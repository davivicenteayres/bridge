use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::{Context, Poll};
use std::time::Duration;

use tokio::io::{
    AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader, DuplexStream, ReadBuf, duplex,
};
use tokio::sync::mpsc;

use super::*;

const MAC_HELLO: &str =
    r#"{"elo":1,"type":"hello","side":"mac","bridge":"0.2.0","actions":["mac.status"]}"#;

struct FakePipe {
    relays: mpsc::Receiver<Option<DuplexStream>>,
    now: Option<DuplexStream>,
    released: Arc<AtomicUsize>,
    refusals: Arc<AtomicUsize>,
}

impl Pipe for FakePipe {
    async fn wait(&mut self) -> std::io::Result<()> {
        match self.relays.recv().await {
            Some(Some(relay)) => {
                self.now = Some(relay);
                Ok(())
            }
            Some(None) => Err(std::io::ErrorKind::BrokenPipe.into()),
            None => std::future::pending().await,
        }
    }

    fn release(&mut self) -> std::io::Result<()> {
        self.now = None;
        self.released.fetch_add(1, Ordering::SeqCst);
        let refusing = self
            .refusals
            .try_update(Ordering::SeqCst, Ordering::SeqCst, |left| {
                left.checked_sub(1)
            })
            .is_ok();
        if refusing {
            Err(std::io::ErrorKind::PermissionDenied.into())
        } else {
            Ok(())
        }
    }
}

impl AsyncRead for FakePipe {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        match self.get_mut().now.as_mut() {
            Some(relay) => Pin::new(relay).poll_read(cx, buf),
            None => Poll::Ready(Ok(())),
        }
    }
}

impl AsyncWrite for FakePipe {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        data: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        match self.get_mut().now.as_mut() {
            Some(relay) => Pin::new(relay).poll_write(cx, data),
            None => Poll::Ready(Err(std::io::ErrorKind::NotConnected.into())),
        }
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        match self.get_mut().now.as_mut() {
            Some(relay) => Pin::new(relay).poll_flush(cx),
            None => Poll::Ready(Ok(())),
        }
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        match self.get_mut().now.as_mut() {
            Some(relay) => Pin::new(relay).poll_shutdown(cx),
            None => Poll::Ready(Ok(())),
        }
    }
}

struct Relay {
    lines: BufReader<tokio::io::ReadHalf<DuplexStream>>,
    writer: tokio::io::WriteHalf<DuplexStream>,
}

impl Relay {
    async fn say(&mut self, line: &str) {
        self.writer
            .write_all(format!("{line}\n").as_bytes())
            .await
            .unwrap();
    }

    async fn hear(&mut self) -> String {
        let mut line = String::new();
        self.lines.read_line(&mut line).await.unwrap();
        line
    }
}

struct World {
    link: Arc<EloLink>,
    relays: mpsc::Sender<Option<DuplexStream>>,
    spares: mpsc::Sender<Option<DuplexStream>>,
    spare_released: Arc<AtomicUsize>,
    released: Arc<AtomicUsize>,
    refusals: Arc<AtomicUsize>,
}

fn world() -> World {
    let (relays, waiting) = mpsc::channel(1);
    let released = Arc::new(AtomicUsize::new(0));
    let refusals = Arc::new(AtomicUsize::new(0));
    let link = Arc::new(EloLink::default());
    let pipe = FakePipe {
        relays: waiting,
        now: None,
        released: Arc::clone(&released),
        refusals: Arc::clone(&refusals),
    };
    let (spares, spare_waiting) = mpsc::channel(1);
    let spare_released = Arc::new(AtomicUsize::new(0));
    let spare = FakePipe {
        relays: spare_waiting,
        now: None,
        released: Arc::clone(&spare_released),
        refusals: Arc::new(AtomicUsize::new(0)),
    };
    let running = Arc::clone(&link);
    tokio::spawn(async move { running.run(pipe, spare, "0.1.0").await });
    World {
        link,
        relays,
        spares,
        spare_released,
        released,
        refusals,
    }
}

impl World {
    async fn spare_relay(&self) -> Relay {
        let (windows, mac) = duplex(64 * 1024);
        self.spares.send(Some(windows)).await.unwrap();
        let (reader, writer) = tokio::io::split(mac);
        Relay {
            lines: BufReader::new(reader),
            writer,
        }
    }

    async fn relay(&self) -> Relay {
        let (windows, mac) = duplex(64 * 1024);
        self.relays.send(Some(windows)).await.unwrap();
        let (reader, writer) = tokio::io::split(mac);
        Relay {
            lines: BufReader::new(reader),
            writer,
        }
    }

    async fn becomes(&self, state: EloLinkState) {
        let mut watching = self.link.watch();
        tokio::time::timeout(
            Duration::from_secs(5),
            watching.wait_for(|now| *now == state),
        )
        .await
        .unwrap()
        .unwrap();
    }

    async fn released(&self, times: usize) {
        tokio::time::timeout(Duration::from_secs(600), async {
            while self.released.load(Ordering::SeqCst) < times {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .unwrap();
    }
}

#[tokio::test]
async fn with_no_relay_the_link_says_the_mac_is_not_connected() {
    let world = world();
    world.becomes(EloLinkState::NaoLigado).await;
    assert!(world.link.client().is_none());
}

#[tokio::test]
async fn the_link_is_on_only_after_the_hello_and_off_again_when_the_mac_leaves() {
    let world = world();
    let mut mac = world.relay().await;
    world.becomes(EloLinkState::Procurando).await;
    assert!(world.link.client().is_none());
    mac.say(MAC_HELLO).await;
    assert!(mac.hear().await.contains(r#""side":"windows""#));
    world.becomes(EloLinkState::Ligado).await;
    assert_eq!(
        world.link.client().map(|c| c.mac().bridge.clone()),
        Some("0.2.0".to_owned())
    );
    drop(mac);
    world.becomes(EloLinkState::NaoLigado).await;
    world.released(1).await;
    assert!(world.link.client().is_none());
    assert_eq!(world.link.last_end(), Some(EloError::Closed));
}

#[tokio::test]
async fn a_failed_hello_frees_the_pipe_and_the_next_relay_gets_in() {
    let world = world();
    let mut first = world.relay().await;
    first
        .say(r#"{"elo":1,"type":"bye","reason":"version"}"#)
        .await;
    world.released(1).await;
    assert_eq!(
        world.link.last_end(),
        Some(EloError::Bye("version".to_owned()))
    );
    let mut second = world.relay().await;
    second.say(MAC_HELLO).await;
    second.hear().await;
    world.becomes(EloLinkState::Ligado).await;
}

#[tokio::test]
async fn the_same_pipe_serves_one_relay_after_another() {
    let world = world();
    for round in 1..=3 {
        let mut mac = world.relay().await;
        mac.say(MAC_HELLO).await;
        mac.hear().await;
        world.becomes(EloLinkState::Ligado).await;
        mac.say(r#"{"elo":1,"type":"bye","reason":"settings_off"}"#)
            .await;
        world.released(round).await;
        world.becomes(EloLinkState::NaoLigado).await;
    }
}

#[tokio::test]
async fn the_demo_link_looks_on_but_has_nothing_behind_it() {
    let link = EloLink::for_demo();
    assert_eq!(link.state(), EloLinkState::Ligado);
    assert!(link.client().is_none());
    assert_eq!(link.last_end(), None);
}

#[test]
fn the_screen_gets_the_three_states_by_name() {
    let names = [
        EloLinkState::NaoLigado,
        EloLinkState::Procurando,
        EloLinkState::Ligado,
    ]
    .map(|state| serde_json::to_string(&state).unwrap());
    assert_eq!(names, [r#""nao-ligado""#, r#""procurando""#, r#""ligado""#]);
}

#[tokio::test(start_paused = true)]
async fn a_failed_wait_frees_the_pipe_and_tries_again_slower_each_time() {
    let world = world();
    let started = tokio::time::Instant::now();
    let mut gaps = Vec::new();
    for round in 1..=7 {
        let before = tokio::time::Instant::now();
        world.relays.send(None).await.unwrap();
        world.released(round).await;
        gaps.push(before.elapsed().as_secs());
    }
    assert_eq!(gaps, [0, 1, 2, 4, 8, 16, 30]);
    assert_eq!(world.link.state(), EloLinkState::NaoLigado);
    assert_eq!(
        world.link.last_end(),
        Some(EloError::Io(std::io::ErrorKind::BrokenPipe))
    );
    assert!(started.elapsed() < Duration::from_secs(62));
}

#[tokio::test(start_paused = true)]
async fn after_a_failed_wait_the_next_relay_still_gets_in_and_the_wait_starts_short_again() {
    let world = world();
    world.relays.send(None).await.unwrap();
    world.released(1).await;
    let mut mac = world.relay().await;
    mac.say(MAC_HELLO).await;
    mac.hear().await;
    world.becomes(EloLinkState::Ligado).await;
    drop(mac);
    world.released(2).await;
    let before = tokio::time::Instant::now();
    world.relays.send(None).await.unwrap();
    world.released(3).await;
    assert_eq!(before.elapsed().as_secs(), 0);
    world.relays.send(None).await.unwrap();
    world.released(4).await;
    assert_eq!(before.elapsed().as_secs(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_release_that_fails_neither_stops_the_link_nor_lets_it_hammer_the_pipe() {
    let world = world();
    world.refusals.store(2, Ordering::SeqCst);
    world.relays.send(None).await.unwrap();
    world.released(1).await;
    let mut mac = world.relay().await;
    mac.say(MAC_HELLO).await;
    mac.hear().await;
    world.becomes(EloLinkState::Ligado).await;
    let before = tokio::time::Instant::now();
    drop(mac);
    world.released(2).await;
    world.becomes(EloLinkState::NaoLigado).await;
    assert_eq!(
        world.link.last_end(),
        Some(EloError::Io(std::io::ErrorKind::PermissionDenied))
    );
    let mut next = world.relay().await;
    next.say(MAC_HELLO).await;
    next.hear().await;
    world.becomes(EloLinkState::Ligado).await;
    assert_eq!(before.elapsed().as_secs(), 1);
}

#[tokio::test]
async fn when_the_mac_leaves_the_state_is_off_as_soon_as_the_client_is_gone() {
    let world = world();
    let mut mac = world.relay().await;
    mac.say(MAC_HELLO).await;
    mac.hear().await;
    world.becomes(EloLinkState::Ligado).await;
    let mut watching = world.link.watch();
    watching.mark_unchanged();
    drop(mac);
    tokio::time::timeout(Duration::from_secs(5), watching.changed())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(*watching.borrow(), EloLinkState::NaoLigado);
    assert!(world.link.client().is_none());
}

const PINGING_HELLO: &str =
    r#"{"elo":1,"type":"hello","side":"mac","bridge":"0.3.0","actions":["mac.status","elo.ping"]}"#;

#[derive(serde::Deserialize)]
struct Asked {
    id: String,
    action: String,
}

fn asked(line: &str) -> Asked {
    serde_json::from_str(line).unwrap()
}

async fn linked_with(world: &World, hello: &str) -> Relay {
    let mut mac = world.relay().await;
    mac.say(hello).await;
    mac.hear().await;
    world.becomes(EloLinkState::Ligado).await;
    mac
}

#[tokio::test(start_paused = true)]
async fn a_mac_that_stops_answering_the_ping_is_dropped_within_150_s() {
    let world = world();
    let mut mac = linked_with(&world, PINGING_HELLO).await;
    let started = tokio::time::Instant::now();
    let ping = asked(&mac.hear().await);
    assert_eq!(ping.action, "elo.ping");
    assert_eq!(started.elapsed(), PING_EVERY);
    world.released(1).await;
    let dropped = started.elapsed();
    assert!(dropped >= PING_EVERY + QUIET && dropped < Duration::from_secs(151));
    assert_eq!(world.link.state(), EloLinkState::NaoLigado);
    assert_eq!(world.link.last_end(), Some(EloError::Silent));
    assert!(world.link.client().is_none());
    drop(mac);
}

#[tokio::test(start_paused = true)]
async fn a_mac_that_answers_keeps_the_link_and_hears_one_ping_every_30_s() {
    let world = world();
    let mut mac = linked_with(&world, PINGING_HELLO).await;
    let started = tokio::time::Instant::now();
    for round in 1..=20u32 {
        let ping = asked(&mac.hear().await);
        assert_eq!(ping.action, "elo.ping");
        assert_eq!(started.elapsed(), PING_EVERY * round);
        mac.say(&format!(
            r#"{{"elo":1,"type":"response","id":"{}","ok":true,"result":{{}}}}"#,
            ping.id
        ))
        .await;
    }
    assert_eq!(world.link.state(), EloLinkState::Ligado);
    assert_eq!(world.released.load(Ordering::SeqCst), 0);
}

#[tokio::test(start_paused = true)]
async fn no_ping_goes_out_while_a_request_waits() {
    let world = world();
    let mut mac = linked_with(&world, PINGING_HELLO).await;
    let client = world.link.client().unwrap();
    let asking = tokio::spawn(async move {
        client
            .ask_raw(&Command::MacStatus(NoArgs {}), None, |_| {})
            .await
            .map(|raw| raw.get().to_owned())
    });
    let request = asked(&mac.hear().await);
    assert_eq!(request.action, "mac.status");
    let started = tokio::time::Instant::now();
    for _ in 0..3 {
        assert!(
            tokio::time::timeout(PING_EVERY, mac.hear()).await.is_err(),
            "a line went out while the request waited"
        );
        mac.say(&format!(
            r#"{{"elo":1,"type":"event","id":"{}","event":{{"step":"lendo","done":0,"of":0}}}}"#,
            request.id
        ))
        .await;
    }
    mac.say(&format!(
        r#"{{"elo":1,"type":"response","id":"{}","ok":true,"result":{{"up":1}}}}"#,
        request.id
    ))
    .await;
    assert_eq!(asking.await.unwrap(), Ok(r#"{"up":1}"#.to_owned()));
    let answered = tokio::time::Instant::now();
    assert_eq!(answered - started, PING_EVERY * 3);
    let ping = asked(&mac.hear().await);
    assert_eq!(ping.action, "elo.ping");
    assert_eq!(answered.elapsed(), PING_EVERY);
}

#[tokio::test(start_paused = true)]
async fn a_mac_without_the_ping_is_never_pinged_and_stays_linked() {
    let world = world();
    let mut mac = linked_with(&world, MAC_HELLO).await;
    assert!(
        tokio::time::timeout(Duration::from_secs(600), mac.hear())
            .await
            .is_err()
    );
    assert_eq!(world.link.state(), EloLinkState::Ligado);
    assert_eq!(world.released.load(Ordering::SeqCst), 0);
}

const NEW_HELLO: &str =
    r#"{"elo":1,"type":"hello","side":"mac","bridge":"0.9.0","actions":["mac.status"]}"#;

fn bridge_of(world: &World) -> Option<String> {
    world
        .link
        .client()
        .map(|client| client.mac().bridge.clone())
}

async fn spare_released(world: &World, times: usize) {
    tokio::time::timeout(Duration::from_secs(600), async {
        while world.spare_released.load(Ordering::SeqCst) < times {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn a_new_relay_takes_over_after_its_hello_and_the_old_one_hears_bye_replaced() {
    let world = world();
    let mut old = linked_with(&world, MAC_HELLO).await;
    let mut new = world.spare_relay().await;
    new.say(NEW_HELLO).await;
    assert!(new.hear().await.contains(r#""side":"windows""#));
    let bye = old.hear().await;
    assert!(
        bye.contains(r#""type":"bye""#) && bye.contains(r#""reason":"replaced""#),
        "{bye}"
    );
    assert_eq!(old.hear().await, "");
    world.released(1).await;
    world.becomes(EloLinkState::Ligado).await;
    assert_eq!(bridge_of(&world).as_deref(), Some("0.9.0"));
    assert_eq!(world.link.last_end(), Some(EloError::Replaced));

    let client = world.link.client().unwrap();
    let asking = tokio::spawn(async move {
        client
            .ask_raw(&Command::MacStatus(NoArgs {}), None, |_| {})
            .await
            .map(|raw| raw.get().to_owned())
    });
    let request = asked(&new.hear().await);
    assert_eq!(request.action, "mac.status");
    new.say(&format!(
        r#"{{"elo":1,"type":"response","id":"{}","ok":true,"result":{{"up":2}}}}"#,
        request.id
    ))
    .await;
    assert_eq!(asking.await.unwrap(), Ok(r#"{"up":2}"#.to_owned()));
}

#[tokio::test(start_paused = true)]
async fn a_relay_without_a_hello_or_with_a_bad_one_never_drops_the_working_link() {
    let world = world();
    let mut old = linked_with(&world, MAC_HELLO).await;
    let silent = world.spare_relay().await;
    spare_released(&world, 1).await;
    drop(silent);
    let mut wrong = world.spare_relay().await;
    wrong
        .say(r#"{"elo":1,"type":"hello","side":"windows","bridge":"0.9.0","actions":[]}"#)
        .await;
    spare_released(&world, 2).await;
    assert_eq!(world.link.state(), EloLinkState::Ligado);
    assert_eq!(bridge_of(&world).as_deref(), Some("0.2.0"));
    assert!(
        tokio::time::timeout(Duration::from_secs(5), old.hear())
            .await
            .is_err()
    );
    assert_eq!(world.released.load(Ordering::SeqCst), 0);
}

async fn asking_on_the_old_link(
    world: &World,
    old: &mut Relay,
) -> (tokio::task::JoinHandle<Result<String, EloError>>, Asked) {
    let client = world.link.client().unwrap();
    let asking = tokio::spawn(async move {
        client
            .ask_raw(&Command::MacStatus(NoArgs {}), None, |_| {})
            .await
            .map(|raw| raw.get().to_owned())
    });
    let request = asked(&old.hear().await);
    (asking, request)
}

#[tokio::test(start_paused = true)]
async fn in_the_middle_of_a_request_an_old_mac_that_sends_its_heartbeat_keeps_the_link() {
    let world = world();
    let mut old = linked_with(&world, MAC_HELLO).await;
    let (asking, request) = asking_on_the_old_link(&world, &mut old).await;
    let mut new = world.spare_relay().await;
    new.say(NEW_HELLO).await;
    new.hear().await;
    assert!(
        tokio::time::timeout(Duration::from_secs(30), old.hear())
            .await
            .is_err(),
        "the old Mac is busy and hears nothing while it works"
    );
    old.say(&format!(
        r#"{{"elo":1,"type":"event","id":"{}","event":{{"step":"trabalhando","done":0,"of":0}}}}"#,
        request.id
    ))
    .await;
    assert_eq!(new.hear().await, "");
    spare_released(&world, 1).await;
    assert_eq!(bridge_of(&world).as_deref(), Some("0.2.0"));
    old.say(&format!(
        r#"{{"elo":1,"type":"response","id":"{}","ok":true,"result":{{"up":1}}}}"#,
        request.id
    ))
    .await;
    assert_eq!(asking.await.unwrap(), Ok(r#"{"up":1}"#.to_owned()));
    assert_eq!(world.link.state(), EloLinkState::Ligado);
}

#[tokio::test(start_paused = true)]
async fn in_the_middle_of_a_request_an_old_mac_that_stays_quiet_is_replaced() {
    let world = world();
    let mut old = linked_with(&world, MAC_HELLO).await;
    let (asking, _request) = asking_on_the_old_link(&world, &mut old).await;
    let mut new = world.spare_relay().await;
    new.say(NEW_HELLO).await;
    new.hear().await;
    let started = tokio::time::Instant::now();
    let bye = old.hear().await;
    assert!(bye.contains(r#""reason":"replaced""#), "{bye}");
    assert_eq!(started.elapsed(), LIFE_WAIT);
    assert_eq!(asking.await.unwrap(), Err(EloError::Replaced));
    world.becomes(EloLinkState::Ligado).await;
    assert_eq!(bridge_of(&world).as_deref(), Some("0.9.0"));
}

#[tokio::test]
async fn closing_drops_the_mac_and_nothing_gets_in_until_the_person_opens_it() {
    let world = world();
    let mut mac = linked_with(&world, MAC_HELLO).await;
    world.link.close();
    assert!(world.link.client().is_none() && world.link.is_closed());
    world.becomes(EloLinkState::NaoLigado).await;
    assert_eq!(mac.hear().await, "");
    let (windows, _mac) = duplex(1024);
    assert!(world.relays.send(Some(windows)).await.is_err());

    let waits = tokio::time::timeout(Duration::from_millis(50), world.link.until(false));
    assert!(waits.await.is_err());
    world.link.open();
    world.link.until(false).await;
    assert!(!world.link.is_closed());
}
