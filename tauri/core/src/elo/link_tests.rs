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
    relays: mpsc::Receiver<DuplexStream>,
    now: Option<DuplexStream>,
    released: Arc<AtomicUsize>,
}

impl Pipe for FakePipe {
    async fn wait(&mut self) -> std::io::Result<()> {
        match self.relays.recv().await {
            Some(relay) => {
                self.now = Some(relay);
                Ok(())
            }
            None => Err(std::io::ErrorKind::BrokenPipe.into()),
        }
    }

    fn release(&mut self) -> std::io::Result<()> {
        self.now = None;
        self.released.fetch_add(1, Ordering::SeqCst);
        Ok(())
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
    relays: mpsc::Sender<DuplexStream>,
    released: Arc<AtomicUsize>,
}

fn world() -> World {
    let (relays, waiting) = mpsc::channel(1);
    let released = Arc::new(AtomicUsize::new(0));
    let link = Arc::new(EloLink::default());
    let pipe = FakePipe {
        relays: waiting,
        now: None,
        released: Arc::clone(&released),
    };
    let running = Arc::clone(&link);
    tokio::spawn(async move { running.run(pipe, "0.1.0").await });
    World {
        link,
        relays,
        released,
    }
}

impl World {
    async fn relay(&self) -> Relay {
        let (windows, mac) = duplex(64 * 1024);
        self.relays.send(windows).await.unwrap();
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
        tokio::time::timeout(Duration::from_secs(5), async {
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
