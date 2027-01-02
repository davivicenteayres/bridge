use std::fmt;
use std::fs;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::stamp::Stamp;
use crate::words::history::{past_pauses, past_pauses_file};
use crate::words::opening::opening_refused;

pub const HISTORY_LIMIT: usize = 50;
pub const WINDOWS_SESSION_PREFIX: &str = "win-bg:";
const OLD_SESSION_NAME: &str = "rexWindow";
const OLD_KEYS: [&str; 7] = [
    OLD_SESSION_NAME,
    "rexSession",
    "rexSessionID",
    "rexWindowID",
    "groupName",
    "groupID",
    "tabID",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ReturnState {
    Returned,
    NotSeen,
    Pending,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryAgent {
    pub args: String,
    pub block: String,
    #[serde(rename = "claudeSessionID")]
    pub claude_session_id: String,
    pub cwd: String,
    pub pid: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub running_seconds: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl HistoryAgent {
    fn tidy(&mut self) {
        let old = self.extra.remove(OLD_SESSION_NAME);
        if self.session_name.is_none() {
            self.session_name = old.and_then(|v| v.as_str().map(str::to_owned));
        }
        for key in OLD_KEYS {
            self.extra.remove(key);
        }
    }

    pub fn name(&self) -> String {
        match &self.session_name {
            Some(name) if !name.is_empty() => name.clone(),
            _ => self
                .args
                .split_whitespace()
                .next()
                .unwrap_or_else(|| opening_refused::nameless())
                .to_owned(),
        }
    }

    pub fn is_windows_path(&self) -> bool {
        let bytes = self.cwd.as_bytes();
        bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && bytes[2] == b'\\'
    }

    pub fn project(&self) -> String {
        if self.is_windows_path() {
            let parts: Vec<&str> = self
                .cwd
                .split(['\\', '/'])
                .filter(|p| !p.is_empty())
                .collect();
            if parts.len() >= 5
                && parts[1].eq_ignore_ascii_case("users")
                && parts[3].eq_ignore_ascii_case("code")
            {
                return parts[4..].join("/");
            }
            return match parts.last() {
                Some(last) if parts.len() > 1 => (*last).to_owned(),
                _ => self.cwd.clone(),
            };
        }
        let parts: Vec<&str> = self.cwd.split('/').filter(|p| !p.is_empty()).collect();
        if parts.len() >= 4 && parts[0] == "home" && parts[2] == "code" {
            return parts[3..].join("/");
        }
        parts
            .last()
            .map_or_else(|| self.cwd.clone(), |last| (*last).to_owned())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameModeAgent {
    pub agent: HistoryAgent,
    pub state: ReturnState,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl GameModeAgent {
    pub fn id(&self) -> &str {
        if self.agent.claude_session_id.is_empty() {
            &self.agent.block
        } else {
            &self.agent.claude_session_id
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameModeSession {
    pub agents: Vec<GameModeAgent>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at: Option<Stamp>,
    #[serde(default)]
    pub ended_without_restore: bool,
    pub id: String,
    pub started_at: Stamp,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl GameModeSession {
    pub fn returned_count(&self) -> usize {
        self.agents
            .iter()
            .filter(|a| a.state == ReturnState::Returned)
            .count()
    }

    pub const fn is_open(&self) -> bool {
        self.ended_at.is_none() && !self.ended_without_restore
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParkedEntry {
    pub session_id: String,
    pub short_id: Option<String>,
    pub name: Option<String>,
    pub cwd: String,
}

impl ParkedEntry {
    fn agent(&self) -> GameModeAgent {
        let short = self.short_id.as_deref().unwrap_or(&self.session_id);
        GameModeAgent {
            agent: HistoryAgent {
                args: String::new(),
                block: format!("{WINDOWS_SESSION_PREFIX}{short}"),
                claude_session_id: self.session_id.clone(),
                cwd: self.cwd.clone(),
                pid: 0,
                running_seconds: None,
                session_name: self.name.clone(),
                source: Some("claude --bg".to_owned()),
                extra: Map::new(),
            },
            state: ReturnState::Pending,
            extra: Map::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameHistory {
    pub sessions: Vec<GameModeSession>,
    pub problems: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryError(pub String);

impl fmt::Display for HistoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&past_pauses_file::not_written(&self.0))
    }
}

impl std::error::Error for HistoryError {}

impl From<io::Error> for HistoryError {
    fn from(error: io::Error) -> Self {
        Self(error.to_string())
    }
}

impl From<serde_json::Error> for HistoryError {
    fn from(error: serde_json::Error) -> Self {
        Self(error.to_string())
    }
}

fn sorted(value: &mut Value) {
    match value {
        Value::Object(map) => {
            map.sort_keys();
            map.values_mut().for_each(sorted);
        }
        Value::Array(items) => items.iter_mut().for_each(sorted),
        _ => {}
    }
}

fn session_id(parked_at: Stamp) -> String {
    format!("parked-{}", parked_at.unix())
}

static WRITES: AtomicU64 = AtomicU64::new(0);

pub struct HistoryStore {
    path: PathBuf,
}

impl HistoryStore {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn in_data_dir(data_dir: &Path) -> Self {
        Self::new(data_dir.join("KiwiBridge").join("game-history.json"))
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn load(&self) -> Vec<GameModeSession> {
        let Ok(text) = fs::read_to_string(&self.path) else {
            return Vec::new();
        };
        let mut sessions: Vec<GameModeSession> = serde_json::from_str(&text).unwrap_or_default();
        for session in &mut sessions {
            for agent in &mut session.agents {
                agent.agent.tidy();
            }
        }
        sessions
    }

    pub fn save(&self, sessions: &[GameModeSession]) -> Result<(), HistoryError> {
        let folder = self
            .path
            .parent()
            .ok_or_else(|| HistoryError(past_pauses_file::no_folder().to_owned()))?;
        let mut builder = fs::DirBuilder::new();
        builder.recursive(true);
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
        builder.create(folder)?;
        let mut value = serde_json::to_value(sessions)?;
        sorted(&mut value);
        let text = serde_json::to_string_pretty(&value)?;
        let name = self
            .path
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let count = WRITES.fetch_add(1, Ordering::Relaxed);
        let temporary = folder.join(format!(".{name}.{}.{count}.tmp", std::process::id()));
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let written = options
            .open(&temporary)
            .and_then(|mut file| file.write_all(text.as_bytes()));
        if let Err(error) = written.and_then(|()| fs::rename(&temporary, &self.path)) {
            if let Err(cleanup) = fs::remove_file(&temporary) {
                // The temporary file may never have been created; the write error is the one that matters.
                drop(cleanup);
            }
            return Err(error.into());
        }
        Ok(())
    }

    pub fn record_park(
        &self,
        parked_at: Stamp,
        parked: &[ParkedEntry],
    ) -> Result<(), HistoryError> {
        let mut sessions = self.load();
        let id = session_id(parked_at);
        let agents: Vec<GameModeAgent> = parked.iter().map(ParkedEntry::agent).collect();
        if let Some(session) = sessions.iter_mut().find(|s| s.id == id) {
            for agent in agents {
                if !session.agents.iter().any(|known| known.id() == agent.id()) {
                    session.agents.push(agent);
                }
            }
            session.ended_at = None;
        } else {
            for session in sessions.iter_mut().filter(|s| s.is_open()) {
                session.ended_without_restore = true;
            }
            sessions.push(GameModeSession {
                agents,
                ended_at: None,
                ended_without_restore: false,
                id,
                started_at: parked_at,
                extra: Map::new(),
            });
        }
        sessions.sort_by_key(|s| std::cmp::Reverse(s.started_at));
        sessions.truncate(HISTORY_LIMIT);
        self.save(&sessions)
    }

    pub fn record_return(
        &self,
        parked_at: Stamp,
        back: &[String],
        everyone_back: bool,
        at: Stamp,
    ) -> Result<(), HistoryError> {
        let mut sessions = self.load();
        let id = session_id(parked_at);
        let Some(session) = sessions.iter_mut().find(|s| s.id == id) else {
            return Ok(());
        };
        for agent in &mut session.agents {
            if back.iter().any(|b| b == agent.id()) {
                agent.state = ReturnState::Returned;
            }
        }
        if everyone_back {
            session.ended_at = Some(at);
        }
        self.save(&sessions)
    }

    pub fn close_open(&self, at: Stamp) -> Result<(), HistoryError> {
        let mut sessions = self.load();
        let mut changed = false;
        for session in sessions.iter_mut().filter(|s| s.is_open()) {
            session.ended_at = Some(at.max(session.started_at));
            for agent in &mut session.agents {
                if agent.state == ReturnState::Pending {
                    agent.state = ReturnState::NotSeen;
                }
            }
            changed = true;
        }
        if changed {
            self.save(&sessions)?;
        }
        Ok(())
    }

    pub fn history(&self, now: Stamp, parked_exists: Option<bool>) -> GameHistory {
        let mut problems = Vec::new();
        if parked_exists == Some(false)
            && let Err(error) = self.close_open(now)
        {
            problems.push(past_pauses::not_closed(&error.0));
        }
        GameHistory {
            sessions: self.load(),
            problems,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Temp {
        folder: PathBuf,
        store: HistoryStore,
    }

    impl Temp {
        fn new() -> Self {
            let count = WRITES.fetch_add(1, Ordering::Relaxed);
            let folder = std::env::temp_dir().join(format!(
                "kb-history-{}-{count}-{}",
                std::process::id(),
                Stamp::now().unix()
            ));
            let store = HistoryStore::new(folder.join("game-history.json"));
            Self { folder, store }
        }

        fn write(&self, text: &str) {
            fs::create_dir_all(&self.folder).unwrap();
            fs::write(self.store.path(), text).unwrap();
        }

        fn text(&self) -> String {
            fs::read_to_string(self.store.path()).unwrap()
        }
    }

    impl Drop for Temp {
        fn drop(&mut self) {
            if let Err(error) = fs::remove_dir_all(&self.folder) {
                // A test that never wrote leaves no folder behind.
                drop(error);
            }
        }
    }

    fn at(text: &str) -> Stamp {
        Stamp::parse(text).unwrap()
    }

    fn b1() -> ParkedEntry {
        ParkedEntry {
            session_id: "aa11bb22-1111-4222-8333-444455556666".to_owned(),
            short_id: Some("aa11bb22".to_owned()),
            name: Some("side-project-b1".to_owned()),
            cwd: "C:\\Users\\dev\\code\\side-project".to_owned(),
        }
    }

    fn rev() -> ParkedEntry {
        ParkedEntry {
            session_id: "cc33dd44-1111-4222-8333-444455556666".to_owned(),
            short_id: Some("cc33dd44".to_owned()),
            name: Some("side-project-rev".to_owned()),
            cwd: "C:\\Users\\dev\\code\\side-project".to_owned(),
        }
    }

    fn agent(state: ReturnState) -> GameModeAgent {
        GameModeAgent {
            agent: HistoryAgent {
                args: "b1".to_owned(),
                block: "block:a".to_owned(),
                claude_session_id: "s".to_owned(),
                cwd: "/Users/dev/code/side-project".to_owned(),
                pid: 1,
                running_seconds: None,
                session_name: None,
                source: None,
                extra: Map::new(),
            },
            state,
            extra: Map::new(),
        }
    }

    fn session(
        id: &str,
        started: &str,
        ended: Option<&str>,
        agents: Vec<GameModeAgent>,
    ) -> GameModeSession {
        GameModeSession {
            agents,
            ended_at: ended.map(at),
            ended_without_restore: false,
            id: id.to_owned(),
            started_at: at(started),
            extra: Map::new(),
        }
    }

    const OLD_REX: &str = r#"[{"id":"parked-1797000000","startedAt":"2026-12-14T20:00:00Z","endedWithoutRestore":false,"agents":[{"state":"pending",
"agent":{"pid":0,"block":"win-bg:3f2a9c1e","claudeSessionID":"3f2a9c1e-1111-4222-8333-444455556666",
"cwd":"C:\\Users\\dev\\code\\web-server","args":"","source":"claude --bg","rexWindow":"b1-web-server",
"rexSession":"web-server","rexSessionID":"session:S1","rexWindowID":"window:W1"}}]}]"#;

    const OLD_GROUP: &str = r#"[{"id":"parked-1797000000","startedAt":"2026-12-14T20:00:00Z","endedWithoutRestore":false,"agents":[{"state":"pending",
"agent":{"pid":0,"block":"win-bg:3f2a9c1e","claudeSessionID":"3f2a9c1e-1111-4222-8333-444455556666",
"cwd":"C:\\Users\\dev\\code\\web-server","args":"","source":"claude --bg","sessionName":"b1-web-server",
"groupName":"web-server","groupID":"session:S1","tabID":"window:W1"}}]}]"#;

    #[test]
    fn a_history_with_the_old_rex_names_still_reads_and_is_written_with_the_new_ones() {
        let temp = Temp::new();
        temp.write(OLD_REX);
        let agent = temp.store.load()[0].agents[0].agent.clone();
        assert_eq!(agent.session_name.as_deref(), Some("b1-web-server"));
        assert_eq!(agent.project(), "web-server");
        temp.store.save(&temp.store.load()).unwrap();
        let written = temp.text();
        assert!(
            written.contains("\"sessionName\": \"b1-web-server\""),
            "{written}"
        );
        assert!(!written.to_lowercase().contains("rex"), "{written}");
        assert_eq!(temp.store.load()[0].agents[0].agent, agent);
    }

    #[test]
    fn a_history_with_the_group_and_tab_keys_still_reads_and_drops_them() {
        let temp = Temp::new();
        temp.write(OLD_GROUP);
        let agent = temp.store.load()[0].agents[0].agent.clone();
        assert_eq!(agent.name(), "b1-web-server");
        assert_eq!(agent.block, "win-bg:3f2a9c1e");
        temp.store.save(&temp.store.load()).unwrap();
        let written = temp.text();
        assert!(
            !written.contains("group") && !written.contains("tabID"),
            "{written}"
        );
    }

    #[test]
    fn a_field_only_the_swift_bridge_knows_survives_a_save_here() {
        let temp = Temp::new();
        temp.write(r#"[{"id":"x","startedAt":"2026-12-14T20:00:00Z","agents":[{"state":"returned","seen":1,"agent":{"pid":0,"block":"b","claudeSessionID":"s","cwd":"/","args":"","colour":"blue"}}],"note":"swift"}]"#);
        temp.store.save(&temp.store.load()).unwrap();
        let written = temp.text();
        for key in ["\"colour\": \"blue\"", "\"note\": \"swift\"", "\"seen\": 1"] {
            assert!(written.contains(key), "{key} {written}");
        }
    }

    #[test]
    fn a_park_opens_a_session_with_the_parked_agents_pending() {
        let temp = Temp::new();
        let parked = at("2026-12-14T20:00:00Z");
        temp.store.record_park(parked, &[b1(), rev()]).unwrap();
        let sessions = temp.store.load();
        assert_eq!(sessions.len(), 1);
        let open = &sessions[0];
        assert!(open.is_open());
        assert_eq!(open.started_at, parked);
        assert_eq!(open.id, format!("parked-{}", parked.unix()));
        let names: Vec<String> = open.agents.iter().map(|a| a.agent.name()).collect();
        assert_eq!(names, ["side-project-b1", "side-project-rev"]);
        assert!(open.agents.iter().all(|a| a.state == ReturnState::Pending));
        assert!(
            open.agents
                .iter()
                .all(|a| a.agent.project() == "side-project")
        );
        assert_eq!(open.agents[0].id(), b1().session_id);
        assert_eq!(open.agents[0].agent.block, "win-bg:aa11bb22");
    }

    #[test]
    fn a_second_park_of_the_same_journal_adds_only_the_new_ones() {
        let temp = Temp::new();
        let parked = at("2026-12-14T20:00:00Z");
        temp.store.record_park(parked, &[b1()]).unwrap();
        temp.store.record_park(parked, &[b1(), rev()]).unwrap();
        let sessions = temp.store.load();
        assert_eq!(sessions.len(), 1);
        let ids: Vec<&str> = sessions[0].agents.iter().map(GameModeAgent::id).collect();
        assert_eq!(ids, [b1().session_id, rev().session_id]);
    }

    #[test]
    fn a_new_park_closes_an_open_one_that_never_came_back() {
        let temp = Temp::new();
        temp.store
            .record_park(at("2026-12-13T20:00:00Z"), &[b1()])
            .unwrap();
        temp.store
            .record_park(at("2026-12-14T20:00:00Z"), &[rev()])
            .unwrap();
        let sessions = temp.store.load();
        let starts: Vec<Stamp> = sessions.iter().map(|s| s.started_at).collect();
        assert_eq!(
            starts,
            [at("2026-12-14T20:00:00Z"), at("2026-12-13T20:00:00Z")]
        );
        assert!(sessions[0].is_open());
        assert!(sessions[1].ended_without_restore);
    }

    #[test]
    fn the_return_marks_who_came_back_and_ends_when_everyone_did() {
        let temp = Temp::new();
        let parked = at("2026-12-14T20:00:00Z");
        temp.store.record_park(parked, &[b1(), rev()]).unwrap();
        temp.store
            .record_return(parked, &[b1().session_id], false, Stamp::now())
            .unwrap();
        let open = temp.store.load().remove(0);
        assert!(open.is_open());
        let states: Vec<ReturnState> = open.agents.iter().map(|a| a.state).collect();
        assert_eq!(states, [ReturnState::Returned, ReturnState::Pending]);
        let end = at("2026-12-14T23:00:00Z");
        temp.store
            .record_return(parked, &[rev().session_id], true, end)
            .unwrap();
        let closed = temp.store.load().remove(0);
        assert_eq!(closed.ended_at, Some(end));
        assert_eq!(closed.returned_count(), 2);
    }

    #[test]
    fn a_return_without_its_park_changes_nothing() {
        let temp = Temp::new();
        temp.store
            .record_return(Stamp::now(), &[b1().session_id], true, Stamp::now())
            .unwrap();
        assert!(temp.store.load().is_empty());
        assert!(!temp.store.path().exists());
    }

    #[test]
    fn the_history_keeps_the_limit() {
        let temp = Temp::new();
        let base = at("2026-01-01T00:00:00Z").unix();
        let days = i64::try_from(HISTORY_LIMIT).unwrap() + 3;
        for day in 0..days {
            temp.store
                .record_park(Stamp::from_unix(base + day * 86_400), &[b1()])
                .unwrap();
        }
        let sessions = temp.store.load();
        assert_eq!(sessions.len(), HISTORY_LIMIT);
        assert_eq!(
            sessions[0].started_at,
            Stamp::from_unix(base + (days - 1) * 86_400)
        );
    }

    #[cfg(unix)]
    #[test]
    fn the_file_is_private_and_an_existing_folder_keeps_its_mode() {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        let temp = Temp::new();
        let first = session(
            "a",
            "2026-12-11T10:00:00-03:00",
            Some("2026-12-11T10:10:00-03:00"),
            vec![agent(ReturnState::Returned)],
        );
        temp.store.save(std::slice::from_ref(&first)).unwrap();
        assert_eq!(mode(temp.store.path()), 0o600);
        assert_eq!(mode(&temp.folder), 0o700);
        fs::set_permissions(&temp.folder, fs::Permissions::from_mode(0o755)).unwrap();
        temp.store.save(&[first]).unwrap();
        assert_eq!(mode(temp.store.path()), 0o600);
        assert_eq!(mode(&temp.folder), 0o755);
        let names: Vec<String> = fs::read_dir(&temp.folder)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["game-history.json"]);
    }

    #[cfg(unix)]
    #[test]
    fn an_old_file_that_was_open_becomes_private() {
        use std::os::unix::fs::PermissionsExt as _;
        let temp = Temp::new();
        temp.write("[]");
        fs::set_permissions(temp.store.path(), fs::Permissions::from_mode(0o644)).unwrap();
        temp.store
            .save(&[session("a", "2026-12-11T13:00:00Z", None, Vec::new())])
            .unwrap();
        let mode = fs::metadata(temp.store.path())
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600);
        assert_eq!(temp.store.load().len(), 1);
    }

    #[test]
    fn an_old_copy_without_the_new_field_loads() {
        let temp = Temp::new();
        temp.write(r#"[{"id":"2026-12-11T10:00:00-03:00","startedAt":"2026-12-11T13:00:00Z","agents":[]}]"#);
        let loaded = temp.store.load();
        assert_eq!(loaded.len(), 1);
        assert!(loaded[0].is_open());
        assert!(!loaded[0].ended_without_restore);
    }

    #[test]
    fn save_and_load() {
        let temp = Temp::new();
        assert!(temp.store.load().is_empty());
        let sessions = vec![
            session(
                "a",
                "2026-12-11T10:00:00-03:00",
                Some("2026-12-11T10:10:00-03:00"),
                vec![agent(ReturnState::Returned)],
            ),
            session(
                "b",
                "2026-12-10T10:00:00-03:00",
                None,
                vec![agent(ReturnState::Pending)],
            ),
        ];
        temp.store.save(&sessions).unwrap();
        assert_eq!(temp.store.load(), sessions);
        assert!(
            temp.text()
                .contains("\"startedAt\": \"2026-12-11T13:00:00Z\"")
        );
    }

    #[test]
    fn a_corrupt_copy_loads_empty() {
        let temp = Temp::new();
        temp.write("not json");
        assert!(temp.store.load().is_empty());
    }

    fn open_entry(id: &str, pending: bool) -> GameModeSession {
        let mut entry = session(id, "2026-12-11T22:39:25Z", None, Vec::new());
        if pending {
            entry.agents.push(agent(ReturnState::Pending));
        }
        entry
    }

    #[test]
    fn seeing_the_windows_in_code_mode_closes_an_open_entry_at_that_time() {
        let temp = Temp::new();
        let done = session(
            "done",
            "2026-12-11T20:00:00Z",
            Some("2026-12-11T20:10:00Z"),
            Vec::new(),
        );
        let gave_up = GameModeSession {
            ended_without_restore: true,
            ..session("gave-up", "2026-12-11T21:00:00Z", None, Vec::new())
        };
        temp.store
            .save(&[open_entry("open", true), gave_up.clone(), done.clone()])
            .unwrap();
        let seen = at("2026-12-15T23:30:00Z");
        let read = temp.store.history(seen, Some(false));
        assert!(read.problems.is_empty());
        let closed = read.sessions.iter().find(|s| s.id == "open").unwrap();
        assert_eq!(closed.ended_at, Some(seen));
        assert_eq!(closed.agents[0].state, ReturnState::NotSeen);
        assert_eq!(
            read.sessions.iter().find(|s| s.id == "gave-up"),
            Some(&gave_up)
        );
        assert_eq!(read.sessions.iter().find(|s| s.id == "done"), Some(&done));
        assert_eq!(temp.store.load(), read.sessions);
    }

    #[test]
    fn closing_never_ends_before_the_start() {
        let temp = Temp::new();
        temp.store.save(&[open_entry("open", false)]).unwrap();
        temp.store.close_open(at("2026-12-01T00:00:00Z")).unwrap();
        assert_eq!(
            temp.store.load()[0].ended_at,
            Some(at("2026-12-11T22:39:25Z"))
        );
    }

    #[test]
    fn an_open_entry_stays_open_while_the_windows_is_in_game_mode_or_unknown() {
        let temp = Temp::new();
        temp.store.save(&[open_entry("open", true)]).unwrap();
        for parked in [Some(true), None] {
            let read = temp.store.history(Stamp::now(), parked);
            assert!(read.sessions[0].is_open());
            assert_eq!(read.sessions[0].agents[0].state, ReturnState::Pending);
        }
    }

    #[test]
    fn the_name_and_the_project_match_the_swift_agent() {
        let mut a = agent(ReturnState::Pending).agent;
        assert_eq!(a.name(), "b1");
        a.args = String::new();
        assert_eq!(a.name(), "agente");
        a.session_name = Some(String::new());
        assert_eq!(a.name(), "agente");
        assert_eq!(a.project(), "side-project");
        a.cwd = "/home/dev/code/work/web-server".to_owned();
        assert_eq!(a.project(), "work/web-server");
        a.cwd = "C:\\Users\\dev\\code\\work\\web-server".to_owned();
        assert_eq!(a.project(), "work/web-server");
        a.cwd = "D:\\projects\\api".to_owned();
        assert_eq!(a.project(), "api");
    }
}

#[cfg(test)]
mod kept_by_earlier {
    use super::*;
    use crate::frozen;

    #[test]
    fn the_history_kept_by_every_earlier_bridge_still_reads() {
        let agent = HistoryAgent {
            args: "--resume".to_owned(),
            block: "win:4c86d518".to_owned(),
            claude_session_id: "4c86d518-b982-4015-a022-6f47f914e501".to_owned(),
            cwd: "C:\\Users\\dev\\code\\side-project".to_owned(),
            pid: 4242,
            running_seconds: Some(60),
            session_name: Some("docs-1".to_owned()),
            source: Some("windows".to_owned()),
            extra: Map::new(),
        };
        let now = vec![GameModeSession {
            agents: vec![GameModeAgent {
                agent,
                state: ReturnState::Pending,
                extra: Map::new(),
            }],
            ended_at: Some(Stamp::from_unix(1_000_060)),
            ended_without_restore: true,
            id: "a1".to_owned(),
            started_at: Stamp::from_unix(1_000_000),
            extra: Map::new(),
        }];
        frozen::still_reads("history", &now);
        frozen::still_says(
            "history-words",
            &[("state", frozen::words::<ReturnState>())],
        );
    }
}
