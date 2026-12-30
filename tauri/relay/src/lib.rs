pub mod door;
pub mod settings;

use std::io;
use std::net::{SocketAddr, TcpListener};
use std::num::NonZeroU32;
use std::sync::Arc;
use std::time::Duration;

use iroh_base::RelayUrl;
use iroh_relay::server::{
    ClientRateLimit, Limits, QuicConfig, RelayConfig, RelayUrls, Server, ServerConfig,
};
use rustls::ServerConfig as Tls;

use crate::door::{Asks, Door};

const BYTES_A_SECOND: NonZeroU32 = NonZeroU32::MIN.saturating_add(2 * 1024 * 1024 - 1);
const ASKS_AGAIN_EVERY: Duration = Duration::from_mins(5);

pub struct Place {
    pub url: RelayUrl,
    pub listener: TcpListener,
    pub finds_addresses: Option<(SocketAddr, Tls)>,
}

pub struct Relay<A> {
    server: Server,
    door: Arc<Door<A>>,
}

pub struct Counts {
    pub inside: usize,
    pub refused: u64,
    pub megabytes: u64,
}

impl<A: Asks> Relay<A> {
    pub async fn open(place: Place, asks: A) -> io::Result<Self> {
        let door = Arc::new(Door::new(asks));
        let mut relay = RelayConfig::from_http_listener(place.listener)?;
        relay.access = door.clone();
        let urls = RelayUrls::new([place.url]);
        relay.relay_urls = Some(urls.map_err(|_| io::Error::other("the address"))?);
        let mut limit = ClientRateLimit::new(BYTES_A_SECOND);
        limit.max_burst_bytes = Some(BYTES_A_SECOND);
        let mut limits = Limits::default();
        limits.client_rx = Some(limit);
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
        Ok(Self { server, door })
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

    pub async fn ask_again(&self) {
        let gone = self.door.no_longer().await;
        if let Some(service) = self.server.relay_service() {
            for machine in gone {
                service.clients().disconnect(machine, None);
            }
        }
    }

    pub async fn keep_asking(&self) {
        loop {
            tokio::time::sleep(ASKS_AGAIN_EVERY).await;
            self.ask_again().await;
        }
    }
}
