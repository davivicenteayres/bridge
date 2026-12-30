use std::collections::BTreeMap;

use tokio::sync::watch;
use tokio::time::timeout;

use super::*;
use crate::called::Called;
use crate::roads::{Addresses, Bridged};
use crate::visits::{How, Path, Visits};

const SOON: Duration = Duration::from_secs(20);

struct Seen {
    watched: watch::Sender<bool>,
    asks: watch::Sender<usize>,
    addresses: Addresses,
    paths: Arc<Mutex<Vec<Path>>>,
}

fn visits(side: &Side) -> Seen {
    let (watched, asks) = (watch::Sender::new(true), watch::Sender::new(0));
    let (addresses, paths) = (Addresses::default(), Arc::default());
    let visits = Visits {
        host: Arc::clone(&side.host),
        endpoint: side.endpoint.clone(),
        relays: Vec::new(),
        addresses: addresses.clone(),
        bridges: side.bridges.clone(),
        watched: watched.subscribe(),
        person_asks: asks.subscribe(),
    };
    let told: Arc<Mutex<Vec<Path>>> = Arc::clone(&paths);
    tokio::spawn(visits.keep(move |what| {
        if let ToBridge::Path(path) = what {
            told.lock().unwrap().push(path);
        }
    }));
    Seen {
        watched,
        asks,
        addresses,
        paths,
    }
}

impl Seen {
    fn hows(&self) -> Vec<How> {
        self.paths.lock().unwrap().iter().map(|it| it.how).collect()
    }

    async fn until(&self, hows: &[How]) {
        let same = timeout(SOON, async {
            while self.hows() != hows {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        });
        assert!(same.await.is_ok(), "{:?}, not {hows:?}", self.hows());
    }
}

const A_WHILE: Duration = Duration::from_millis(700);

#[tokio::test]
async fn a_visit_finds_the_way_the_name_and_the_hour() {
    let Pair {
        sides: [a, b],
        clock,
    } = pair(true).await;
    a.goes_to_meet(&b).await.unwrap();
    assert_eq!(b.host.last_seen(a.keys.identity()), Some(NOW));
    clock.store(NOW + 60, Ordering::Relaxed);
    let there = b.keys.identity();
    let seen = visits(&a);
    tokio::time::sleep(A_WHILE).await;
    assert!(seen.hows().is_empty(), "nobody looked for it yet");
    seen.addresses.were_searched(&BTreeSet::from([there]));
    seen.until(&[How::None]).await;
    assert!(seen.addresses.put(there, b.address.clone()));
    seen.until(&[How::None, How::Direct]).await;
    assert_eq!(seen.paths.lock().unwrap()[1].last_seen, Some(NOW + 60));
    let listed = a.host.listed().await.remove(0);
    let here = Called::here();
    assert_eq!((listed.name, listed.system), (here.name, Some(here.system)));
    assert_eq!(b.host.last_seen(a.keys.identity()), Some(NOW + 60));
}

#[tokio::test]
async fn nobody_is_visited_unseen_or_while_a_person_asks() {
    let Pair { sides: [a, b], .. } = pair(true).await;
    a.goes_to_meet(&b).await.unwrap();
    let seen = visits(&a);
    seen.addresses
        .were_searched(&BTreeSet::from([b.keys.identity()]));
    seen.until(&[How::None]).await;
    seen.asks.send_replace(1);
    assert!(seen.addresses.put(b.keys.identity(), b.address.clone()));
    tokio::time::sleep(A_WHILE).await;
    seen.watched.send_replace(false);
    seen.asks.send_replace(0);
    tokio::time::sleep(A_WHILE).await;
    assert_eq!(seen.hows(), [How::None]);
    seen.watched.send_replace(true);
    seen.until(&[How::None, How::Direct]).await;
}

#[tokio::test]
async fn a_visit_under_way_leaves_when_a_person_asks_and_comes_back_after() {
    let Pair { sides: [a, b], .. } = pair(true).await;
    a.goes_to_meet(&b).await.unwrap();
    let there = b.keys.identity();
    b.endpoint.close().await;
    let silent = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    silent.set_nonblocking(true).unwrap();
    let place = TransportAddr::Ip(silent.local_addr().unwrap());
    let nowhere = EndpointAddr::from_parts(b.address.id, [place]);
    let knocks = || {
        let mut bytes = [0; 2048];
        std::iter::from_fn(|| silent.recv(&mut bytes).ok()).count()
    };
    let seen = visits(&a);
    assert!(seen.addresses.put(there, nowhere));
    tokio::time::sleep(A_WHILE).await;
    assert!(knocks() > 0);
    seen.asks.send_replace(1);
    tokio::time::sleep(A_WHILE).await;
    knocks();
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert_eq!(knocks(), 0, "it left");
    seen.asks.send_replace(0);
    let back = timeout(SOON, async {
        while knocks() == 0 {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    });
    assert!(back.await.is_ok(), "and came back");
}

#[tokio::test]
async fn one_that_showed_us_out_has_no_way() {
    let Pair { sides: [a, b], .. } = pair(true).await;
    a.goes_to_meet(&b).await.unwrap();
    let there = b.keys.identity();
    assert!(b.host.leave(a.keys.identity(), Leaving::Forgotten).await);
    let seen = visits(&a);
    assert!(seen.addresses.put(there, b.address.clone()));
    let is_out = timeout(SOON, async {
        while !a.bridges.has_shut_us_out(there) {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    });
    assert!(is_out.await.is_ok());
    seen.until(&[How::None]).await;
}

#[tokio::test]
async fn one_that_did_not_answer_and_calls_is_visited_at_once() {
    let Pair {
        sides: [a, b],
        clock,
    } = pair(true).await;
    a.goes_to_meet(&b).await.unwrap();
    let (ours, there) = (a.keys.identity(), b.keys.identity());
    let bridged = a.bridges.of(there).unwrap();
    let put = |exchange| {
        let other = Bridged {
            exchange,
            ..bridged.clone()
        };
        a.bridges.put(BTreeMap::from([(there, other)]));
    };
    put([0; 32]);
    let seen = visits(&a);
    assert!(seen.addresses.put(there, b.address.clone()));
    seen.until(&[How::None]).await;
    put(bridged.exchange);
    tokio::time::sleep(A_WHILE).await;
    assert_eq!(seen.hows(), [How::None]);
    clock.store(NOW + 60, Ordering::Relaxed);
    let said = b.host.transcript_for_tests(ours);
    let called = Caller::meet(&b.endpoint, a.address.clone(), &[], said).await;
    assert!(called.is_ok());
    seen.until(&[How::None, How::Direct]).await;
}
