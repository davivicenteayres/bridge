use std::collections::VecDeque;
use std::sync::{Mutex, PoisonError};

use super::{
    LINK_LOST, Link, MacAgent, MacFuture, MacProblem, MacReading, MacSeats, MacSessions, MacSource,
    MacStatus, MacWatch, Mood, ago,
};
use crate::agents::Shown;
use crate::roles::AgentRole;
use crate::stamp::Stamp;

const STATUS: &str = r#"{"availableBytes":8589934592,"bridge":"0.1.0","externalDisplay":false,"lidOpen":true,"memoryTotalBytes":17179869184,"memoryUsedBytes":8589934592,"onPower":true}"#;

const SESSIONS: &str = r#"{"sessions":[
{"folder":"/Users/dev/code/side-project","kind":"background","name":"side-project-b1","session":"aa11bb22-0000-4000-8000-00000000b001","shortID":"aa11bb22","startedAt":"2026-12-17T10:00:00Z","state":"working"},
{"folder":"/Users/dev/code/side-project","kind":"background","name":"side-project-b2","session":"cc33dd44-0000-4000-8000-00000000b002","shortID":"cc33dd44","startedAt":"2026-12-17T11:00:00Z","state":"waiting"},
{"folder":"/Users/dev/code/web-server","kind":"background","name":"web-server-rev","session":"ee55ff66-0000-4000-8000-00000000b003","shortID":"ee55ff66","startedAt":"2026-12-17T09:00:00Z","state":"asleep"},
{"folder":"/Users/dev/code/web-server","kind":"terminal","name":"web-server-exp","session":"0b1c2d3e-0000-4000-8000-00000000e004","startedAt":"2026-12-17T12:00:00Z","state":"waiting"},
{"folder":"/Users/dev","kind":"other","session":"99999999-0000-4000-8000-000000000009","startedAt":"2026-12-17T08:00:00Z","state":"working"}
]}"#;

const SEATS: &str = r#"{"channels":true,"seats":[
{"channel":"side-project","handle":"b1","needsPerson":false,"role":"builder","running":true,"session":"aa11bb22-0000-4000-8000-00000000b001","state":"working","task":{"id":"T7","title":"Busca nas notas"}},
{"channel":"side-project","handle":"b2","needsPerson":true,"running":true,"session":"cc33dd44-0000-4000-8000-00000000b002","state":"waiting"}
]}"#;

fn reading() -> MacReading {
    MacReading {
        status: serde_json::from_str::<MacStatus>(STATUS).expect("the Swift status reads"),
        sessions: serde_json::from_str::<MacSessions>(SESSIONS).expect("the Swift sessions read"),
        seats: serde_json::from_str::<MacSeats>(SEATS).expect("the Swift seats read"),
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

const NOON: Stamp = Stamp::from_unix(1_797_508_800);

const fn at(seconds: i64) -> Stamp {
    Stamp::from_unix(NOON.unix() + seconds)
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
    let watch = MacWatch::default();
    let view = watch.view(NOON);
    assert_eq!(view.link, Link::NotLinked);
    assert_eq!(view.seen, None);
    assert_eq!(view.status, None);
    assert!(view.background.is_empty() && view.in_terminal.is_empty() && view.agents.is_empty());
}

#[tokio::test]
async fn a_fresh_reading_shows_the_mac_sessions_without_any_button() {
    let watch = MacWatch::default();
    watch.refresh(&QueuedMac::new([Ok(reading())]), NOON).await;
    let view = watch.view(at(2));
    assert_eq!(view.link, Link::Live);
    assert_eq!(view.seen.as_deref(), Some("agora"));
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
    let watch = MacWatch::default();
    watch.refresh(&QueuedMac::new([Ok(reading())]), NOON).await;
    assert_eq!(
        watch.view(NOON).agents,
        [
            MacAgent {
                name: "@b2".to_owned(),
                role: Some(AgentRole::Builder),
                project: "side-project".to_owned(),
                task: None,
                mood: Mood::NeedsYou,
            },
            MacAgent {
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
    let watch = MacWatch::default();
    watch.refresh(&QueuedMac::new([Ok(reading())]), NOON).await;
    assert_eq!(watch.view(at(45)).link, Link::Live);
    let old = watch.view(at(46));
    assert_eq!(old.link, Link::Stale);
    assert_eq!(old.seen.as_deref(), Some("há 46 s"));
    assert_eq!(watch.view(at(180)).seen.as_deref(), Some("há 3 min"));
}

#[tokio::test]
async fn when_the_link_drops_the_last_reading_stays_marked_old_with_the_reason() {
    let watch = MacWatch::default();
    let mac = QueuedMac::new([
        Ok(reading()),
        Err(MacProblem::NotLinked),
        Err(MacProblem::Failed("O Mac não respondeu.".to_owned())),
        Ok(reading()),
    ]);
    watch.refresh(&mac, NOON).await;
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
    assert_eq!(back.seen.as_deref(), Some("agora"));
    assert_eq!(back.problem, None);
}

#[tokio::test]
async fn a_mac_that_never_answered_is_not_linked_and_says_why_when_it_knows() {
    let watch = MacWatch::default();
    watch
        .refresh(&QueuedMac::new([Err(MacProblem::NotLinked)]), NOON)
        .await;
    assert_eq!(watch.view(NOON).link, Link::NotLinked);
    assert_eq!(watch.view(NOON).problem, None);
    let failed = MacWatch::default();
    failed
        .refresh(
            &QueuedMac::new([Err(MacProblem::Failed(
                "O Mac recusou a leitura.".to_owned(),
            ))]),
            NOON,
        )
        .await;
    assert_eq!(failed.view(NOON).link, Link::NotLinked);
    assert_eq!(
        failed.view(NOON).problem.as_deref(),
        Some("O Mac recusou a leitura.")
    );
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
    read.sessions.problem = Some("Não consegui listar as sessões.".to_owned());
    let view = super::view_of(&read, Link::Live, "agora".to_owned(), None);
    assert_eq!(
        view.problem.as_deref(),
        Some("Não consegui listar as sessões.")
    );
}
