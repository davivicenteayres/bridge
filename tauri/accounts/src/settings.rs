use std::path::{Path, PathBuf};

use data_encoding::HEXLOWER;

use crate::providers::App;
use crate::usage::Caps;

pub struct Settings {
    pub origin: String,
    pub port: u16,
    pub folder: PathBuf,
    pub key: [u8; 32],
    pub relay: [u8; 32],
    pub github: App,
    pub google: Option<[App; 2]>,
    pub caps: Caps,
}

impl Settings {
    pub fn read(var: impl Fn(&str) -> Option<String>) -> Result<Self, &'static str> {
        let origin = var("KB_ORIGIN").filter(|it| is_origin(it));
        let port = var("KB_PORT").and_then(|it| it.parse().ok());
        let bytes = |name: &'static str, unit: u64| {
            let number = var(name).and_then(|it| it.parse::<u64>().ok());
            let number = number.filter(|it| *it != 0).ok_or(name)?;
            number.checked_mul(unit).ok_or(name)
        };
        let caps = Caps {
            account: bytes("KB_ACCOUNT_MONTH_GB", 1_000_000_000)?,
            month: bytes("KB_MONTH_GB", 1_000_000_000)?,
        };
        let secrets = PathBuf::from(var("CREDENTIALS_DIRECTORY").ok_or("CREDENTIALS_DIRECTORY")?);
        Ok(Self {
            origin: origin.ok_or("KB_ORIGIN")?,
            port: port.filter(|it| *it != 0).ok_or("KB_PORT")?,
            folder: var("KB_FOLDER").ok_or("KB_FOLDER")?.into(),
            key: key(&secrets.join("account-key")).ok_or("account-key")?,
            relay: key(&secrets.join("relay-key")).ok_or("relay-key")?,
            github: app(&secrets.join("github")).ok_or("github")?,
            google: google(&secrets)?,
            caps,
        })
    }
}

pub struct Admin {
    pub port: u16,
    pub key: [u8; 32],
}

impl Admin {
    pub fn read(folder: &Path) -> Result<Self, &'static str> {
        let place = std::fs::read_to_string(folder.join("place")).ok();
        let port = place.and_then(|text| {
            let port = text.lines().find_map(|it| it.strip_prefix("KB_PORT="));
            port?.trim().parse().ok()
        });
        Ok(Self {
            port: port.filter(|it| *it != 0).ok_or("place")?,
            key: key(&folder.join("account-key")).ok_or("account-key")?,
        })
    }
}

pub fn is_origin(text: &str) -> bool {
    let page = reqwest::Url::parse(text).ok();
    page.is_some_and(|it| it.scheme() == "https" && it.origin().ascii_serialization() == text)
}

pub fn key(place: &Path) -> Option<[u8; 32]> {
    let text = std::fs::read_to_string(place).ok()?;
    HEXLOWER
        .decode(text.trim().as_bytes())
        .ok()?
        .try_into()
        .ok()
}

fn google(secrets: &Path) -> Result<Option<[App; 2]>, &'static str> {
    let names = ["google", "google-codes"];
    let is_empty = |name| std::fs::read(secrets.join(name)).is_ok_and(|it| it.is_empty());
    if names.into_iter().all(is_empty) {
        return Ok(None);
    }
    let [browser, codes] = names.map(|name| app(&secrets.join(name)).ok_or(name));
    Ok(Some([browser?, codes?]))
}

fn app(place: &Path) -> Option<App> {
    let text = std::fs::read_to_string(place).ok()?;
    let mut lines = text.lines().map(str::trim);
    let (id, secret) = (lines.next()?, lines.next()?);
    let is_whole = !id.is_empty() && !secret.is_empty() && lines.all(str::is_empty);
    is_whole.then(|| App {
        id: id.to_owned(),
        secret: secret.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_bare_https_address_is_an_origin() {
        assert!(is_origin("https://ours.example") && is_origin("https://localhost:8443"));
        for wrong in [
            "http://ours.example",
            "https://ours.example/",
            "https://ours.example/path",
            "https://a@ours.example",
            "ours.example",
        ] {
            assert!(!is_origin(wrong), "{wrong}");
        }
    }

    #[test]
    fn who_runs_the_server_is_read_from_its_folder() {
        let name = format!("kb-accounts-admin-{}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        std::fs::create_dir_all(&folder).unwrap();
        assert_eq!(Admin::read(&folder).err(), Some("place"));
        let place = "KB_ORIGIN=https://ours.example\nKB_PORT=8700\nKB_RELAY_PORT=8701\n";
        std::fs::write(folder.join("place"), place).unwrap();
        assert_eq!(Admin::read(&folder).err(), Some("account-key"));
        std::fs::write(folder.join("account-key"), "2a".repeat(32)).unwrap();
        let admin = Admin::read(&folder).unwrap();
        assert_eq!((admin.port, admin.key), (8700, [42; 32]));
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn what_is_missing_or_half_written_is_named_and_never_shown() {
        let folder = std::env::temp_dir().join(format!("kb-settings-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let secrets = folder.to_str().unwrap().to_owned();
        let read = || {
            Settings::read(|name| match name {
                "KB_ORIGIN" => Some("https://ours.example".to_owned()),
                "KB_PORT" => Some("8700".to_owned()),
                "KB_FOLDER" => Some("data".to_owned()),
                "KB_ACCOUNT_MONTH_GB" => Some("200".to_owned()),
                "KB_MONTH_GB" => Some("20000".to_owned()),
                _ => Some(secrets.clone()),
            })
        };
        assert_eq!(read().err(), Some("account-key"));
        std::fs::write(folder.join("account-key"), "2a".repeat(32) + "\n").unwrap();
        assert_eq!(read().err(), Some("relay-key"));
        std::fs::write(folder.join("relay-key"), "2b".repeat(32)).unwrap();
        for name in ["github", "google", "google-codes"] {
            std::fs::write(folder.join(name), "only-an-id\n").unwrap();
            assert_eq!(read().err(), Some(name));
            std::fs::write(folder.join(name), "id\nsecret\n").unwrap();
        }
        let settings = read().ok().unwrap();
        assert_eq!((settings.key, settings.port), ([42; 32], 8700));
        assert_eq!(settings.relay, [43; 32]);
        assert_eq!(settings.caps, Caps::default());
        assert!(settings.google.is_some());
        std::fs::write(folder.join("google"), "").unwrap();
        assert_eq!(read().err(), Some("google"));
        std::fs::write(folder.join("google-codes"), "").unwrap();
        assert!(read().ok().unwrap().google.is_none());
        std::fs::remove_file(folder.join("google")).unwrap();
        assert_eq!(read().err(), Some("google"));
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
