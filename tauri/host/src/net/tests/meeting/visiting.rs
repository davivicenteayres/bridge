use std::collections::BTreeMap;

use tokio::sync::watch;
use tokio::time::timeout;

use super::*;
use crate::about_you::{AboutYou, Entered};
use crate::called::Called;
use crate::login::Provider;
use crate::names::Names;
use crate::photo::{BYTES, Photo};
use crate::roads::{Addresses, Bridged};
use crate::visits::{How, Path, Visits};

const SOON: Duration = Duration::from_secs(20);

pub(super) struct Seen {
    watched: watch::Sender<bool>,
    asks: watch::Sender<usize>,
    stirs: watch::Sender<u64>,
    pub(super) addresses: Addresses,
    paths: Arc<Mutex<Vec<Path>>>,
}

pub(super) fn visits(side: &Side) -> Seen {
    let (watched, asks) = (watch::Sender::new(true), watch::Sender::new(0));
    let stirs = watch::Sender::new(0);
    let (addresses, paths) = (Addresses::default(), Arc::default());
    let visits = Visits {
        host: Arc::clone(&side.host),
        endpoint: side.endpoint.clone(),
        relays: Vec::new(),
        addresses: addresses.clone(),
        bridges: side.bridges.clone(),
        watched: watched.subscribe(),
        person_asks: asks.subscribe(),
        stirred: stirs.subscribe(),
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
        stirs,
        addresses,
        paths,
    }
}

impl Seen {
    fn hows(&self) -> Vec<How> {
        self.paths.lock().unwrap().iter().map(|it| it.how).collect()
    }

    pub(super) async fn until(&self, hows: &[How]) {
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

#[tokio::test]
async fn one_that_did_not_answer_is_visited_at_once_when_something_changes_here() {
    let Pair { sides: [a, b], .. } = pair(true).await;
    a.goes_to_meet(&b).await.unwrap();
    let there = b.keys.identity();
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
    let said = a.host.transcript_for_tests(there);
    let of_the_person = Caller::meet(&a.endpoint, b.address.clone(), &[], said);
    let of_the_person = of_the_person.await.unwrap();
    tokio::time::sleep(A_WHILE).await;
    assert_eq!(seen.hows(), [How::None], "nothing changed yet");
    crate::stirs::stir(&seen.stirs);
    seen.until(&[How::None, How::Direct]).await;
    assert!(of_the_person.who_are_you().await.is_ok(), "it was cut");
}

pub(super) fn knows_the_person(side: &Side) -> Arc<AboutYou> {
    let fetches = Box::new(|_| -> Pin<Box<dyn Future<Output = _> + Send>> {
        Box::pin(std::future::pending())
    });
    let here = side.keys.identity();
    let about = AboutYou::at(&side.folder.0, here, Box::new(|| NOW), fetches);
    side.host.keep_about_you(Arc::clone(&about));
    about.entered(Entered {
        account: Some("one".to_owned()),
        with: Provider::GitHub,
        name: None,
        photo: None,
    });
    about
}

#[tokio::test]
async fn a_visit_brings_the_name_and_the_photo_of_the_person_and_then_that_it_was_removed() {
    let Pair { sides: [a, b], .. } = pair(true).await;
    let (here, there) = (knows_the_person(&a), knows_the_person(&b));
    let photo = Photo::of((0..=255).cycle().take(BYTES).collect()).unwrap();
    there.rename("Meu").unwrap();
    there.choose_photo(Some(photo.clone())).unwrap();
    a.goes_to_meet(&b).await.unwrap();
    let seen = visits(&a);
    assert!(seen.addresses.put(b.keys.identity(), b.address.clone()));
    seen.until(&[How::Direct]).await;
    let you = here.you();
    assert_eq!((you.name.as_deref(), you.photo), (Some("Meu"), Some(photo)));
    there.choose_photo(None).unwrap();
    seen.watched.send_replace(false);
    tokio::time::sleep(Duration::from_millis(50)).await;
    seen.watched.send_replace(true);
    let is_gone = timeout(SOON, async {
        while here.you().photo.is_some() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    });
    assert!(is_gone.await.is_ok());
}

#[tokio::test]
async fn only_one_that_controls_and_still_has_the_bridge_hears_of_the_person() {
    let Pair { sides: [a, b], .. } = pair(true).await;
    let about = knows_the_person(&b);
    about.rename("Meu").unwrap();
    about
        .choose_photo(Some(Photo::of(vec![1; BYTES]).unwrap()))
        .unwrap();
    let stamp = about.told().has_photo.unwrap().stamp;
    a.goes_to_meet(&b).await.unwrap();
    let said = a.host.transcript_for_tests(b.keys.identity());
    let line = Caller::meet(&a.endpoint, b.address.clone(), &[], said);
    let line = line.await.unwrap();
    assert_eq!(line.about_you().await, Ok(about.told()));
    assert!(line.photo_of_you(stamp).await.is_ok());
    let other = Photo::of(vec![2; BYTES]).unwrap();
    about.choose_photo(Some(other)).unwrap();
    assert!(line.photo_of_you(stamp).await.is_err());
    about.choose_photo(None).unwrap();
    assert!(line.photo_of_you(stamp).await.is_err());
    assert!(a.host.about_you_with(b.keys.identity()).await.is_none());
    assert!(
        b.host
            .about_you_with(MachineId::new([9; 32]))
            .await
            .is_none()
    );
    let unknown = Caller::dial(&a.endpoint, b.address.clone(), &[]).await;
    assert!(unknown.unwrap().about_you().await.is_err());
    b.host.leave(a.keys.identity(), Leaving::Forgotten).await;
    assert!(b.host.about_you_with(a.keys.identity()).await.is_none());
}

#[tokio::test]
async fn only_one_that_controls_is_told_the_names_of_the_others() {
    let computers = [computer(), computer_that(Role::Receives)];
    let opens: Opens = |builder| Box::pin(at_home(builder));
    let Pair { sides: [a, b], .. } = pair_of(computers, true, opens).await;
    a.goes_to_meet(&b).await.unwrap();
    let said = a.host.transcript_for_tests(b.keys.identity());
    let line = Caller::meet(&a.endpoint, b.address.clone(), &[], said);
    assert_eq!(line.await.unwrap().your_names().await, Ok(Vec::new()));
    let back = b.host.transcript_for_tests(a.keys.identity());
    let line = Caller::meet(&b.endpoint, a.address.clone(), &[], back);
    assert!(line.await.unwrap().your_names().await.is_err());
    let unknown = Caller::dial(&a.endpoint, b.address.clone(), &[]).await;
    assert!(unknown.unwrap().your_names().await.is_err());
    b.host.leave(a.keys.identity(), Leaving::Forgotten).await;
    let gone = Caller::dial(&a.endpoint, b.address.clone(), &[]).await;
    let asks = async { gone.ok()?.your_names().await.ok() };
    assert!(asks.await.is_none());
}

#[tokio::test]
async fn a_visit_asks_for_names_only_to_one_that_controls() {
    for role in [Role::Controls, Role::Receives] {
        let opens: Opens = |builder| Box::pin(at_home(builder));
        let Pair { sides: [a, b], .. } =
            pair_of([computer(), computer_that(role)], true, opens).await;
        a.goes_to_meet(&b).await.unwrap();
        let (seen, there) = (visits(&a), b.keys.identity());
        assert!(seen.addresses.put(there, b.address.clone()));
        seen.until(&[How::Direct]).await;
        assert_eq!(a.host.told_names().has_heard(there), role == Role::Controls);
    }
}

#[tokio::test]
async fn another_computer_at_a_remembered_address_gets_nothing() {
    let Pair { sides: [a, b], .. } = pair(true).await;
    let (there, secret) = computer();
    let guests = Guests::new([a.keys.identity()]);
    let other = at_home(secured(secret, &[], guests)).await;
    let port = other.bound_sockets()[0].port();
    let said = a.host.transcript_for_tests(b.keys.identity());
    for (id, lets_in) in [(b.address.id, false), (other.id(), true)] {
        let address = EndpointAddr::new(id).with_ip_addr(([127, 0, 0, 1], port).into());
        let calls = Caller::meet(&a.endpoint, address, &[], said);
        let hears = async {
            let line = other.accept().await.unwrap().await;
            if let Ok(line) = &line {
                line.close(0_u32.into(), &[]);
            }
            line.is_ok()
        };
        let both = timeout(SOON, async { tokio::join!(calls, hears) }).await;
        let (called, heard) = both.unwrap();
        assert!(called.is_err());
        assert_eq!(heard, lets_in);
    }
    assert_eq!(
        there.card().identity,
        MachineId::new(*other.id().as_bytes())
    );
}

#[tokio::test]
async fn the_name_the_person_gives_a_computer_shows_at_once_and_only_while_it_is_there() {
    let Pair { sides: [a, b], .. } = pair(true).await;
    let folder = Folder::new();
    std::fs::create_dir(&folder.0).unwrap();
    let there = b.keys.identity();
    let stranger = MachineId::new([9; 32]);
    let before = Names::at(&folder.0);
    before.give(stranger, "Antigo").unwrap();
    a.host.keep_names(before).await;
    assert_eq!(Names::at(&folder.0).of(stranger), None);
    let (told, mut hears) = tokio::sync::mpsc::unbounded_channel();
    let tells = move |what| drop(told.send(what));
    tokio::spawn(keep_telling(Arc::clone(&a.host), a.bridges.seen(), tells));
    let own = a.host.listed().await.remove(0).name;
    for (given, shown) in [("Sala", Some("Sala".to_owned())), ("", own)] {
        a.host.name_computer(there, given.to_owned()).await.unwrap();
        let shows = async {
            while let Some(what) = hears.recv().await {
                if matches!(&what, ToBridge::Computers(all) if all[0].name == shown) {
                    return;
                }
            }
        };
        timeout(SOON, shows).await.unwrap();
    }
    let not_there = a.host.name_computer(stranger, "Sala".to_owned()).await;
    assert_eq!(not_there, Err(crate::account::Why::NotThere));
}
