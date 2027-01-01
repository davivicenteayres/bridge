use std::rc::Rc;
use std::sync::Mutex;
use std::time::SystemTime;

use fake_accounts::Fake;
use iroh::Watcher;
use iroh::tls::CaTlsConfig;
use rustls::pki_types::CertificateDer;
use rustls::pki_types::pem::PemObject;
use tokio::time::timeout;

use super::*;
use crate::client::{Server, ServerError};
use crate::forgetting::mailed;
use crate::joining::tests::server::{
    Loses, NAME, accounts_at, accounts_in, accounts_with, line_to,
};
use crate::net::tests::far::our_relay;
use crate::net::with_relays_later;
use crate::post::Post;
use crate::roads::{Addresses, Settler};
use crate::touch::{Answers, Settles, State, Touch};

const SOON: Duration = Duration::from_secs(40);

pub(super) type Signs = Box<dyn Fn(&str) -> Vec<u8>>;

pub(super) fn touch(
    side: &Side,
    place: &str,
    lost: Option<&'static str>,
) -> Touch<Loses, Signs, Settler> {
    touch_by(side, line_to(place, lost))
}

fn server_of(side: &Side, line: Loses) -> Server<Loses, Signs> {
    let secret = side.endpoint.secret_key().clone();
    let sign: Signs = Box::new(move |text| secret.sign(text.as_bytes()).to_bytes().to_vec());
    Server::new(line, NAME.to_owned(), side.keys.identity(), sign)
}

fn touch_by<H>(side: &Side, line: Loses) -> Touch<Loses, Signs, H> {
    let server = server_of(side, line);
    Touch {
        host: Arc::clone(&side.host),
        endpoint: side.endpoint.clone(),
        relays: Vec::new(),
        addresses: Addresses::default(),
        bridges: side.bridges.clone(),
        post: Post::new(server).unwrap(),
        settles: None,
        entered: Arc::default(),
        watched: tokio::sync::watch::Sender::default().subscribe(),
        stirred: tokio::sync::watch::Sender::default().subscribe(),
        server_is_back: Arc::default(),
        is_relayed: false,
        about: None,
        inside: None,
    }
}

pub(super) async fn until(is_so: impl Fn() -> bool) {
    while !is_so() {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

#[tokio::test]
async fn two_that_joined_find_each_other_with_no_address_given() {
    for lost in [None, Some("/v1/addresses"), Some("/v1/address-put")] {
        let Pair { sides: [a, b], .. } = pair(true).await;
        let ids = [a.keys.identity(), b.keys.identity()];
        let (place, _fake) = accounts_with(ids).await;
        let (of_a, of_b) = (touch(&a, &place, lost), touch(&b, &place, lost));
        let addresses = [of_a.addresses.clone(), of_b.addresses.clone()];
        let both = || {
            let knows = addresses[0].of(ids[1]).is_some() && addresses[1].of(ids[0]).is_some();
            knows && a.has(&b) && b.has(&a)
        };
        let met = timeout(SOON, async {
            tokio::select! {
                () = of_a.keep(|_| ()) => {}
                () = of_b.keep(|_| ()) => {}
                () = until(both) => {}
            }
        });
        assert!(met.await.is_ok(), "{lost:?}");
        assert!(matches!(a.sees(&b).await, Ok(Answer::Seen(_))));
    }
}

async fn may_cancel(side: &Side, place: &str) -> bool {
    let server = server_of(side, line_to(place, None));
    let seen: serde_json::Value = server.ask("account", &serde_json::json!({})).await.unwrap();
    seen["mayCancel"].as_bool().unwrap()
}

#[tokio::test]
async fn a_bridge_still_waiting_is_said_with_its_true_role() {
    for role in [Role::Controls, Role::Receives] {
        let there = computer_that(role);
        let opens: Opens = |builder| Box::pin(at_home(builder));
        let Pair { sides: [a, b], .. } = pair_of([computer(), there], true, opens).await;
        let (place, _fake) = accounts_with([a.keys.identity(), b.keys.identity()]).await;
        let lines = [line_to(&place, None), line_to(&place, None)];
        let heard = lines.each_ref().map(|it| Rc::clone(&it.heard));
        let [to_a, to_b] = lines;
        let of_a: Touch<_, _, Settler> = touch_by(&a, to_a);
        let of_b: Touch<_, _, Settler> = touch_by(&b, to_b);
        let have_said = || {
            let mut heard = heard.iter().map(|it| it.borrow());
            heard.all(|it| it.iter().any(|it| it == "/v1/say-bridge")) && a.has(&b)
        };
        let met = timeout(SOON, async {
            tokio::select! {
                () = of_a.keep(|_| ()) => {}
                () = of_b.keep(|_| ()) => {}
                () = until(have_said) => {}
            }
        });
        assert!(met.await.is_ok(), "{role:?}");
        assert!(may_cancel(&a, &place).await, "{role:?}");
        let has_power = may_cancel(&b, &place).await;
        assert_eq!(has_power, role == Role::Controls, "{role:?}");
    }
}

#[tokio::test]
async fn with_no_bridge_nothing_is_asked_and_the_address_is_forgotten() {
    let Pair { sides: [a, b], .. } = pair(true).await;
    let nowhere = "http://127.0.0.1:9";
    let of_a = touch(&a, nowhere, None);
    let addresses = of_a.addresses.clone();
    let there = b.keys.identity();
    assert!(addresses.put(there, b.address.clone()));
    assert!(a.host.leave(there, Leaving::TakenOut).await);
    let said = Mutex::new(Vec::new());
    let says = |state: &State| said.lock().unwrap().push(state.clone());
    let kept = of_a.keep(says);
    assert!(timeout(Duration::from_secs(2), kept).await.is_err());
    assert_eq!(addresses.of(there), None);
    assert!(said.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_server_that_does_not_answer_is_said_once() {
    let Pair { sides: [a, b], .. } = pair(true).await;
    let said = Mutex::new(Vec::new());
    let says = |state: &State| said.lock().unwrap().push(state.failed.clone());
    let of_a = touch(&a, "http://127.0.0.1:9", None);
    let addresses = of_a.addresses.clone();
    assert!(!addresses.was_searched(b.keys.identity()));
    let kept = of_a.keep(says);
    assert!(timeout(Duration::from_secs(9), kept).await.is_err());
    assert_eq!(*said.lock().unwrap(), [Some(ServerError::NoAnswer)]);
    assert!(addresses.was_searched(b.keys.identity()));
}

#[tokio::test]
async fn a_network_that_comes_back_starts_the_wait_over() {
    let Pair { sides: [a, _b], .. } = pair(true).await;
    let line = line_to("http://127.0.0.1:9", None);
    line.is_down.set(true);
    let heard = Rc::clone(&line.heard);
    let of_a: Touch<_, _, Settler> = touch_by(&a, line);
    let asked_after_it_came_back = async {
        tokio::time::sleep(Duration::from_secs(10)).await;
        let before = heard.borrow().len();
        let new = "203.0.113.7:4433".parse().unwrap();
        a.endpoint.add_external_addr(new).await;
        tokio::time::sleep(Duration::from_secs(7)).await;
        heard.borrow().len() - before
    };
    tokio::select! {
        () = of_a.keep(|_| ()) => unreachable!(),
        asked = asked_after_it_came_back => assert!(asked >= 2, "{asked}"),
    }
}

#[tokio::test]
async fn a_server_that_comes_back_says_that_something_changed_here() {
    let Pair { sides: [a, b], .. } = pair(true).await;
    let (place, _fake) = accounts_with([a.keys.identity(), b.keys.identity()]).await;
    let line = line_to(&place, None);
    let is_down = Rc::clone(&line.is_down);
    is_down.set(true);
    let of_a: Touch<_, _, Settler> = touch_by(&a, line);
    let is_back = Arc::clone(&of_a.server_is_back);
    let comes_back = async {
        let early = timeout(Duration::from_secs(4), is_back.notified()).await;
        assert!(early.is_err(), "it is still down");
        is_down.set(false);
        timeout(Duration::from_secs(20), is_back.notified()).await
    };
    tokio::select! {
        () = of_a.keep(|_| ()) => unreachable!(),
        told = comes_back => assert!(told.is_ok(), "nobody was told"),
    }
}

#[tokio::test]
async fn one_that_never_answers_holds_back_no_round() {
    let Pair { sides: [a, b], .. } = pair(true).await;
    let silent = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    let place = TransportAddr::Ip(silent.local_addr().unwrap());
    let nowhere = EndpointAddr::from_parts(b.address.id, [place]);
    let (place, _fake) = accounts_with([a.keys.identity(), b.keys.identity()]).await;
    let line = line_to(&place, None);
    let heard = Rc::clone(&line.heard);
    let of_a: Touch<_, _, Settler> = touch_by(&a, line);
    assert!(of_a.addresses.put(b.keys.identity(), nowhere));
    let kept = of_a.keep(|_| ());
    assert!(timeout(Duration::from_secs(8), kept).await.is_err());
    let rounds = heard
        .borrow()
        .iter()
        .filter(|it| *it == "/v1/addresses")
        .count();
    assert!(rounds >= 2, "{rounds}");
}

#[derive(Clone, Default)]
struct Slow {
    begun: Arc<AtomicU64>,
    breaks: bool,
}

impl Settles for Slow {
    fn is_open_with(&self, _machine: MachineId) -> bool {
        true
    }

    async fn settle(&self, _machine: MachineId) {
        let before = self.begun.fetch_add(1, Ordering::Relaxed);
        assert!(!self.breaks || before > 0, "the first one breaks");
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
}

async fn settling(side: &Side, other: &Side, slow: &Slow) -> Touch<Loses, Signs, Slow> {
    side.goes_to_meet(other).await.unwrap();
    let mut touch = touch_by(side, line_to("http://127.0.0.1:9", None));
    let there = other.keys.identity();
    assert!(touch.addresses.put(there, other.address.clone()));
    touch.settles = Some(slow.clone());
    touch
}

#[tokio::test]
async fn a_bridge_cut_while_a_move_ends_does_not_make_it_spin() {
    let Pair { sides: [a, b], .. } = pair(true).await;
    let slow = Slow::default();
    let touch = settling(&a, &b, &slow).await;
    let mut kept = std::pin::pin!(touch.keep(|_| ()));
    let mut turns = 0;
    let counted = std::future::poll_fn(|context| {
        turns += 1;
        kept.as_mut().poll(context)
    });
    let cut = async {
        until(|| slow.begun.load(Ordering::Relaxed) == 1).await;
        a.bridges.cut(b.keys.identity());
        tokio::time::sleep(Duration::from_secs(9)).await;
    };
    tokio::select! {
        () = counted => {}
        () = cut => {}
    }
    assert_eq!(slow.begun.load(Ordering::Relaxed), 1);
    assert!(turns < 200, "{turns}");
}

#[tokio::test]
async fn one_that_breaks_is_tried_again() {
    let Pair { sides: [a, b], .. } = pair(true).await;
    let slow = Slow {
        breaks: true,
        ..Slow::default()
    };
    let kept = settling(&a, &b, &slow).await.keep(|_| ());
    let again = timeout(SOON, async {
        tokio::select! {
            () = kept => {}
            () = until(|| slow.begun.load(Ordering::Relaxed) == 2) => {}
        }
    });
    assert!(again.await.is_ok());
}

#[tokio::test]
async fn one_told_later_still_hears_who_was_forgotten() {
    let Pair { sides: [a, b], .. } = pair(true).await;
    a.goes_to_meet(&b).await.unwrap();
    let gone = both_know([&a, &b], &computer().0);
    let of_a = touch(&a, "http://127.0.0.1:9", None);
    let addresses = of_a.addresses.clone();
    let there = b.keys.identity();
    let told = async {
        assert!(a.host.leave(gone, Leaving::Forgotten).await);
        tokio::time::sleep(Duration::from_millis(500)).await;
        assert!(!b.list.lock().unwrap().has_forgotten(gone));
        assert!(addresses.put(there, b.address.clone()));
        while !a.host.not_told().await.is_empty() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    let told = timeout(SOON, async {
        tokio::select! {
            () = of_a.keep(|_| ()) => {}
            () = told => {}
        }
    });
    assert!(told.await.is_ok());
    assert!(b.list.lock().unwrap().has_forgotten(gone));
}

#[tokio::test]
async fn with_no_way_to_meet_the_mail_still_shows_the_thief_out() {
    let Pair { sides: [a, b], .. } = pair(true).await;
    a.goes_to_meet(&b).await.unwrap();
    let (ours, theirs) = (a.keys.identity(), b.keys.identity());
    let thief = computer().0;
    let stolen = both_know([&a, &b], &thief);
    assert!(b.host.hear_one(stolen, &word(&thief, ours)).is_some());
    assert!(a.host.leave(stolen, Leaving::Forgotten).await);
    let (place, _fake) = accounts_with([ours, theirs]).await;
    let (mut of_a, mut of_b) = (touch(&a, &place, None), touch(&b, &place, None));
    for (one, with) in [(&of_a, theirs), (&of_b, ours)] {
        one.post.says_bridge_for_tests(with).await;
    }
    for turn in 0..4 {
        for (side, touch) in [(&a, &mut of_a), (&b, &mut of_b)] {
            let out = side.host.forgotten_by().await.into_iter().collect();
            let round = touch.trade(&side.bridges.machines(), &out, turn).await;
            assert_eq!(round.unwrap().failed, None);
        }
    }
    assert_eq!(a.host.forgotten_by().await, [theirs]);
    assert!(b.list.lock().unwrap().has_forgotten(stolen));
    assert!(!b.host.guests().has(stolen));
    let (none, out) = (BTreeSet::new(), BTreeSet::from([theirs]));
    let round = of_a.trade(&none, &out, 4).await;
    assert_eq!(round.unwrap().failed, None);
    assert!(a.host.not_told().await.is_empty(), "the answer came too");
}

#[tokio::test]
async fn who_already_showed_us_out_is_still_told_who_we_forget_later() {
    let Pair { sides: [a, b], .. } = pair(true).await;
    a.goes_to_meet(&b).await.unwrap();
    let (ours, theirs) = (a.keys.identity(), b.keys.identity());
    let thief = computer().0;
    let stolen = both_know([&a, &b], &thief);
    assert!(b.host.hear_one(stolen, &word(&thief, ours)).is_some());
    let of_a = touch(&a, "http://127.0.0.1:9", None);
    assert!(of_a.addresses.put(theirs, b.address.clone()));
    a.bridges.shut_us_out(theirs);
    let owner = async {
        while a.host.forgotten_by().await.is_empty() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        assert!(b.host.guests().has(stolen));
        assert!(a.host.leave(stolen, Leaving::Forgotten).await);
        let missing = a.host.not_told().await;
        assert_eq!(missing[0].not_told, BTreeSet::from([theirs]));
        while !a.host.not_told().await.is_empty() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    let told = timeout(SOON, async {
        tokio::select! {
            () = of_a.keep(|_| ()) => {}
            () = owner => {}
        }
    });
    assert!(told.await.is_ok());
    let back = Caller::knock(&b.endpoint, a.address.clone(), &[]).await;
    assert!(back.is_err(), "we call it, it does not call us");
    assert!(b.list.lock().unwrap().has_forgotten(stolen));
    assert!(!b.host.guests().has(stolen));
}

#[tokio::test]
async fn one_refused_at_the_door_goes_to_hear_why_by_itself() {
    let Pair { sides: [a, b], .. } = pair(true).await;
    a.goes_to_meet(&b).await.unwrap();
    let there = b.keys.identity();
    assert!(b.host.leave(a.keys.identity(), Leaving::Forgotten).await);
    let of_a = touch(&a, "http://127.0.0.1:9", None);
    assert!(of_a.addresses.put(there, b.address.clone()));
    let knows = async {
        assert_eq!(a.stops_one_at(&b).await, Err(Lost::Forgotten));
        while a.host.forgotten_by().await.is_empty() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    let knows = timeout(SOON, async {
        tokio::select! {
            () = of_a.keep(|_| ()) => {}
            () = knows => {}
        }
    });
    assert!(knows.await.is_ok());
    assert_eq!(a.host.forgotten_by().await, [there]);
}

#[tokio::test]
async fn mail_the_disk_did_not_keep_is_not_read() {
    let Pair { sides: [a, b], .. } = pair(true).await;
    a.goes_to_meet(&b).await.unwrap();
    let (ours, gone) = (a.keys.identity(), both_know([&a, &b], &computer().0));
    assert!(a.host.leave(gone, Leaving::Forgotten).await);
    let notice = a.list.lock().unwrap().notice_of(gone).unwrap();
    let mail = mailed(&[notice]);
    let in_the_way = b.folder.0.join("computers.json.next");
    std::fs::create_dir(&in_the_way).unwrap();
    assert!(!b.host.reads_mail(ours, &mail).await);
    std::fs::remove_dir(&in_the_way).unwrap();
    assert!(b.host.reads_mail(ours, &mail).await);
    assert!(b.list.lock().unwrap().has_forgotten(gone));
}

async fn switch(place: Arc<Mutex<String>>) -> (String, Arc<tokio::sync::Notify>) {
    let door = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let here = format!("http://{}", door.local_addr().unwrap());
    let cuts = Arc::new(tokio::sync::Notify::new());
    let cut = Arc::clone(&cuts);
    tokio::spawn(async move {
        let mut open = tokio::task::JoinSet::new();
        loop {
            tokio::select! {
                () = cut.notified() => open = tokio::task::JoinSet::new(),
                Ok((mut from, _)) = door.accept() => {
                    let there = place.lock().unwrap().replace("http://", "");
                    open.spawn(async move {
                        let mut to = tokio::net::TcpStream::connect(there).await.unwrap();
                        let _ = tokio::io::copy_bidirectional(&mut from, &mut to).await;
                    });
                }
            }
        }
    });
    (here, cuts)
}

#[tokio::test]
async fn whoever_enters_the_account_again_finds_the_other_in_seconds() {
    for were_in in [false, true] {
        let Pair { sides: [a, b], .. } = pair(true).await;
        a.goes_to_meet(&b).await.unwrap();
        let (ours, theirs) = (a.keys.identity(), b.keys.identity());
        let strangers = [8, 9].map(|it| MachineId::new([it; 32]));
        let first = if were_in { [ours, theirs] } else { strangers };
        let (deleted, _one) = accounts_with(first).await;
        let (entered, _two) = accounts_with([ours, theirs]).await;
        let place = Arc::new(Mutex::new(deleted));
        let (through, cuts) = switch(Arc::clone(&place)).await;
        let (of_a, of_b) = (touch(&a, &through, None), touch(&b, &through, None));
        let wakes = [Arc::clone(&of_a.entered), Arc::clone(&of_b.entered)];
        let addresses = [of_a.addresses.clone(), of_b.addresses.clone()];
        let person = async {
            let found = || addresses[0].of(theirs).is_some() && addresses[1].of(ours).is_some();
            if were_in {
                wakes.iter().for_each(|it| it.notify_one());
                until(found).await;
            } else {
                tokio::time::sleep(Duration::from_secs(5)).await;
                assert!(!found());
            }
            addresses
                .iter()
                .for_each(|it| it.keep_only(&BTreeSet::new()));
            *place.lock().unwrap() = entered;
            cuts.notify_one();
            let begun = tokio::time::Instant::now();
            wakes.iter().for_each(|it| it.notify_one());
            until(found).await;
            begun.elapsed()
        };
        let found = timeout(SOON, async {
            tokio::select! {
                () = of_a.keep(|_| ()) => unreachable!(),
                () = of_b.keep(|_| ()) => unreachable!(),
                took = person => took,
            }
        });
        let took = found.await.unwrap();
        assert!(took < Duration::from_secs(15), "{took:?}");
    }
}

type Watching = Touch<Loses, Signs, Settler>;

fn far_apart(builder: Builder) -> Pin<Box<dyn Future<Output = Endpoint> + Send>> {
    let builder = with_relays_later(builder).clear_ip_transports();
    Box::pin(async { builder.bind().await.unwrap() })
}

async fn while_both_keep(both: [Watching; 2], says: impl Fn(&State), person: impl Future) {
    let [of_a, of_b] = both;
    let met = timeout(SOON, async {
        tokio::select! {
            () = of_a.keep(&says) => unreachable!(),
            () = of_b.keep(&says) => unreachable!(),
            _ = person => {}
        }
    });
    assert!(met.await.is_ok());
}

fn with_relay(side: &Side, place: &str, relay: &RelayUrl) -> Watching {
    Touch {
        relays: vec![relay.clone()],
        ..touch(side, place, None)
    }
}

#[tokio::test]
async fn two_far_apart_open_with_no_bridge_join_and_meet_by_our_relay() {
    let Pair { sides: [a, b], .. } = pair_that(true, far_apart).await;
    assert!(a.endpoint.bound_sockets().is_empty() && b.endpoint.bound_sockets().is_empty());
    let (place, fake) = accounts_with([a.keys.identity(), b.keys.identity()]).await;
    let (url, relay) = our_relay(move |it| fake.may_relay([it]).contains(&it)).await;
    let both = [with_relay(&a, &place, &url), with_relay(&b, &place, &url)];
    let person = async {
        until(|| a.has(&b) && b.has(&a)).await;
        assert_eq!(relay.inside(), 2);
        assert!(b.host.leave(a.keys.identity(), Leaving::Forgotten).await);
        while relay.inside() > 0 {
            relay.ask_again();
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    };
    while_both_keep(both, |_| (), person).await;
}

#[tokio::test]
async fn with_our_relay_down_the_direct_ones_go_on_and_the_server_is_not_blamed() {
    let near: Opens = |builder| Box::pin(at_home(with_relays_later(builder)));
    let Pair { sides: [a, b], .. } = pair_that(true, near).await;
    let (place, fake) = accounts_with([a.keys.identity(), b.keys.identity()]).await;
    let (url, relay) = our_relay(move |it| fake.may_relay([it]).contains(&it)).await;
    let mut both = [with_relay(&a, &place, &url), with_relay(&b, &place, &url)];
    let watched = [0, 1].map(|_| tokio::sync::watch::Sender::new(true));
    for (touch, watched) in both.iter_mut().zip(&watched) {
        touch.watched = watched.subscribe();
    }
    let reached = Mutex::new(Vec::new());
    let says = |state: &State| reached.lock().unwrap().push(state.reach().server);
    let person = async {
        until(|| a.has(&b) && b.has(&a) && relay.inside() == 2).await;
        drop(relay);
        let there = url.socket_addrs(|| None).unwrap()[0];
        while tokio::net::TcpStream::connect(there).await.is_ok() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        for _ in 0..3 {
            assert!(matches!(a.sees(&b).await, Ok(Answer::Seen(_))));
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    };
    while_both_keep(both, says, person).await;
    let reached = reached.into_inner().unwrap();
    assert!(
        !reached.is_empty() && reached.iter().all(|it| *it == Answers::Ok),
        "{reached:?}"
    );
}

fn trusting_the_front_door(builder: Builder) -> Builder {
    let root = std::env::var("KB_FRONT_ROOT").unwrap();
    let root = CertificateDer::from_pem_file(root).unwrap();
    builder.ca_tls_config(CaTlsConfig::custom_roots([root]))
}

#[tokio::test]
#[ignore = "needs a real front door and relay: the proof with the server runs it"]
async fn through_the_real_front_door_two_far_apart_meet_and_one_learns_its_address() {
    let url: RelayUrl = std::env::var("KB_ORIGIN").unwrap().parse().unwrap();
    let port = std::env::var("KB_PORT").unwrap().parse().unwrap();
    let opens: Opens = |builder| far_apart(trusting_the_front_door(builder));
    let Pair { sides: [a, b], .. } = pair_that(true, opens).await;
    let (place, _fake) = accounts_at(port, [a.keys.identity(), b.keys.identity()]).await;
    let both = [with_relay(&a, &place, &url), with_relay(&b, &place, &url)];
    let person = async {
        until(|| a.has(&b) && b.has(&a)).await;
        tokio::time::sleep(Duration::from_secs(15)).await;
        assert!(matches!(a.sees(&b).await, Ok(Answer::Seen(_))));
    };
    while_both_keep(both, |_| (), person).await;
    let builder = secured(SecretKey::generate(), &[url], Guests::default());
    let builder = trusting_the_front_door(builder).clear_ip_transports();
    let alone = builder
        .bind_addr("127.0.0.1:0")
        .unwrap()
        .bind()
        .await
        .unwrap();
    let mut reports = alone.net_report();
    let learns = async {
        while !reports.get().is_some_and(|it| it.global_v4.is_some()) {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    };
    assert!(timeout(SOON, learns).await.is_ok(), "{:?}", reports.get());
}

#[tokio::test]
async fn two_that_open_again_together_find_each_other_in_seconds() {
    let Pair { sides: [a, b], .. } = pair(true).await;
    let ids = [a.keys.identity(), b.keys.identity()];
    let (place, _fake) = accounts_with(ids).await;
    for in_time in [SOON, Duration::from_secs(12)] {
        let (of_a, of_b) = (touch(&a, &place, None), touch(&b, &place, None));
        let addresses = [of_a.addresses.clone(), of_b.addresses.clone()];
        let both = || addresses[0].of(ids[1]).is_some() && addresses[1].of(ids[0]).is_some();
        let found = timeout(in_time, async {
            tokio::select! {
                () = of_a.keep(|_| ()) => {}
                () = of_b.keep(|_| ()) => {}
                () = until(|| both() && a.has(&b) && b.has(&a)) => {}
            }
        });
        assert!(found.await.is_ok(), "{in_time:?}");
    }
}

#[tokio::test]
async fn a_letter_that_cannot_be_read_does_not_make_it_ask_faster() {
    let Pair { sides: [a, b], .. } = pair(true).await;
    a.goes_to_meet(&b).await.unwrap();
    let ids = [a.keys.identity(), b.keys.identity()];
    let (place, _fake) = accounts_with(ids).await;
    for (side, with) in [(&a, ids[1]), (&b, ids[0])] {
        let old = touch(side, &place, None);
        old.post.says_bridge_for_tests(with).await;
    }
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    let now = u64::try_from(now.as_millis()).unwrap();
    for turn in 0..2 {
        for (side, with) in [(&a, ids[1]), (&b, ids[0])] {
            let mut old = touch(side, &place, None);
            let (with, out) = (BTreeSet::from([with]), BTreeSet::new());
            let round = old.trade(&with, &out, now + turn).await;
            assert_eq!(round.unwrap().failed, None);
        }
    }
    let line = line_to(&place, None);
    let heard = Rc::clone(&line.heard);
    let of_a: Touch<_, _, Settler> = touch_by(&a, line);
    let addresses = of_a.addresses.clone();
    let kept = of_a.keep(|_| ());
    assert!(timeout(Duration::from_secs(10), kept).await.is_err());
    assert_eq!(addresses.of(ids[1]), None);
    let rounds = heard.borrow();
    let rounds = rounds.iter().filter(|it| *it == "/v1/addresses").count();
    assert!((3..=4).contains(&rounds), "{rounds}");
}

#[tokio::test]
async fn the_name_of_an_account_goes_when_it_ended_and_not_when_the_server_forgot_it() {
    for ended in [false, true] {
        let Pair { sides: [a, b], .. } = pair(true).await;
        a.goes_to_meet(&b).await.unwrap();
        let fake = Fake::new(NAME).unwrap();
        if ended {
            super::leaving::ends_the_account_of(&fake, [a.keys.identity(), b.keys.identity()]);
        }
        let others = [[8; 32], [9; 32]].map(MachineId::new);
        let (place, _serving) = accounts_in(&fake, 0, 2, others).await;
        let about = super::visiting::knows_the_person(&a);
        about.rename("Meu").unwrap();
        let mut of_a = touch(&a, &place, None);
        of_a.about = Some(Arc::clone(&about));
        let kept = timeout(Duration::from_secs(5), of_a.keep(|_| ()));
        assert!(kept.await.is_err());
        assert_eq!(about.you().name.is_none(), ended);
    }
}
