//! The backup folder: what it holds after each day and each failure, when a backup is due, and
//! what the Owner is told. The shop's own data and the folder lie in two places, as they do on a
//! computer.
use std::cell::Cell;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use alm_core::synthetic_read_model::ReadModel;
use alm_core::{Money, Role};
use alm_sync::{Intent, SalesAuthority as _};
use tauri_plugin_dialog::FilePath;

use super::commands::{choose_with, folder_save, folder_stop};
use super::*;
use crate::screen_tests::Root;

/// 2025-04-30, 10:00 UTC.
const NOON: u64 = 1_746_007_200_000;
const MINUTE: u64 = 60 * 1000;
const DAY: u64 = 24 * 60 * MINUTE;
const DATA: &str = "ALM_data.json";
const TODAY: &str = "ALM_backup_2025-04-30.json";

struct Shop {
    state: AppState,
    clock: Arc<AtomicU64>,
    out: Root,
    root: Root,
}

fn opened(root: &Path, clock: &Arc<AtomicU64>) -> AppState {
    let mut trial = Trial::open(root, None).unwrap();
    let clock = clock.clone();
    trial.clock = Some(Arc::new(move || clock.load(Ordering::Relaxed)));
    trial.refresh().unwrap();
    Mutex::new(trial)
}

impl Shop {
    fn new(label: &str) -> Self {
        let root = Root::new(label);
        let clock = Arc::new(AtomicU64::new(NOON));
        Self {
            state: opened(&root.0, &clock),
            clock,
            out: Root::new(&format!("{label}-folder")),
            root,
        }
    }

    fn connected(label: &str) -> Self {
        let shop = Self::new(label);
        shop.choose(&shop.out.0).unwrap();
        shop
    }

    fn trial(&self) -> std::sync::MutexGuard<'_, Trial> {
        self.state.lock().unwrap()
    }

    fn reopen(&mut self) {
        self.state = opened(&self.root.0, &self.clock);
    }

    fn command(&self, name: &str) -> State<'_, AppState> {
        State::for_test(&self.state, name).unwrap()
    }

    fn choose(&self, folder: &Path) -> Result<String, String> {
        choose_with(&self.command("folder_choose"), || {
            Some(FilePath::Path(folder.to_owned()))
        })
    }

    fn look(&self) {
        look(&State::for_backup(&self.state)).unwrap();
    }

    fn later(&self, ms: u64) {
        self.clock.fetch_add(ms, Ordering::Relaxed);
    }

    /// One more change, which this device holds.
    fn change(&self) -> u64 {
        let mut trial = self.trial();
        let rate = Money::from_minor_units(i64::try_from(self.held(&trial)).unwrap() + 100);
        trial.send(&Intent::SetLoadingDefault { rate }).unwrap();
        trial.refresh().unwrap();
        self.held(&trial)
    }

    fn held(&self, trial: &Trial) -> u64 {
        trial.projection.checkpoint().unwrap().unwrap().0
    }

    fn files(&self) -> Vec<String> {
        let mut names: Vec<_> = (fs::read_dir(&self.out.0).unwrap())
            .map(|file| file.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    fn read(&self, name: &str) -> Vec<u8> {
        fs::read(self.out.0.join(name)).unwrap()
    }

    /// The checkpoint a file of the folder was made at.
    fn at(&self, name: &str) -> u64 {
        let file = ReadModel::open(Role::Owner, || Ok(self.read(name))).unwrap();
        file.held_book(Role::Owner).unwrap().unwrap().checkpoint
    }

    fn job(&self) -> Job {
        self.trial().folder_job(self.out.0.clone(), false).unwrap()
    }

    fn is_connected(&self) -> bool {
        self.trial().folder_kept().record.folder.is_some()
    }

    fn trouble(&self) -> Option<Trouble> {
        let failed = self.trial().folder_kept().record.failed;
        failed.map(|failed| failed.trouble)
    }

    /// What the page is told with its next background check.
    fn toast(&self) -> Option<String> {
        let reply = crate::commands::sync_pull(self.command("sync_pull"), "settings".into());
        reply.unwrap().toast
    }

    /// Puts another file's start in place of this one's.
    fn rewrite(&self, name: &str, from: &str, to: &str) {
        let text = String::from_utf8(self.read(name)).unwrap();
        assert!(text.contains(from), "{name}: {from}");
        fs::write(self.out.0.join(name), text.replacen(from, to, 1)).unwrap();
    }
}

#[test]
fn changes_are_written_within_minutes_and_each_day_leaves_one_dated_file() {
    let shop = Shop::connected("folder-days");
    assert_eq!(shop.files(), [TODAY, DATA]);
    assert_eq!(shop.read(TODAY), shop.read(DATA));
    let first = shop.at(DATA);

    let changed = shop.change();
    assert!(changed > first);
    shop.look();
    assert_eq!((shop.at(DATA), shop.at(TODAY)), (changed, first));

    let changed = shop.change();
    shop.later(BETWEEN_MS - 1);
    shop.look();
    assert!(shop.at(DATA) < changed, "at most once in a few minutes");
    shop.later(1);
    shop.look();
    assert_eq!(shop.at(DATA), changed);

    fs::remove_file(shop.out.0.join(DATA)).unwrap();
    shop.later(BETWEEN_MS);
    shop.look();
    assert_eq!(shop.files(), [TODAY], "nothing new, so nothing is written");

    shop.later(DAY);
    shop.look();
    assert_eq!(shop.files(), [TODAY, "ALM_backup_2025-05-01.json", DATA]);
    assert_eq!(shop.at("ALM_backup_2025-05-01.json"), changed);
}

#[test]
fn no_backup_is_made_of_data_that_is_old_incomplete_or_not_the_owners() {
    type Change = fn(&mut Trial);
    let cases: [(&str, Change); 5] = [
        ("no answer yet", |trial| {
            trial.sync.status = SyncStatus::Idle
        }),
        ("no connection", |trial| {
            trial.sync.status = SyncStatus::Offline { since_ms: NOON };
        }),
        ("rows that cannot be read", |trial| {
            let batch = trial.authority.pull(Role::Owner, None).unwrap();
            let mut rows = trial.projection.stored_rows().unwrap().unwrap();
            rows.lists.get_mut("owner.book.products").unwrap()[0].1 = "{".into();
            trial.projection.apply_with_rows(&batch, &rows).unwrap();
            trial.reload_projection().unwrap();
            assert!(trial.posted.unproved());
        }),
        ("a Manager", |trial| trial.set_owner(false).unwrap()),
        ("access removed", |trial| trial.revoked = true),
    ];
    for (what, change) in cases {
        let shop = Shop::connected("folder-not-due");
        let before = shop.read(DATA);
        shop.change();
        change(&mut shop.trial());
        shop.look();
        assert_eq!(shop.read(DATA), before, "{what}");
        assert_eq!(shop.files(), [TODAY, DATA], "{what}");
    }
}

#[test]
fn a_failure_at_any_step_leaves_the_old_files_and_no_other() {
    let full = |_: &Path, _: &[u8]| Err(io::ErrorKind::StorageFull.into());
    let denied = |_: &Path, _: &[u8]| Err(io::ErrorKind::PermissionDenied.into());
    let short = |path: &Path, bytes: &[u8]| fs::write(path, &bytes[..bytes.len() / 2]);
    let half_then_full = |path: &Path, bytes: &[u8]| {
        fs::write(path, &bytes[..bytes.len() / 2])?;
        Err(io::ErrorKind::StorageFull.into())
    };
    let busy = |_: &Path, _: &Path| Err(io::Error::from_raw_os_error(32));
    let refused = |_: &Path, _: &Path| Err(io::ErrorKind::PermissionDenied.into());
    let real = Disk::REAL;
    let disk = |write, rename, windows| Disk {
        write,
        rename,
        windows,
    };
    let cases = [
        ("full", disk(&full, real.rename, false), Trouble::Full),
        (
            "full halfway",
            disk(&half_then_full, real.rename, false),
            Trouble::Full,
        ),
        ("denied", disk(&denied, real.rename, false), Trouble::Denied),
        ("cut", disk(&short, real.rename, false), Trouble::NotWhole),
        ("open", disk(real.write, &busy, true), Trouble::InUse),
        ("open too", disk(real.write, &refused, true), Trouble::InUse),
        ("fixed", disk(real.write, &refused, false), Trouble::Denied),
    ];
    let shop = Shop::connected("folder-failures");
    let before = shop.read(DATA);
    shop.change();
    shop.later(DAY);
    for (what, disk, trouble) in &cases {
        let done = shop.job().run(disk, &|| true);
        assert_eq!(done, Err(*trouble), "{what}");
        assert_eq!(shop.files(), [TODAY, DATA], "{what}");
        assert!(shop.read(DATA) == before, "{what}");
    }

    // The current file is in its place already when the dated one fails.
    let not_dated = |from: &Path, to: &Path| {
        if to.ends_with(DATA) {
            fs::rename(from, to)
        } else {
            Err(io::ErrorKind::StorageFull.into())
        }
    };
    let done = shop
        .job()
        .run(&disk(real.write, &not_dated, false), &|| true);
    assert_eq!(done, Err(Trouble::Full));
    assert_eq!(shop.files(), [TODAY, DATA]);
    assert!(shop.read(DATA) != before);

    let elsewhere = shop.out.0.with_extension("away");
    fs::rename(&shop.out.0, &elsewhere).unwrap();
    assert_eq!(shop.job().run(&real, &|| true), Err(Trouble::Gone));
    assert!(!shop.out.0.exists(), "no folder is made in its place");
    fs::rename(&elsewhere, &shop.out.0).unwrap();
    assert!(matches!(shop.job().run(&real, &|| true), Ok(Some(_))));
}

#[test]
fn a_write_clears_what_this_device_left_and_nothing_else() {
    let shop = Shop::connected("folder-leftovers");
    let own = shop.trial().device_id.clone();
    let stay = [
        format!("{DATA}.another-device.tmp"),
        format!("notes.txt.{own}.tmp"),
        format!("ALM_backup_draft.json.{own}.tmp"),
    ];
    let go = [format!("{DATA}.{own}.tmp"), format!("{TODAY}.{own}.tmp")];
    for name in stay.iter().chain(&go) {
        fs::write(shop.out.0.join(name), b"half").unwrap();
    }
    shop.change();
    shop.look();
    let mut expected = [&stay[..], &[TODAY.to_owned(), DATA.to_owned()]].concat();
    expected.sort();
    assert_eq!(shop.files(), expected);
}

#[test]
fn the_newest_thirty_dated_files_stay_and_only_this_shops_are_removed() {
    let shop = Shop::connected("folder-thirty");
    let ours = shop.read(DATA);
    let older: Vec<_> = (1..=31)
        .map(|day| format!("ALM_backup_2025-03-{day:02}.json"))
        .collect();
    for name in &older {
        fs::write(shop.out.0.join(name), &ours).unwrap();
    }
    let others = [
        "ALM_backup_2025-1-02.json",
        "ALM_backup_2025-01-03 (1).json",
        "ALM_backup_2025-02-30.json",
        "ALM-backup-2025-01-04.json",
        "alm_backup_2025-01-05.json",
        "ALM_backup_2025-01-06.json.old",
    ];
    for name in others {
        fs::write(shop.out.0.join(name), &ours).unwrap();
    }
    fs::write(
        shop.out.0.join("ALM_backup_2025-01-07.json"),
        br#"{"meta":{"version":2}}"#,
    )
    .unwrap();
    fs::create_dir(shop.out.0.join("ALM_backup_2025-01-08.json")).unwrap();
    let before = shop.files();

    shop.change();
    shop.later(DAY);
    let full = |_: &Path, _: &[u8]| Err(io::ErrorKind::StorageFull.into());
    let disk = Disk {
        write: &full,
        ..Disk::REAL
    };
    assert_eq!(shop.job().run(&disk, &|| true), Err(Trouble::Full));
    assert_eq!(shop.files(), before, "a failure removes nothing");

    shop.look();
    let mut expected = before;
    expected.push("ALM_backup_2025-05-01.json".into());
    // Today's and yesterday's, and 28 of March.
    expected.retain(|name| !older[..3].contains(name));
    expected.sort();
    assert_eq!(shop.files(), expected);
}

#[test]
fn a_file_of_the_old_app_or_another_shop_and_a_newer_one_are_not_replaced() {
    let old_app = br#"{"meta":{"version":2},"bills":[]}"#;
    let shop = Shop::new("folder-foreign");
    for name in [DATA, TODAY] {
        fs::write(shop.out.0.join(name), old_app).unwrap();
        let refused = shop.choose(&shop.out.0).unwrap_err();
        assert_eq!(refused, Trouble::Foreign.words());
        assert_eq!(shop.files(), [name]);
        assert_eq!(shop.read(name), old_app);
        assert!(!shop.is_connected(), "it is not kept");
        fs::remove_file(shop.out.0.join(name)).unwrap();
    }

    shop.choose(&shop.out.0).unwrap();
    let own = shop.read(DATA);
    let checkpoint = shop.at(DATA);
    shop.rewrite(DATA, r#""shop":"simulation""#, r#""shop":"another shop""#);
    let other = shop.read(DATA);
    shop.change();
    shop.look();
    assert_eq!(shop.trouble(), Some(Trouble::Foreign));
    assert_eq!(shop.read(DATA), other);

    fs::write(shop.out.0.join(DATA), own).unwrap();
    let newer = format!(r#""checkpoint":{}"#, checkpoint + 1000);
    shop.rewrite(DATA, &format!(r#""checkpoint":{checkpoint}"#), &newer);
    shop.later(BETWEEN_MS);
    shop.look();
    assert_eq!(shop.trouble(), Some(Trouble::Newer));
    let start = String::from_utf8(shop.read(DATA)[..200].to_vec()).unwrap();
    assert!(start.contains(&newer));

    let page = folder_save(shop.command("folder_save")).unwrap();
    assert!(page.contains("Saved to folder ✓"));
    assert_eq!(shop.trouble(), None);
    assert_eq!(shop.at(DATA), shop.held(&shop.trial()));
}

#[test]
fn a_folder_is_chosen_changed_and_stopped_and_the_choice_stays() {
    let mut shop = Shop::new("folder-choice");
    let page = shop.trial().render("settings").unwrap();
    assert!(page.contains("📁 Connect Backup Folder"));
    assert!(!page.contains("Stop Folder Backup"));
    assert!(folder_save(shop.command("folder_save")).is_err());

    let closed = choose_with(&shop.command("folder_choose"), || None).unwrap();
    assert_eq!(closed, "");
    let inside = shop.root.0.join("inside");
    fs::create_dir(&inside).unwrap();
    let refused = shop.choose(&inside).unwrap_err();
    assert_eq!(refused, "Choose a folder outside this app's data folder.");
    let refused = shop.choose(&shop.out.0.join("no such")).unwrap_err();
    assert_eq!(refused, Trouble::Gone.words());
    assert!(!shop.is_connected());

    let page = shop.choose(&shop.out.0).unwrap();
    for words in [
        "Backup folder set: ",
        "📁 Change Backup Folder",
        "Save to Folder Now",
        "Stop Folder Backup",
        "Last folder backup: 30 Apr, 10:00 am",
        &shop.out.0.display().to_string(),
    ] {
        assert!(page.contains(words), "{words}");
    }

    shop.reopen();
    assert!(shop.is_connected(), "after the app was closed");
    let page = shop.trial().render("settings").unwrap();
    assert!(page.contains("Last folder backup: 30 Apr, 10:00 am"));

    let second = Root::new("folder-choice-second");
    shop.choose(&second.0).unwrap();
    let left = shop.read(DATA);
    shop.change();
    shop.look();
    assert_eq!(shop.read(DATA), left, "the first folder is left as it was");
    assert_ne!(fs::read(second.0.join(DATA)).unwrap(), left);

    let page = folder_stop(shop.command("folder_stop")).unwrap();
    assert!(page.contains("The files in the folder stay there."));
    assert!(page.contains("📁 Connect Backup Folder"));
    let left = fs::read(second.0.join(DATA)).unwrap();
    shop.change();
    shop.later(DAY);
    shop.look();
    assert_eq!(fs::read(second.0.join(DATA)).unwrap(), left);
    shop.reopen();
    assert!(!shop.is_connected());
}

#[test]
fn only_the_owner_sees_the_folder_and_what_its_files_show() {
    let shop = Shop::connected("folder-seen");
    let page = shop.trial().render("settings").unwrap();
    for words in [
        "The files show your costs and profit to whoever opens the folder",
        "on another disk or a synced drive",
        "your data also survives the loss of this computer",
    ] {
        assert!(page.contains(words), "{words}");
    }
    shop.trial().set_owner(false).unwrap();
    let page = shop.trial().render("settings").unwrap();
    for word in ["folder_", "Backup Folder", "Auto-save", "ALM_data.json"] {
        assert!(!page.contains(word), "Manager: {word}");
    }
    for name in ["folder_choose", "folder_save", "folder_stop"] {
        assert!(shop.command(name).lock().is_err(), "Manager: {name}");
    }
    assert_eq!(shop.trial().folder_news(), None);
}

#[test]
fn a_failure_is_told_once_and_again_after_it_was_mended() {
    let shop = Shop::connected("folder-told");
    let away = shop.out.0.with_extension("away");
    let part = |away_now: bool| {
        let (from, to) = if away_now {
            (&shop.out.0, &away)
        } else {
            (&away, &shop.out.0)
        };
        fs::rename(from, to).unwrap();
    };
    assert_eq!(shop.toast(), None);
    let gone = format!("Folder backup failed. {}", Trouble::Gone.words());

    part(true);
    shop.change();
    shop.look();
    assert_eq!(shop.toast(), Some(gone.clone()));
    let page = shop.trial().render("settings").unwrap();
    assert!(page.contains("(last try failed)"));
    assert!(page.contains("The last try (30 Apr, 10:00 am) failed. The backup folder is not"));
    assert!(page.contains("Last folder backup: 30 Apr, 10:00 am"));
    for _ in 0..3 {
        shop.later(BETWEEN_MS);
        shop.look();
        assert_eq!(shop.toast(), None);
    }
    let page = shop.trial().render("settings").unwrap();
    assert!(page.contains("The last try (30 Apr, 10:15 am) failed."));

    part(false);
    fs::write(shop.out.0.join(DATA), b"{}").unwrap();
    shop.later(BETWEEN_MS);
    shop.look();
    let foreign = format!("Folder backup failed. {}", Trouble::Foreign.words());
    assert_eq!(shop.toast(), Some(foreign), "another reason is told");

    fs::remove_file(shop.out.0.join(DATA)).unwrap();
    shop.later(BETWEEN_MS);
    shop.look();
    assert_eq!((shop.trouble(), shop.toast()), (None, None));
    let page = shop.trial().render("settings").unwrap();
    assert!(page.contains("Last folder backup: 30 Apr, 10:25 am"));
    assert!(!page.contains("The last try"));

    part(true);
    shop.change();
    shop.later(BETWEEN_MS);
    shop.look();
    assert_eq!(shop.toast(), Some(gone));
    part(false);
}

#[test]
fn a_backup_older_than_two_days_is_told_once_when_the_app_is_opened() {
    let mut shop = Shop::connected("folder-old");
    shop.later(OLD_MS);
    shop.reopen();
    assert_eq!(shop.trial().folder_news(), None);

    shop.later(1);
    assert_eq!(shop.trial().folder_news(), None, "only at the opening");
    shop.reopen();
    let told = shop.trial().folder_news().unwrap();
    assert_eq!(
        told,
        "The last backup in the backup folder is more than two days old (30 Apr, 10:00 am). \
         A new one is made once this device is up to date."
    );
    assert_eq!(shop.trial().folder_news(), None);
}

#[test]
fn a_choice_that_cannot_be_read_again_is_said() {
    let mut shop = Shop::connected("folder-unreadable");
    let file = {
        let trial = shop.trial();
        trial.folder_file(&trial.account)
    };
    for damaged in [
        "folder\n",
        "good\tno number\t1\n",
        "failed\tunknown\t1\tnew\n",
    ] {
        fs::write(&file, damaged).unwrap();
        shop.reopen();
        assert_eq!(shop.trouble(), Some(Trouble::Forgotten), "{damaged}");
        let told = shop.trial().folder_news().unwrap();
        assert!(told.ends_with(Trouble::Forgotten.words()));
        let trial = shop.trial();
        assert!(trial.has_files_outside(&trial.account), "they may be there");
    }
    shop.choose(&shop.out.0).unwrap();
    assert_eq!(shop.trouble(), None);
}

#[test]
fn the_app_is_free_while_a_backup_is_made_and_written() {
    let shop = Shop::connected("folder-free");
    shop.change();
    let free = Cell::new(0);
    let look = || {
        assert!(shop.state.try_lock().is_ok(), "the app waits");
        free.set(free.get() + 1);
    };
    let write = |path: &Path, bytes: &[u8]| {
        look();
        (Disk::REAL.write)(path, bytes)
    };
    let rename = |from: &Path, to: &Path| {
        look();
        fs::rename(from, to)
    };
    let disk = Disk {
        write: &write,
        rename: &rename,
        windows: false,
    };
    let done = shop.job().run(&disk, &|| true);
    assert!(matches!(done, Ok(Some(_))));
    assert_eq!(free.get(), 2);
}

#[test]
fn a_session_that_ends_while_a_backup_is_written_changes_no_file() {
    let shop = Shop::connected("folder-session");
    let before = shop.read(DATA);
    shop.change();
    let job = shop.job();
    let write = |path: &Path, bytes: &[u8]| {
        shop.trial().leave_session("", false);
        (Disk::REAL.write)(path, bytes)
    };
    let disk = Disk {
        write: &write,
        ..Disk::REAL
    };
    let done = job.run(&disk, &|| shop.trial().still_backs_up(&job.source));
    assert_eq!(done, Ok(None));
    assert_eq!(shop.files(), [TODAY, DATA]);
    assert!(shop.read(DATA) == before);
    let record = |shop: &Shop| shop.trial().folder_kept().record.clone();
    let kept = record(&shop);
    shop.trial().folder_done(&job, Err(Trouble::Full)).unwrap();
    assert_eq!(record(&shop), kept, "nor what the next session is told");
}

#[test]
fn a_sign_out_leaves_the_folder_and_the_same_account_finds_it_again() {
    let root = Root::new("folder-sign-out");
    let out = Root::new("folder-sign-out-folder");
    let state: AppState = Mutex::new(crate::credentials_tests::signed_in_owner(&root.0));
    let choose = State::for_test(&state, "folder_choose").unwrap();
    choose_with(&choose, || Some(FilePath::Path(out.0.clone()))).unwrap();
    let file = |name: &str| -> PathBuf { out.0.join(name) };
    let kept = fs::read(file(DATA)).unwrap();
    let except =
        "removed from this device, except the files in the backup folder, which stay there.";

    let mut trial = state.lock().unwrap();
    trial.rest_logout().unwrap();
    assert!(trial.message.contains(except), "{}", trial.message);
    assert_eq!(fs::read(file(DATA)).unwrap(), kept);
    assert!(trial.folder_view().is_none(), "nobody is signed in");

    let login = crate::dev_authority::LoginForm::new("owner@alm.test", "synthetic-password");
    trial.rest_login(&login).unwrap();
    assert!(
        trial.folder_view().is_none(),
        "locked until the server answers"
    );
    let answer = trial.authority.pull(Role::Owner, None).unwrap();
    trial.store_batch(&answer).unwrap();
    let view = trial.folder_view().unwrap();
    assert_eq!(view.folder, Some(out.0.display().to_string()));
    drop(trial);

    // The files of a folder that was stopped stay too, and no removal of them is claimed.
    folder_stop(State::for_test(&state, "folder_stop").unwrap()).unwrap();
    let mut trial = state.lock().unwrap();
    trial.rest_logout().unwrap();
    assert!(trial.message.contains(except), "{}", trial.message);
    assert_eq!(fs::read(file(DATA)).unwrap(), kept);
}

/// The file in the folder may be all that is left of a shop whose data was lost.
#[test]
fn an_empty_shop_never_replaces_the_backup_that_can_fill_it() {
    let shop = Shop::connected("folder-empty");
    shop.change();
    shop.later(BETWEEN_MS);
    shop.look();
    let (kept, files) = (shop.read(DATA), shop.files());
    crate::follow_tests::filled::lose_the_data(&mut shop.trial());
    shop.later(DAY);
    shop.look();
    assert_eq!(shop.trouble(), Some(Trouble::Empty));
    let page = folder_save(shop.command("folder_save")).unwrap();
    assert!(page.contains("(last try failed)"));
    let refused = shop.choose(&shop.out.0).unwrap_err();
    assert_eq!(refused, Trouble::Empty.words());
    assert!(shop.read(DATA) == kept);
    assert_eq!(shop.files(), files);

    let mut trial = shop.trial();
    let page = trial.render("settings").unwrap();
    assert!(page.contains(r#"data-action="backup_fill_open" data-q="folder""#));
    trial.fill_open("folder").unwrap();
    trial.fill_confirm("FILL").unwrap();
    let page = trial.render("settings").unwrap();
    assert!(page.contains("The server took ALM_data.json"));
    assert!(page.contains("Every row of the server is the file's ✓"));
    let held = shop.held(&trial);
    drop(trial);
    shop.later(BETWEEN_MS);
    shop.look();
    assert_eq!((shop.trouble(), shop.at(DATA)), (None, held));
}

#[test]
fn an_account_without_a_folder_is_told_that_its_backups_were_removed() {
    let root = Root::new("folder-sign-out-none");
    let mut trial = crate::credentials_tests::signed_in_owner(&root.0);
    trial.rest_logout().unwrap();
    let removed = "This account's backups were removed from this device.";
    assert!(trial.message.ends_with(removed), "{}", trial.message);
}
