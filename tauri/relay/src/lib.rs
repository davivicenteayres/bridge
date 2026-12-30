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
const LOOKS_AGAIN_AFTER: Duration = Duration::from_millis(50);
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
        let asks = async {
            loop {
                tokio::time::sleep(ASKS_AGAIN_EVERY).await;
                self.ask_again().await;
            }
        };
        tokio::join!(asks, self.keep_few_each());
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
    use std::collections::BTreeSet;

    use iroh_base::{EndpointId, SecretKey};
    use iroh_dns::dns::DnsResolver;
    use iroh_relay::client::{Client, ClientBuilder};
    use iroh_relay::protos::relay::{ClientToRelayMsg, RelayToClientMsg};
    use n0_future::{SinkExt, StreamExt};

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

    #[tokio::test]
    async fn one_computer_keeps_two_connections_however_many_it_opens() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url: RelayUrl = format!("http://{}", listener.local_addr().unwrap())
            .parse()
            .unwrap();
        let place = Place {
            url: url.clone(),
            listener,
            finds_addresses: None,
        };
        let relay = Relay::open(place, Everyone).await.unwrap();
        let secret = SecretKey::from_bytes(&[1; 32]);
        let person = async {
            let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
            let tls = rustls::ClientConfig::builder_with_provider(provider)
                .with_safe_default_protocol_versions()
                .unwrap()
                .with_root_certificates(rustls::RootCertStore::empty())
                .with_no_client_auth();
            let builder = ClientBuilder::new(url, secret, DnsResolver::new());
            let builder = builder.tls_client_config(tls);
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
}
