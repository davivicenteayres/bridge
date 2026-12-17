use serde::Serialize;

use crate::history::{GameHistory, GameModeSession, HistoryStore, ReturnState};
use crate::parked::ParkedStore;
use crate::stamp::Stamp;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryLine {
    pub id: String,
    pub name: String,
    pub project: String,
    pub session_id: String,
    pub state: ReturnState,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryCard {
    pub id: String,
    pub started_at: Stamp,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ended_at: Option<Stamp>,
    pub open: bool,
    pub agents: Vec<HistoryLine>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryScreen {
    pub sessions: Vec<HistoryCard>,
    pub problems: Vec<String>,
}

impl HistoryCard {
    fn of(session: &GameModeSession) -> Self {
        Self {
            id: session.id.clone(),
            started_at: session.started_at,
            ended_at: session.ended_at,
            open: session.is_open(),
            agents: session
                .agents
                .iter()
                .map(|agent| HistoryLine {
                    id: agent.id().to_owned(),
                    name: agent
                        .agent
                        .session_name
                        .clone()
                        .unwrap_or_else(|| agent.agent.args.clone()),
                    project: agent.agent.project(),
                    session_id: agent.agent.claude_session_id.clone(),
                    state: agent.state,
                })
                .collect(),
        }
    }
}

impl From<&GameHistory> for HistoryScreen {
    fn from(history: &GameHistory) -> Self {
        Self {
            sessions: history.sessions.iter().map(HistoryCard::of).collect(),
            problems: history.problems.clone(),
        }
    }
}

pub fn read_history(
    store: &HistoryStore,
    parked: Option<&ParkedStore>,
    now: Stamp,
) -> HistoryScreen {
    HistoryScreen::from(&store.history(now, parked.map(ParkedStore::exists)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::{GameModeAgent, HistoryAgent};
    use serde_json::Map;
    use std::fs;
    use std::path::PathBuf;

    struct Folder(PathBuf);

    impl Folder {
        fn new(tag: &str) -> Self {
            let path = std::env::temp_dir().join(format!(
                "kiwibridge-history-screen-{tag}-{}",
                std::process::id()
            ));
            if let Err(error) = fs::remove_dir_all(&path) {
                // A fresh folder usually does not exist yet; anything left behind is removed when it does.
                drop(error);
            }
            Self(path)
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

    fn agent(name: Option<&str>, cwd: &str, state: ReturnState) -> GameModeAgent {
        GameModeAgent {
            agent: HistoryAgent {
                args: "claude --bg".to_owned(),
                block: "windows-bg:aa11bb22".to_owned(),
                claude_session_id: "aa11bb22-1111-4222-8333-444455556666".to_owned(),
                cwd: cwd.to_owned(),
                pid: 0,
                running_seconds: None,
                session_name: name.map(str::to_owned),
                source: None,
                extra: Map::new(),
            },
            state,
            extra: Map::new(),
        }
    }

    fn open_session() -> GameModeSession {
        GameModeSession {
            agents: vec![agent(
                Some("side-project-b1"),
                "C:\\Users\\dev\\code\\side-project",
                ReturnState::Pending,
            )],
            ended_at: None,
            ended_without_restore: false,
            id: "open".to_owned(),
            started_at: Stamp::from_unix(1_800_000_000),
            extra: Map::new(),
        }
    }

    #[test]
    fn the_screen_gets_names_projects_and_states_without_the_raw_fields()
    -> Result<(), serde_json::Error> {
        let history = GameHistory {
            sessions: vec![open_session()],
            problems: vec!["x".to_owned()],
        };
        let shown = serde_json::to_value(HistoryScreen::from(&history))?;
        assert_eq!(
            shown,
            serde_json::json!({
                "sessions": [{
                    "id": "open",
                    "startedAt": "2027-01-15T08:00:00Z",
                    "open": true,
                    "agents": [{
                        "id": "aa11bb22-1111-4222-8333-444455556666",
                        "name": "side-project-b1",
                        "project": "side-project",
                        "sessionId": "aa11bb22-1111-4222-8333-444455556666",
                        "state": "pending"
                    }]
                }],
                "problems": ["x"]
            })
        );
        Ok(())
    }

    #[test]
    fn an_agent_without_a_session_name_shows_its_whole_command_like_the_mac() {
        let mut nameless = open_session();
        for item in &mut nameless.agents {
            item.agent.session_name = None;
            item.agent.args = "claude --bg --model opus".to_owned();
        }
        let history = GameHistory {
            sessions: vec![nameless],
            problems: Vec::new(),
        };
        let shown = HistoryScreen::from(&history);
        let name = shown
            .sessions
            .first()
            .and_then(|card| card.agents.first())
            .map(|line| line.name.as_str());
        assert_eq!(name, Some("claude --bg --model opus"));
    }

    #[test]
    fn without_a_journal_to_ask_an_open_entry_stays_open() -> Result<(), Box<dyn std::error::Error>>
    {
        let folder = Folder::new("mac");
        let store = HistoryStore::in_data_dir(&folder.0);
        store.save(&[open_session()])?;

        let shown = read_history(&store, None, Stamp::from_unix(1_800_100_000));

        assert!(shown.sessions.first().is_some_and(|card| card.open));
        Ok(())
    }

    #[test]
    fn with_no_journal_on_this_windows_an_open_entry_closes()
    -> Result<(), Box<dyn std::error::Error>> {
        let folder = Folder::new("windows");
        let store = HistoryStore::in_data_dir(&folder.0);
        store.save(&[open_session()])?;
        let parked = ParkedStore::windows_in(&folder.0);

        let shown = read_history(&store, Some(&parked), Stamp::from_unix(1_800_100_000));

        let card = shown.sessions.first().ok_or("sem entrada")?;
        assert!(!card.open);
        assert_eq!(card.ended_at, Some(Stamp::from_unix(1_800_100_000)));
        assert_eq!(
            card.agents.first().map(|line| line.state),
            Some(ReturnState::NotSeen)
        );
        Ok(())
    }
}
