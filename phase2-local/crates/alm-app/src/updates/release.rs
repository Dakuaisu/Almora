//! What a release offers this device: its `latest.json`, in the form the Tauri updater reads, and
//! the signature its file must carry. `latest.json` itself is not signed, so nothing is taken on
//! its word: the signed name of the file has to say the version and the device it is for.
use std::collections::HashMap;
use std::fmt;
use std::path::PathBuf;
use std::time::Duration;

use alm_sync::{Fetch, FetchError, base64url_decode};
use minisign_verify::{PublicKey, Signature};

use super::record::Trouble;

const LATEST_LIMIT: u64 = 256 * 1024;
const FILE_LIMIT: u64 = 200 * 1024 * 1024;
/// The longest notes shown, in characters.
const NOTES_LIMIT: usize = 4_000;

/// A released version, `major.minor.patch`. Android counts it as one number, which has room for
/// a minor and a patch up to 999.
#[derive(
    Clone,
    Copy,
    Debug,
    Default,
    Eq,
    Ord,
    PartialEq,
    PartialOrd,
    serde::Deserialize,
    serde::Serialize,
)]
#[serde(try_from = "String", into = "String")]
pub(crate) struct Version {
    major: u64,
    minor: u64,
    patch: u64,
}

impl Version {
    pub(crate) const fn new(major: u64, minor: u64, patch: u64) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }

    pub(crate) fn parse(text: &str) -> Option<Self> {
        let mut parts = text.split('.').map(|part| {
            let plain = part.bytes().all(|byte| byte.is_ascii_digit())
                && (part.len() == 1 || !part.starts_with('0'));
            plain.then(|| part.parse::<u64>().ok()).flatten()
        });
        let version = Self::new(parts.next()??, parts.next()??, parts.next()??);
        let whole = parts.next().is_none();
        (whole && version.major <= 2_000 && version.minor <= 999 && version.patch <= 999)
            .then_some(version)
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

impl TryFrom<String> for Version {
    type Error = &'static str;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::parse(&text).ok_or("not a released version")
    }
}

impl From<Version> for String {
    fn from(version: Version) -> Self {
        version.to_string()
    }
}

/// A version above this app's, with the file for this device.
#[derive(Clone, Debug, Eq, PartialEq, serde::Deserialize, serde::Serialize)]
pub(crate) struct Offer {
    pub(crate) version: Version,
    pub(crate) notes: String,
    url: String,
    signature: String,
}

#[derive(serde::Deserialize)]
struct Latest {
    version: Version,
    notes: Option<String>,
    platforms: HashMap<String, Platform>,
}

#[derive(serde::Deserialize)]
struct Platform {
    url: String,
    signature: String,
}

/// The device as a release names it.
pub(super) fn target() -> String {
    let system = match std::env::consts::OS {
        "macos" => "darwin",
        other => other,
    };
    format!("{system}-{}", std::env::consts::ARCH)
}

/// Where this app's versions come from, and the key their files are signed with.
#[derive(Clone)]
pub(super) struct Source {
    endpoint: String,
    key: PublicKey,
    /// The version that is running, and the device it runs on.
    pub(super) mine: Version,
    pub(super) target: String,
    /// The folder a downloaded version waits in.
    pub(super) shelf: PathBuf,
    /// How long an answer, and the whole file, may take.
    pub(super) answer: Duration,
    pub(super) whole: Duration,
    pub(super) https_only: bool,
}

impl Source {
    /// The updater's settings in `tauri.conf.json`: `None` without a key or an address, or with
    /// ones that cannot be used.
    pub(super) fn configured(
        settings: &serde_json::Value,
        mine: Version,
        shelf: PathBuf,
    ) -> Option<Self> {
        let key = settings.get("pubkey")?.as_str()?;
        let endpoint = settings.get("endpoints")?.get(0)?.as_str()?;
        Some(Self {
            endpoint: endpoint.to_owned(),
            key: PublicKey::decode(&unwrapped(key)?).ok()?,
            mine,
            target: target(),
            shelf,
            answer: Duration::from_secs(15),
            whole: Duration::from_secs(30 * 60),
            https_only: true,
        })
    }

    fn fetch(&self, url: &str, limit: u64, whole: Duration) -> Result<Vec<u8>, Trouble> {
        let fetch = Fetch {
            limit,
            answer: self.answer,
            whole,
            https_only: self.https_only,
        };
        fetch.get(url).map_err(|error| match error {
            FetchError::NotSecure => Trouble::Unusable,
            FetchError::NoAnswer => Trouble::NoAnswer,
            FetchError::TooLarge => Trouble::TooLarge,
            FetchError::Cut => Trouble::Cut,
        })
    }

    /// The newest release, when it is above this app's version.
    pub(super) fn newest(&self) -> Result<Option<Offer>, Trouble> {
        let latest = self.fetch(&self.endpoint, LATEST_LIMIT, 2 * self.answer)?;
        let mut latest: Latest = serde_json::from_slice(&latest).map_err(|_| Trouble::Unusable)?;
        if latest.version <= self.mine {
            return Ok(None);
        }
        let file = (latest.platforms.remove(&self.target)).ok_or(Trouble::Unusable)?;
        let notes = latest.notes.unwrap_or_default();
        Ok(Some(Offer {
            version: latest.version,
            notes: notes.trim().chars().take(NOTES_LIMIT).collect(),
            url: file.url,
            signature: file.signature,
        }))
    }

    /// The whole file of `offer`, with its signature checked.
    pub(super) fn download(&self, offer: &Offer) -> Result<Vec<u8>, Trouble> {
        let file = self.fetch(&offer.url, FILE_LIMIT, self.whole)?;
        self.verify(offer, &file)?;
        Ok(file)
    }

    /// The signature holds for the whole file and for its name, which says the version and the
    /// device, so an older signed file is not taken for a newer one.
    pub(super) fn verify(&self, offer: &Offer, file: &[u8]) -> Result<(), Trouble> {
        let signature = unwrapped(&offer.signature)
            .and_then(|text| Signature::decode(&text).ok())
            .ok_or(Trouble::Forged)?;
        (self.key.verify(file, &signature, true)).map_err(|_| Trouble::Forged)?;
        let named = format!("file:almora-{}-{}.", offer.version, self.target);
        (signature.trusted_comment().split('\t'))
            .any(|part| part.starts_with(&named))
            .then_some(())
            .ok_or(Trouble::Forged)
    }
}

/// Keys and signatures are minisign's text files, written as base64 in one line.
fn unwrapped(text: &str) -> Option<String> {
    String::from_utf8(base64url_decode(text.trim())?).ok()
}

#[cfg(test)]
mod tests {
    use super::Version;

    #[test]
    fn versions_are_three_plain_numbers_in_their_order() {
        let ordered = ["0.1.0", "0.1.9", "0.1.10", "0.2.0", "1.0.0", "2000.999.999"];
        let read: Vec<_> = ordered.map(|text| Version::parse(text).unwrap()).into();
        assert!(read.is_sorted_by(|a, b| a < b));
        for (version, text) in read.iter().zip(ordered) {
            assert_eq!(version.to_string(), text);
        }
        for text in [
            "",
            "1",
            "1.2",
            "1.2.3.4",
            "v1.2.3",
            "1.2.3-beta",
            "1.2.03",
            "1.2.+3",
            "1..3",
            " 1.2.3",
            "1.1000.0",
            "1.0.1000",
            "2001.0.0",
            "99999999999999999999.0.0",
        ] {
            assert_eq!(Version::parse(text), None, "{text}");
        }
    }
}
