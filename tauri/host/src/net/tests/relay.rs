use std::collections::BTreeSet;
use std::fmt;
use std::net::TcpListener;
use std::num::NonZeroU32;
use std::sync::{Arc, Mutex};

use iroh::{EndpointId, RelayUrl};
use iroh_relay::server::{
    Access, AccessControl, ClientRateLimit, ClientRequest, ConnectionId, Limits, RelayConfig,
    RelayUrls, Server, ServerConfig,
};

type May = Box<dyn Fn([u8; 32]) -> bool + Send + Sync>;

struct Door {
    may: May,
    inside: Mutex<Vec<(EndpointId, ConnectionId)>>,
}

impl fmt::Debug for Door {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Door")
    }
}

impl AccessControl for Door {
    async fn on_connect(&self, request: &ClientRequest) -> Access {
        let machine = request.endpoint_id();
        if !(self.may)(*machine.as_bytes()) {
            return Access::Deny { reason: None };
        }
        let one = (machine, request.connection_id());
        self.inside.lock().unwrap().push(one);
        Access::Allow
    }

    fn on_disconnect(&self, machine: EndpointId, connection: ConnectionId) {
        let one = (machine, connection);
        self.inside.lock().unwrap().retain(|it| *it != one);
    }
}

pub(crate) struct TestRelay {
    server: Server,
    door: Arc<Door>,
}

impl TestRelay {
    pub(crate) async fn open(
        url: &RelayUrl,
        listener: TcpListener,
        bytes_a_second: Option<NonZeroU32>,
        may: May,
    ) -> Self {
        let inside = Mutex::default();
        let door = Arc::new(Door { may, inside });
        let mut relay = RelayConfig::from_http_listener(listener).unwrap();
        relay.access = door.clone();
        relay.relay_urls = Some(RelayUrls::new([url.clone()]).unwrap());
        let mut limits = Limits::default();
        limits.client_rx = bytes_a_second.map(ClientRateLimit::new);
        relay.limits = limits;
        let mut config = ServerConfig::default();
        config.relay = Some(relay);
        let server = Server::spawn(config).await.unwrap();
        Self { server, door }
    }

    fn machines(&self) -> BTreeSet<EndpointId> {
        let inside = self.door.inside.lock().unwrap();
        inside.iter().map(|it| it.0).collect()
    }

    pub(crate) fn inside(&self) -> usize {
        self.machines().len()
    }

    pub(crate) fn ask_again(&self) {
        let service = self.server.relay_service().unwrap();
        for machine in self.machines() {
            if !(self.door.may)(*machine.as_bytes()) {
                service.clients().disconnect(machine, None);
            }
        }
    }

    pub(crate) fn bytes_sent(&self) -> u64 {
        self.server.metrics().server.bytes_sent.get()
    }
}
