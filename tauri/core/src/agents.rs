use serde::Serialize;

use crate::computer::Computer;
use crate::session_end;
use crate::sessions::{Kind, Session, SessionList, State};

pub const RESUME_MESSAGE: &str =
    "A pessoa te religou pela Bridge. Continue de onde parou e confira se ficou algo pela metade.";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Shown {
    Working,
    Waiting,
    NeedsYou,
    Asleep,
    Stopped,
    Failed,
    Unknown,
}

pub fn shown(session: &Session) -> Shown {
    let alive = session.is_alive();
    match session.state {
        Some(State::Failed) => Shown::Failed,
        Some(State::Stopped) => Shown::Stopped,
        Some(State::Working) if alive => Shown::Working,
        Some(State::Blocked) if alive => Shown::NeedsYou,
        Some(State::Done) if alive => Shown::Waiting,
        Some(State::Working | State::Blocked | State::Done) => Shown::Asleep,
        Some(State::Other(_)) | None => Shown::Unknown,
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentLine {
    pub id: String,
    pub label: String,
    pub folder: String,
    pub folder_name: String,
    pub short_id: Option<String>,
    pub session_id: Option<String>,
    pub shown: Shown,
    pub in_terminal: bool,
    pub can_resume: bool,
    pub end_action: Option<String>,
    pub attach_command: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentsView {
    pub computer: Computer,
    pub background: Vec<AgentLine>,
    pub in_terminal: Vec<AgentLine>,
    pub problem: Option<String>,
}

pub fn is_attach_id(id: &str) -> bool {
    id.len() == 8
        && id
            .chars()
            .all(|character| matches!(character, '0'..='9' | 'a'..='f'))
}

pub fn attach_command(short_id: &str) -> Option<String> {
    is_attach_id(short_id).then(|| format!("claude attach {short_id}"))
}

pub(crate) fn folder_name(cwd: &str) -> String {
    cwd.split(['/', '\\'])
        .rfind(|part| !part.is_empty())
        .unwrap_or(cwd)
        .to_owned()
}

pub fn label(session: &Session) -> String {
    session
        .name
        .clone()
        .filter(|name| !name.is_empty())
        .or_else(|| session.short_id.clone())
        .unwrap_or_else(|| "sessão".to_owned())
}

fn line(session: &Session) -> AgentLine {
    let in_terminal = session.kind == Kind::Interactive;
    let shown = shown(session);
    let attach_id = session
        .short_id
        .as_deref()
        .filter(|id| !in_terminal && is_attach_id(id));
    let label = label(session);
    let id = session
        .session_id
        .clone()
        .or_else(|| session.short_id.clone())
        .unwrap_or_else(|| format!("{label}\n{}\n{}", session.cwd, session.started_at_ms));
    AgentLine {
        id,
        label,
        folder: session.cwd.clone(),
        folder_name: folder_name(&session.cwd),
        short_id: session.short_id.clone(),
        session_id: session.session_id.clone(),
        shown,
        in_terminal,
        can_resume: !in_terminal
            && !session.is_alive()
            && session.session_id.is_some()
            && shown != Shown::Failed,
        end_action: session_end::can_end(session).then(|| session_end::action(session).to_owned()),
        attach_command: attach_id.and_then(attach_command),
    }
}

pub fn view(list: &SessionList) -> AgentsView {
    let mut sessions: Vec<&Session> = list
        .sessions
        .iter()
        .filter(|session| matches!(session.kind, Kind::Background | Kind::Interactive))
        .collect();
    sessions.sort_by(|a, b| b.started_at_ms.total_cmp(&a.started_at_ms));
    let (in_terminal, background): (Vec<AgentLine>, Vec<AgentLine>) = sessions
        .into_iter()
        .map(line)
        .partition(|line| line.in_terminal);
    AgentsView {
        computer: list.computer,
        background,
        in_terminal,
        problem: list.problem.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::{AgentsView, Shown, attach_command, shown, view};
    use crate::computer::Computer;
    use crate::sessions::{Kind, Session, SessionList, State};

    fn session(kind: Kind, state: Option<State>, pid: Option<i64>) -> Session {
        Session {
            short_id: Some("4c86d518".to_owned()),
            session_id: Some("7f3c2a10-0000-4000-8000-0000000000b1".to_owned()),
            name: Some("side-project-b1".to_owned()),
            cwd: "/Users/dev/code/side-project".to_owned(),
            kind,
            state,
            pid,
            status: None,
            waiting_for: None,
            started_at_ms: 1.0,
        }
    }

    #[test]
    fn the_state_reads_like_the_mac_bridge() {
        let cases = [
            (Some(State::Working), Some(10), Shown::Working),
            (Some(State::Blocked), Some(10), Shown::NeedsYou),
            (Some(State::Done), Some(10), Shown::Waiting),
            (Some(State::Working), None, Shown::Asleep),
            (Some(State::Blocked), None, Shown::Asleep),
            (Some(State::Done), None, Shown::Asleep),
            (Some(State::Stopped), None, Shown::Stopped),
            (Some(State::Failed), Some(10), Shown::Failed),
            (Some(State::Other("x".to_owned())), None, Shown::Unknown),
            (None, None, Shown::Unknown),
        ];
        for (state, pid, expected) in cases {
            assert_eq!(
                shown(&session(Kind::Background, state.clone(), pid)),
                expected,
                "{state:?} {pid:?}"
            );
        }
    }

    #[test]
    fn background_and_terminal_sessions_go_to_their_own_block_newest_first() {
        let mut old = session(Kind::Background, Some(State::Working), Some(1));
        old.session_id = Some("a-1".to_owned());
        let mut new = session(Kind::Background, Some(State::Done), None);
        new.session_id = Some("a-2".to_owned());
        new.started_at_ms = 5.0;
        let terminal = session(Kind::Interactive, Some(State::Working), Some(2));
        let other = session(Kind::Other("cron".to_owned()), None, None);
        let shown = view(&SessionList {
            computer: Computer::Windows,
            sessions: vec![old, new, terminal, other],
            problem: None,
        });
        let ids: Vec<&str> = shown
            .background
            .iter()
            .map(|line| line.id.as_str())
            .collect();
        assert_eq!(ids, ["a-2", "a-1"]);
        assert_eq!(shown.in_terminal.len(), 1);
        assert!(shown.in_terminal.iter().all(|line| line.in_terminal));
    }

    #[test]
    fn resume_only_when_not_alive_and_never_for_a_terminal() {
        let alive = view_of(session(Kind::Background, Some(State::Working), Some(9)));
        assert!(!alive.background[0].can_resume);
        let asleep = view_of(session(Kind::Background, Some(State::Working), None));
        assert!(asleep.background[0].can_resume);
        let failed = view_of(session(Kind::Background, Some(State::Failed), None));
        assert!(!failed.background[0].can_resume);
        let terminal = view_of(session(Kind::Interactive, Some(State::Working), Some(9)));
        let line = &terminal.in_terminal[0];
        assert!(!line.can_resume && line.attach_command.is_none());
    }

    #[test]
    fn a_background_session_can_be_stopped_or_taken_off_the_list_and_a_terminal_cannot() {
        let alive = view_of(session(Kind::Background, Some(State::Working), Some(9)));
        assert_eq!(alive.background[0].end_action.as_deref(), Some("Parar"));
        let asleep = view_of(session(Kind::Background, Some(State::Done), None));
        assert_eq!(
            asleep.background[0].end_action.as_deref(),
            Some("Tirar da lista")
        );
        let terminal = view_of(session(Kind::Interactive, Some(State::Working), Some(9)));
        assert_eq!(terminal.in_terminal[0].end_action, None);
        let mut odd = session(Kind::Background, Some(State::Working), Some(9));
        odd.short_id = Some("not-hex!".to_owned());
        assert_eq!(view_of(odd).background[0].end_action, None);
    }

    #[test]
    fn the_command_to_copy_is_only_for_an_id_the_bridge_knows() {
        assert_eq!(
            attach_command("4c86d518").as_deref(),
            Some("claude attach 4c86d518")
        );
        for bad in ["4C86D518", "4c86d51", "4c86d518a", "4c86;rm ", ""] {
            assert_eq!(attach_command(bad), None, "{bad}");
        }
        let line = &view_of(session(Kind::Background, Some(State::Working), Some(9))).background[0];
        assert_eq!(
            line.attach_command.as_deref(),
            Some("claude attach 4c86d518")
        );
        assert_eq!(line.folder_name, "side-project");
        assert_eq!(line.label, "side-project-b1");
    }

    #[test]
    fn the_screen_gets_camel_case_words() {
        let json = serde_json::to_value(view_of(session(
            Kind::Background,
            Some(State::Blocked),
            Some(9),
        )))
        .unwrap_or_default();
        assert_eq!(json["computer"], "windows");
        assert_eq!(json["background"][0]["shown"], "needsYou");
        assert_eq!(json["background"][0]["folderName"], "side-project");
        assert_eq!(json["inTerminal"], serde_json::json!([]));
    }

    fn view_of(session: Session) -> AgentsView {
        view(&SessionList {
            computer: Computer::Windows,
            sessions: vec![session],
            problem: None,
        })
    }
}
