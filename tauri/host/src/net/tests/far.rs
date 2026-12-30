use std::collections::{BTreeMap, BTreeSet};

use bridge_relay::door::Asks;
use bridge_relay::{Place, Relay};
use iroh::EndpointId;
use tokio::sync::watch;
use tokio::time::timeout;

use super::road::{Same, crossed};
use super::*;
use crate::hands::Orders;
use crate::hands::tests::conducting::pair;
use crate::hands::tests::moving::{AGENT, There};
use crate::link::ToBridge;
use crate::net::{PIECE_BY_THE_RELAY, Road, most_in_a_piece};
use crate::roads::{Addresses, Bridged, Bridges};
use crate::visits::{How, Visits};

const EXCHANGE: [u8; 32] = [7; 32];
const SOON: Duration = Duration::from_secs(30);

fn only_by_relay(builder: Builder) -> Builder {
    builder.clear_ip_transports()
}

fn by_both(builder: Builder) -> Builder {
    let builder = only_by_relay(builder).bind_addr("127.0.0.1:0");
    builder.unwrap()
}

struct Everyone;

impl Asks for Everyone {
    async fn may(&self, machines: &[EndpointId]) -> Option<BTreeSet<EndpointId>> {
        Some(machines.iter().copied().collect())
    }
}

pub(super) async fn our_relay<A: Asks>(asks: A) -> (RelayUrl, Relay<A>) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let place = format!("http://{}", listener.local_addr().unwrap());
    relay_at(place.parse().unwrap(), listener, asks).await
}

async fn relay_at<A: Asks>(
    url: RelayUrl,
    listener: std::net::TcpListener,
    asks: A,
) -> (RelayUrl, Relay<A>) {
    let place = Place {
        url: url.clone(),
        listener,
        finds_addresses: None,
        speeds: bridge_relay::gate::Speeds {
            total: 1 << 30,
            slow: 256 * 1024,
        },
    };
    (url, Relay::open(place, asks).await.unwrap())
}

async fn online(builder: Builder) -> Endpoint {
    let endpoint = builder.bind().await.unwrap();
    timeout(SOON, endpoint.online()).await.unwrap();
    endpoint
}

struct Far {
    house: House,
    endpoint: Endpoint,
    relays: Vec<RelayUrl>,
}

impl Far {
    async fn new(there: &There, relay: &RelayUrl, how: fn(Builder) -> Builder) -> Self {
        let rules = Rules {
            clock: Box::new(Moment::now),
            unproven_addresses: 8,
        };
        let relays = vec![relay.clone()];
        let bound = async |builder| {
            let endpoint = online(how(builder)).await;
            let address = EndpointAddr::new(endpoint.id()).with_relay_url(relay.clone());
            (endpoint, address)
        };
        let worker = Box::new(there.hands.clone());
        let house = House::hosting_at(rules, worker, Arc::default(), &relays, bound).await;
        house.host.keep_members(Box::new(Same));
        let guests = Guests::new([house.there]);
        let endpoint = online(how(secured(house.mac.clone(), &relays, guests))).await;
        Self {
            house,
            endpoint,
            relays,
        }
    }

    fn bridges(&self) -> Bridges {
        let bridges = Bridges::default();
        let bridged = Bridged {
            there: Role::Controls,
            exchange: EXCHANGE,
            name: "uma".to_owned(),
        };
        bridges.put(BTreeMap::from([(self.house.there, bridged)]));
        bridges
    }

    fn road(&self) -> Road<TestKey, TestKey> {
        let house = &self.house;
        house.host.set_role(Role::Controls);
        let (key, finger) = (house.key.again(), house.finger.again());
        let (endpoint, address) = (self.endpoint.clone(), house.address.clone());
        let road = Road::new(
            endpoint,
            address,
            self.relays.clone(),
            Role::Controls,
            key,
            finger,
        );
        road.of_bridge(self.bridges(), EXCHANGE)
    }

    async fn is_seen(&self) -> How {
        let addresses = Addresses::default();
        assert!(addresses.put(self.house.there, self.house.address.clone()));
        let (watched, asks) = (watch::Sender::new(true), watch::Sender::new(0));
        let visits = Visits {
            host: Arc::clone(&self.house.host),
            endpoint: self.endpoint.clone(),
            relays: self.relays.clone(),
            addresses,
            bridges: self.bridges(),
            watched: watched.subscribe(),
            person_asks: asks.subscribe(),
        };
        let (says, mut told) = tokio::sync::mpsc::unbounded_channel();
        let visiting = visits.keep(move |what| drop(says.send(what)));
        let seen = timeout(SOON, async {
            tokio::select! {
                () = visiting => None,
                what = told.recv() => what,
            }
        });
        match seen.await.unwrap() {
            Some(ToBridge::Path(path)) => path.how,
            what => panic!("{what:?}"),
        }
    }
}

#[tokio::test]
async fn far_from_home_an_order_and_an_agent_go_by_the_relay() {
    let (relay, _open) = our_relay(Everyone).await;
    for brings in [false, true] {
        let (here, there) = pair(brings);
        let far = Far::new(&there, &relay, only_by_relay).await;
        assert!(far.endpoint.bound_sockets().is_empty());
        assert_eq!(far.is_seen().await, How::Internet);
        let road = far.road();
        let step = crossed([&here, &there], brings, false, &far.house, &road).await;
        assert_eq!(step, PIECE_BY_THE_RELAY as u64);
        assert!(step <= 512 * 1024, "{step}");
        if !brings {
            let which = serde_json::json!({"agent": AGENT}).to_string();
            let stopped = road.order(Action::Stop, &which, &|| false).await;
            assert!(matches!(stopped, Ok(Outcome::Stopped(_))), "{stopped:?}");
        }
        assert_eq!(far.is_seen().await, How::Internet);
    }
}

#[tokio::test]
async fn two_that_meet_by_the_relay_find_the_direct_way() {
    let (relay, _open) = our_relay(Everyone).await;
    let (_here, there) = pair(false);
    let far = Far::new(&there, &relay, by_both).await;
    assert_eq!(far.is_seen().await, How::Direct);
}

struct Slowed;

impl Asks for Slowed {
    async fn may(&self, machines: &[EndpointId]) -> Option<BTreeSet<EndpointId>> {
        Some(machines.iter().copied().collect())
    }

    async fn passed(
        &self,
        _batch: &str,
        passed: &BTreeMap<EndpointId, u64>,
    ) -> Option<BTreeSet<EndpointId>> {
        Some(passed.keys().copied().collect())
    }
}

async fn relay_behind_a_front_door<A: Asks>(asks: A) -> (RelayUrl, Relay<A>) {
    let front = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", front.local_addr().unwrap());
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let door = listener.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((mut outside, _)) = front.accept().await {
            tokio::spawn(async move {
                let mut inside = tokio::net::TcpStream::connect(door).await?;
                tokio::io::copy_bidirectional(&mut outside, &mut inside).await
            });
        }
    });
    relay_at(url.parse().unwrap(), listener, asks).await
}

#[tokio::test]
async fn a_small_question_is_answered_while_a_slow_computer_sends_a_lot() {
    const ALPN: &[u8] = b"slow";
    let (relay, open) = relay_behind_a_front_door(Slowed).await;
    let secrets = [1, 2].map(|seed| SecretKey::from_bytes(&[seed; 32]));
    let ids = secrets
        .each_ref()
        .map(|it| MachineId::new(*it.public().as_bytes()));
    let [mine, theirs] = secrets;
    let bound = async |secret, other| {
        let builder = secured(secret, std::slice::from_ref(&relay), Guests::new([other]));
        online(only_by_relay(builder.alpns(vec![ALPN.to_vec()]))).await
    };
    let (here, there) = (bound(mine, ids[1]).await, bound(theirs, ids[0]).await);
    open.says_what_passed().await;
    let answers = tokio::spawn({
        let there = there.clone();
        async move {
            let line = there.accept().await.unwrap().await.unwrap();
            while let Ok((mut says, mut asked)) = line.accept_bi().await {
                tokio::spawn(async move {
                    let asked = asked.read_to_end(PIECE).await.unwrap();
                    says.write_all(&asked[..3]).await.unwrap();
                    says.finish().unwrap();
                });
            }
        }
    });
    let address = EndpointAddr::new(there.id()).with_relay_url(relay.clone());
    let line = here.connect(address, ALPN).await.unwrap();
    let asks = async |what: &[u8]| {
        let (mut says, mut heard) = line.open_bi().await.unwrap();
        says.write_all(what).await.unwrap();
        says.finish().unwrap();
        heard.read_to_end(64).await.unwrap()
    };
    let moves = async || loop {
        asks(&vec![7; most_in_a_piece(&line)]).await;
    };
    let (mut slowest, began) = (Duration::ZERO, tokio::time::Instant::now());
    let sees = async {
        while began.elapsed() < Duration::from_secs(25) {
            let asked = tokio::time::Instant::now();
            assert_eq!(asks(b"see").await, b"see");
            slowest = slowest.max(asked.elapsed());
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
    };
    tokio::select! {
        () = sees => {}
        _ = async { tokio::join!(moves(), moves(), moves()) } => unreachable!(),
    }
    assert_eq!(open.cut(), 0);
    assert!(slowest < Duration::from_secs(9), "{slowest:?}");
    let sent = open.bytes_sent();
    assert!(sent < 30 * 512 * 1024, "it was slow: {sent}");
    answers.abort();
}

#[tokio::test]
async fn a_piece_grows_as_soon_as_the_same_line_goes_direct() {
    let (relay, _open) = our_relay(Everyone).await;
    let secrets = [3, 4].map(|seed| SecretKey::from_bytes(&[seed; 32]));
    let ids = secrets
        .each_ref()
        .map(|it| MachineId::new(*it.public().as_bytes()));
    let [mine, theirs] = secrets;
    let bound = async |secret, other| {
        let guests = Guests::new([other]);
        online(by_both(secured(
            secret,
            std::slice::from_ref(&relay),
            guests,
        )))
        .await
    };
    let (here, there) = (bound(mine, ids[1]).await, bound(theirs, ids[0]).await);
    let address = EndpointAddr::new(there.id()).with_relay_url(relay.clone());
    let meets = async { there.accept().await.unwrap().await.unwrap() };
    let (line, _held) = tokio::join!(here.connect(address, ALPN), meets);
    let line = line.unwrap();
    assert_eq!(most_in_a_piece(&line), PIECE_BY_THE_RELAY);
    let grows = async {
        while most_in_a_piece(&line) != PIECE {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    timeout(SOON, grows).await.unwrap();
}
