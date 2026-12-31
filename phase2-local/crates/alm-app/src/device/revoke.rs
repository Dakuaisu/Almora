//! End access first, then try every cleanup step even if a file or the credential store fails.
use std::io;
use std::sync::PoisonError;

use alm_core::Role;
use alm_store::ProjectionStore;

use crate::{Trial, text};

#[derive(Default)]
struct Cleanup(Vec<String>);

impl Cleanup {
    fn attempt(&mut self, what: &str, result: Result<(), impl std::fmt::Display>) {
        if let Err(error) = result {
            self.0.push(format!("{what}: {error}"));
        }
    }

    fn file(&mut self, what: &str, result: io::Result<()>) {
        self.attempt(
            what,
            result.or_else(|err| {
                if err.kind() == io::ErrorKind::NotFound {
                    Ok(())
                } else {
                    Err(err)
                }
            }),
        );
    }
}

impl Trial {
    pub(crate) fn downgrade(&mut self, granted: Role) -> Result<(), String> {
        self.owner = granted == Role::Owner;
        let message = match granted {
            Role::Manager => "This account is no longer an Owner on the server: sign in again.",
            Role::Owner => "This account's role changed to Owner on the server: sign in again.",
        };
        self.leave_session(message, true);
        if self.rest_config.is_none() && self.refresh().is_err() {
            self.mark_sync_problem();
        }
        Ok(())
    }

    pub(crate) fn revoke(&mut self) -> Result<(), String> {
        if self.revoked {
            return Ok(());
        }
        self.revoked = true;
        self.leave_session(crate::trial::REVOKED, true);
        crate::device_log::record(
            &self.device_root,
            "sync",
            "Sync stopped: this account's access was removed",
        );
        Ok(())
    }

    /// Drops authorization and screen data before any credential, file or network work.
    /// A normal sign-out keeps the account's outbox; a change of access purges it.
    pub(crate) fn leave_session(&mut self, message: &str, drop_queue: bool) {
        self.sync.reset_session();
        self.forget_folder();
        // A backup being made has the shop's file open for a moment: it could not be removed.
        let reading = self.device_file_reading.clone();
        let _closed = reading.lock().unwrap_or_else(PoisonError::into_inner);
        let session = self.session.take();
        self.rest = None;
        self.reset_screen_state();
        self.directory.customers.clear();
        let mut cleanup = Cleanup::default();
        cleanup.attempt(
            "clear posted view",
            super::Posted::empty().map(|posted| self.posted = posted),
        );
        let remembered = if session.is_none() && self.rest_config.is_some() {
            match crate::dev_authority::saved_account_id(&self.device_root) {
                Ok(account) => account,
                Err(error) => {
                    cleanup.attempt("read sign-in marker", Err::<(), _>(error));
                    None
                }
            }
        } else {
            None
        };
        let files_outside = std::iter::once(self.account.as_str())
            .chain(remembered.as_deref())
            .any(|account| self.has_files_outside(account));
        if let Some(session) = session.as_ref() {
            cleanup.attempt("forget sign-in", self.forget_credentials(session.user_id()));
        } else if let Some(account) = remembered.as_deref() {
            cleanup.attempt("forget sign-in", self.forget_credentials(account));
        } else if self.rest_config.is_some() {
            cleanup.attempt("forget sign-in marker", self.remove_sign_in_marker());
        }

        // The open SQLite file is purged in place; delete the other role's file independently.
        let other = match self.projection.role() {
            Role::Owner => Role::Manager,
            Role::Manager => Role::Owner,
        };
        let mut owner_files = Cleanup::default();
        owner_files.attempt("remove the shop's data", self.projection.purge());
        owner_files.attempt(
            "remove the other role's shop data",
            ProjectionStore::remove_scoped(&self.device_root, &self.account, other),
        );
        if let Some(account) = remembered
            .as_deref()
            .filter(|account| *account != self.account.as_str())
        {
            owner_files.attempt(
                "remove the remembered Owner's shop data",
                ProjectionStore::remove_scoped(&self.device_root, account, Role::Owner),
            );
            owner_files.attempt(
                "remove the remembered Manager's shop data",
                ProjectionStore::remove_scoped(&self.device_root, account, Role::Manager),
            );
        }
        if drop_queue && !self.revoked && self.projection.role() != self.role() {
            let old = self.projection.role();
            let opened =
                ProjectionStore::open_scoped(&self.device_root, &self.account, self.role());
            cleanup.attempt(
                "open the new role's shop data",
                opened.map(|store| self.projection = store),
            );
            if self.projection.role() != old {
                owner_files.attempt(
                    "remove the old role's shop data",
                    ProjectionStore::remove_scoped(&self.device_root, &self.account, old),
                );
            }
        }
        if drop_queue {
            owner_files.attempt("purge queued requests", self.outbox.purge());
        } else if self.rehearsal.is_none() {
            owner_files.attempt("scrub resolved requests", self.outbox.scrub_resolved());
        }
        owner_files.file("remove outputs", std::fs::remove_dir_all(&self.outputs));
        if self.outputs != self.device_root.join("outputs") {
            owner_files.file(
                "remove device outputs",
                std::fs::remove_dir_all(self.device_root.join("outputs")),
            );
        }
        owner_files.file(
            "remove restored copies",
            std::fs::remove_dir_all(self.device_root.join("restored")),
        );
        owner_files.file(
            "remove temporary restore",
            std::fs::remove_file(self.device_root.join("shop.json.restoring")),
        );
        if self.rehearsal.is_none() {
            owner_files.attempt(
                "remove archived shop records",
                self.shop
                    .scrub_to_settings(Role::Owner)
                    .map_err(crate::refusal),
            );
            owner_files.file(
                "remove backups",
                std::fs::remove_dir_all(self.device_root.join("backups")),
            );
            owner_files.file(
                "remove legacy imports",
                std::fs::remove_dir_all(self.legacy_dir()),
            );
            owner_files.file(
                "remove old settings stage",
                std::fs::remove_file(self.device_root.join("shop.setting-stage")),
            );
            match std::fs::read_dir(&self.device_root) {
                Ok(entries) => {
                    for entry in entries {
                        match entry {
                            Ok(entry)
                                if entry
                                    .file_name()
                                    .to_string_lossy()
                                    .starts_with("shop.json.stage-") =>
                            {
                                owner_files.file(
                                    "remove staged shop archive",
                                    std::fs::remove_file(entry.path()),
                                );
                            }
                            Ok(_) => {}
                            Err(error) => {
                                owner_files
                                    .attempt("read staged shop archives", Err::<(), _>(error));
                            }
                        }
                    }
                }
                Err(error) => owner_files.attempt("read staged shop archives", Err::<(), _>(error)),
            }
        }

        if let Some(session) = session {
            cleanup.attempt(
                "end the session at the sign-in service",
                session
                    .sign_out()
                    .map_err(|_| "could not confirm sign-out at the service"),
            );
        }
        self.not_remembered = false;
        message.clone_into(&mut self.message);
        if owner_files.0.is_empty() && self.rehearsal.is_none() {
            if !self.message.is_empty() {
                self.message.push(' ');
            }
            self.message += if files_outside {
                "This account's backups were removed from this device, except the files in the backup folder, which stay there."
            } else {
                "This account's backups were removed from this device."
            };
        }
        cleanup.0.extend(owner_files.0);
        if !cleanup.0.is_empty() {
            self.message += &format!(" Cleanup incomplete: {}.", cleanup.0.join("; "));
        }
    }

    pub(crate) fn remove_sign_in_marker(&mut self) -> Result<(), String> {
        self.saved_refresh = None;
        let tmp = self.device_root.join("signed-in-account.txt.tmp");
        let _ = std::fs::remove_file(tmp);
        match std::fs::remove_file(self.device_root.join(crate::dev_authority::SIGNED_IN)) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(text(error)),
        }
    }
}
