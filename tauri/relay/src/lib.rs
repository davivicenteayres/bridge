pub mod door;
pub mod gate;
pub mod settings;
mod toll;

use std::io;
use std::net::{Ipv4Addr, SocketAddr, TcpListener};
use std::num::NonZeroU32;
use std::sync::Arc;
use std::time::Duration;

use iroh_base::RelayUrl;
use iroh_relay::server::{
    ClientRateLimit, Limits, QuicConfig, RelayConfig, RelayUrls, Server, ServerConfig,
};
use rustls::ServerConfig as Tls;
use socket2::SockRef;
use tokio::sync::Mutex;
use tokio::task::JoinHandle;

use crate::door::{Asks, Door};
use crate::gate::{Gate, Speeds};
use crate::toll::Toll;

const BYTES_A_SECOND: NonZeroU32 = NonZeroU32::MIN.saturating_add(2 * 1024 * 1024 - 1);
const LOOKS_AGAIN_AFTER: Duration = Duration::from_millis(50);
const LOOKS_FOR_THE_GATE_EVERY: Duration = Duration::from_secs(1);
const HOLDS: usize = 32 * 1024;
const ASKS_AGAIN_EVERY: Duration = Duration::from_mins(5);

pub struct Place {
    pub url: RelayUrl,
    pub listener: TcpListener,
    pub finds_addresses: Option<(SocketAddr, Tls)>,
    pub speeds: Speeds,
}

pub struct Relay<A> {
    server: Server,
    door: Arc<Door<A>>,
    gate: Arc<Gate>,
    keeps: JoinHandle<()>,
    toll: Mutex<Toll>,
}

impl<A> Drop for Relay<A> {
    fn drop(&mut self) {
        self.keeps.abort();
    }
}

pub struct Counts {
    pub inside: usize,
    pub refused: u64,
    pub megabytes: u64,
}

impl<A: Asks> Relay<A> {
    pub async fn open(place: Place, asks: A) -> io::Result<Self> {
        let gate = Gate::new(place.speeds);
        let door = Arc::new(Door::new(asks, Arc::clone(&gate)));
        SockRef::from(&place.listener).set_recv_buffer_size(HOLDS)?;
        place.listener.set_nonblocking(true)?;
        let outside = tokio::net::TcpListener::from_std(place.listener)?;
        let inside = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let behind = inside.local_addr()?;
        let mut relay = RelayConfig::from_http_listener(inside)?;
        relay.access = door.clone();
        let urls = RelayUrls::new([place.url]);
        relay.relay_urls = Some(urls.map_err(|_| io::Error::other("the address"))?);
        let mut limits = Limits::default();
        limits.client_rx = Some(ClientRateLimit::new(BYTES_A_SECOND));
        relay.limits = limits;
        let mut config = ServerConfig::default();
        config.relay = Some(relay);
        config.quic = place.finds_addresses.map(|(place, tls)| {
            let mut quic = QuicConfig::new(place);
            quic.server_config = Some(tls);
            quic
        });
        let server = Server::spawn(config).await;
        let server = server.map_err(|why| io::Error::other(why.to_string()))?;
        let keeps = tokio::spawn(Arc::clone(&gate).keep(outside, behind));
        Ok(Self {
            server,
            door,
            gate,
            keeps,
            toll: Mutex::default(),
        })
    }

    pub fn counts(&self) -> Counts {
        let sent = self.server.metrics().server.bytes_sent.get();
        Counts {
            inside: self.door.inside(),
            refused: self.door.refused(),
            megabytes: sent / (1024 * 1024),
        }
    }

    pub fn bytes_sent(&self) -> u64 {
        self.server.metrics().server.bytes_sent.get()
    }

    pub fn cut(&self) -> u64 {
        self.server.metrics().server.disconnects.get()
    }

    pub async fn ask_again(&self) {
        let gone = self.door.no_longer().await;
        if let Some(service) = self.server.relay_service() {
            for machine in gone {
                service.clients().disconnect(machine, None);
            }
        }
    }

    pub async fn says_what_passed(&self) {
        let mut toll = self.toll.lock().await;
        toll.add(self.gate.passed(), self.gate.slow());
        while let Some((batch, passed)) = toll.next() {
            let Some(slow) = self.door.asks.passed(batch, passed).await else {
                return;
            };
            self.gate.slows(&passed.keys().copied().collect(), &slow);
            toll.was_heard();
        }
    }

    pub async fn keep_asking(&self) {
        let asks = async {
            loop {
                tokio::time::sleep(ASKS_AGAIN_EVERY).await;
                self.ask_again().await;
                self.says_what_passed().await;
            }
        };
        let fell = async {
            while !self.keeps.is_finished() {
                tokio::time::sleep(LOOKS_FOR_THE_GATE_EVERY).await;
            }
        };
        tokio::select! {
            () = asks => {}
            () = self.keep_few_each() => {}
            () = fell => {}
        }
    }

    async fn keep_few_each(&self) {
        loop {
            for (machine, connection) in self.door.too_many().await {
                if let Some(service) = self.server.relay_service() {
                    service.clients().disconnect(machine, Some(connection));
                }
            }
            tokio::time::sleep(LOOKS_AGAIN_AFTER).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use iroh_base::{EndpointId, SecretKey};
    use iroh_dns::dns::DnsResolver;
    use iroh_relay::client::{Client, ClientBuilder};
    use iroh_relay::protos::relay::{ClientToRelayMsg, RelayToClientMsg};
    use n0_future::{SinkExt, StreamExt};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    use super::*;

    struct Everyone;

    impl Asks for Everyone {
        async fn may(&self, machines: &[EndpointId]) -> Option<BTreeSet<EndpointId>> {
            Some(machines.iter().copied().collect())
        }
    }

    async fn is_alive(client: &mut Client) -> bool {
        if client.send(ClientToRelayMsg::Ping([7; 8])).await.is_err() {
            return false;
        }
        while let Some(Ok(said)) = client.next().await {
            if matches!(said, RelayToClientMsg::Pong(_)) {
                return true;
            }
        }
        false
    }

    async fn opened<A: Asks>(asks: A) -> (Relay<A>, RelayUrl) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let url: RelayUrl = format!("http://{address}").parse().unwrap();
        let place = Place {
            url: url.clone(),
            listener,
            finds_addresses: None,
            speeds: Speeds {
                total: 1 << 30,
                slow: 256 * 1024,
            },
        };
        (Relay::open(place, asks).await.unwrap(), url)
    }

    fn client(url: RelayUrl, secret: SecretKey) -> ClientBuilder {
        let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
        let tls = rustls::ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_root_certificates(rustls::RootCertStore::empty())
            .with_no_client_auth();
        let builder = ClientBuilder::new(url, secret, DnsResolver::new());
        builder.tls_client_config(tls)
    }

    type Batch = (String, BTreeMap<EndpointId, u64>);

    #[derive(Clone, Default)]
    struct Hears(Arc<std::sync::Mutex<Vec<Batch>>>);

    impl Asks for Hears {
        async fn may(&self, machines: &[EndpointId]) -> Option<BTreeSet<EndpointId>> {
            Some(machines.iter().copied().collect())
        }

        async fn passed(
            &self,
            batch: &str,
            passed: &BTreeMap<EndpointId, u64>,
        ) -> Option<BTreeSet<EndpointId>> {
            let mut heard = self.0.lock().unwrap();
            heard.push((batch.to_owned(), passed.clone()));
            (heard.len() > 1).then(|| passed.keys().copied().collect())
        }
    }

    #[tokio::test]
    async fn a_count_nobody_heard_goes_again_the_same_and_the_slow_are_slowed() {
        let hears = Hears::default();
        let (relay, url) = opened(hears.clone()).await;
        let secret = SecretKey::from_bytes(&[1; 32]);
        let machine = secret.public();
        let mut one = client(url, secret).connect().await.unwrap();
        assert!(is_alive(&mut one).await);
        relay.says_what_passed().await;
        assert!(relay.gate.slow().is_empty());
        assert!(is_alive(&mut one).await);
        relay.says_what_passed().await;
        let heard = hears.0.lock().unwrap().clone();
        assert_eq!(heard.len(), 3);
        assert_eq!(heard[0], heard[1]);
        assert_ne!(heard[1].0, heard[2].0);
        assert!(heard.iter().all(|(_, passed)| passed[&machine] > 0));
        assert_eq!(relay.gate.slow(), BTreeSet::from([machine]));
    }

    fn weighs() -> String {
        let pid = std::process::id().to_string();
        let ps = std::process::Command::new("ps")
            .args(["-o", "rss=,time=", "-p", &pid])
            .output()
            .unwrap();
        String::from_utf8(ps.stdout).unwrap().trim().to_owned()
    }

    #[tokio::test(flavor = "multi_thread")]
    #[ignore = "a measurement: the relay and fifty computers in one process"]
    async fn fifty_connections_weigh() {
        let (relay, url) = opened(Everyone).await;
        println!("alone: {}", weighs());
        let mut all = Vec::new();
        for seed in 1..=50 {
            let secret = SecretKey::from_bytes(&[seed; 32]);
            all.push(client(url.clone(), secret).connect().await.unwrap());
        }
        println!("fifty open: {}", weighs());
        tokio::time::sleep(Duration::from_secs(5)).await;
        println!("5 s quiet: {}", weighs());
        let to = SecretKey::from_bytes(&[50; 32]).public();
        let mut last = all.pop().unwrap();
        let drains = tokio::spawn(async move { while last.next().await.is_some() {} });
        let began = tokio::time::Instant::now();
        let sends = all.into_iter().map(|mut one| async move {
            while began.elapsed() < Duration::from_secs(8) {
                let said = ClientToRelayMsg::Datagrams {
                    dst_endpoint_id: to,
                    datagrams: vec![7; 1200].into(),
                };
                one.send(said).await.unwrap();
                tokio::time::sleep(Duration::from_millis(8)).await;
            }
        });
        n0_future::join_all(sends).await;
        println!(
            "8 s busy, {} MB out: {}",
            relay.bytes_sent() >> 20,
            weighs()
        );
        drains.abort();
    }

    #[tokio::test]
    async fn one_computer_keeps_two_connections_however_many_it_opens() {
        let (relay, url) = opened(Everyone).await;
        let secret = SecretKey::from_bytes(&[1; 32]);
        let person = async {
            let builder = client(url, secret);
            let opens = (0..6).map(|_| builder.connect());
            let mut clients: Vec<Client> = Vec::new();
            for client in n0_future::join_all(opens).await {
                clients.extend(client.ok());
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
            let mut alive = 0;
            for client in &mut clients {
                alive += usize::from(is_alive(client).await);
            }
            assert_eq!(alive, door::MOST_EACH);
        };
        tokio::select! {
            () = relay.keep_asking() => unreachable!(),
            () = person => {}
        }
    }

    #[tokio::test]
    async fn a_second_request_in_the_same_line_is_never_answered() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let door = listener.local_addr().unwrap();
        let place = Place {
            url: format!("http://{door}").parse().unwrap(),
            listener,
            finds_addresses: None,
            speeds: Speeds {
                total: 1 << 30,
                slow: 1 << 20,
            },
        };
        let _relay = Relay::open(place, Everyone).await.unwrap();
        let mut line = tokio::net::TcpStream::connect(door).await.unwrap();
        let first = "GET /ping HTTP/1.1\r\nHost: ours\r\nConnection: keep-alive\r\n\r\n";
        let second = "GET /ping HTTP/1.1\r\nHost: ours\r\nkb-line: 00\r\n\r\n";
        line.write_all(first.as_bytes()).await.unwrap();
        line.write_all(second.as_bytes()).await.unwrap();
        let mut said = String::new();
        let read = line.read_to_string(&mut said);
        let read = tokio::time::timeout(Duration::from_secs(5), read).await;
        assert!(read.is_ok(), "the line stayed open");
        assert_eq!(said.matches("HTTP/1.1 200").count(), 1, "{said}");
    }
}
