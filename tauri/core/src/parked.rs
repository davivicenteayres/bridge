use std::fmt;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

use crate::history::ParkedEntry;
use crate::stamp::Stamp;

pub const PARKED_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParkedSeat {
    pub channel: String,
    pub handle: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
}

impl ParkedSeat {
    pub fn new(channel: impl Into<String>, handle: impl Into<String>) -> Self {
        Self {
            channel: channel.into(),
            handle: handle.into(),
            token: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParkedSession {
    #[serde(rename = "sessionID")]
    pub session_id: String,
    #[serde(rename = "shortID", default, skip_serializing_if = "Option::is_none")]
    pub short_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub cwd: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seat: Option<ParkedSeat>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub options: Option<Vec<String>>,
}

impl ParkedSession {
    pub fn resume_message(opening: &str) -> String {
        format!(
            "{opening} Você foi parado num ponto seguro e voltou de onde estava: confira se ficou algo pela metade."
        )
    }

    pub fn label(&self) -> &str {
        self.name
            .as_deref()
            .or(self.short_id.as_deref())
            .unwrap_or(&self.session_id)
    }

    pub fn entry(&self) -> ParkedEntry {
        ParkedEntry {
            session_id: self.session_id.clone(),
            short_id: self.short_id.clone(),
            name: self.name.clone(),
            cwd: self.cwd.clone(),
        }
    }

    pub fn has_held_seat(&self) -> bool {
        self.seat.as_ref().is_some_and(|seat| seat.token.is_some())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParkedSessions {
    pub parked_at: Stamp,
    pub sessions: Vec<ParkedSession>,
    pub version: u32,
}

impl ParkedSessions {
    pub const fn new(parked_at: Stamp, sessions: Vec<ParkedSession>) -> Self {
        Self {
            parked_at,
            sessions,
            version: PARKED_VERSION,
        }
    }

    pub fn contains(&self, session_id: &str) -> bool {
        self.sessions
            .iter()
            .any(|session| session.session_id == session_id)
    }

    pub fn keep(&mut self, now: ParkedSession) {
        let earlier = self
            .sessions
            .iter_mut()
            .find(|session| session.session_id == now.session_id);
        match earlier {
            Some(earlier) => {
                let seat = earlier.seat.take();
                *earlier = ParkedSession {
                    seat: now.seat.clone().or(seat),
                    ..now
                };
            }
            None => self.sessions.push(now),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParkedError {
    Unreadable(String),
    Unwritable(String),
}

impl fmt::Display for ParkedError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreadable(path) => write!(
                f,
                "Não consegui ler o diário de quem está estacionado ({path}); nada foi retomado."
            ),
            Self::Unwritable(path) => {
                write!(
                    f,
                    "Não consegui gravar o diário de quem está estacionado ({path})."
                )
            }
        }
    }
}

impl std::error::Error for ParkedError {}

static WRITES: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone)]
pub struct ParkedStore {
    path: PathBuf,
}

impl ParkedStore {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn windows_in(data_dir: &Path) -> Self {
        Self::new(
            data_dir
                .join("KiwiBridge")
                .join("game-mode")
                .join("windows-parked.json"),
        )
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn exists(&self) -> bool {
        self.path.exists() || !self.leftovers().is_ok_and(|found| found.is_empty())
    }

    fn shown(&self) -> String {
        self.path.display().to_string()
    }

    fn file_name(&self) -> String {
        self.path
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
    }

    fn is_mac_leftover(&self, name: &str) -> bool {
        name.strip_prefix('.')
            .and_then(|rest| rest.strip_prefix(self.file_name().as_str()))
            .and_then(|rest| rest.strip_prefix('.'))
            .is_some_and(|guid| {
                guid.len() == 32
                    && guid
                        .bytes()
                        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            })
    }

    fn leftovers(&self) -> io::Result<Vec<PathBuf>> {
        let Some(folder) = self.path.parent() else {
            return Ok(Vec::new());
        };
        let entries = match fs::read_dir(folder) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(error),
        };
        let mut found = Vec::new();
        for entry in entries {
            let entry = entry?;
            let named = entry
                .file_name()
                .to_str()
                .is_some_and(|name| self.is_mac_leftover(name));
            if !named {
                continue;
            }
            let modified = entry.metadata().and_then(|meta| {
                if meta.is_file() {
                    meta.modified().map(Some)
                } else {
                    Ok(None)
                }
            });
            match modified {
                Ok(Some(at)) => found.push((at, entry.path())),
                Ok(None) => {}
                Err(error) if error.kind() == io::ErrorKind::NotFound => {
                    // The leftover was moved or removed after the folder was listed, so it is no longer one.
                }
                Err(error) => return Err(error),
            }
        }
        found.sort_by(|a, b| b.cmp(a));
        Ok(found.into_iter().map(|(_, path)| path).collect())
    }

    fn recover(&self) -> io::Result<()> {
        if self.path.exists() {
            return Ok(());
        }
        let mut found = self.leftovers()?.into_iter();
        let Some(newest) = found.next() else {
            return Ok(());
        };
        fs::rename(&newest, &self.path)?;
        found.try_for_each(|path| gone(fs::remove_file(path)))
    }

    pub fn load(&self) -> Result<Option<ParkedSessions>, ParkedError> {
        if self.recover().is_err() {
            return Err(ParkedError::Unreadable(self.shown()));
        }
        let text = match fs::read_to_string(&self.path) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err(ParkedError::Unreadable(self.shown())),
        };
        match serde_json::from_str::<ParkedSessions>(&text) {
            Ok(parked) if parked.version == PARKED_VERSION => Ok(Some(parked)),
            _ => Err(ParkedError::Unreadable(self.shown())),
        }
    }

    pub fn save(&self, parked: &ParkedSessions) -> Result<(), ParkedError> {
        self.write(parked)
            .map_err(|_| ParkedError::Unwritable(self.shown()))
    }

    fn write(&self, parked: &ParkedSessions) -> io::Result<()> {
        let folder = self
            .path
            .parent()
            .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?;
        let mut builder = fs::DirBuilder::new();
        builder.recursive(true);
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
        builder.create(folder)?;
        #[cfg(unix)]
        fs::set_permissions(folder, std::os::unix::fs::PermissionsExt::from_mode(0o700))?;
        let text = sorted_json(parked)?;
        let name = self.file_name();
        let count = WRITES.fetch_add(1, Ordering::Relaxed);
        let temporary = folder.join(format!(".{name}.{}.{count}.tmp", std::process::id()));
        let written = Self::write_private(&temporary, text.as_bytes())
            .and_then(|()| fs::rename(&temporary, &self.path));
        if let Err(error) = written {
            if let Err(cleanup) = fs::remove_file(&temporary) {
                // The temporary file may never have been created; the write error is the one that matters.
                drop(cleanup);
            }
            return Err(error);
        }
        Ok(())
    }

    fn write_private(temporary: &Path, bytes: &[u8]) -> io::Result<()> {
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut file = options.open(temporary)?;
        #[cfg(windows)]
        bridge_win_sys::restrict_file_to_owner(temporary)?;
        file.write_all(bytes)?;
        file.sync_all()
    }

    pub fn clear(&self) -> Result<(), ParkedError> {
        let unwritable = || ParkedError::Unwritable(self.shown());
        match fs::remove_file(&self.path) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(_) => return Err(unwritable()),
        }
        let left = self.leftovers().map_err(|_| unwritable())?;
        left.into_iter()
            .try_for_each(|path| gone(fs::remove_file(path)))
            .map_err(|_| unwritable())
    }
}

fn gone(removed: io::Result<()>) -> io::Result<()> {
    match removed {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

fn sorted_json(parked: &ParkedSessions) -> io::Result<String> {
    let mut value = serde_json::to_value(parked).map_err(io::Error::other)?;
    sort_keys(&mut value);
    serde_json::to_string_pretty(&value).map_err(io::Error::other)
}

fn sort_keys(value: &mut serde_json::Value) {
    match value {
        serde_json::Value::Object(map) => {
            map.sort_keys();
            map.values_mut().for_each(sort_keys);
        }
        serde_json::Value::Array(items) => items.iter_mut().for_each(sort_keys),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOKEN: &str = "kst_0123456789abcdefghij";

    const FROM_SWIFT: &str = r#"{
  "parkedAt" : "2026-12-16T13:04:05Z",
  "sessions" : [
    {
      "cwd" : "C:\\Users\\dev\\code\\side-project",
      "name" : "b1-side-project",
      "seat" : {
        "channel" : "home",
        "handle" : "wren",
        "token" : "kst_0123456789abcdefghij"
      },
      "sessionID" : "0b6c3a52-6a4d-4f7c-9a39-2f1f5b1c7d10",
      "shortID" : "0b6c3a52"
    },
    {
      "cwd" : "C:\\Users\\dev\\code\\web-server",
      "sessionID" : "7d1e2f30-1111-4222-8333-944455556666"
    }
  ],
  "version" : 1
}"#;

    struct Folder(PathBuf);

    impl Folder {
        fn new(tag: &str) -> Self {
            let count = WRITES.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "kiwibridge-parked-{tag}-{}-{count}",
                std::process::id()
            ));
            if let Err(error) = fs::remove_dir_all(&path) {
                // A fresh folder usually does not exist yet; anything left behind is removed when it does.
                drop(error);
            }
            Self(path)
        }

        fn store(&self) -> ParkedStore {
            ParkedStore::windows_in(&self.0)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            if let Err(error) = fs::remove_dir_all(&self.0) {
                // The test may never have created the folder; nothing else to clean.
                drop(error);
            }
        }
    }

    fn sample() -> ParkedSessions {
        let mut seat = ParkedSeat::new("home", "wren");
        seat.token = Some(TOKEN.to_owned());
        ParkedSessions::new(
            Stamp::parse("2026-12-16T13:04:05Z").unwrap_or(Stamp::from_unix(0)),
            vec![
                ParkedSession {
                    session_id: "0b6c3a52-6a4d-4f7c-9a39-2f1f5b1c7d10".to_owned(),
                    short_id: Some("0b6c3a52".to_owned()),
                    name: Some("b1-side-project".to_owned()),
                    cwd: r"C:\Users\dev\code\side-project".to_owned(),
                    seat: Some(seat),
                    options: None,
                },
                ParkedSession {
                    session_id: "7d1e2f30-1111-4222-8333-944455556666".to_owned(),
                    short_id: None,
                    name: None,
                    cwd: r"C:\Users\dev\code\web-server".to_owned(),
                    seat: None,
                    options: None,
                },
            ],
        )
    }

    #[test]
    fn the_journal_written_by_swift_is_read_as_it_is() -> Result<(), Box<dyn std::error::Error>> {
        let parked: ParkedSessions = serde_json::from_str(FROM_SWIFT)?;
        assert_eq!(parked, sample());
        Ok(())
    }

    #[test]
    fn what_this_bridge_writes_is_what_swift_writes() -> Result<(), Box<dyn std::error::Error>> {
        let written: serde_json::Value = serde_json::from_str(&sorted_json(&sample())?)?;
        let swift: serde_json::Value = serde_json::from_str(FROM_SWIFT)?;
        assert_eq!(written, swift);
        let text = sorted_json(&sample())?;
        let order: Vec<usize> = ["\"parkedAt\"", "\"sessions\"", "\"version\""]
            .iter()
            .filter_map(|key| text.find(key))
            .collect();
        assert_eq!(order.len(), 3);
        assert!(order.windows(2).all(|pair| pair[0] < pair[1]), "{text}");
        Ok(())
    }

    #[test]
    fn save_load_and_clear_go_round() -> Result<(), Box<dyn std::error::Error>> {
        let folder = Folder::new("round");
        let store = folder.store();
        assert!(!store.exists());
        assert_eq!(store.load()?, None);
        store.save(&sample())?;
        assert!(store.exists());
        assert_eq!(store.load()?, Some(sample()));
        store.clear()?;
        assert!(!store.exists());
        store.clear()?;
        let leftovers = fs::read_dir(store.path().parent().ok_or("sem pasta")?)?.count();
        assert_eq!(leftovers, 0);
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn the_journal_holds_a_seat_token_so_only_the_user_reads_it()
    -> Result<(), Box<dyn std::error::Error>> {
        use std::os::unix::fs::PermissionsExt;
        let folder = Folder::new("mode");
        let store = folder.store();
        store.save(&sample())?;
        let file = fs::metadata(store.path())?.permissions().mode() & 0o777;
        let dir = fs::metadata(store.path().parent().ok_or("sem pasta")?)?
            .permissions()
            .mode()
            & 0o777;
        assert_eq!((file, dir), (0o600, 0o700));
        Ok(())
    }

    #[test]
    fn a_broken_or_newer_journal_is_unreadable() -> Result<(), Box<dyn std::error::Error>> {
        let folder = Folder::new("broken");
        let store = folder.store();
        for text in [
            "{",
            "[]",
            &FROM_SWIFT.replace("\"version\" : 1", "\"version\" : 2"),
            &FROM_SWIFT.replace("2026-12-16T13:04:05Z", "ontem"),
        ] {
            let parent = store.path().parent().ok_or("sem pasta")?;
            fs::create_dir_all(parent)?;
            fs::write(store.path(), text)?;
            assert!(
                matches!(store.load(), Err(ParkedError::Unreadable(_))),
                "{text}"
            );
        }
        let said = ParkedError::Unreadable("x".to_owned()).to_string();
        assert_eq!(
            said,
            "Não consegui ler o diário de quem está estacionado (x); nada foi retomado."
        );
        Ok(())
    }

    #[test]
    fn the_message_back_says_to_check_and_the_label_is_the_name_or_the_id() {
        let parked = sample();
        let said = ParkedSession::resume_message("O Windows voltou ao trabalho.");
        assert!(said.ends_with("confira se ficou algo pela metade."));
        assert_eq!(parked.sessions[0].label(), "b1-side-project");
        assert_eq!(
            parked.sessions[1].label(),
            "7d1e2f30-1111-4222-8333-944455556666"
        );
    }

    const MAC_GUID: &str = "0123456789abcdef0123456789abcdef";

    fn game_mode(store: &ParkedStore) -> Result<PathBuf, Box<dyn std::error::Error>> {
        let dir = store.path().parent().ok_or("sem pasta")?.to_path_buf();
        fs::create_dir_all(&dir)?;
        Ok(dir)
    }

    fn left_at(
        dir: &Path,
        name: &str,
        text: &str,
        seconds_ago: u64,
    ) -> Result<PathBuf, Box<dyn std::error::Error>> {
        let path = dir.join(name);
        fs::write(&path, text)?;
        let at = std::time::SystemTime::now() - std::time::Duration::from_secs(seconds_ago);
        fs::File::options()
            .write(true)
            .open(&path)?
            .set_modified(at)?;
        Ok(path)
    }

    #[test]
    fn a_journal_the_mac_left_under_its_temporary_name_comes_back()
    -> Result<(), Box<dyn std::error::Error>> {
        let folder = Folder::new("recover");
        let store = folder.store();
        let dir = game_mode(&store)?;
        let left = left_at(
            &dir,
            &format!(".windows-parked.json.{MAC_GUID}"),
            FROM_SWIFT,
            0,
        )?;

        assert!(store.exists());
        let parked = store.load()?.ok_or("o diário não voltou")?;

        assert_eq!(parked.sessions.len(), 2);
        assert!(store.path().exists());
        assert!(!left.exists());
        Ok(())
    }

    #[test]
    fn the_newest_comes_back_and_the_older_ones_go() -> Result<(), Box<dyn std::error::Error>> {
        let folder = Folder::new("newest");
        let store = folder.store();
        let dir = game_mode(&store)?;
        let older = FROM_SWIFT.replace("2026-12-16T13:04:05Z", "2026-12-15T09:00:00Z");
        let old = left_at(
            &dir,
            ".windows-parked.json.ffffffffffffffffffffffffffffffff",
            &older,
            600,
        )?;
        left_at(
            &dir,
            &format!(".windows-parked.json.{MAC_GUID}"),
            FROM_SWIFT,
            0,
        )?;

        let parked = store.load()?.ok_or("o diário não voltou")?;

        assert_eq!(parked.parked_at.to_string(), "2026-12-16T13:04:05Z");
        assert!(!old.exists());
        assert_eq!(fs::read_dir(&dir)?.count(), 1);
        Ok(())
    }

    #[test]
    fn only_names_the_mac_bridge_makes_are_taken() -> Result<(), Box<dyn std::error::Error>> {
        let folder = Folder::new("names");
        let store = folder.store();
        let dir = game_mode(&store)?;
        let others = [
            format!(".windows-parked.json.{}.7.tmp", std::process::id()),
            ".windows-parked.json.0123456789ABCDEF0123456789ABCDEF".to_owned(),
            ".windows-parked.json.0123456789abcdef0123456789abcde".to_owned(),
            ".mac-parked.json.0123456789abcdef0123456789abcdef".to_owned(),
            format!("windows-parked.json.{MAC_GUID}"),
        ];
        for name in &others {
            left_at(&dir, name, FROM_SWIFT, 0)?;
        }

        assert!(!store.exists());
        assert_eq!(store.load()?, None);
        store.clear()?;

        assert_eq!(fs::read_dir(&dir)?.count(), others.len());
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_with_a_leftover_name_and_a_broken_link_are_not_leftovers()
    -> Result<(), Box<dyn std::error::Error>> {
        let folder = Folder::new("unrelated");
        let store = folder.store();
        let dir = game_mode(&store)?;
        std::os::unix::fs::symlink(
            dir.join("nowhere"),
            dir.join(".windows-parked.json.123.4.tmp"),
        )?;
        fs::create_dir(dir.join(format!(".windows-parked.json.{MAC_GUID}")))?;

        assert!(!store.exists());
        assert_eq!(store.load()?, None);
        store.clear()?;
        Ok(())
    }

    #[test]
    fn with_the_journal_in_place_a_leftover_is_left_alone() -> Result<(), Box<dyn std::error::Error>>
    {
        let folder = Folder::new("inplace");
        let store = folder.store();
        let dir = game_mode(&store)?;
        store.save(&sample())?;
        let left = left_at(
            &dir,
            &format!(".windows-parked.json.{MAC_GUID}"),
            FROM_SWIFT,
            0,
        )?;

        assert_eq!(store.load()?, Some(sample()));

        assert!(left.exists());
        Ok(())
    }

    #[test]
    fn clearing_takes_the_leftovers_too_so_nothing_comes_back()
    -> Result<(), Box<dyn std::error::Error>> {
        let folder = Folder::new("clear");
        let store = folder.store();
        let dir = game_mode(&store)?;
        store.save(&sample())?;
        left_at(
            &dir,
            &format!(".windows-parked.json.{MAC_GUID}"),
            FROM_SWIFT,
            0,
        )?;

        store.clear()?;

        assert!(!store.exists());
        assert_eq!(store.load()?, None);
        assert_eq!(fs::read_dir(&dir)?.count(), 0);
        Ok(())
    }
}

#[cfg(test)]
mod kept_by_earlier {
    use super::*;
    use crate::frozen;

    #[test]
    fn who_was_parked_by_every_earlier_bridge_still_reads() {
        let now = ParkedSessions {
            parked_at: Stamp::from_unix(1_000_000),
            sessions: vec![ParkedSession {
                session_id: "4c86d518-b982-4015-a022-6f47f914e501".to_owned(),
                short_id: Some("4c86d518".to_owned()),
                name: Some("docs-1".to_owned()),
                cwd: "C:\\Users\\dev\\code\\side-project".to_owned(),
                seat: Some(ParkedSeat {
                    channel: "docs".to_owned(),
                    handle: "b1".to_owned(),
                    token: Some("token-inventado".to_owned()),
                }),
                options: Some(vec!["--model".to_owned(), "haiku".to_owned()]),
            }],
            version: PARKED_VERSION,
        };
        frozen::still_reads("parked", &now);
    }
}
