use std::collections::BTreeSet;
use std::fs;
use std::time::Duration;

use iroh::{EndpointAddr, SecretKey};
use tokio::time::timeout;

use super::*;
use crate::net::{Guests, secured};
use crate::roster::tests::Folder;

const HOME: On = (Ipv4Addr::LOCALHOST, Ipv6Addr::LOCALHOST);
const NOW: u64 = 1_000_000_000;
const SOON: Duration = Duration::from_secs(10);

fn one(number: u8, port: u16) -> (MachineId, EndpointAddr) {
    let id = SecretKey::from_bytes(&[number; 32]).public();
    let place = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let address = EndpointAddr::new(id).with_ip_addr(place);
    (MachineId::new(*id.as_bytes()), address)
}

fn folder() -> Folder {
    let folder = Folder::new();
    fs::create_dir(&folder.0).unwrap();
    folder
}

fn known(address: &EndpointAddr, worked: u64) -> Known {
    Known {
        address: packed(address),
        worked,
    }
}

fn nobody_seen() -> watch::Receiver<BTreeMap<MachineId, u64>> {
    watch::Sender::default().subscribe()
}

async fn opens(ports: Ports) -> Endpoint {
    let build = || {
        let nobody = Guests::new([]);
        let builder = secured(SecretKey::from_bytes(&[1; 32]), &[], nobody);
        let builder = builder.clear_ip_transports();
        match ports {
            Ports { v4: None, .. } => builder.bind_addr("127.0.0.1:0").unwrap(),
            _ => builder,
        }
    };
    bind(build, HOME, ports).await.unwrap()
}

async fn until(is_so: impl Fn() -> bool) {
    let waits = timeout(SOON, async {
        while !is_so() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    });
    waits.await.unwrap();
}

#[tokio::test]
async fn one_that_opens_again_has_its_port_and_knows_where_the_others_were() {
    let folder = folder();
    let ((here, _), (there, address)) = (one(1, 1), one(2, 7000));
    let (gone, old) = one(3, 7001);
    let first = LastSeenAt::read(&folder.0, here);
    assert_eq!(first.ports(), Ports::default());
    let endpoint = opens(first.ports()).await;
    let ports = Ports::of(&endpoint);
    let addresses = Addresses::default();
    let keeps =
        tokio::spawn(first.keep(addresses.clone(), endpoint.clone(), nobody_seen(), || NOW));
    assert!(addresses.put(there, address.clone()) && addresses.put(gone, old));
    let kept = || LastSeenAt::read(&folder.0, here).kept;
    until(|| kept().addresses.len() == 2).await;
    addresses.keep_only(&BTreeSet::from([there]));
    until(|| kept().addresses.len() == 1).await;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let facts = fs::metadata(folder.0.join(FILE)).unwrap();
        assert_eq!(facts.permissions().mode() & 0o777, 0o600);
    }
    keeps.abort();
    endpoint.close().await;
    drop(endpoint);
    let mut again = LastSeenAt::read(&folder.0, here);
    assert_eq!(again.ports(), ports);
    let after = Addresses::default();
    again.tell(&after, &[], NOW);
    assert_eq!(after.of(there), Some(address.clone()));
    assert!(!after.is_fresh(there) && after.of(gone).is_none());
    assert!(after.put(there, address) && after.is_fresh(there));
    assert_eq!(Ports::of(&opens(ports).await), ports);
}

#[tokio::test]
async fn a_port_that_is_taken_is_waited_for_and_then_another_will_do() {
    let taken = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    let busy = taken.local_addr().unwrap().port();
    let ports = Ports {
        v4: Some(busy),
        v6: None,
    };
    let build = || {
        let nobody = Guests::new([]);
        let secret = SecretKey::from_bytes(&[1; 32]);
        secured(secret, &[], nobody).clear_ip_transports()
    };
    let start = Instant::now();
    let free_later = async {
        sleep(Duration::from_secs(1)).await;
        drop(taken);
    };
    let (endpoint, ()) = tokio::join!(bind(build, HOME, ports), free_later);
    let endpoint = endpoint.unwrap();
    assert_eq!(Ports::of(&endpoint), ports);
    let build_later = || {
        if start.elapsed() < Duration::from_secs(4) {
            build()
        } else {
            build().bind_addr("127.0.0.1:0").unwrap()
        }
    };
    let other = bind(build_later, HOME, ports).await.unwrap();
    assert_ne!(Ports::of(&other).v4, Some(busy));
}

#[tokio::test]
async fn another_identity_starts_with_nothing_and_a_newer_address_is_not_replaced() {
    let folder = folder();
    let ((here, _), (there, old), (_, new)) = (one(1, 1), one(2, 7000), one(2, 8000));
    let mut last = LastSeenAt::read(&folder.0, here);
    last.kept.addresses.insert(there, known(&old, NOW));
    last.kept.ports.v4 = Some(7);
    last.write().await;
    let other = LastSeenAt::read(&folder.0, one(9, 1).0);
    assert!(other.kept.addresses.is_empty() && other.ports() == Ports::default());
    let addresses = Addresses::default();
    assert!(addresses.put(there, new.clone()));
    LastSeenAt::read(&folder.0, here).tell(&addresses, &[], NOW);
    assert_eq!(addresses.of(there), Some(new));
    fs::write(folder.0.join(FILE), b"{\"owner\":").unwrap();
    assert!(LastSeenAt::read(&folder.0, here).kept.addresses.is_empty());
}

#[test]
fn an_address_lasts_a_week_after_it_last_worked_and_only_with_our_relay() {
    let folder = folder();
    let ((here, _), (there, address)) = (one(1, 1), one(2, 7000));
    let ours: RelayUrl = "https://ours.example".parse().unwrap();
    let foreign: RelayUrl = "https://foreign.example".parse().unwrap();
    let both = address.clone().with_relay_url(foreign.clone());
    let told = |known: Known, now| {
        let mut last = LastSeenAt::read(&folder.0, here);
        last.kept.addresses.insert(there, known);
        let addresses = Addresses::default();
        last.tell(&addresses, std::slice::from_ref(&ours), now);
        addresses.of(there)
    };
    let found = Some(address.clone());
    assert_eq!(told(known(&both, NOW), NOW + LASTS - 1), found);
    assert_eq!(told(known(&both, NOW), NOW + LASTS), None);
    assert_eq!(told(known(&both, NOW + 2 * WRITES_AFTER), NOW), None);
    let only = EndpointAddr::new(address.id).with_relay_url(foreign);
    assert_eq!(told(known(&only, NOW), NOW), None);
    let good = EndpointAddr::new(address.id).with_relay_url(ours.clone());
    assert_eq!(told(known(&good, NOW), NOW), Some(good));
}

#[test]
fn a_good_link_makes_it_last_and_silence_does_not() {
    let folder = folder();
    let ((here, _), (there, address), (_, moved)) = (one(1, 1), one(2, 7000), one(2, 8000));
    let mut last = LastSeenAt::read(&folder.0, here);
    let addresses = Addresses::default();
    assert!(addresses.put(there, address));
    let mut worked = |sightings: &[(MachineId, u64)], now| {
        let sightings = sightings.iter().copied().collect();
        last.gather(&addresses.seen().borrow(), &sightings, now);
        last.kept.addresses.get(&there).map(|it| it.worked)
    };
    assert_eq!(worked(&[], NOW), Some(NOW));
    assert_eq!(worked(&[(there, NOW + 60)], NOW + 60), Some(NOW));
    let later = NOW + WRITES_AFTER;
    assert_eq!(worked(&[(there, later)], later), Some(later));
    assert!(addresses.put(there, moved));
    assert_eq!(worked(&[(there, later)], later + 5), Some(later + 5));
    assert_eq!(worked(&[(there, later)], later + 5 + LASTS), None);
}
