//! What a device remembers of its updates, and the downloaded version that waits to be installed.
//! Nothing here is the shop's, so it stays after a sign-out.
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use super::release::{Offer, Version};
use crate::text;

/// Why there is no new version, or why it was not installed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Trouble {
    NoAnswer,
    Unusable,
    TooLarge,
    Cut,
    Forged,
    NotKept,
    Lost,
    Changed,
    NoConnection,
    Busy,
    Printing,
    NotAllowed,
    Declined,
    NoSpace,
    NotInstalled,
}

impl Trouble {
    const ALL: [(Self, &'static str); 15] = [
        (Self::NoAnswer, "no-answer"),
        (Self::Unusable, "unusable"),
        (Self::TooLarge, "too-large"),
        (Self::Cut, "cut"),
        (Self::Forged, "forged"),
        (Self::NotKept, "not-kept"),
        (Self::Lost, "lost"),
        (Self::Changed, "changed"),
        (Self::NoConnection, "no-connection"),
        (Self::Busy, "busy"),
        (Self::Printing, "printing"),
        (Self::NotAllowed, "not-allowed"),
        (Self::Declined, "declined"),
        (Self::NoSpace, "no-space"),
        (Self::NotInstalled, "not-installed"),
    ];

    pub(super) fn named(word: &str) -> Option<Self> {
        (Self::ALL.iter().find(|(_, name)| *name == word)).map(|(trouble, _)| *trouble)
    }

    fn name(self) -> &'static str {
        (Self::ALL.iter().find(|(trouble, _)| *trouble == self)).map_or("", |(_, name)| *name)
    }

    /// What happened and what to do.
    pub(crate) const fn words(self) -> &'static str {
        match self {
            Self::NoAnswer => {
                "There was no answer from the place new versions come from. It is asked again within an hour."
            }
            Self::Unusable => {
                "The newest release could not be read. It is looked at again within an hour; if it goes on, have the release checked."
            }
            Self::TooLarge => {
                "The new version's file is larger than an update can be, so nothing was kept. Have the release checked."
            }
            Self::Cut => {
                "The download broke off, so nothing of it was kept. It is tried again within an hour."
            }
            Self::Forged => {
                "The new version's file is not signed as this app's for this version, so it was thrown away. Have the release checked."
            }
            Self::NotKept => {
                "The new version could not be kept on this device. Free some space on it: it is tried again within an hour."
            }
            Self::Lost => {
                "The downloaded version was no longer whole, so it was thrown away and nothing was installed. It is downloaded again."
            }
            Self::Changed => {
                "The release was changed after it was downloaded, so nothing was installed. It is looked at again now."
            }
            Self::NoConnection => {
                "A new version is installed only with a connection, and there was none. Press Update now in Settings once this device is connected."
            }
            Self::Busy => {
                "Something in the app was not finished yet, so nothing was installed. Press Update now in Settings: it says what it waits for."
            }
            Self::Printing => {
                "A document is still being printed, so nothing was installed. Press Update now in Settings when it is done."
            }
            Self::NotAllowed => {
                "Android does not let this app install its own versions yet. Press Update now in Settings, allow it on the page that opens, then press Update now again."
            }
            Self::Declined => {
                "Android's question was not answered with yes, so nothing was installed. Press Update now in Settings to be asked again."
            }
            Self::NoSpace => {
                "There is not enough space on this device to install the new version. Free some, then press Update now in Settings."
            }
            Self::NotInstalled => {
                "The new version could not be installed, and the app is as it was. Press Update now in Settings to try again."
            }
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(super) struct Record {
    /// When the last release was read.
    pub(super) checked_ms: Option<u64>,
    pub(super) failed: Option<(Trouble, u64)>,
    /// The version whose install was begun: it is not begun again by itself.
    pub(super) tried: Option<Version>,
}

impl Record {
    fn path(shelf: &Path) -> PathBuf {
        shelf.join("record.txt")
    }

    /// The record in `shelf`; without one that can be read the device just asks again.
    pub(super) fn read(shelf: &Path) -> Self {
        let mut record = Self::default();
        for line in std::fs::read_to_string(Self::path(shelf))
            .unwrap_or_default()
            .lines()
        {
            let parts: Vec<_> = line.split('\t').collect();
            match parts[..] {
                ["checked", at] => record.checked_ms = at.parse().ok(),
                ["failed", word, at] => record.failed = Trouble::named(word).zip(at.parse().ok()),
                ["tried", version] => record.tried = Version::parse(version),
                _ => {}
            }
        }
        record
    }

    pub(super) fn save(&self, shelf: &Path) -> Result<(), String> {
        let mut text = String::new();
        if let Some(at) = self.checked_ms {
            text += &format!("checked\t{at}\n");
        }
        if let Some((trouble, at)) = self.failed {
            text += &format!("failed\t{}\t{at}\n", trouble.name());
        }
        if let Some(version) = self.tried {
            text += &format!("tried\t{version}\n");
        }
        write(&Self::path(shelf), text.as_bytes())
    }
}

/// Writes a whole file, or leaves the one that is there.
pub(super) fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(text)?;
    }
    crate::dev_authority::write_atomic(path, &path.with_extension("tmp"), bytes)
}

/// The downloaded file of a version, under one name, so that Android's installer is never given
/// another one.
const FILE: &str = "new-version.bin";
/// What the file is, written once the file is whole.
const OFFER: &str = "new-version.json";

/// Removes the downloaded version, whole or not.
pub(super) fn clear(shelf: &Path) -> Result<(), String> {
    for name in [OFFER, FILE, "new-version.tmp"] {
        match std::fs::remove_file(shelf.join(name)) {
            Err(error) if error.kind() != ErrorKind::NotFound => return Err(text(error)),
            _ => {}
        }
    }
    Ok(())
}

pub(super) fn keep(shelf: &Path, offer: &Offer, file: &[u8]) -> Result<(), String> {
    clear(shelf)?;
    write(&shelf.join(FILE), file)?;
    write(
        &shelf.join(OFFER),
        &serde_json::to_vec(offer).map_err(text)?,
    )
}

/// The version that waits in `shelf`, if one is there whole.
pub(super) fn kept(shelf: &Path) -> Option<Offer> {
    let offer = serde_json::from_slice(&std::fs::read(shelf.join(OFFER)).ok()?).ok()?;
    shelf.join(FILE).is_file().then_some(offer)
}

pub(super) fn file(shelf: &Path) -> Result<Vec<u8>, Trouble> {
    std::fs::read(shelf.join(FILE)).map_err(|_| Trouble::Lost)
}

#[cfg(test)]
mod tests {
    use super::{Record, Trouble, Version};
    use crate::screen_tests::Root;

    #[test]
    fn a_record_reads_back_as_it_was_saved_and_a_lost_one_is_empty() {
        let root = Root::new("update-record");
        let shelf = root.0.join("updates");
        assert_eq!(Record::read(&shelf), Record::default());
        for (trouble, name) in Trouble::ALL {
            let record = Record {
                checked_ms: Some(5),
                failed: Some((trouble, 7)),
                tried: Version::parse("1.2.3"),
            };
            record.save(&shelf).unwrap();
            assert_eq!(Record::read(&shelf), record);
            assert_eq!(Trouble::named(name), Some(trouble));
        }
        std::fs::write(Record::path(&shelf), [0xff, 0xfe, 0]).unwrap();
        assert_eq!(Record::read(&shelf), Record::default());
    }
}
