use super::*;
use crate::computers::ForgotYou;
use crate::confirm::Confirmation;
use crate::forgetting::{Stand, Standing, ToDeliver};
use crate::marks::Stopped;
use crate::roster::Vouch;
use crate::roster::tests::vouch;
use crate::signing::{Confirmer, NoYes, ToConfirm};

struct Home {
    server: Side,
    windows: Side,
    tower: Side,
    mac: Arc<Computer>,
}

fn keeps(side: &Side, name: &str, proof: &Proof, vouch: Option<Vouch>) {
    let (machine, said) = (proof.machine(), proof.transcript().unwrap());
    let mut list = side.list.lock().unwrap();
    if list.transcript_of(machine).is_none() {
        list.add(name, proof, vouch, NOW).unwrap();
    }
    list.met(machine, &said, NOW).unwrap();
    drop(list);
    side.host.joined(machine);
}

async fn home() -> Home {
    let clock = Arc::new(AtomicU64::new(NOW));
    let opens: Opens = |builder| Box::pin(at_home(builder));
    let [server, windows, tower] = [
        computer_that(Role::Receives),
        computer_that(Role::Controls),
        computer_that(Role::Controls),
    ];
    let mac = computer().0;
    let (at_server, _) = joined(&server.0, &mac);
    let (of_windows, of_server) = joined(&server.0, &windows.0);
    let (of_tower, of_server_at_tower) = joined(&server.0, &tower.0);
    let (tower_at_windows, windows_at_tower) = joined(&windows.0, &tower.0);
    let server = Side::new(server, &at_server, &clock, opens).await;
    let windows = Side::new(windows, &of_server, &clock, opens).await;
    let tower = Side::new(tower, &of_server_at_tower, &clock, opens).await;
    keeps(&server, "one", &at_server, None);
    keeps(
        &server,
        "windows",
        &of_windows,
        Some(vouch(&mac, &of_windows)),
    );
    let by_windows = vouch(&windows.keys.0, &of_tower);
    keeps(&server, "tower", &of_tower, Some(by_windows));
    keeps(&windows, "one", &of_server, None);
    keeps(&windows, "tower", &tower_at_windows, None);
    keeps(&tower, "one", &of_server_at_tower, None);
    keeps(&tower, "windows", &windows_at_tower, None);
    windows.goes_to_meet(&server).await.unwrap();
    tower.goes_to_meet(&server).await.unwrap();
    windows.goes_to_meet(&tower).await.unwrap();
    both_know([&windows, &tower], &mac);
    server.host.guests().add(mac.card().identity);
    Home {
        server,
        windows,
        tower,
        mac,
    }
}

impl Home {
    fn gone(&self) -> MachineId {
        self.mac.card().identity
    }

    fn order(&self) -> ToDeliver {
        self.order_about(self.gone())
    }

    fn order_about(&self, gone: MachineId) -> ToDeliver {
        let at = self.server.keys.identity();
        let standing = Standing {
            at,
            by: self.windows.keys.identity(),
            gone,
            bridge: self.windows.host.transcript_for_tests(at),
        };
        let signature = Confirmation(self.windows.keys.0.sign(&standing.text()));
        let stand = Stand {
            by: standing.by,
            gone: standing.gone,
            signature,
        };
        ToDeliver { at, stand }
    }

    fn has_forgotten(&self, side: &Side) -> bool {
        side.list.lock().unwrap().has_forgotten(self.gone())
    }
}

async fn tells(from: &Side, to: &Side) -> Result<(), CallError> {
    let address = to.address.clone();
    from.host.go_tell(&from.endpoint, address, &[]).await
}

fn waits(side: &Side, to: &Side) -> usize {
    let list = side.list.lock().unwrap();
    list.to_deliver(to.keys.identity()).len()
}

#[tokio::test]
async fn one_that_orders_a_forgetting_with_its_person_still_commands_the_server() {
    let home = home().await;
    let Home {
        server, windows, ..
    } = &home;
    let before = windows.sees(server).await;
    assert!(matches!(before, Ok(Answer::Seen(_))), "{before:?}");
    let orders = vec![home.order()];
    assert!(windows.host.forget_with(home.gone(), orders).await);
    assert_eq!(waits(windows, server), 1);
    assert_eq!(tells(windows, server).await, Ok(()));
    assert_eq!(waits(windows, server), 0);
    assert!(home.has_forgotten(server) && !server.host.guests().has(home.gone()));
    assert!(server.has(windows) && server.has(&home.tower));
    assert!(matches!(windows.sees(server).await, Ok(Answer::Seen(_))));
}

#[tokio::test]
async fn another_computer_takes_the_order_when_the_one_that_gave_it_is_gone() {
    let home = home().await;
    let Home {
        server,
        windows,
        tower,
        ..
    } = &home;
    let orders = vec![home.order()];
    assert!(windows.host.forget_with(home.gone(), orders).await);
    assert_eq!(tells(windows, tower).await, Ok(()));
    assert!(home.has_forgotten(tower) && waits(tower, server) == 1);
    assert_eq!(waits(windows, server), 1, "only the server ends it");
    windows.endpoint.close().await;
    assert_eq!(tells(tower, server).await, Ok(()));
    assert!(home.has_forgotten(server) && waits(tower, server) == 0);
    assert!(server.has(windows) && server.has(tower));
}

#[tokio::test]
async fn an_order_the_server_refuses_leaves_the_queue_and_the_notice_goes_on() {
    let home = home().await;
    let Home {
        server,
        windows,
        tower,
        ..
    } = &home;
    let mut spoiled = home.order();
    spoiled.stand.signature.0[9] ^= 1;
    let from = windows.keys.identity();
    let kept = tower.list.lock().unwrap().keep_to_deliver(from, &spoiled);
    assert_eq!(kept, Ok(()));
    assert!(tower.host.leave(home.gone(), Leaving::Forgotten).await);
    let cut = tells(tower, server).await;
    assert!(
        matches!(cut, Err(CallError::Closed(_))),
        "it leaves too: {cut:?}"
    );
    assert!(home.has_forgotten(server) && waits(tower, server) == 0);
    assert!(!server.has(windows) && !server.has(tower));
}

#[tokio::test]
async fn a_server_that_cannot_write_keeps_the_order_waiting_and_hears_no_notice() {
    let home = home().await;
    let Home {
        server, windows, ..
    } = &home;
    let orders = vec![home.order()];
    assert!(windows.host.forget_with(home.gone(), orders).await);
    let in_the_way = server.folder.0.join("computers.json.next");
    std::fs::create_dir(&in_the_way).unwrap();
    assert!(tells(windows, server).await.is_err());
    assert_eq!(waits(windows, server), 1);
    assert!(server.has(windows) && !server.host.guests().has(home.gone()));
    std::fs::remove_dir(&in_the_way).unwrap();
    assert_eq!(tells(windows, server).await, Ok(()));
    assert!(home.has_forgotten(server) && server.has(windows));
    assert_eq!(waits(windows, server), 0);
}

#[tokio::test]
async fn an_order_not_signed_by_its_person_forgets_nobody() {
    let home = home().await;
    let mut spoiled = home.order();
    spoiled.stand.signature.0[9] ^= 1;
    let windows = &home.windows;
    let orders = vec![spoiled];
    assert!(!windows.host.forget_with(home.gone(), orders).await);
    assert!(!home.has_forgotten(windows) && waits(windows, &home.server) == 0);
}

#[tokio::test]
async fn an_order_waiting_opens_again_and_leaves_with_the_bridge_to_that_server() {
    let home = home().await;
    let Home {
        server, windows, ..
    } = &home;
    let there = server.keys.identity();
    let orders = vec![home.order()];
    assert!(windows.host.forget_with(home.gone(), orders).await);
    let read = || std::fs::read_to_string(windows.folder.0.join("computers.json")).unwrap();
    assert!(read().contains("toDeliver") && read().contains("\\\"format\\\":2"));
    assert!(windows.host.leave(there, Leaving::Forgotten).await);
    assert!(!read().contains("toDeliver") && !read().contains("format"));
}

#[tokio::test]
async fn one_that_does_not_know_the_order_hangs_up_and_still_hears_the_notice() {
    let home = home().await;
    let Home { windows, tower, .. } = &home;
    let there = tower.keys.identity();
    let said = windows.host.transcript_for_tests(there);
    let line = Caller::meet(&windows.endpoint, tower.address.clone(), &[], said).await;
    let mut unknown = home.order();
    unknown.stand.signature = Confirmation(vec![0; MAX_ORDER_BYTES]);
    let took = windows
        .host
        .deliver(&line.unwrap(), there, vec![unknown])
        .await;
    assert_eq!(took, Ok(false), "it asks for another line");
    assert!(windows.host.leave(home.gone(), Leaving::Forgotten).await);
    assert_eq!(tells(windows, tower).await, Ok(()));
    assert!(home.has_forgotten(tower));
}

#[tokio::test]
async fn an_order_after_the_notice_was_told_still_asks_for_a_visit() {
    let home = home().await;
    let Home {
        server,
        windows,
        tower,
        ..
    } = &home;
    let there = server.keys.identity();
    let (of_old, _) = joined(&windows.keys.0, &computer().0);
    keeps(windows, "old", &of_old, None);
    let old = of_old.machine();
    assert!(windows.host.leave(old, Leaving::Forgotten).await);
    assert_eq!(tells(windows, server).await, Ok(()));
    assert!(!windows.host.has_to_tell(there));
    let order = home.order_about(old);
    assert!(windows.host.forget_with(old, vec![order]).await);
    assert!(windows.host.has_to_tell(there));
    assert_eq!(tells(windows, tower).await, Ok(()));
    assert!(!windows.host.has_to_tell(tower.keys.identity()), "a favour");
    assert_eq!(tells(windows, server).await, Ok(()));
    assert!(!windows.host.has_to_tell(there) && server.has(windows));
    let list = std::fs::read_to_string(windows.folder.0.join("computers.json")).unwrap();
    assert!(!list.contains("toDeliver") && !list.contains("format"));
}

#[tokio::test]
async fn a_signature_longer_than_any_key_makes_is_not_kept_for_another() {
    let home = home().await;
    let Home { windows, tower, .. } = &home;
    let from = windows.keys.identity();
    for (bytes, kept) in [(1025, Err(RosterError::Tampered)), (1024, Ok(()))] {
        let mut order = home.order();
        order.stand.signature = Confirmation(vec![0; bytes]);
        let said = tower.list.lock().unwrap().keep_to_deliver(from, &order);
        assert_eq!(said, kept, "{bytes}");
    }
}

#[derive(Clone)]
struct Person {
    keys: Arc<Computer>,
    says: Result<(), NoYes>,
    boxes: Arc<Mutex<Vec<(String, ToConfirm)>>>,
}

impl Person {
    fn of(side: &Side, says: Result<(), NoYes>) -> Self {
        Self {
            keys: Arc::clone(&side.keys.0),
            says,
            boxes: Arc::default(),
        }
    }

    async fn forgets(&self, side: &Side, gone: MachineId, is_over: bool) -> Result<bool, NoYes> {
        let asks = |bridge: &str| Hand(self.clone(), bridge.to_owned());
        side.host.forget_confirmed(gone, asks, || is_over).await
    }

    fn boxes(&self) -> usize {
        self.boxes.lock().unwrap().len()
    }
}

struct Hand(Person, String);

impl Confirmer for Hand {
    async fn confirm(&self, what: &ToConfirm) -> Result<Vec<u8>, NoYes> {
        let Self(person, bridge) = self;
        let asked = (bridge.clone(), what.clone());
        person.boxes.lock().unwrap().push(asked);
        person.says.map(|()| person.keys.sign(&what.text()))
    }
}

#[tokio::test]
async fn forgetting_asks_the_person_once_for_each_server_and_keeps_its_place_there() {
    let home = home().await;
    let Home {
        server, windows, ..
    } = &home;
    let person = Person::of(windows, Ok(()));
    assert_eq!(person.forgets(windows, home.gone(), false).await, Ok(true));
    let boxes = person.boxes.lock().unwrap().clone();
    assert!(matches!(&boxes[..], [(bridge, ToConfirm::Forget(it))]
        if bridge == "one" && it.at == server.keys.identity() && it.gone == home.gone()));
    assert_eq!(tells(windows, server).await, Ok(()));
    assert!(home.has_forgotten(server) && server.has(windows));
    let (at, by) = (server.keys.identity(), windows.keys.identity());
    let list = server.list.lock().unwrap();
    assert_eq!(
        (list.who_ordered(home.gone()), list.who_ordered(at)),
        (Some(by), None)
    );
}

#[tokio::test]
async fn a_box_that_is_refused_fails_or_comes_too_late_forgets_nobody() {
    let home = home().await;
    let Home {
        server, windows, ..
    } = &home;
    for (says, is_over) in [
        (Err(NoYes::SaidNo), false),
        (Err(NoYes::Failed), false),
        (Ok(()), true),
    ] {
        let person = Person::of(windows, says);
        let told = person.forgets(windows, home.gone(), is_over).await;
        assert_eq!(told, Err(says.err().unwrap_or(NoYes::SaidNo)));
        assert_eq!(person.boxes(), 1);
        assert!(!home.has_forgotten(windows) && waits(windows, server) == 0);
    }
}

#[tokio::test]
async fn forgetting_the_server_itself_or_from_it_asks_for_no_box() {
    let home = home().await;
    let Home {
        server, windows, ..
    } = &home;
    for (side, gone) in [(windows, server.keys.identity()), (server, home.gone())] {
        let person = Person::of(side, Err(NoYes::SaidNo));
        assert_eq!(person.forgets(side, gone, false).await, Ok(true));
        assert_eq!(person.boxes(), 0);
    }
}

#[tokio::test]
async fn one_taken_out_of_a_server_hears_from_it_who_asked_for_that() {
    let home = home().await;
    let Home {
        server,
        windows,
        tower,
        ..
    } = &home;
    let person = Person::of(tower, Ok(()));
    let (gone, by) = (windows.keys.identity(), tower.keys.identity());
    assert_eq!(person.forgets(tower, gone, false).await, Ok(true));
    assert_eq!(tells(tower, server).await, Ok(()));
    assert!(server.has(tower) && !server.has(windows));
    assert_eq!(tells(windows, server).await, Ok(()));
    let told = ForgotYou {
        machine: server.keys.identity(),
        controls: false,
        by: Some(by),
    };
    let list = windows.list.lock().unwrap();
    assert_eq!(list.who_forgot_us().collect::<Vec<_>>(), [told]);
}

#[tokio::test]
async fn one_that_forgot_us_asks_for_a_box_only_if_it_could_let_others_in() {
    for (role, boxes) in [(Role::Receives, 0), (Role::Controls, 1)] {
        let home = home().await;
        let Home {
            server, windows, ..
        } = &home;
        let other = computer_that(role).0;
        let (of_other, of_windows) = joined(&windows.keys.0, &other);
        keeps(windows, "other", &of_other, None);
        let gone = of_other.machine();
        let word = word(&other, of_windows.machine()).signature;
        let list = Arc::clone(&windows.list);
        let told = list.lock().unwrap().was_forgotten_by(gone, word, None);
        told.unwrap();
        let person = Person::of(windows, Ok(()));
        assert_eq!(person.forgets(windows, gone, false).await, Ok(true));
        assert_eq!(person.boxes(), boxes);
        assert!(windows.has(server));
    }
}

#[tokio::test]
async fn each_of_two_sees_the_copy_alone_and_when_one_forgets_the_other_stops_saying_it() {
    let home = home().await;
    let Home {
        server,
        windows,
        tower,
        ..
    } = &home;
    let there = server.keys.identity();
    let asks = async |side: &Side| {
        let bridged = side.bridges.of(there).unwrap();
        let address = server.address.clone();
        let asked = side.bridges.meet(&side.endpoint, address, &[], &bridged);
        asked.await.map(drop)
    };
    asks(windows).await.unwrap();
    asks(tower).await.unwrap();
    let mine = format!("mark-mine-{}", tower.keys.identity());
    std::fs::remove_file(server.folder.0.join(mine)).unwrap();
    tower.bridges.marks().grows_old();
    assert_eq!(asks(tower).await, Err(CallError::Stopped));
    let stopped = async |side: &Side| {
        let listed = side.host.listed().await;
        let it = listed.into_iter().find(|it| it.machine == there);
        it.map(|it| it.stopped)
    };
    assert_eq!(stopped(tower).await, Some(Some(Stopped::TwoOfIt)));
    assert_eq!(stopped(windows).await, Some(None));
    assert!(windows.host.leave(there, Leaving::Forgotten).await);
    tells(windows, tower).await.unwrap();
    assert_eq!((stopped(windows).await, stopped(tower).await), (None, None));
}

#[tokio::test]
async fn one_already_stopped_is_told_nothing_however_often_it_is_called() {
    let home = home().await;
    let Home {
        server,
        windows,
        tower,
        ..
    } = &home;
    let there = server.keys.identity();
    let bridged = windows.bridges.of(there).unwrap();
    let asks = async || {
        let address = server.address.clone();
        let asked = windows
            .bridges
            .meet(&windows.endpoint, address, &[], &bridged);
        asked.await
    };
    let open = asks().await.unwrap();
    let mine = format!("mark-mine-{}", windows.keys.identity());
    std::fs::remove_file(server.folder.0.join(mine)).unwrap();
    windows.bridges.marks().grows_old();
    assert_eq!(asks().await.err(), Some(CallError::Stopped));

    let on_the_open_line = windows.host.deliver(&open, there, vec![home.order()]);
    assert_eq!(on_the_open_line.await, Err(CallError::Stopped));
    assert!(!home.has_forgotten(server));

    let gone = tower.keys.identity();
    assert!(windows.host.leave(gone, Leaving::Forgotten).await);
    let untold = || windows.list.lock().unwrap().to_tell(there).len();
    assert_eq!(untold(), 1);
    for is_closed in [false, false, true] {
        windows.bridges.close(is_closed);
        let told = tells(windows, server).await;
        assert_eq!(told, Err(CallError::Stopped), "closed: {is_closed}");
        let address = server.address.clone();
        let met = windows.host.go_meet(&windows.endpoint, address, &[]).await;
        assert_eq!(met, Err(CallError::Stopped), "closed: {is_closed}");
        assert_eq!(untold(), 1);
    }
    windows.bridges.close(false);
    assert!(windows.host.leave(there, Leaving::Forgotten).await);
    assert!(!windows.bridges.has_stopped(there));
}
