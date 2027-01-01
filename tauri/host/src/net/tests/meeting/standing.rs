use super::*;
use crate::confirm::Confirmation;
use crate::forgetting::{Stand, Standing, ToDeliver};
use crate::roster::Vouch;
use crate::roster::tests::vouch;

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
