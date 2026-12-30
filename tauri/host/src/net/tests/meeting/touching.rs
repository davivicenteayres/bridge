use std::rc::Rc;
use std::sync::Mutex;

use tokio::time::timeout;

use super::*;
use crate::client::{Server, ServerError};
use crate::forgetting::mailed;
use crate::joining::tests::server::{Loses, NAME, accounts_with, line_to};
use crate::post::Post;
use crate::roads::{Addresses, Settler};
use crate::touch::{Settles, State, Touch};

const SOON: Duration = Duration::from_secs(40);

type Signs = Box<dyn Fn(&str) -> Vec<u8>>;

fn touch(side: &Side, place: &str, lost: Option<&'static str>) -> Touch<Loses, Signs, Settler> {
    touch_by(side, line_to(place, lost))
}

fn touch_by<H>(side: &Side, line: Loses) -> Touch<Loses, Signs, H> {
    let secret = side.endpoint.secret_key().clone();
    let sign: Signs = Box::new(move |text| secret.sign(text.as_bytes()).to_bytes().to_vec());
    let server = Server::new(line, NAME.to_owned(), side.keys.identity(), sign);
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
    }
}

async fn until(is_so: impl Fn() -> bool) {
    while !is_so() {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

#[tokio::test]
async fn two_that_joined_find_each_other_with_no_address_given() {
    for lost in [None, Some("/v1/addresses"), Some("/v1/address-put")] {
        let Pair { sides: [a, b], .. } = pair(true).await;
        let ids = [a.keys.identity(), b.keys.identity()];
        let (place, _folder) = accounts_with(ids).await;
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
async fn one_that_never_answers_holds_back_no_round() {
    let Pair { sides: [a, b], .. } = pair(true).await;
    let silent = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    let place = TransportAddr::Ip(silent.local_addr().unwrap());
    let nowhere = EndpointAddr::from_parts(b.address.id, [place]);
    let (place, _folder) = accounts_with([a.keys.identity(), b.keys.identity()]).await;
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
    let (place, _folder) = accounts_with([ours, theirs]).await;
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
        assert!(took < Duration::from_secs(12), "{took:?}");
    }
}
