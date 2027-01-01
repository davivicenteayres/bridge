use serde::{Deserialize, Serialize};

use crate::computer::Computer;
use crate::parked::{ParkedError, ParkedSessions};
use crate::roles::AgentRole;
use crate::seats::{ChannelSeat, ChannelSeats, SeatTask};
use crate::session_end::{self, Kiwi};
use crate::sessions::checks::is_valid_session_id;
use crate::sessions::{Kind, Session, SessionList, Sessions, State};

pub const RESUME_MESSAGE: &str =
    "A pessoa te religou pela Bridge. Continue de onde parou e confira se ficou algo pela metade.";

pub const PARKED_NOTE: &str = "Estacionado enquanto o Windows está livre. Volta de onde parou quando você tocar em \"Religar o Windows\", na Ponte.";

pub const PARKED_UNKNOWN: &str = "Não consegui ver quem está estacionado no Windows, então o \"Retomar\" e o \"Parar\" ficam desligados até eu conseguir.";

pub type ParkedRead = Result<Option<ParkedSessions>, ParkedError>;

pub fn parked_on(computer: Computer, load: impl FnOnce() -> ParkedRead) -> ParkedRead {
    match computer {
        Computer::Windows => load(),
        Computer::Mac => Ok(None),
    }
}

pub fn is_parked(parked: &ParkedRead, session_id: Option<&str>) -> bool {
    match parked {
        Ok(Some(parked)) => session_id.is_some_and(|id| parked.contains(id)),
        Ok(None) => false,
        Err(_) => true,
    }
}

pub fn refuse_parked(parked: &ParkedRead, session_id: Option<&str>) -> Result<(), &'static str> {
    match parked {
        _ if !is_parked(parked, session_id) => Ok(()),
        Err(_) => Err(PARKED_UNKNOWN),
        Ok(_) => Err(PARKED_NOTE),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ShellStatus {
    pub demo: bool,
    pub channels: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Shown {
    Ready,
    Working,
    Waiting,
    NeedsYou,
    Asleep,
    Stopped,
    Failed,
    #[serde(other)]
    Unknown,
}

pub fn shown(session: &Session) -> Shown {
    let alive = session.is_alive();
    match session.state {
        Some(State::Failed) => Shown::Failed,
        Some(State::Stopped) => Shown::Stopped,
        Some(State::Fresh) => Shown::Ready,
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
    pub resume_command: Option<String>,
    pub opens_terminal: bool,
    pub goes_to_terminal: bool,
    pub parked: Option<String>,
    pub running_since_ms: Option<f64>,
    pub role: Option<AgentRole>,
    pub seat: Option<SeatLine>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SeatLine {
    pub handle: String,
    pub channel: String,
    pub task: Option<SeatTask>,
    pub needs_person: bool,
    pub waiting: Option<String>,
}

impl SeatLine {
    fn of(seat: &ChannelSeat) -> Self {
        let needs_person = seat.needs_person();
        Self {
            handle: seat.handle.clone(),
            channel: seat.channel.clone(),
            task: seat.task.clone(),
            needs_person,
            waiting: needs_person.then(|| seat.waiting_hint()),
        }
    }
}

pub fn role_of(seat: Option<&ChannelSeat>, name: Option<&str>) -> Option<AgentRole> {
    seat.and_then(|seat| seat.role.as_deref())
        .and_then(|role| AgentRole::from_key(role).or_else(|| AgentRole::from_word(role)))
        .or_else(|| seat.and_then(|seat| AgentRole::from_word(&seat.handle)))
        .or_else(|| name.and_then(AgentRole::from_word))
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

pub fn resume_command(session_id: &str) -> Option<String> {
    is_valid_session_id(session_id).then(|| format!("claude --resume {session_id}"))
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
        .unwrap_or_else(|| "agente".to_owned())
}

fn line(session: &Session, computer: Computer, seats: Option<&ChannelSeats>) -> AgentLine {
    let seat = seats.and_then(|seats| seats.seat_of_session(session));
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
        resume_command: session.session_id.as_deref().and_then(resume_command),
        opens_terminal: computer == Computer::Windows && attach_id.is_some(),
        goes_to_terminal: crate::terminal_window::goes_to_terminal(session, computer),
        parked: None,
        running_since_ms: session.is_alive().then_some(session.started_at_ms),
        role: role_of(seat, session.name.as_deref()),
        seat: seat.map(SeatLine::of),
    }
}

pub fn mark_parked(view: &mut AgentsView, parked: &ParkedRead) {
    let mut touched = false;
    for line in &mut view.background {
        if !is_parked(parked, line.session_id.as_deref()) {
            continue;
        }
        touched |= line.can_resume
            || line.end_action.is_some()
            || line.opens_terminal
            || line.resume_command.is_some();
        line.can_resume = false;
        line.end_action = None;
        line.opens_terminal = false;
        line.resume_command = None;
        if parked.is_ok() {
            line.parked = Some(PARKED_NOTE.to_owned());
        }
    }
    if parked.is_err() && touched && view.problem.is_none() {
        view.problem = Some(PARKED_UNKNOWN.to_owned());
    }
}

pub async fn listed(sessions: &Sessions, kiwi: &Kiwi) -> AgentsView {
    let (list, seats) = tokio::join!(sessions.list(), kiwi.listed_seats());
    view_with(&list, seats.as_ref())
}

pub fn view(list: &SessionList) -> AgentsView {
    view_with(list, None)
}

pub fn view_with(list: &SessionList, seats: Option<&ChannelSeats>) -> AgentsView {
    let live = seats.map(|seats| seats.live(&list.sessions));
    let mut sessions: Vec<&Session> = list
        .sessions
        .iter()
        .filter(|session| matches!(session.kind, Kind::Background | Kind::Interactive))
        .collect();
    sessions.sort_by(|a, b| b.started_at_ms.total_cmp(&a.started_at_ms));
    let (in_terminal, background): (Vec<AgentLine>, Vec<AgentLine>) = sessions
        .into_iter()
        .map(|session| line(session, list.computer, live.as_ref()))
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
    use super::{
        AgentRole, AgentsView, SeatLine, SeatTask, Shown, attach_command, mark_parked,
        resume_command, role_of, shown, view, view_with,
    };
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
    fn a_running_session_says_since_when_and_a_stopped_one_does_not() {
        let mut alive = session(Kind::Background, Some(State::Working), Some(10));
        alive.started_at_ms = 1_797_268_338_669.0;
        assert_eq!(
            super::line(&alive, Computer::Windows, None).running_since_ms,
            Some(1_797_268_338_669.0)
        );
        let asleep = session(Kind::Background, Some(State::Done), None);
        assert_eq!(
            super::line(&asleep, Computer::Windows, None).running_since_ms,
            None
        );
        let json = serde_json::to_string(&super::line(&alive, Computer::Windows, None)).unwrap();
        assert!(
            json.contains(r#""runningSinceMs":1797268338669.0"#),
            "{json}"
        );
    }

    #[test]
    fn the_state_reads_like_the_mac_bridge() {
        let cases = [
            (Some(State::Fresh), Some(10), Shown::Ready),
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

    #[test]
    fn the_resume_command_comes_only_from_a_clean_session_id_and_leaves_when_parked() {
        assert_eq!(
            resume_command("7f3c2a10-0000-4000-8000-0000000000b1").as_deref(),
            Some("claude --resume 7f3c2a10-0000-4000-8000-0000000000b1")
        );
        for wrong in [
            "",
            "-x",
            "a b",
            "a;rm -rf ~",
            "a&b",
            "$(x)",
            "a\nb",
            "C:\\x",
        ] {
            assert_eq!(resume_command(wrong), None, "{wrong:?}");
        }
        let on = |id: Option<&str>| {
            let mut one = session(Kind::Background, Some(State::Working), None);
            one.session_id = id.map(str::to_owned);
            view(&SessionList {
                computer: Computer::Windows,
                sessions: vec![one],
                problem: None,
            })
        };
        assert_eq!(
            on(Some("7f3c2a10-0000-4000-8000-0000000000b1")).background[0]
                .resume_command
                .as_deref(),
            Some("claude --resume 7f3c2a10-0000-4000-8000-0000000000b1")
        );
        assert_eq!(on(Some("x;y")).background[0].resume_command, None);
        assert_eq!(on(None).background[0].resume_command, None);
        let mut parked_view = on(Some("7f3c2a10-0000-4000-8000-0000000000b1"));
        mark_parked(
            &mut parked_view,
            &parked(&["7f3c2a10-0000-4000-8000-0000000000b1"]),
        );
        assert_eq!(parked_view.background[0].resume_command, None);
    }

    fn parked(ids: &[&str]) -> super::ParkedRead {
        let sessions = ids
            .iter()
            .map(|id| crate::parked::ParkedSession {
                session_id: (*id).to_owned(),
                short_id: None,
                name: None,
                cwd: "C:\\Users\\dev\\code\\side-project".to_owned(),
                seat: Some(crate::parked::ParkedSeat::new("side-project", "b1")),
                options: None,
            })
            .collect();
        Ok(Some(crate::parked::ParkedSessions::new(
            crate::stamp::Stamp::from_unix(0),
            sessions,
        )))
    }

    fn two_asleep() -> AgentsView {
        let mut first = session(Kind::Background, Some(State::Working), None);
        first.session_id = Some("parked-1".to_owned());
        let mut second = session(Kind::Background, Some(State::Done), None);
        second.session_id = Some("free-2".to_owned());
        view(&SessionList {
            computer: Computer::Windows,
            sessions: vec![first, second],
            problem: None,
        })
    }

    fn line_of<'a>(view: &'a AgentsView, id: &str) -> &'a super::AgentLine {
        view.background
            .iter()
            .find(|line| line.id == id)
            .expect("the line is listed")
    }

    #[test]
    fn a_parked_session_has_no_resume_or_stop_and_says_who_brings_it_back() {
        let mut shown = two_asleep();
        super::mark_parked(&mut shown, &parked(&["parked-1"]));
        let parked_line = line_of(&shown, "parked-1");
        assert!(!parked_line.can_resume);
        assert_eq!(parked_line.end_action, None);
        assert_eq!(parked_line.parked.as_deref(), Some(super::PARKED_NOTE));
        let free = line_of(&shown, "free-2");
        assert!(free.can_resume);
        assert_eq!(free.end_action.as_deref(), Some("Tirar da lista"));
        assert_eq!(free.parked, None);
        assert_eq!(shown.problem, None);
    }

    #[test]
    fn with_no_journal_nothing_is_parked() {
        let mut shown = two_asleep();
        super::mark_parked(&mut shown, &Ok(None));
        assert!(
            shown
                .background
                .iter()
                .all(|line| line.can_resume && line.parked.is_none())
        );
        assert_eq!(super::refuse_parked(&Ok(None), Some("parked-1")), Ok(()));
        let journal = parked(&["parked-1"]);
        assert_eq!(
            super::refuse_parked(&journal, Some("parked-1")),
            Err(super::PARKED_NOTE)
        );
        assert_eq!(super::refuse_parked(&journal, Some("free-2")), Ok(()));
        assert_eq!(super::refuse_parked(&journal, None), Ok(()));
    }

    #[test]
    fn an_unreadable_journal_turns_resume_and_stop_off_and_says_why() {
        let unreadable: super::ParkedRead = Err(crate::parked::ParkedError::Unreadable(
            "windows-parked.json".to_owned(),
        ));
        let mut shown = two_asleep();
        super::mark_parked(&mut shown, &unreadable);
        assert!(
            shown
                .background
                .iter()
                .all(|line| !line.can_resume && line.end_action.is_none() && line.parked.is_none())
        );
        assert_eq!(shown.problem.as_deref(), Some(super::PARKED_UNKNOWN));
        for id in [Some("free-2"), None] {
            assert_eq!(
                super::refuse_parked(&unreadable, id),
                Err(super::PARKED_UNKNOWN)
            );
        }
    }

    #[test]
    fn only_the_windows_reads_the_journal() {
        let unreadable = || -> super::ParkedRead {
            Err(crate::parked::ParkedError::Unreadable(
                "windows-parked.json".to_owned(),
            ))
        };
        assert_eq!(super::parked_on(Computer::Mac, unreadable), Ok(None));
        assert!(super::parked_on(Computer::Windows, unreadable).is_err());
        assert_eq!(
            super::parked_on(Computer::Windows, || parked(&["parked-1"])),
            parked(&["parked-1"])
        );
    }

    #[test]
    fn the_parked_words_stay_screen_words() {
        for text in [super::PARKED_NOTE, super::PARKED_UNKNOWN] {
            assert!(!text.contains("diário"), "{text}");
        }
    }

    #[test]
    fn the_footer_gets_whether_it_is_the_demo_and_whether_channels_answers()
    -> Result<(), serde_json::Error> {
        let status = super::ShellStatus {
            demo: false,
            channels: true,
        };
        assert_eq!(
            serde_json::to_value(status)?,
            serde_json::json!({ "demo": false, "channels": true })
        );
        Ok(())
    }

    #[test]
    fn only_a_background_session_on_windows_opens_in_the_terminal_and_never_while_parked() {
        let on = |computer: Computer| {
            view(&SessionList {
                computer,
                sessions: vec![
                    session(Kind::Background, Some(State::Working), Some(1)),
                    session(Kind::Interactive, Some(State::Working), Some(2)),
                ],
                problem: None,
            })
        };
        let windows = on(Computer::Windows);
        assert!(windows.background[0].opens_terminal);
        assert!(!windows.in_terminal[0].opens_terminal);
        assert!(!on(Computer::Mac).background[0].opens_terminal);
        let asleep = view(&SessionList {
            computer: Computer::Windows,
            sessions: vec![session(Kind::Background, Some(State::Working), None)],
            problem: None,
        });
        assert_eq!(asleep.background[0].shown, Shown::Asleep);
        assert!(asleep.background[0].opens_terminal);
        let mut odd = session(Kind::Background, Some(State::Working), Some(1));
        odd.short_id = Some("not-hex!".to_owned());
        let odd = view(&SessionList {
            computer: Computer::Windows,
            sessions: vec![odd],
            problem: None,
        });
        assert!(!odd.background[0].opens_terminal);
        let mut parked_view = on(Computer::Windows);
        mark_parked(
            &mut parked_view,
            &parked(&["7f3c2a10-0000-4000-8000-0000000000b1"]),
        );
        assert!(!parked_view.background[0].opens_terminal);
        let mut unknown = on(Computer::Windows);
        unknown.background[0].can_resume = false;
        unknown.background[0].end_action = None;
        mark_parked(
            &mut unknown,
            &Err(crate::parked::ParkedError::Unreadable("x".to_owned())),
        );
        assert!(!unknown.background[0].opens_terminal);
        assert_eq!(unknown.problem.as_deref(), Some(super::PARKED_UNKNOWN));
    }

    #[test]
    fn only_a_live_session_open_in_a_terminal_on_windows_goes_to_its_terminal() {
        let on = |computer: Computer, pid: Option<i64>| {
            view(&SessionList {
                computer,
                sessions: vec![
                    session(Kind::Background, Some(State::Working), Some(1)),
                    session(Kind::Interactive, Some(State::Working), pid),
                ],
                problem: None,
            })
        };
        let windows = on(Computer::Windows, Some(2));
        assert!(windows.in_terminal[0].goes_to_terminal);
        assert!(!windows.background[0].goes_to_terminal);
        assert!(!on(Computer::Mac, Some(2)).in_terminal[0].goes_to_terminal);
        assert!(!on(Computer::Windows, None).in_terminal[0].goes_to_terminal);
    }

    fn seats(json: &str) -> crate::seats::ChannelSeats {
        crate::seats::ChannelSeats::parse(&crate::command::CommandResult::success(format!(
            r#"{{"version":1,"seats":[{json}]}}"#
        )))
        .unwrap()
    }

    fn named(name: &str, id: &str, pid: Option<i64>, state: State) -> Session {
        let mut one = session(Kind::Background, Some(state), pid);
        one.name = Some(name.to_owned());
        one.session_id = Some(id.to_owned());
        one.short_id = None;
        one
    }

    #[test]
    fn each_session_shows_its_channels_seat_by_pid_or_by_session() {
        let list = SessionList {
            computer: Computer::Windows,
            sessions: vec![
                named("app-one", "sess-a", Some(295), State::Working),
                named("app-two", "sess-b", None, State::Blocked),
                named("side-project-exp", "sess-c", Some(9), State::Working),
            ],
            problem: None,
        };
        let shown = view_with(
            &list,
            Some(&seats(
                r#"{"channel":"app","handle":"wren","folder":"","pid":295,"session":"other","running":true,"role":"builder","state":"working","task":{"id":"T7","title":"Ship the list"}},
                {"channel":"app","handle":"owl","folder":"","pid":297,"session":"sess-b","running":true,"role":"reviewer","state":"waiting","task":{"id":"T9","title":"Pick a name"},"gate":{"kind":"decision","ask":31}}"#,
            )),
        );
        let by_name = |name: &str| {
            shown
                .background
                .iter()
                .find(|line| line.label == name)
                .unwrap()
        };
        let wren = by_name("app-one");
        assert_eq!(wren.role, Some(AgentRole::Builder));
        assert_eq!(
            wren.seat,
            Some(SeatLine {
                handle: "wren".to_owned(),
                channel: "app".to_owned(),
                task: Some(SeatTask {
                    id: "T7".to_owned(),
                    title: "Ship the list".to_owned()
                }),
                needs_person: false,
                waiting: None,
            })
        );
        let owl = by_name("app-two");
        assert_eq!(owl.role, Some(AgentRole::Reviewer));
        let owl = owl.seat.as_ref().unwrap();
        assert!(owl.needs_person);
        assert_eq!(
            owl.waiting.as_deref(),
            Some("Espera uma resposta sua no canal app (pergunta #31).")
        );
        let alone = by_name("side-project-exp");
        assert_eq!(alone.seat, None);
        assert_eq!(alone.role, None);
        assert!(
            view(&list)
                .background
                .iter()
                .all(|line| line.seat.is_none())
        );
    }

    #[test]
    fn a_seat_that_left_only_follows_a_session_still_alive() {
        let list = SessionList {
            computer: Computer::Windows,
            sessions: vec![
                named("gone", "sess-d", None, State::Done),
                named("alive", "sess-e", Some(40), State::Working),
            ],
            problem: None,
        };
        let shown = view_with(
            &list,
            Some(&seats(
                r#"{"channel":"app","handle":"heron","folder":"","session":"sess-d","running":false},
                {"channel":"app","handle":"kite3","folder":"","session":"sess-e","running":false}"#,
            )),
        );
        let handles: Vec<(&str, Option<&str>)> = shown
            .background
            .iter()
            .map(|line| {
                (
                    line.label.as_str(),
                    line.seat.as_ref().map(|seat| seat.handle.as_str()),
                )
            })
            .collect();
        assert_eq!(handles, [("gone", None), ("alive", Some("kite3"))]);
    }

    #[test]
    fn the_role_comes_from_the_seat_then_the_handle_then_the_name() {
        let seat = |role: Option<&str>, handle: &str| crate::seats::ChannelSeat {
            channel: "app".to_owned(),
            handle: handle.to_owned(),
            folder: String::new(),
            pid: None,
            session: None,
            running: true,
            role: role.map(str::to_owned),
            state: None,
            task: None,
            gate: None,
            link: None,
            stale: false,
        };
        assert_eq!(
            role_of(Some(&seat(Some("bug-hunter"), "b1")), Some("rev")),
            Some(AgentRole::BugHunter)
        );
        assert_eq!(
            role_of(Some(&seat(None, "rev")), Some("b1")),
            Some(AgentRole::Reviewer)
        );
        assert_eq!(
            role_of(Some(&seat(None, "wren")), Some("b1")),
            Some(AgentRole::Builder)
        );
        assert_eq!(role_of(None, Some("rev2")), Some(AgentRole::Reviewer));
        assert_eq!(role_of(None, Some("side-project")), None);
    }
}
