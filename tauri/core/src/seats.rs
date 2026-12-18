use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Deserializer, Serialize};

use crate::command::{CommandRequest, CommandResult, CommandRunner};
use crate::computer::Computer;
use crate::roles::AgentRole;
use crate::sessions::Session;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SeatState {
    Working,
    Waiting,
    Idle,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeatTask {
    pub id: String,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeatGate {
    pub kind: String,
    #[serde(default)]
    pub ask: Option<i64>,
    #[serde(default)]
    pub by: Option<String>,
    #[serde(default)]
    pub text: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelSeat {
    pub channel: String,
    pub handle: String,
    #[serde(default, deserialize_with = "null_is_default")]
    pub folder: String,
    #[serde(default)]
    pub pid: Option<i64>,
    #[serde(default)]
    pub session: Option<String>,
    #[serde(default, deserialize_with = "null_is_default")]
    pub running: bool,
    #[serde(default)]
    pub role: Option<String>,
    #[serde(default, deserialize_with = "known_state")]
    pub state: Option<SeatState>,
    #[serde(default)]
    pub task: Option<SeatTask>,
    #[serde(default)]
    pub gate: Option<SeatGate>,
    #[serde(default)]
    pub link: Option<String>,
    #[serde(default, deserialize_with = "null_is_default")]
    pub stale: bool,
}

fn null_is_default<'de, D: Deserializer<'de>, T: Default + Deserialize<'de>>(
    deserializer: D,
) -> Result<T, D::Error> {
    Ok(Option::<T>::deserialize(deserializer)?.unwrap_or_default())
}

fn known_state<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<SeatState>, D::Error> {
    let raw = Option::<String>::deserialize(deserializer)?;
    Ok(match raw.as_deref() {
        Some("working") => Some(SeatState::Working),
        Some("waiting") => Some(SeatState::Waiting),
        Some("idle") => Some(SeatState::Idle),
        _ => None,
    })
}

impl ChannelSeat {
    pub fn needs_person(&self) -> bool {
        self.state == Some(SeatState::Waiting)
            && self
                .gate
                .as_ref()
                .is_some_and(|gate| gate.kind == "decision")
    }

    pub fn opens(&self) -> Option<ChannelsLink> {
        self.link.as_deref().and_then(ChannelsLink::parse)
    }

    fn question(&self) -> String {
        self.gate
            .as_ref()
            .and_then(|gate| gate.ask)
            .map(|ask| format!(" (pergunta #{ask})"))
            .unwrap_or_default()
    }

    pub fn waiting_hint(&self) -> String {
        format!(
            "Espera uma resposta sua no canal {}{}.",
            self.channel,
            self.question()
        )
    }

    pub fn needs_person_hint(&self) -> String {
        let question = self.question();
        let opening = self.opens().map_or_else(
            || "o Channels".to_owned(),
            |link| format!("{} no Channels", link.what()),
        );
        format!(
            "Espera uma resposta sua no canal {}{question}. Clique pra abrir {opening}.",
            self.channel
        )
    }

    pub fn agent_role(&self) -> Option<AgentRole> {
        self.role.as_deref().and_then(AgentRole::from_key)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "lowercase")]
pub enum LinkTarget {
    Ask(u64),
    Task(String),
    Channel,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ChannelsLink {
    pub url: String,
    pub target: LinkTarget,
}

impl ChannelsLink {
    pub fn parse(text: &str) -> Option<Self> {
        let rest = text.strip_prefix("kiwi://open/")?;
        let (tag, query) = rest.split_at_checked(32)?;
        if !tag
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return None;
        }
        let target = if query.is_empty() {
            LinkTarget::Channel
        } else if let Some(ask) = query.strip_prefix("?ask=") {
            LinkTarget::Ask(positive(ask)?)
        } else {
            let task = query.strip_prefix("?task=T")?;
            positive(task)?;
            LinkTarget::Task(format!("T{task}"))
        };
        Some(Self {
            url: text.to_owned(),
            target,
        })
    }

    pub fn what(&self) -> String {
        match &self.target {
            LinkTarget::Ask(number) => format!("a pergunta #{number}"),
            LinkTarget::Task(id) => format!("a tarefa {id}"),
            LinkTarget::Channel => "o canal".to_owned(),
        }
    }

    pub fn says(&self) -> String {
        format!("Abrir {} no Channels", self.what())
    }
}

fn positive(digits: &str) -> Option<u64> {
    let first = digits.bytes().next()?;
    if !(b'1'..=b'9').contains(&first)
        || digits.len() > 15
        || !digits.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    digits.parse().ok()
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct ChannelSeats {
    pub seats: Vec<ChannelSeat>,
}

#[derive(Deserialize)]
struct SeatsFile {
    version: u32,
    seats: Vec<ChannelSeat>,
}

pub const SEATS_VERSION: u32 = 1;
pub const SEATS_ARGUMENTS: [&str; 4] = ["seat", "list", "--all", "--json"];

impl ChannelSeats {
    pub fn parse(result: &CommandResult) -> Option<Self> {
        if !result.succeeded() {
            return None;
        }
        let file: SeatsFile = serde_json::from_str(&result.stdout).ok()?;
        (file.version == SEATS_VERSION).then_some(Self { seats: file.seats })
    }

    pub fn live(&self, sessions: &[Session]) -> Self {
        let alive: HashSet<&str> = sessions
            .iter()
            .filter(|session| session.is_alive())
            .filter_map(|session| session.session_id.as_deref())
            .filter(|id| !id.is_empty())
            .collect();
        Self {
            seats: self
                .seats
                .iter()
                .filter(|seat| {
                    seat.running || seat.session.as_deref().is_some_and(|id| alive.contains(id))
                })
                .cloned()
                .collect(),
        }
    }

    pub fn seat_of(&self, pid: Option<i64>, session_id: Option<&str>) -> Option<&ChannelSeat> {
        if let Some(pid) = pid
            && let Some(seat) = self
                .seats
                .iter()
                .find(|seat| seat.running && seat.pid == Some(pid))
        {
            return Some(seat);
        }
        let id = session_id.filter(|id| !id.is_empty())?;
        self.seats
            .iter()
            .find(|seat| seat.session.as_deref() == Some(id))
    }

    pub fn seat_of_session(&self, session: &Session) -> Option<&ChannelSeat> {
        self.seat_of(session.pid, session.session_id.as_deref())
    }
}

pub fn kiwi_candidates(computer: Computer, home: Option<&Path>) -> Vec<PathBuf> {
    match computer {
        Computer::Mac => home
            .map(|home| home.join(".kiwi/bin/kiwi"))
            .into_iter()
            .chain([
                PathBuf::from("/opt/homebrew/bin/kiwi"),
                PathBuf::from("/usr/local/bin/kiwi"),
            ])
            .collect(),
        Computer::Windows => home
            .map(|home| home.join(".kiwi").join("bin").join("kiwi.exe"))
            .into_iter()
            .collect(),
    }
}

pub fn find_kiwi(computer: Computer) -> Option<String> {
    let home = crate::claude::home_folder(computer).map(PathBuf::from);
    kiwi_candidates(computer, home.as_deref())
        .into_iter()
        .find(|path| path.is_file())
        .map(|path| path.to_string_lossy().into_owned())
}

pub async fn read_seats(
    runner: &dyn CommandRunner,
    kiwi: Option<&str>,
    timeout: Duration,
) -> Option<ChannelSeats> {
    let kiwi = kiwi?;
    let result = runner
        .run(
            CommandRequest::new(kiwi, SEATS_ARGUMENTS, timeout)
                .dying_with_the_bridge()
                .as_routine(),
        )
        .await;
    ChannelSeats::parse(&result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::FakeRunner;
    use crate::sessions::{Kind, State, Status};

    const SEATS_OUTPUT: &str = r#"{"version":1,"seats":[
     {"channel":"app","handle":"wren","folder":"/home/dev/code/app","harness":"claude","model":"claude-opus-5-5","pid":295,"session":"sess-a","running":true,"role":"builder","state":"working","task":{"id":"T7","title":"Ship the list"},"gate":null,"stale":false},
     {"channel":"app","handle":"owl","folder":"/home/dev/code/app","harness":"claude","model":null,"pid":297,"session":"sess-b","running":true,"role":"reviewer","state":"waiting","task":{"id":"T9","title":"Pick a name"},"gate":{"kind":"decision","ask":31,"by":"owner","text":"a decision from owner (#31)"},"stale":false},
     {"channel":"site","handle":"finch","folder":"/home/dev/code/side-project","harness":"claude","model":null,"pid":301,"session":"sess-c","running":true,"role":"bug-hunter","state":"idle","task":null,"gate":null,"stale":false},
     {"channel":"site","handle":"heron","folder":"/home/dev/code/side-project","harness":"codex","model":null,"pid":null,"session":null,"running":false,"role":null,"state":null,"task":null,"gate":null,"stale":false}
    ]}"#;
    const TAG: &str = "0a1b2c3d4e5f60718293a4b5c6d7e8f9";

    fn seats(stdout: &str) -> ChannelSeats {
        ChannelSeats::parse(&CommandResult::success(stdout)).unwrap()
    }

    fn seat(channel: &str, gate: Option<SeatGate>, link: Option<String>) -> ChannelSeat {
        ChannelSeat {
            channel: channel.to_owned(),
            handle: "owl".to_owned(),
            folder: String::new(),
            pid: None,
            session: None,
            running: true,
            role: None,
            state: Some(SeatState::Waiting),
            task: None,
            gate,
            link,
            stale: false,
        }
    }

    fn decision(ask: Option<i64>) -> Option<SeatGate> {
        Some(SeatGate {
            kind: "decision".to_owned(),
            ask,
            by: Some("owner".to_owned()),
            text: None,
        })
    }

    fn session(id: &str, pid: Option<i64>) -> Session {
        Session {
            short_id: Some(id.chars().take(8).collect()),
            session_id: Some(id.to_owned()),
            name: Some("app".to_owned()),
            cwd: "/home/dev/code/app".to_owned(),
            kind: Kind::Background,
            state: Some(if pid.is_some() {
                State::Working
            } else {
                State::Done
            }),
            pid,
            status: pid.map(|_| Status::Idle),
            waiting_for: None,
            started_at_ms: 0.0,
        }
    }

    #[test]
    fn reads_what_the_command_prints() {
        let all = seats(SEATS_OUTPUT);
        let handles: Vec<&str> = all.seats.iter().map(|s| s.handle.as_str()).collect();
        assert_eq!(handles, ["wren", "owl", "finch", "heron"]);
        assert!(!all.seats[3].running);
        let wren = &all.seats[0];
        assert_eq!(wren.folder, "/home/dev/code/app");
        assert_eq!(wren.pid, Some(295));
        assert_eq!(wren.session.as_deref(), Some("sess-a"));
        assert_eq!(wren.state, Some(SeatState::Working));
        assert_eq!(
            wren.task,
            Some(SeatTask {
                id: "T7".to_owned(),
                title: "Ship the list".to_owned()
            })
        );
        assert_eq!(wren.agent_role(), Some(AgentRole::Builder));
        assert!(!wren.needs_person());
        assert_eq!(all.seats[2].agent_role(), Some(AgentRole::BugHunter));
        assert_eq!(all.seats[2].state, Some(SeatState::Idle));
    }

    #[test]
    fn waiting_on_a_person_needs_you() {
        let owl = &seats(SEATS_OUTPUT).seats[1];
        assert!(owl.needs_person());
        assert_eq!(owl.gate.as_ref().and_then(|g| g.ask), Some(31));
        assert_eq!(owl.task.as_ref().map(|t| t.id.as_str()), Some("T9"));
    }

    #[test]
    fn a_seat_with_a_link_opens_its_ask_or_its_task() {
        let out = format!(
            r#"{{"version":1,"seats":[{{"channel":"app","handle":"wren","pid":1,"running":true,"state":"working","link":"kiwi://open/{TAG}?task=T7"}},{{"channel":"app","handle":"owl","pid":2,"running":true,"state":"waiting","gate":{{"kind":"decision","ask":31,"by":"owner"}},"link":"kiwi://open/{TAG}?ask=31"}},{{"channel":"app","handle":"finch","pid":3,"running":true,"state":"idle","link":null}}]}}"#
        );
        let all = seats(&out).seats;
        let task = all[0].opens().unwrap();
        assert_eq!(task.target, LinkTarget::Task("T7".to_owned()));
        assert_eq!(task.url, format!("kiwi://open/{TAG}?task=T7"));
        assert_eq!(task.says(), "Abrir a tarefa T7 no Channels");
        let ask = all[1].opens().unwrap();
        assert_eq!(ask.target, LinkTarget::Ask(31));
        assert_eq!(ask.says(), "Abrir a pergunta #31 no Channels");
        assert_eq!(all[2].link, None);
        assert_eq!(all[2].opens(), None);
        assert_eq!(
            ChannelsLink::parse(&format!("kiwi://open/{TAG}")).map(|l| l.target),
            Some(LinkTarget::Channel)
        );
    }

    #[test]
    fn the_hint_of_a_seat_that_needs_you_says_what_its_link_opens() {
        let on_task = seat(
            "app",
            decision(None),
            Some(format!("kiwi://open/{TAG}?task=T7")),
        );
        let on_channel = seat("app", decision(None), Some(format!("kiwi://open/{TAG}")));
        let on_ask = seat(
            "app",
            decision(Some(31)),
            Some(format!("kiwi://open/{TAG}?ask=31")),
        );
        let no_link = seat("app", decision(Some(31)), None);
        assert!(on_task.needs_person());
        assert_eq!(
            on_task.needs_person_hint(),
            "Espera uma resposta sua no canal app. Clique pra abrir a tarefa T7 no Channels."
        );
        assert_eq!(
            on_channel.needs_person_hint(),
            "Espera uma resposta sua no canal app. Clique pra abrir o canal no Channels."
        );
        assert_eq!(
            on_ask.needs_person_hint(),
            "Espera uma resposta sua no canal app (pergunta #31). Clique pra abrir a pergunta #31 no Channels."
        );
        assert_eq!(
            no_link.needs_person_hint(),
            "Espera uma resposta sua no canal app (pergunta #31). Clique pra abrir o Channels."
        );
    }

    #[test]
    fn a_kiwi_without_the_link_opens_nothing() {
        assert!(
            seats(SEATS_OUTPUT)
                .seats
                .iter()
                .all(|s| s.link.is_none() && s.opens().is_none())
        );
    }

    #[test]
    fn a_link_that_is_not_exactly_an_open_link_is_refused() {
        for text in [
            "https://example.com/open/0a1b2c3d4e5f60718293a4b5c6d7e8f9?ask=31",
            "kiwi://join/mc2-4u2dwIeijB9T9jh4JERA4Q-62qozsSxRQzg3q6a",
            "kiwi://open/mc2-4u2dwIeijB9T9jh4JERA4Q-62qozsSxRQzg3q6a?ask=31",
            "kiwi://open/0A1B2C3D4E5F60718293A4B5C6D7E8F9?ask=31",
            "kiwi://open/0a1b2c3d4e5f60718293a4b5c6d7e8f?ask=31",
            "kiwi://open/0a1b2c3d4e5f60718293a4b5c6d7e8f9?ask=0",
            "kiwi://open/0a1b2c3d4e5f60718293a4b5c6d7e8f9?ask=31&task=T7",
            "kiwi://open/0a1b2c3d4e5f60718293a4b5c6d7e8f9?task=7",
            "kiwi://open/0a1b2c3d4e5f60718293a4b5c6d7e8f9?ask=31#x",
            "kiwi://open/0a1b2c3d4e5f60718293a4b5c6d7e8f9/../x",
            "kiwi://open/0a1b2c3d4e5f60718293a4b5c6d7e8f9?ask=31 ; open /Applications",
            "kiwi://open/0a1b2c3d4e5f60718293a4b5c6d7e8f9?ask=1234567890123456",
            "kiwi://open/0a1b2c3d4e5f60718293a4b5c6d7e8f9?task=T",
            "file:///etc/hosts",
            "",
        ] {
            assert_eq!(ChannelsLink::parse(text), None, "{text}");
            let out = format!(
                r#"{{"version":1,"seats":[{{"channel":"app","handle":"wren","pid":1,"running":true,"link":{}}}]}}"#,
                serde_json::to_string(text).unwrap()
            );
            let parsed = seats(&out);
            assert_eq!(parsed.seats[0].link.as_deref(), Some(text));
            assert_eq!(parsed.seats[0].opens(), None);
        }
        assert!(ChannelsLink::parse(&format!("kiwi://open/{TAG}?ask=123456789012345")).is_some());
    }

    #[test]
    fn a_null_where_swift_takes_the_default_keeps_the_list() {
        let out = r#"{"version":1,"seats":[{"channel":"app","handle":"wren","folder":null,"pid":1,"running":null,"stale":null,"state":"waiting","gate":{"kind":"decision","ask":-3}},{"channel":"app","handle":"owl","pid":2,"running":true}]}"#;
        let all = seats(out);
        assert_eq!(all.seats.len(), 2);
        let wren = &all.seats[0];
        assert_eq!(wren.folder, "");
        assert!(!wren.running);
        assert!(!wren.stale);
        assert_eq!(wren.gate.as_ref().and_then(|g| g.ask), Some(-3));
        assert!(wren.needs_person());
        assert!(all.seats[1].running);
    }

    #[test]
    fn waiting_on_something_else_does_not() {
        let out = r#"{"version":1,"seats":[{"channel":"app","handle":"wren","folder":"/home/dev/code/app","pid":1,"session":"s","running":true,"role":"builder","state":"waiting","task":{"id":"T7","title":"Ship"},"gate":{"kind":"check","step":"gate ci","left":120,"text":"a run, step gate ci (2m left)"},"stale":false}]}"#;
        let wren = &seats(out).seats[0];
        assert_eq!(wren.state, Some(SeatState::Waiting));
        assert!(!wren.needs_person());
    }

    #[test]
    fn a_stale_seat_or_a_state_it_does_not_know_has_no_state() {
        let out = r#"{"version":1,"seats":[{"channel":"app","handle":"wren","folder":"/home/dev/code/app","pid":1,"session":"s","running":true,"role":null,"state":null,"task":null,"gate":null,"stale":true},{"channel":"app","handle":"owl","folder":"/home/dev/code/app","pid":2,"session":"t","running":true,"role":"scribe","state":"dreaming","task":null,"gate":null,"stale":false}]}"#;
        let all = seats(out);
        assert!(all.seats[0].stale);
        assert_eq!(all.seats[0].state, None);
        assert_eq!(all.seats[1].state, None);
        assert_eq!(all.seats[1].agent_role(), None);
    }

    #[test]
    fn anything_else_is_no_channels() {
        let timed_out = CommandResult {
            timed_out: true,
            ..CommandResult::success(SEATS_OUTPUT)
        };
        let failed_with_output = CommandResult {
            stdout: SEATS_OUTPUT.to_owned(),
            ..CommandResult::failure(1, "kiwi: unknown command")
        };
        for result in [
            CommandResult::success(r#"{"version":2,"seats":[]}"#),
            CommandResult::success("usage: kiwi seat hold | bind"),
            CommandResult::success(""),
            failed_with_output,
            CommandResult::failure(127, "bash: kiwi: command not found"),
            timed_out,
            CommandResult::failure(
                255,
                "ssh: connect to host win port 2222: Connection refused",
            ),
        ] {
            assert_eq!(ChannelSeats::parse(&result), None, "{result:?}");
        }
    }

    #[test]
    fn an_agent_is_its_process_or_else_its_session() {
        let all = seats(SEATS_OUTPUT);
        let handle = |pid: i64, session: &str| {
            all.seat_of(Some(pid), Some(session))
                .map(|s| s.handle.clone())
        };
        assert_eq!(handle(297, ""), Some("owl".to_owned()));
        assert_eq!(handle(9999, "sess-c"), Some("finch".to_owned()));
        assert_eq!(handle(295, "sess-c"), Some("wren".to_owned()));
        assert_eq!(handle(9999, ""), None);
        assert_eq!(handle(9999, "other"), None);
    }

    const KITE: &str = "aaaa1111-1111-4222-8333-444455556666";
    const NAP: &str = "bbbb2222-1111-4222-8333-444455556666";

    fn live_case() -> (ChannelSeats, Vec<Session>) {
        let out = format!(
            r#"{{"version":1,"seats":[{{"channel":"app","handle":"old","pid":4242,"session":"cccc3333-1111-4222-8333-444455556666","running":false}},{{"channel":"app","handle":"wren","pid":295,"session":"sess-a","running":true}},{{"channel":"app","handle":"kite","pid":4242,"session":"{KITE}","running":false}},{{"channel":"app","handle":"nap","pid":77,"session":"{NAP}","running":false}}]}}"#
        );
        (
            seats(&out),
            vec![session(KITE, Some(4242)), session(NAP, None)],
        )
    }

    #[test]
    fn a_seat_is_live_when_kiwi_says_so_or_when_its_session_is_alive() {
        let (all, sessions) = live_case();
        let live = all.live(&sessions);
        let handles: Vec<&str> = live.seats.iter().map(|s| s.handle.as_str()).collect();
        assert_eq!(handles, ["wren", "kite"]);
    }

    #[test]
    fn the_same_process_id_is_not_enough_for_a_seat_kiwi_calls_stopped() {
        let (all, sessions) = live_case();
        assert_eq!(
            all.seat_of_session(&sessions[0]).map(|s| s.handle.as_str()),
            Some("kite")
        );
        assert_eq!(all.seat_of(Some(4242), None), None);
        assert_eq!(
            all.seat_of(Some(295), None).map(|s| s.handle.as_str()),
            Some("wren")
        );
    }

    #[test]
    fn kiwi_is_looked_for_where_it_installs() {
        let home = Path::new("/Users/dev");
        assert_eq!(
            kiwi_candidates(Computer::Mac, Some(home)),
            [
                PathBuf::from("/Users/dev/.kiwi/bin/kiwi"),
                PathBuf::from("/opt/homebrew/bin/kiwi"),
                PathBuf::from("/usr/local/bin/kiwi"),
            ]
        );
        assert_eq!(
            kiwi_candidates(Computer::Windows, Some(Path::new("C:\\Users\\dev"))),
            [Path::new("C:\\Users\\dev")
                .join(".kiwi")
                .join("bin")
                .join("kiwi.exe")]
        );
        assert!(kiwi_candidates(Computer::Windows, None).is_empty());
    }

    #[tokio::test]
    async fn this_computer_asks_its_own_kiwi() {
        let runner = FakeRunner::in_order([CommandResult::success(SEATS_OUTPUT)]);
        let read = read_seats(&runner, Some("/x/kiwi"), Duration::from_secs(8)).await;
        assert_eq!(read.map(|s| s.seats.len()), Some(4));
        let calls = runner.calls();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].executable, "/x/kiwi");
        assert_eq!(calls[0].arguments, SEATS_ARGUMENTS);
    }

    #[tokio::test]
    async fn without_kiwi_nothing_runs() {
        let runner = FakeRunner::in_order([]);
        assert_eq!(
            read_seats(&runner, None, Duration::from_secs(8)).await,
            None
        );
        assert!(runner.calls().is_empty());
    }
}
