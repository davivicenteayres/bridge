use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use serde::Deserialize;
use serde::de::DeserializeOwned;
use tokio::sync::Semaphore;

use super::{
    BUILD_GONE, BuildLine, LINK_LOST, Link, MAC_TICK, MacAgent, MacAsk, MacBuild, MacBuilds,
    MacCardAgent, MacFuture, MacLink, MacPreset, MacPresets, MacProblem, MacReading, MacSeat,
    MacSeats, MacSessions, MacSettings, MacSource, MacStatus, MacStuck, MacStuckCrossing, MacWatch,
    Moment, Mood, NO_ANSWER, NO_ANSWER_YET, ProjectFolder, STUCK_NOTE, StuckCard, WindowsHello,
    ago, read_over_elo,
};
use crate::agents::Shown;
use crate::elo::{Command, EloError, Failure};
use crate::roles::AgentRole;
use crate::stamp::Stamp;

const STATUS: &str = r#"{"availableBytes":8589934592,"bridge":"0.1.0","externalDisplay":false,"lidOpen":true,"memoryTotalBytes":17179869184,"memoryUsedBytes":8589934592,"onPower":true}"#;

const SESSIONS: &str = r#"{"sessions":[
{"folder":"side-project","kind":"background","name":"side-project-b1","session":"aa11bb22-0000-4000-8000-00000000b001","shortID":"aa11bb22","startedAt":"2026-12-17T10:00:00Z","state":"working"},
{"folder":"side-project","kind":"background","name":"side-project-b2","session":"cc33dd44-0000-4000-8000-00000000b002","shortID":"cc33dd44","startedAt":"2026-12-17T11:00:00Z","state":"waiting"},
{"folder":"web-server","kind":"background","name":"web-server-rev","session":"ee55ff66-0000-4000-8000-00000000b003","shortID":"ee55ff66","startedAt":"2026-12-17T09:00:00Z","state":"asleep"},
{"folder":"web-server","kind":"terminal","name":"web-server-exp","session":"0b1c2d3e-0000-4000-8000-00000000e004","startedAt":"2026-12-17T12:00:00Z","state":"waiting"},
{"folder":"dev","kind":"other","session":"99999999-0000-4000-8000-000000000009","startedAt":"2026-12-17T08:00:00Z","state":"working"}
]}"#;

const SEATS: &str = r#"{"channels":true,"seats":[
{"channel":"side-project","handle":"b1","needsPerson":false,"role":"builder","running":true,"session":"aa11bb22-0000-4000-8000-00000000b001","state":"working","task":{"id":"T7","title":"Busca nas notas"}},
{"channel":"side-project","handle":"b2","needsPerson":true,"running":true,"session":"cc33dd44-0000-4000-8000-00000000b002","state":"waiting"}
]}"#;

fn reading() -> MacReading {
    MacReading {
        status: serde_json::from_str::<MacStatus>(STATUS).expect("the status reads"),
        sessions: serde_json::from_str::<MacSessions>(SESSIONS).expect("the sessions read"),
        seats: serde_json::from_str::<MacSeats>(SEATS).expect("the seats read"),
        settings: None,
        builds: None,
        presets: None,
        stuck: None,
        computer: None,
    }
}

struct QueuedMac(Mutex<VecDeque<Result<MacReading, MacProblem>>>);

impl QueuedMac {
    fn new(answers: impl IntoIterator<Item = Result<MacReading, MacProblem>>) -> Self {
        Self(Mutex::new(answers.into_iter().collect()))
    }
}

impl MacSource for QueuedMac {
    fn read(&self) -> MacFuture<'_> {
        let next = self
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .pop_front()
            .unwrap_or(Err(MacProblem::NotLinked));
        Box::pin(std::future::ready(next))
    }
}

fn clock() -> impl Fn(u64) -> Moment {
    let start = Moment::now();
    move |seconds| Moment {
        steady: start.steady + Duration::from_secs(seconds),
        wall: Stamp::from_unix(start.wall.unix() + i64::try_from(seconds).unwrap_or(i64::MAX)),
    }
}

async fn watching(
    answers: impl IntoIterator<Item = Result<MacReading, MacProblem>>,
) -> (MacWatch, impl Fn(u64) -> Moment) {
    let watch = MacWatch::default();
    let at = clock();
    watch.refresh(&QueuedMac::new(answers), at(0)).await;
    (watch, at)
}

#[test]
fn what_the_mac_writes_is_read_field_by_field() {
    let read = reading();
    assert_eq!(read.status.on_power, Some(true));
    assert_eq!(read.status.lid_open, Some(true));
    assert_eq!(read.status.memory_total_bytes, 17_179_869_184);
    let first = &read.sessions.sessions[0];
    assert_eq!(first.short_id.as_deref(), Some("aa11bb22"));
    assert_eq!(
        first.started_at,
        Stamp::parse("2026-12-17T10:00:00Z").expect("iso")
    );
    assert_eq!(read.sessions.sessions[3].short_id, None);
    assert!(read.seats.channels);
    assert_eq!(
        read.seats.seats[0]
            .task
            .as_ref()
            .map(|task| task.title.as_str()),
        Some("Busca nas notas")
    );
    assert_eq!(read.seats.seats[1].role, None);
}

#[test]
fn before_any_reading_the_mac_card_says_the_bridges_are_not_linked() {
    let view = MacWatch::default().view(Moment::now());
    assert_eq!(view.link, Link::NotLinked);
    assert_eq!(view.seen, None);
    assert_eq!(view.status, None);
    assert!(view.background.is_empty() && view.in_terminal.is_empty() && view.agents.is_empty());
}

#[tokio::test]
async fn a_fresh_reading_shows_the_mac_sessions_without_any_button() {
    let (watch, at) = watching([Ok(reading())]).await;
    let view = watch.view(at(2));
    assert_eq!(view.link, Link::Live);
    assert_eq!(view.seen, None);
    assert_eq!(watch.view(at(14)), view);
    assert_eq!(
        view.status.as_ref().and_then(|status| status.on_power),
        Some(true)
    );
    let labels: Vec<&str> = view
        .background
        .iter()
        .map(|line| line.label.as_str())
        .collect();
    assert_eq!(
        labels,
        ["side-project-b2", "side-project-b1", "web-server-rev"]
    );
    let shown: Vec<Shown> = view.background.iter().map(|line| line.shown).collect();
    assert_eq!(shown, [Shown::Waiting, Shown::Working, Shown::Asleep]);
    assert_eq!(view.in_terminal.len(), 1);
    assert!(view.in_terminal[0].in_terminal);
    assert_eq!(view.in_terminal[0].folder_name, "web-server");
    for line in view.background.iter().chain(&view.in_terminal) {
        assert!(!line.can_resume, "{}", line.label);
        assert_eq!(line.end_action, None, "{}", line.label);
        assert_eq!(line.attach_command, None, "{}", line.label);
    }
}

#[tokio::test]
async fn the_ponte_shows_who_each_running_agent_is_on_the_channels() {
    let (watch, at) = watching([Ok(reading())]).await;
    assert_eq!(
        watch.view(at(0)).agents,
        [
            MacAgent {
                session: Some("cc33dd44-0000-4000-8000-00000000b002".to_owned()),
                name: "@b2".to_owned(),
                role: Some(AgentRole::Builder),
                project: "side-project".to_owned(),
                task: None,
                mood: Mood::NeedsYou,
            },
            MacAgent {
                session: Some("aa11bb22-0000-4000-8000-00000000b001".to_owned()),
                name: "@b1".to_owned(),
                role: Some(AgentRole::Builder),
                project: "side-project".to_owned(),
                task: Some("Busca nas notas".to_owned()),
                mood: Mood::Working,
            },
        ]
    );
}

#[tokio::test]
async fn an_old_reading_says_how_old_it_is_and_never_passes_for_live() {
    let (watch, at) = watching([Ok(reading())]).await;
    assert_eq!(watch.view(at(45)).link, Link::Live);
    let old = watch.view(at(46));
    assert_eq!(old.link, Link::Stale);
    assert_eq!(old.seen.as_deref(), Some("há 46 s"));
    assert_eq!(watch.view(at(180)).seen.as_deref(), Some("há 3 min"));
}

#[tokio::test]
async fn a_clock_that_goes_back_never_turns_an_old_reading_live() {
    let watch = MacWatch::default();
    let at = clock();
    watch
        .refresh(&QueuedMac::new([Ok(reading())]), at(60))
        .await;
    assert_eq!(watch.view(at(0)).link, Link::Stale);
    assert_eq!(watch.view(at(61)).link, Link::Live);
}

#[tokio::test]
async fn when_the_link_drops_the_last_reading_stays_marked_old_with_the_reason() {
    let watch = MacWatch::default();
    let at = clock();
    let mac = QueuedMac::new([
        Ok(reading()),
        Err(MacProblem::NotLinked),
        Err(MacProblem::Failed("O Mac não respondeu.".to_owned())),
        Ok(reading()),
    ]);
    watch.refresh(&mac, at(0)).await;
    watch.refresh(&mac, at(15)).await;
    let dropped = watch.view(at(16));
    assert_eq!(dropped.link, Link::Stale);
    assert_eq!(dropped.seen.as_deref(), Some("há 16 s"));
    assert_eq!(dropped.problem.as_deref(), Some(LINK_LOST));
    assert_eq!(dropped.background.len(), 3);

    watch.refresh(&mac, at(30)).await;
    assert_eq!(
        watch.view(at(31)).problem.as_deref(),
        Some("O Mac não respondeu.")
    );

    watch.refresh(&mac, at(45)).await;
    let back = watch.view(at(46));
    assert_eq!(back.link, Link::Live);
    assert_eq!(back.seen, None);
    assert_eq!(back.problem, None);
}

#[tokio::test]
async fn a_mac_that_never_answered_is_not_linked_and_says_why_when_it_knows() {
    let (unlinked, at) = watching([Err(MacProblem::NotLinked)]).await;
    assert_eq!(unlinked.view(at(0)).link, Link::NotLinked);
    assert_eq!(unlinked.view(at(0)).problem, None);
    let (failed, at) = watching([Err(MacProblem::Failed(
        "O Mac recusou a leitura.".to_owned(),
    ))])
    .await;
    assert_eq!(failed.view(at(0)).link, Link::NotLinked);
    assert_eq!(
        failed.view(at(0)).problem.as_deref(),
        Some("O Mac recusou a leitura.")
    );
}

#[tokio::test]
async fn a_linked_mac_that_never_answers_says_so_instead_of_asking_to_link_the_bridges() {
    let (quiet, at) = watching([Err(MacProblem::NoAnswer)]).await;
    let view = quiet.view(at(0));
    assert_eq!(view.link, Link::NotLinked);
    assert_eq!(view.problem.as_deref(), Some(NO_ANSWER_YET));
    assert!(!NO_ANSWER_YET.contains("quando as duas Bridges estiverem ligadas"));

    let watch = MacWatch::default();
    let at = clock();
    let mac = QueuedMac::new([Ok(reading()), Err(MacProblem::NoAnswer)]);
    watch.refresh(&mac, at(0)).await;
    watch.refresh(&mac, at(15)).await;
    let stopped = watch.view(at(16));
    assert_eq!(stopped.link, Link::Stale);
    assert_eq!(stopped.problem.as_deref(), Some(NO_ANSWER));
}

#[tokio::test]
async fn only_a_linked_mac_that_does_not_answer_is_marked_as_not_answering() {
    let (quiet, at) = watching([Err(MacProblem::NoAnswer)]).await;
    assert!(quiet.view(at(0)).no_answer);
    let (dropped, at) = watching([Err(MacProblem::NotLinked)]).await;
    assert!(!dropped.view(at(0)).no_answer);
    let (refused, at) = watching([Err(MacProblem::Failed(
        "O Mac recusou a leitura.".to_owned(),
    ))])
    .await;
    assert!(!refused.view(at(0)).no_answer);

    let watch = MacWatch::default();
    let at = clock();
    let mac = QueuedMac::new([Ok(reading()), Err(MacProblem::NoAnswer), Ok(reading())]);
    watch.refresh(&mac, at(0)).await;
    assert!(!watch.view(at(1)).no_answer);
    watch.refresh(&mac, at(15)).await;
    let stopped = watch.view(at(16));
    assert_eq!(stopped.link, Link::Stale);
    assert!(stopped.no_answer);
    watch.refresh(&mac, at(30)).await;
    assert!(!watch.view(at(31)).no_answer);
}

#[test]
fn a_read_that_times_out_is_a_mac_that_did_not_answer_not_a_dropped_link() {
    assert_eq!(super::problem_of(EloError::TimedOut), MacProblem::NoAnswer);
    assert_eq!(super::problem_of(EloError::Closed), MacProblem::NotLinked);
}

#[test]
fn the_age_reads_like_the_mac_ponte() {
    let cases = [
        (0, "agora"),
        (4, "agora"),
        (5, "há 5 s"),
        (59, "há 59 s"),
        (60, "há 1 min"),
        (3599, "há 59 min"),
        (3600, "há 1 h"),
        (5400, "há 1 h 30 min"),
        (90_000, "há 1 d 1 h"),
    ];
    for (seconds, text) in cases {
        assert_eq!(ago(seconds), text, "{seconds}");
    }
}

#[test]
fn the_session_problem_from_the_mac_reaches_the_card() {
    let mut read = reading();
    read.sessions.problem = Some("Não consegui listar os agentes.".to_owned());
    let view = super::view_of(&read, Link::Live, None, None, 0, Stamp::now());
    assert_eq!(
        view.problem.as_deref(),
        Some("Não consegui listar os agentes.")
    );
}

#[derive(Deserialize)]
struct Answer<T> {
    result: T,
}

fn result<T: DeserializeOwned>(line: &str) -> T {
    serde_json::from_str::<Answer<T>>(line)
        .expect("a response line from the Swift")
        .result
}

#[test]
fn the_swift_mac_sends_folder_names_and_never_a_path_of_the_mac() {
    let written = include_str!("swift-reads.jsonl");
    assert!(written.contains(r#""folder":"side-project""#));
    assert!(!written.contains("/Users"), "{written}");
    assert!(!written.contains(r#""folder":"/"#), "{written}");
}

#[tokio::test]
async fn the_lines_the_swift_mac_writes_are_read_as_they_are() {
    let lines: Vec<&str> = include_str!("swift-reads.jsonl").lines().collect();
    assert_eq!(lines.len(), 6);
    let builds = result::<MacBuilds>(lines[5]).builds;
    assert_eq!(builds.len(), 1);
    assert_eq!(builds[0].request, "req-1");
    assert_eq!(builds[0].repo, "side-project");
    assert_eq!(
        builds[0].until,
        Stamp::parse("2026-12-11T14:42:00Z").expect("a date")
    );
    let read = MacReading {
        status: result::<MacStatus>(lines[0]),
        sessions: result::<MacSessions>(lines[1]),
        seats: result::<MacSeats>(lines[2]),
        settings: Some(result::<MacSettings>(lines[3])),
        builds: Some(builds),
        presets: Some(result::<MacPresets>(lines[4]).presets),
        stuck: None,
        computer: None,
    };
    assert_eq!(read.status.memory_used_bytes, 6000);
    assert_eq!(read.status.park_wait_seconds, Some(180));
    assert_eq!(
        read.settings
            .as_ref()
            .and_then(|kept| kept.stay_here.clone()),
        Some(vec!["private-notes".to_owned(), "taxes".to_owned()])
    );
    assert_eq!(read.sessions.problem, None);
    let (watch, at) = watching([Ok(read)]).await;
    let view = watch.view(at(1));
    assert_eq!(view.link, Link::Live);
    assert_eq!(view.background.len(), 1);
    assert_eq!(view.in_terminal.len(), 1);
    assert_eq!(view.in_terminal[0].label, "0f0f0f0f");
    assert_eq!(
        view.agents,
        [MacAgent {
            session: Some("5af853de-38d0-483b-94c0-0f58eb87dc79".to_owned()),
            name: "@warm-koala".to_owned(),
            role: Some(AgentRole::Builder),
            project: "side-project".to_owned(),
            task: Some("Exportar em PDF".to_owned()),
            mood: Mood::NeedsYou,
        }]
    );
}

#[tokio::test]
async fn the_mac_card_shows_every_session_by_name_and_only_the_ones_on_the_ponte_come() {
    let (watch, at) = watching([Ok(reading())]).await;
    let card = watch.view(at(0)).card;
    let names: Vec<(&str, &str, bool, bool)> = card
        .iter()
        .map(|shown| {
            (
                shown.agent.name.as_str(),
                shown.under.as_str(),
                shown.comes,
                shown.in_terminal,
            )
        })
        .collect();
    assert_eq!(
        names,
        [
            ("@b2", "sem tarefa", true, false),
            ("@b1", "Busca nas notas", true, false),
            ("web-server-rev", "web-server", false, false),
            ("web-server-exp", "web-server", false, true),
        ]
    );
    assert_eq!(
        card[1],
        MacCardAgent {
            agent: MacAgent {
                session: Some("aa11bb22-0000-4000-8000-00000000b001".to_owned()),
                name: "@b1".to_owned(),
                role: Some(AgentRole::Builder),
                project: "side-project".to_owned(),
                task: Some("Busca nas notas".to_owned()),
                mood: Mood::Working,
            },
            under: "Busca nas notas".to_owned(),
            in_terminal: false,
            comes: true,
        }
    );
    let shown = serde_json::to_value(&card[3]).expect("the card agent serializes");
    assert_eq!(shown["name"], "web-server-exp");
    assert_eq!(shown["inTerminal"], true);
    assert_eq!(shown["comes"], false);
}

#[tokio::test]
async fn a_resting_seat_says_so_and_a_seat_without_a_state_shows_the_project() {
    let seats = r#"{"channels":true,"seats":[
{"channel":"side-project","handle":"b1","needsPerson":false,"running":true,"session":"aa11bb22-0000-4000-8000-00000000b001","state":"idle"},
{"channel":"side-project","handle":"b2","needsPerson":false,"running":true,"session":"cc33dd44-0000-4000-8000-00000000b002"}
]}"#;
    let read = MacReading {
        seats: serde_json::from_str::<MacSeats>(seats).expect("the seats read"),
        ..reading()
    };
    let (watch, at) = watching([Ok(read)]).await;
    let under: Vec<String> = watch
        .view(at(0))
        .card
        .into_iter()
        .map(|shown| shown.under)
        .collect();
    assert_eq!(
        under,
        ["side-project", "descansando", "web-server", "web-server"]
    );
}

#[test]
fn a_seat_that_comes_with_a_token_or_a_link_keeps_neither() {
    let line = r#"{"channel":"side-project","handle":"b1","link":"kiwi://open/0123456789abcdef0123456789abcdef?ask=57","needsPerson":false,"running":true,"token":"kst_0123456789abcdef0123456789"}"#;
    let seat: MacSeat = serde_json::from_str(line).expect("extra keys are ignored");
    let kept = format!("{seat:?}");
    assert!(!kept.contains("kst_"), "{kept}");
    assert!(!kept.contains("kiwi://"), "{kept}");
    assert_eq!(seat.handle, "b1");
}

#[tokio::test]
async fn after_the_computer_sleeps_an_old_reading_is_not_live_even_if_the_steady_clock_stood_still()
{
    let (watch, at) = watching([Ok(reading())]).await;
    let read_at = at(0);
    let woke = Moment {
        steady: read_at.steady + Duration::from_secs(2),
        wall: Stamp::from_unix(read_at.wall.unix() + 120),
    };
    let view = watch.view(woke);
    assert_eq!(view.link, Link::Stale);
    assert_eq!(view.seen.as_deref(), Some("há 2 min"));
}

#[tokio::test]
async fn a_wall_clock_that_goes_back_counts_for_nothing_and_the_steady_one_decides() {
    let (watch, at) = watching([Ok(reading())]).await;
    let read_at = at(0);
    let set_back = Moment {
        steady: read_at.steady + Duration::from_secs(10),
        wall: Stamp::from_unix(read_at.wall.unix() - 3600),
    };
    let view = watch.view(set_back);
    assert_eq!(view.link, Link::Live);
    assert_eq!(view.seen, None);
    let old_and_set_back = Moment {
        steady: read_at.steady + Duration::from_secs(50),
        wall: Stamp::from_unix(read_at.wall.unix() - 3600),
    };
    let old = watch.view(old_and_set_back);
    assert_eq!(old.link, Link::Stale);
    assert_eq!(old.seen.as_deref(), Some("há 50 s"));
}

#[test]
fn a_tick_that_took_much_longer_than_it_should_means_the_computer_woke_up() {
    let before = Stamp::from_unix(1_797_508_800);
    let after = |seconds: i64| Stamp::from_unix(before.unix() + seconds);
    assert!(!super::woke(before, after(5), MAC_TICK));
    assert!(!super::woke(before, after(35), MAC_TICK));
    assert!(super::woke(before, after(36), MAC_TICK));
    assert!(super::woke(before, after(3600), MAC_TICK));
    assert!(!super::woke(before, after(-3600), MAC_TICK));
}

#[test]
fn the_mac_is_read_at_start_every_fifteen_seconds_and_right_after_the_computer_wakes() {
    let at = clock();
    assert!(super::due(None, at(0), at(0)));
    assert!(!super::due(Some(at(0)), at(5), at(10)));
    assert!(super::due(Some(at(0)), at(10), at(15)));
    let slept = Moment {
        steady: at(0).steady + Duration::from_secs(5),
        wall: Stamp::from_unix(at(0).wall.unix() + 600),
    };
    assert!(super::due(Some(at(0)), at(0), slept));
}

struct GatedMac {
    reads: AtomicUsize,
    gate: Semaphore,
}

impl GatedMac {
    fn with_passes(passes: usize) -> Arc<Self> {
        Arc::new(Self {
            reads: AtomicUsize::new(0),
            gate: Semaphore::new(passes),
        })
    }

    fn reads(&self) -> usize {
        self.reads.load(Ordering::SeqCst)
    }
}

impl MacSource for GatedMac {
    fn read(&self) -> MacFuture<'_> {
        Box::pin(async move {
            self.reads.fetch_add(1, Ordering::SeqCst);
            match self.gate.acquire().await {
                Ok(_pass) => Ok(reading()),
                Err(_closed) => Err(MacProblem::NotLinked),
            }
        })
    }
}

#[tokio::test]
async fn looking_now_reads_the_mac_again_even_with_a_fresh_reading() {
    let mac = GatedMac::with_passes(1);
    let link = MacLink::new(mac.clone());
    assert_eq!(link.look_now().await.link, Link::Live);
    assert_eq!(link.look_now().await.link, Link::Live);
    assert_eq!(mac.reads(), 2);
}

#[tokio::test]
async fn a_look_that_comes_while_the_mac_is_being_read_waits_for_that_reading() {
    let mac = GatedMac::with_passes(0);
    let link = MacLink::new(mac.clone());
    let open = async {
        tokio::task::yield_now().await;
        mac.gate.add_permits(1);
    };
    let (first, second, ()) = tokio::join!(link.look_now(), link.look_now(), open);
    assert_eq!(mac.reads(), 1);
    assert_eq!(first.link, Link::Live);
    assert_eq!(second.link, Link::Live);
}

#[tokio::test]
async fn the_card_title_names_the_agent_by_its_seat_or_by_its_line() {
    let (watch, at) = watching([Ok(reading())]).await;
    let view = watch.view(at(0));
    assert_eq!(
        view.name_of("aa11bb22-0000-4000-8000-00000000b001")
            .as_deref(),
        Some("@b1")
    );
    assert_eq!(
        view.name_of("ee55ff66-0000-4000-8000-00000000b003")
            .as_deref(),
        Some("web-server-rev")
    );
    assert_eq!(view.name_of("99999999-0000-4000-8000-000000000999"), None);
}

struct ScriptedMac {
    announced: Vec<String>,
    asked: std::sync::Mutex<Vec<&'static str>>,
    refuse_settings: bool,
    builds: Option<String>,
    who: String,
}

impl ScriptedMac {
    fn announcing(actions: &[&str]) -> Self {
        Self {
            announced: actions.iter().map(|action| (*action).to_owned()).collect(),
            asked: std::sync::Mutex::new(Vec::new()),
            refuse_settings: false,
            builds: None,
            who: "{}".to_owned(),
        }
    }

    fn announcing_with_builds(actions: &[&str], builds: &str) -> Self {
        Self {
            builds: Some(builds.to_owned()),
            ..Self::announcing(actions)
        }
    }
}

impl MacAsk for ScriptedMac {
    fn announced(&self) -> &[String] {
        &self.announced
    }

    fn ask<T: DeserializeOwned + Send>(
        &self,
        command: &Command,
    ) -> impl Future<Output = Result<T, EloError>> + Send {
        let lines: Vec<&str> = include_str!("swift-reads.jsonl").lines().collect();
        self.asked
            .lock()
            .expect("the asks are kept")
            .push(command.action());
        let answer = match command.action() {
            "mac.settings" if self.refuse_settings => Err(EloError::Refused(Failure {
                code: "failed".to_owned(),
                message: "O Mac não conseguiu ler os ajustes.".to_owned(),
            })),
            "mac.status" => Ok(result::<T>(lines[0])),
            "mac.sessions" => Ok(result::<T>(lines[1])),
            "mac.seats" => Ok(result::<T>(lines[2])),
            "mac.settings" => Ok(result::<T>(lines[3])),
            "build.pending" => Ok(result::<T>(self.builds.as_deref().unwrap_or(PENDING))),
            "mac.presets" => Ok(result::<T>(lines[4])),
            "mac.stuck" => Ok(result::<T>(stuck_lines()[0])),
            "elo.computer" if self.who.is_empty() => Err(EloError::TimedOut),
            "elo.computer" => Ok(result::<T>(&format!(r#"{{"result":{}}}"#, self.who))),
            _ => Err(EloError::BadResult),
        };
        std::future::ready(answer)
    }
}

#[tokio::test]
async fn a_mac_that_says_which_computer_it_is_is_asked_before_anything_else() {
    let one = "07".repeat(32);
    let actions = ["mac.status", "mac.sessions", "mac.seats", "elo.computer"];
    for (who, heard) in [
        (
            format!(r#"{{"computer":"{one}"}}"#),
            Some(Some(one.clone())),
        ),
        (r#"{"computer":null}"#.to_owned(), Some(None)),
        ("{}".to_owned(), None),
        (r#"{"computer":"Mac"}"#.to_owned(), Some(None)),
        (String::new(), None),
    ] {
        let mac = ScriptedMac {
            who,
            ..ScriptedMac::announcing(&actions)
        };
        let read = read_over_elo(&mac).await.expect("the Mac answers");
        assert_eq!(read.computer, heard);
        assert_eq!(
            mac.asked.lock().expect("the asks are kept")[0],
            "elo.computer"
        );
    }
}

#[tokio::test]
async fn an_old_mac_is_nobody_and_a_failed_answer_is_not_known() {
    let old = ScriptedMac::announcing(&["mac.status", "mac.sessions", "mac.seats"]);
    let read = read_over_elo(&old).await.expect("the Mac answers");
    assert_eq!(read.computer, Some(None));
    let ours = |computer| {
        serde_json::to_string(&crate::elo::OfComputer { computer }).expect("it is written")
    };
    assert_eq!(ours(None), "{}");
    assert_eq!(ours(Some(None)), r#"{"computer":null}"#);
}

const READS: [&str; 3] = ["mac.status", "mac.sessions", "mac.seats"];

#[tokio::test]
async fn a_mac_that_announces_its_settings_is_asked_for_them() {
    let mac = ScriptedMac::announcing(&[READS[0], READS[1], READS[2], "mac.settings"]);
    let read = read_over_elo(&mac).await.expect("the Mac answers");
    assert_eq!(
        *mac.asked.lock().expect("the asks are kept"),
        [READS[0], READS[1], READS[2], "mac.settings"]
    );
    let (watch, at) = watching([Ok(read)]).await;
    let settings = watch
        .view(at(1))
        .settings
        .expect("the view carries the settings");
    assert!(settings.live_crossing);
    assert_eq!(
        settings.project_folders[1],
        ProjectFolder {
            project: "work/web-server".to_owned(),
            folder: "web-server".to_owned(),
        }
    );
}

#[tokio::test]
async fn a_mac_that_does_not_announce_its_settings_is_never_asked_and_the_view_has_none() {
    let mac = ScriptedMac::announcing(&READS);
    let read = read_over_elo(&mac).await.expect("the Mac answers");
    assert_eq!(*mac.asked.lock().expect("the asks are kept"), READS);
    assert_eq!(read.settings, None);
    let (watch, at) = watching([Ok(read)]).await;
    let view = watch.view(at(1));
    assert_eq!(view.link, Link::Live);
    assert_eq!(view.settings, None);
}

#[tokio::test]
async fn a_mac_that_opens_sessions_from_outside_gives_only_the_presets_marked_for_it() {
    let mac =
        ScriptedMac::announcing(&[READS[0], READS[1], READS[2], "mac.presets", "session.start"]);
    let read = read_over_elo(&mac).await.expect("the Mac answers");
    assert_eq!(
        *mac.asked.lock().expect("the asks are kept"),
        [READS[0], READS[1], READS[2], "mac.presets"]
    );
    let all = read.presets.clone().expect("the presets are read");
    assert!(all.iter().any(|preset| !preset.open_from_outside));
    let (watch, at) = watching([Ok(read)]).await;
    let starts = watch.view(at(1)).starts;
    assert!(!starts.is_empty());
    assert!(starts.iter().all(|preset| preset.open_from_outside));
    assert_eq!(
        starts.len(),
        all.iter().filter(|preset| preset.open_from_outside).count()
    );
}

#[tokio::test]
async fn presets_are_never_asked_when_the_mac_cannot_open_a_session() {
    for announced in [
        &[READS[0], READS[1], READS[2], "mac.presets"][..],
        &[READS[0], READS[1], READS[2], "session.start"][..],
    ] {
        let mac = ScriptedMac::announcing(announced);
        let read = read_over_elo(&mac).await.expect("the Mac answers");
        assert_eq!(*mac.asked.lock().expect("the asks are kept"), READS);
        assert_eq!(read.presets, None);
        let (watch, at) = watching([Ok(read)]).await;
        assert_eq!(watch.view(at(1)).starts, Vec::<MacPreset>::new());
    }
}

#[tokio::test]
async fn a_refused_reading_says_the_mac_words() {
    let mut mac = ScriptedMac::announcing(&[READS[0], READS[1], READS[2], "mac.settings"]);
    mac.refuse_settings = true;
    assert_eq!(
        read_over_elo(&mac).await,
        Err(MacProblem::Failed(
            "O Mac não conseguiu ler os ajustes.".to_owned()
        ))
    );
}

#[tokio::test]
async fn even_a_path_from_the_mac_reaches_the_screen_as_a_folder_name() {
    let mut read = reading();
    read.settings = Some(MacSettings {
        live_crossing: false,
        stay_here: Some(vec!["/Users/dev/code/private-notes/".to_owned()]),
        project_folders: vec![ProjectFolder {
            project: "side-project".to_owned(),
            folder: "C:\\Users\\dev\\code\\side-project".to_owned(),
        }],
        default_folder: Some("/Users/dev/Bridge".to_owned()),
        windows_hello: None,
    });
    let (watch, at) = watching([Ok(read)]).await;
    let settings = watch
        .view(at(1))
        .settings
        .expect("the view carries the settings");
    assert_eq!(settings.stay_here, Some(vec!["private-notes".to_owned()]));
    assert_eq!(settings.project_folders[0].folder, "side-project");
}

#[test]
fn the_windows_hello_key_on_the_mac_has_three_distinct_answers() {
    let old = result::<MacSettings>(
        r#"{"elo":1,"id":"r-1","ok":true,"result":{"liveCrossing":false,"projectFolders":[]},"type":"response"}"#,
    );
    assert_eq!(old.windows_hello, None);
    let none = result::<MacSettings>(
        r#"{"elo":1,"id":"r-1","ok":true,"result":{"liveCrossing":false,"projectFolders":[],"windowsHello":{"registered":false}},"type":"response"}"#,
    );
    assert_eq!(
        none.windows_hello,
        Some(WindowsHello {
            registered: false,
            sha256: None
        })
    );
    let digest = "105f39bc253e0ecdf8d2e4e46fe9efc9e707203069112301538c0a446cf5ecd2";
    let kept = result::<MacSettings>(&format!(
        r#"{{"elo":1,"id":"r-1","ok":true,"result":{{"liveCrossing":false,"projectFolders":[],"windowsHello":{{"registered":true,"sha256":"{digest}"}}}},"type":"response"}}"#
    ));
    assert_eq!(
        kept.windows_hello,
        Some(WindowsHello {
            registered: true,
            sha256: Some(digest.to_owned())
        })
    );
}

#[tokio::test]
async fn only_a_lowercase_sha256_from_the_mac_reaches_the_screen() {
    for (sent, shown) in [
        (Some("ABCDEF".repeat(10) + "ABCD"), None),
        (Some("not a digest".to_owned()), None),
        (Some("ab".repeat(32)), Some("ab".repeat(32))),
    ] {
        let mut read = reading();
        read.settings = Some(MacSettings {
            live_crossing: false,
            stay_here: None,
            project_folders: Vec::new(),
            default_folder: None,
            windows_hello: Some(WindowsHello {
                registered: true,
                sha256: sent,
            }),
        });
        let (watch, at) = watching([Ok(read)]).await;
        let settings = watch
            .view(at(1))
            .settings
            .expect("the view carries the settings");
        assert_eq!(
            settings.windows_hello,
            Some(WindowsHello {
                registered: true,
                sha256: shown
            })
        );
    }
}

#[test]
fn a_mac_from_before_the_wait_was_announced_still_reads() {
    let old = r#"{"elo":1,"id":"r-1","ok":true,"result":{"availableBytes":1,"bridge":"0.1.0","externalDisplay":null,"lidOpen":null,"memoryTotalBytes":2,"memoryUsedBytes":1,"onPower":null},"type":"response"}"#;
    assert_eq!(result::<MacStatus>(old).park_wait_seconds, None);
}

const PENDING: &str = r#"{"elo":1,"id":"r-1","ok":true,"result":{"builds":[{"channel":"web-server","command":"test","commit":"3f2a9c1e0b7d4e5f6a7b8c9d0e1f2a3b4c5d6e7f","from":"b1","repo":"web-server","request":"req-1","task":"T12","until":"2026-12-11T14:42:00Z"},{"channel":"web-server","command":"lint","commit":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","from":"b2","repo":"web-server","request":"req-2","until":"2026-12-11T14:40:30Z"}]},"type":"response"}"#;

#[tokio::test]
async fn a_mac_that_serves_builds_is_asked_and_the_view_shows_the_ones_still_waiting() {
    let mac = ScriptedMac::announcing(&[READS[0], READS[1], READS[2], "build.pending"]);
    let read = read_over_elo(&mac).await.expect("the Mac answers");
    assert_eq!(
        *mac.asked.lock().expect("the asks are kept"),
        [READS[0], READS[1], READS[2], "build.pending"]
    );
    let builds = read.builds.clone().expect("the reading carries the builds");
    assert_eq!(builds.len(), 2);
    assert_eq!(builds[1].task, None);
    let now = Stamp::parse("2026-12-11T14:40:40Z").expect("a stamp");
    let view = super::view_of(&read, Link::Live, None, None, 0, now);
    let lines = view.builds.clone().expect("the view carries the builds");
    assert_eq!(
        lines,
        [BuildLine {
            request: "req-1".to_owned(),
            repo: "web-server".to_owned(),
            commit: "3f2a9c1e0b".to_owned(),
            command: "test".to_owned(),
            from: "b1".to_owned(),
            channel: "web-server".to_owned(),
            task: Some("T12".to_owned()),
            waits: "Espera mais 1 min".to_owned(),
            run: None,
            branch: None,
            subject: None,
            asked: None,
        }]
    );
    assert_eq!(lines[0].title(), "web-server: test em 3f2a9c1e0b");
    assert_eq!(
        view.build_title("req-1").as_deref(),
        Ok("web-server: test em 3f2a9c1e0b")
    );
    assert_eq!(view.build_title("req-2"), Err(BUILD_GONE));
    assert_eq!(view.build_title("req-9"), Err(BUILD_GONE));
    let late = Stamp::parse("2026-12-11T14:41:30Z").expect("a stamp");
    let last = super::view_of(&read, Link::Live, None, None, 0, late);
    assert_eq!(
        last.builds.expect("the builds")[0].waits,
        "Espera mais 30 s"
    );
}

const PENDING_FULL: &str = r#"{"elo":1,"id":"r-1","ok":true,"result":{"builds":[{"asked":"2026-12-11T14:39:30Z","branch":"t12-search","channel":"web-server","command":"test","commit":"3f2a9c1e0b7d4e5f6a7b8c9d0e1f2a3b4c5d6e7f","from":"b1","repo":"web-server","request":"req-1","run":"swift test","subject":"Fix sync\u202eevil\nnext","task":"T12","until":"2026-12-11T14:42:00Z"},{"branch":"\u200f","channel":"web-server","command":"lint","commit":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","from":"b2","repo":"web-server","request":"req-2","subject":"LONG","until":"2026-12-11T14:42:00Z"}]},"type":"response"}"#;

#[tokio::test]
async fn a_newer_mac_sends_what_runs_the_branch_the_subject_and_when_and_the_view_shows_them_clean()
{
    let full = PENDING_FULL.replace("LONG", &"x".repeat(200));
    let mac = ScriptedMac::announcing_with_builds(
        &[READS[0], READS[1], READS[2], "build.pending"],
        &full,
    );
    let read = read_over_elo(&mac).await.expect("the Mac answers");
    let now = Stamp::parse("2026-12-11T14:40:40Z").expect("a stamp");
    let view = super::view_of(&read, Link::Live, None, None, 0, now);
    let lines = view.builds.expect("the view carries the builds");
    assert_eq!(lines[0].run.as_deref(), Some("swift test"));
    assert_eq!(lines[0].branch.as_deref(), Some("t12-search"));
    assert_eq!(lines[0].subject.as_deref(), Some("Fix sync evil next"));
    assert_eq!(lines[0].asked.as_deref(), Some("há 1 min"));
    assert_eq!(lines[1].run, None);
    assert_eq!(lines[1].branch, None);
    assert_eq!(lines[1].asked, None);
    let cut = lines[1]
        .subject
        .clone()
        .expect("a long subject is cut, not dropped");
    assert_eq!(cut.chars().count(), super::OUTSIDE_LINE_MAX + 1);
    assert!(cut.ends_with('…'));
}

#[test]
fn text_from_the_mac_loses_controls_and_bidi_marks_and_an_empty_one_is_nothing() {
    assert_eq!(
        super::outside_line("swift test").as_deref(),
        Some("swift test")
    );
    assert_eq!(
        super::outside_line("a\u{202e}b\u{2066}c\u{0007}d\u{feff}e").as_deref(),
        Some("a b c d e")
    );
    assert_eq!(super::outside_line("  \u{200b}\n "), None);
    assert_eq!(
        super::outside_line("main\u{e0041}\u{e0042}\u{e007f}").as_deref(),
        Some("main"),
        "the tag characters that can smuggle hidden text are gone"
    );
    assert_eq!(
        super::outside_line("a\u{1d173}b\u{890}c\u{110bd}d\u{13430}e\u{1bca0}f\u{e0001}g")
            .as_deref(),
        Some("a b c d e f g")
    );
    assert_eq!(
        super::outside_line("x\u{e0080}y\u{50000}z\u{fffe}w").as_deref(),
        Some("x y z w"),
        "the empty planes and the noncharacters go too"
    );
    assert_eq!(
        super::outside_line("caf\u{e9} \u{4e2d} \u{1f600} \u{e0100}").as_deref(),
        Some("caf\u{e9} \u{4e2d} \u{1f600} \u{e0100}"),
        "letters, emoji and the ideographic variation selectors stay"
    );
    assert_eq!(super::outside_line(""), None);
    assert_eq!(
        super::outside_line(&"é".repeat(130)).map(|cut| cut.chars().count()),
        Some(super::OUTSIDE_LINE_MAX + 1)
    );
}

#[tokio::test]
async fn a_mac_that_does_not_serve_builds_is_never_asked_and_the_view_has_no_list() {
    let mac = ScriptedMac::announcing(&READS);
    let read = read_over_elo(&mac).await.expect("the Mac answers");
    assert_eq!(read.builds, None);
    let (watch, at) = watching([Ok(read)]).await;
    let view = watch.view(at(1));
    assert_eq!(view.builds, None);
    assert_eq!(view.build_title("req-1"), Err(BUILD_GONE));
}

fn with_builds(builds: Vec<MacBuild>) -> MacReading {
    MacReading {
        builds: Some(builds),
        ..reading()
    }
}

fn waiting_build(request: &str, left: i64) -> MacBuild {
    MacBuild {
        request: request.to_owned(),
        repo: "web-server".to_owned(),
        commit: "3f2a9c1e0b7d4e5f6a7b8c9d0e1f2a3b4c5d6e7f".to_owned(),
        command: "test".to_owned(),
        from: "b1".to_owned(),
        channel: "web-server".to_owned(),
        task: None,
        until: Stamp::from_unix(Stamp::now().unix() + left),
        run: None,
        branch: None,
        subject: None,
        asked: None,
    }
}

#[tokio::test]
async fn the_link_alerts_a_new_request_once_and_not_while_the_mac_is_unreachable() {
    let one = vec![waiting_build("req-1", 120)];
    let two = vec![waiting_build("req-1", 120), waiting_build("req-2", 120)];
    let link = MacLink::new(Arc::new(QueuedMac::new([
        Err(MacProblem::NotLinked),
        Ok(with_builds(one.clone())),
        Ok(with_builds(one)),
        Err(MacProblem::NotLinked),
        Ok(with_builds(two)),
    ])));
    let at = clock();
    let mut alerted = Vec::new();
    for read in 0..5 {
        for alert in link.read_once(at(read * 5)).await {
            alerted.push(alert.request);
        }
    }
    assert_eq!(alerted, ["req-1", "req-2"]);
    assert_eq!(link.unseen_build(), Some("req-2".to_owned()));
    assert_eq!(link.unseen_build(), Some("req-1".to_owned()));
    assert_eq!(link.unseen_build(), None);
}

#[tokio::test]
async fn a_click_on_the_alert_names_its_request_and_looking_at_the_page_sees_them_all() {
    let link = MacLink::new(Arc::new(QueuedMac::new([Ok(with_builds(vec![
        waiting_build("req-1", 120),
        waiting_build("req-2", 120),
    ]))])));
    let alerts = link.read_once(clock()(0)).await;
    assert_eq!(alerts.len(), 2);
    assert_eq!(
        alerts[0].body,
        "web-server: abra a Bridge pra aprovar ou negar."
    );
    assert_eq!(link.clicked(alerts[0].id), Some("req-1".to_owned()));
    link.builds_seen();
    assert_eq!(link.unseen_build(), None);
}

#[tokio::test]
async fn a_mac_without_builds_never_alerts() {
    let link = MacLink::new(Arc::new(QueuedMac::new([Ok(reading())])));
    assert!(link.read_once(clock()(0)).await.is_empty());
    assert_eq!(link.unseen_build(), None);
}

#[tokio::test]
async fn a_request_first_seen_by_looking_now_is_still_alerted_by_the_next_reading() {
    let builds = vec![waiting_build("req-1", 120)];
    let link = MacLink::new(Arc::new(QueuedMac::new([
        Ok(with_builds(builds.clone())),
        Ok(with_builds(builds)),
    ])));
    assert!(link.look_now().await.builds.is_some());
    let alerted: Vec<String> = link
        .read_once(clock()(15))
        .await
        .into_iter()
        .map(|alert| alert.request)
        .collect();
    assert_eq!(alerted, ["req-1"]);
}

fn stuck_lines() -> Vec<&'static str> {
    include_str!("swift-stuck.jsonl").lines().collect()
}

fn crossing(last_step: Option<&str>, partly_undone: bool, seconds: i64) -> MacStuckCrossing {
    MacStuckCrossing {
        agent: "b2".to_owned(),
        session: "e2674301-0000-4000-8000-000000000000".to_owned(),
        last_step: last_step.map(str::to_owned),
        partly_undone,
        seconds,
    }
}

#[test]
fn the_stuck_crossings_the_swift_mac_writes_are_read_with_or_without_a_last_step() {
    let lines = stuck_lines();
    assert_eq!(lines.len(), 2);
    assert_eq!(
        result::<MacStuck>(lines[0]).crossings,
        [
            crossing(Some("Retomando no Mac"), true, 600),
            crossing(None, false, 600)
        ]
    );
    assert!(result::<MacStuck>(lines[1]).crossings.is_empty());
    assert!(!include_str!("swift-stuck.jsonl").contains("/Users"));
}

#[test]
fn a_stuck_card_says_what_the_mac_card_says_and_where_to_undo_it() {
    let card = StuckCard::of(&crossing(Some("Retomando no Mac"), true, 600), 0);
    assert_eq!(card.title, "A travessia do b2 ficou no meio");
    assert_eq!(
        card.reached,
        "O último passo feito foi \"Retomando no Mac\". A Bridge já desfez parte dela."
    );
    assert_eq!(card.since, "Começou há 10 min.");
    assert_eq!(
        card.note,
        "O \"Devolver ao Windows\" se faz na Bridge do Mac, por enquanto."
    );
    assert_eq!(card.note, STUCK_NOTE);
    let nothing = StuckCard::of(&crossing(None, false, 30), 0);
    assert_eq!(nothing.reached, "Nenhum passo tinha sido feito.");
    assert_eq!(nothing.since, "Começou há 30 s.");
}

#[test]
fn the_age_keeps_counting_from_the_read_and_never_goes_below_zero() {
    assert_eq!(
        StuckCard::of(&crossing(None, false, 600), 120).since,
        "Começou há 12 min."
    );
    assert_eq!(
        StuckCard::of(&crossing(None, false, -40), -9).since,
        "Começou agora."
    );
    assert_eq!(
        StuckCard::of(&crossing(None, false, i64::MAX), 60).since,
        StuckCard::of(&crossing(None, false, i64::MAX), 0).since
    );
}

#[tokio::test]
async fn a_mac_that_announces_its_stuck_crossings_is_asked_and_the_ponte_gets_a_card_for_each() {
    let mac = ScriptedMac::announcing(&[READS[0], READS[1], READS[2], "mac.stuck"]);
    let read = read_over_elo(&mac).await.expect("the Mac answers");
    assert_eq!(
        *mac.asked.lock().expect("the asks are kept"),
        [READS[0], READS[1], READS[2], "mac.stuck"]
    );
    let (watch, at) = watching([Ok(read)]).await;
    let view = watch.view(at(60));
    let titles: Vec<&str> = view.stuck.iter().map(|card| card.title.as_str()).collect();
    assert_eq!(
        titles,
        [
            "A travessia do b2 ficou no meio",
            "A travessia do b2 ficou no meio"
        ]
    );
    assert_eq!(view.stuck[0].since, "Começou há 11 min.");
}

#[tokio::test]
async fn a_mac_that_does_not_announce_its_stuck_crossings_is_never_asked_and_shows_no_card() {
    let mac = ScriptedMac::announcing(&READS);
    let read = read_over_elo(&mac).await.expect("the Mac answers");
    assert_eq!(*mac.asked.lock().expect("the asks are kept"), READS);
    assert_eq!(read.stuck, None);
    let (watch, at) = watching([Ok(read)]).await;
    assert!(watch.view(at(1)).stuck.is_empty());
}

#[test]
fn a_mac_session_has_the_same_role_on_the_agents_tab_as_on_the_ponte() {
    let read = crate::demo::DemoMac::default().reading();
    let view = super::view_of(&read, Link::Live, None, None, 0, Stamp::now());
    let line = view
        .background
        .iter()
        .find(|line| line.label == "web-server-exp")
        .expect("the demo Mac has the explorer in the background");
    let agent = view
        .agents
        .iter()
        .find(|agent| agent.session == line.session_id)
        .expect("the explorer is on the Ponte");
    assert_eq!(line.role, Some(AgentRole::Explorer));
    assert_eq!(line.role, agent.role);
    let notes = view
        .in_terminal
        .iter()
        .find(|line| line.label == "notas")
        .expect("the demo Mac has notas in a terminal");
    assert_eq!(notes.role, None);
}
