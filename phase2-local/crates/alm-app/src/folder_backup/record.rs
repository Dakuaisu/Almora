//! What a device remembers of an account's backup folder: where it is, the last good backup and
//! what stopped the last one. It holds no figure of the shop, so it stays after a sign-out.
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// Why a backup was not made.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Trouble {
    Gone,
    Full,
    Denied,
    InUse,
    Foreign,
    Newer,
    Empty,
    NotWhole,
    NotMade,
    Forgotten,
    Other,
}

impl Trouble {
    const ALL: [(Self, &'static str); 11] = [
        (Self::Gone, "gone"),
        (Self::Full, "full"),
        (Self::Denied, "denied"),
        (Self::InUse, "in-use"),
        (Self::Foreign, "foreign"),
        (Self::Newer, "newer"),
        (Self::Empty, "empty"),
        (Self::NotWhole, "not-whole"),
        (Self::NotMade, "not-made"),
        (Self::Forgotten, "forgotten"),
        (Self::Other, "other"),
    ];

    /// What happened and what to do.
    pub(crate) const fn words(self) -> &'static str {
        match self {
            Self::Gone => {
                "The backup folder is not there. Connect its disk or drive again, or press Change Backup Folder."
            }
            Self::Full => {
                "The disk of the backup folder is full. Free some space on it, or choose a folder on another disk."
            }
            Self::Denied if cfg!(target_os = "macos") => {
                "This app may not write in the backup folder. Allow it in System Settings, Privacy & Security, Files and Folders, or choose another folder."
            }
            Self::Denied => {
                "This app may not write in the backup folder. Allow it in the folder's properties, or choose another folder."
            }
            Self::InUse => {
                "The backup file is open in another program, so it was not replaced. Close that program: the backup is tried again in a few minutes."
            }
            Self::Foreign => {
                "The folder holds a backup of the old app or of another shop under the same name, so nothing was written over it. Choose another folder."
            }
            Self::Newer => {
                "The folder holds a newer backup of this shop than this device's data, so it was left as it is. Choose another folder. If this one is connected and the server's data was put back to an earlier day, Save to Folder Now replaces it."
            }
            Self::Empty => {
                "The server holds no shop data, so the backup in the folder was left as it is. If the data was lost, fill the server from that backup under Backup & Restore."
            }
            Self::NotWhole => {
                "The new file could not be read back as it was written, so the old one was kept. Check the disk, or choose a folder on another one."
            }
            Self::NotMade => {
                "The backup could not be made from this device's data. It is tried again in a few minutes; if it goes on, have the app checked."
            }
            Self::Forgotten => {
                "This device could not read which backup folder was chosen. Choose it again."
            }
            Self::Other => {
                "The backup could not be written. It is tried again in a few minutes; if it goes on, choose another folder."
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Good {
    pub(super) at_ms: u64,
    pub(super) checkpoint: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Failed {
    pub(super) trouble: Trouble,
    pub(super) at_ms: u64,
    pub(super) told: bool,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(super) struct Record {
    pub(super) folder: Option<PathBuf>,
    pub(super) good: Option<Good>,
    pub(super) failed: Option<Failed>,
    /// An earlier folder, which keeps its files.
    left: bool,
}

impl Record {
    /// Starts anew with `folder`, or with none.
    pub(super) fn begin(&mut self, folder: Option<PathBuf>, good: Option<Good>) {
        let left =
            self.leaves_files() && (self.left || self.folder.is_none() || self.folder != folder);
        *self = Self {
            folder,
            good,
            failed: None,
            left,
        };
    }

    /// Whether files may lie in a folder outside the app, also in one that was forgotten.
    pub(super) fn leaves_files(&self) -> bool {
        let forgotten = |failed: Failed| failed.trouble == Trouble::Forgotten;
        self.left || self.folder.is_some() || self.failed.is_some_and(forgotten)
    }

    /// The record at `path`; one that cannot be read says so, as the backups stop with it.
    pub(super) fn read(path: &Path, now_ms: u64) -> Self {
        let read = match std::fs::read_to_string(path) {
            Err(error) if error.kind() == ErrorKind::NotFound => return Self::default(),
            text => text.ok().and_then(|text| Self::parse(&text)),
        };
        read.unwrap_or_else(|| {
            let mut lost = Self::default();
            lost.fail(Trouble::Forgotten, now_ms);
            lost
        })
    }

    fn parse(text: &str) -> Option<Self> {
        let mut record = Self::default();
        for line in text.lines() {
            let (key, value) = line.split_once('\t')?;
            let mut parts = value.split('\t');
            match key {
                "folder" => record.folder = Some(PathBuf::from(value)),
                "left" => record.left = value == "files",
                "good" => {
                    record.good = Some(Good {
                        at_ms: parts.next()?.parse().ok()?,
                        checkpoint: parts.next()?.parse().ok()?,
                    });
                }
                "failed" => {
                    let word = parts.next()?;
                    record.failed = Some(Failed {
                        trouble: Trouble::ALL.iter().find(|(_, w)| *w == word)?.0,
                        at_ms: parts.next()?.parse().ok()?,
                        told: parts.next()? == "told",
                    });
                }
                _ => return None,
            }
        }
        Some(record)
    }

    pub(super) fn save(&self, path: &Path) -> Result<(), String> {
        let mut text = String::new();
        if let Some(folder) = &self.folder {
            text += &format!("folder\t{}\n", folder.to_str().ok_or("Unreadable path.")?);
        }
        if self.left {
            text += "left\tfiles\n";
        }
        if let Some(good) = self.good {
            text += &format!("good\t{}\t{}\n", good.at_ms, good.checkpoint);
        }
        if let Some(failed) = self.failed {
            let word = Trouble::ALL.iter().find(|(t, _)| *t == failed.trouble);
            text += &format!(
                "failed\t{}\t{}\t{}\n",
                word.map_or("other", |(_, word)| *word),
                failed.at_ms,
                if failed.told { "told" } else { "new" }
            );
        }
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(crate::text)?;
        }
        crate::dev_authority::write_atomic(path, &path.with_extension("tmp"), text.as_bytes())
    }

    pub(super) fn told(&mut self) {
        if let Some(failed) = &mut self.failed {
            failed.told = true;
        }
    }

    /// Notes a failure; the same one again was told already.
    pub(super) fn fail(&mut self, trouble: Trouble, now_ms: u64) {
        let told = self
            .failed
            .is_some_and(|failed| failed.told && failed.trouble == trouble);
        self.failed = Some(Failed {
            trouble,
            at_ms: now_ms,
            told,
        });
    }
}
