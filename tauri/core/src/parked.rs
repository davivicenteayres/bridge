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
}

impl ParkedSession {
    pub fn resume_message(&self, opening: &str) -> String {
        if self.seat.is_none() {
            format!(
                "{opening} Você foi parado num ponto seguro e voltou de onde estava: confira se ficou algo pela metade."
            )
        } else {
            format!(
                "{opening} O seu assento no canal volta em instantes: espere um pouco antes de usar o kiwi e depois confira o canal e a sua tarefa."
            )
        }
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
                "Não consegui ler o diário do modo jogo ({path}); nada foi retomado."
            ),
            Self::Unwritable(path) => {
                write!(f, "Não consegui gravar o diário do modo jogo ({path}).")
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
        self.path.exists()
    }

    fn shown(&self) -> String {
        self.path.display().to_string()
    }

    pub fn load(&self) -> Result<Option<ParkedSessions>, ParkedError> {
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
        let name = self
            .path
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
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
        match fs::remove_file(&self.path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(_) => Err(ParkedError::Unwritable(self.shown())),
        }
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
                },
                ParkedSession {
                    session_id: "7d1e2f30-1111-4222-8333-944455556666".to_owned(),
                    short_id: None,
                    name: None,
                    cwd: r"C:\Users\dev\code\web-server".to_owned(),
                    seat: None,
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
            "Não consegui ler o diário do modo jogo (x); nada foi retomado."
        );
        Ok(())
    }

    #[test]
    fn the_message_back_depends_on_the_seat() {
        let parked = sample();
        assert!(
            parked.sessions[0]
                .resume_message("O Windows voltou do modo jogo.")
                .contains("assento no canal volta")
        );
        assert!(
            parked.sessions[1]
                .resume_message("O Windows voltou do modo jogo.")
                .ends_with("confira se ficou algo pela metade.")
        );
        assert_eq!(parked.sessions[0].label(), "b1-side-project");
        assert_eq!(
            parked.sessions[1].label(),
            "7d1e2f30-1111-4222-8333-944455556666"
        );
    }
}
