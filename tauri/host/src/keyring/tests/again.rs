use std::collections::BTreeSet;
use std::rc::Rc;

use super::bridge::Bridge;
use super::*;
use crate::crossing::ledger::CrossingId;
use crate::forgetting::{Notice, notice_text};
use crate::join::Card;
use crate::join::tests::NOW;
use crate::joining::tests::{Safe, joins, list_of};
use crate::order::Base64Bytes;
use crate::starting_again::{Again, drop_let_go, let_go, prepare, start_again};

fn free(_: &BTreeSet<MachineId>) -> Option<Vec<CrossingId>> {
    Some(Vec::new())
}

const STRANGER: MachineId = MachineId::new([9; 32]);
const NEXT: &str = "again.next";
const READY: &str = "again";

struct Forgotten {
    folder: Folder,
    bridge: Bridge,
    by: MachineId,
    old: MachineId,
}

fn says_forgot(by: &Rc<Safe>, gone: MachineId) -> Notice {
    let signed = by.sign_list(&notice_text(by.identity(), gone)).unwrap();
    let signature = Base64Bytes(signed.try_into().unwrap());
    Notice { gone, signature }
}

impl Forgotten {
    async fn new() -> Self {
        let (folder, there) = (Folder::new(), Folder::new());
        let bridge = Bridge::default();
        let ours = std::sync::Mutex::new(list_or_new(&folder.0, link(&bridge), NOW).unwrap());
        let safe = Safe::new(Role::Controls);
        let theirs = list_of(&there, &safe);
        let [joined, _] = joins((&ours, None), &theirs, &|| NOW).await;
        let by = joined.unwrap();
        let mut list = ours.into_inner().unwrap();
        let said = list.transcript_of(by).unwrap();
        list.met(by, &said, NOW).unwrap();
        list.hear(by, &says_forgot(&safe, STRANGER)).unwrap();
        let old = list.keys().identity();
        let word = says_forgot(&safe, old).signature;
        list.was_forgotten_by(by, word, None).unwrap();
        Self {
            folder,
            bridge,
            by,
            old,
        }
    }

    fn opens(&self) -> Roster<Keyring> {
        let list = list_at(&self.folder.0, link(&self.bridge), NOW);
        list.unwrap().unwrap()
    }

    fn has(&self, name: &str) -> bool {
        self.folder.0.join(name).exists()
    }

    fn is_the_old_one(&self) {
        let list = self.opens();
        assert_eq!(list.keys().identity(), self.old);
        assert_eq!(list.forgotten_by().collect::<Vec<_>>(), [self.by]);
        assert!(list.has_forgotten(STRANGER));
        self.has_only_the_key_of(self.old);
        assert!(!self.has(NEXT) && !self.has(READY));
    }

    fn is_a_new_one(&self) {
        let list = self.opens();
        let new = list.keys().identity();
        assert_ne!(new, self.old);
        assert!(!list.has_bridges() && list.forgotten_by().next().is_none());
        assert!(list.has_forgotten(STRANGER));
        let ours = list.notice_of(STRANGER).unwrap();
        let card = Card {
            identity: new,
            orders: list.keys().orders().unwrap(),
            confirms: None,
            role: list.role(),
        };
        assert!(ours.is_by(&card), "signed again by the new one");
        self.has_only_the_key_of(new);
        assert!(!self.has(NEXT) && !self.has(READY));
    }

    fn has_only_the_key_of(&self, machine: MachineId) {
        let chip = self.bridge.chip.lock().unwrap();
        let wanted: Vec<String> = if cfg!(target_os = "macos") {
            vec![machine.to_string()]
        } else {
            Vec::new()
        };
        assert_eq!(chip.orders.keys().cloned().collect::<Vec<_>>(), wanted);
    }
}

fn link(bridge: &Bridge) -> Option<Arc<Link>> {
    cfg!(target_os = "macos").then(|| bridge.link())
}

#[tokio::test]
async fn one_that_was_forgotten_starts_again_as_a_new_computer() {
    let it = Forgotten::new().await;
    let mut list = it.opens();
    start_again(&mut list, Again::WasForgotten, &free).unwrap();
    assert_eq!(list.forget(it.by), Err(RosterError::Disk), "it is over");
    assert_eq!(list.can_join(), Err(RosterError::AlreadyJoining));
    drop(list);
    it.is_a_new_one();
    let chip = it.bridge.chip.lock().unwrap();
    assert!(chip.made.is_empty() && chip.kept.is_empty());
}

#[tokio::test]
async fn one_that_switches_account_leaves_its_bridges_and_not_who_it_forgot() {
    let (folder, there) = (Folder::new(), Folder::new());
    let bridge = Bridge::default();
    let ours = std::sync::Mutex::new(list_or_new(&folder.0, link(&bridge), NOW).unwrap());
    let safe = Safe::new(Role::Controls);
    let theirs = list_of(&there, &safe);
    let [joined, _] = joins((&ours, None), &theirs, &|| NOW).await;
    let by = joined.unwrap();
    let mut list = ours.into_inner().unwrap();
    let said = list.transcript_of(by).unwrap();
    list.met(by, &said, NOW).unwrap();
    list.hear(by, &says_forgot(&safe, STRANGER)).unwrap();
    let old = list.keys().identity();
    assert!(list.has_bridges() && list.forgotten_by().next().is_none());
    start_again(&mut list, Again::SwitchesAccount, &free).unwrap();
    drop(list);
    let it = Forgotten {
        folder,
        bridge,
        by,
        old,
    };
    it.is_a_new_one();
}

#[tokio::test]
async fn cut_before_it_is_ready_it_stays_the_one_it_was() {
    for kept in 0..4 {
        let it = Forgotten::new().await;
        let list = it.opens();
        let next = it.folder.0.join(NEXT);
        prepare(&list, &next).unwrap();
        let new = Keyring::at(&next).unwrap().identity();
        drop(list);
        if kept < 3 {
            fs::remove_file(next.join("computers.json")).unwrap();
            fs::remove_file(next.join("old-identity")).unwrap();
        }
        if kept < 2 {
            it.bridge
                .chip
                .lock()
                .unwrap()
                .orders
                .remove(&new.to_string());
        }
        if kept < 1 {
            fs::remove_file(next.join(IDENTITY)).unwrap();
        }
        it.is_the_old_one();
    }
}

#[tokio::test]
async fn cut_after_it_is_ready_it_ends_on_opening() {
    for done in 0..5 {
        let it = Forgotten::new().await;
        let mut list = it.opens();
        start_again(&mut list, Again::WasForgotten, &free).unwrap();
        drop(list);
        let (folder, ready) = (&it.folder.0, it.folder.0.join(READY));
        if done > 0 {
            fs::rename(ready.join("computers.json"), folder.join("computers.json")).unwrap();
        }
        if done > 1 {
            fs::rename(ready.join(IDENTITY), folder.join(IDENTITY)).unwrap();
        }
        if done > 2 {
            let mut chip = it.bridge.chip.lock().unwrap();
            chip.orders.remove(&it.old.to_string());
        }
        if done > 3 {
            fs::remove_file(ready.join("old-identity")).unwrap();
        }
        it.is_a_new_one();
    }
}

#[tokio::test]
async fn it_does_not_start_again_unasked_or_with_a_move_unfinished() {
    let it = Forgotten::new().await;
    let mut list = it.opens();
    for free_until in [0, 1] {
        let asked = std::cell::Cell::new(0);
        let is_free = |_: &_| (asked.replace(asked.get() + 1) < free_until).then(Vec::new);
        let refused = start_again(&mut list, Again::WasForgotten, &is_free);
        assert_eq!(refused, Err(RosterError::Moving));
        assert!(!it.has(NEXT) && !it.has(READY));
    }
    list.forget(it.by).unwrap();
    let refused = start_again(&mut list, Again::WasForgotten, &free);
    assert_eq!(refused, Err(RosterError::NotThere), "nobody forgot it");
    let refused = start_again(&mut list, Again::SwitchesAccount, &|_: &_| None);
    assert_eq!(refused, Err(RosterError::Moving));
    drop(list);
    assert_eq!(it.opens().keys().identity(), it.old);
    it.has_only_the_key_of(it.old);
}

#[tokio::test]
async fn who_is_to_be_let_go_is_kept_with_the_new_one_and_read_however_often_it_is_cut() {
    let ids: Vec<_> = ['a', 'b']
        .map(|it| CrossingId::new(&it.to_string().repeat(32)).unwrap())
        .into();
    for cuts in 0..3 {
        let it = Forgotten::new().await;
        let mut list = it.opens();
        let another = std::cell::Cell::new(0);
        let changes = |_: &_| {
            let some = ids[..=another.replace(another.get() + 1)].to_vec();
            Some(some)
        };
        let refused = start_again(&mut list, Again::WasForgotten, &changes);
        assert_eq!(refused, Err(RosterError::Moving), "another one came");
        assert!(!it.has(NEXT) && !it.has(READY) && let_go(&it.folder.0).is_none());
        start_again(&mut list, Again::WasForgotten, &|_: &_| Some(ids.clone())).unwrap();
        drop(list);
        assert!(let_go(&it.folder.0).is_none(), "not before it ends");
        if cuts > 0 {
            let kept = it.folder.0.join(READY).join("let-go");
            fs::copy(kept, it.folder.0.join("let-go")).unwrap();
        }
        let new = it.opens().keys().identity();
        for _ in 0..cuts {
            assert_eq!(it.opens().keys().identity(), new);
        }
        assert_eq!(let_go(&it.folder.0).as_ref(), Some(&ids));
        assert!(drop_let_go(&it.folder.0) && drop_let_go(&it.folder.0));
        it.is_a_new_one();
        assert!(let_go(&it.folder.0).is_none());
    }
}

#[cfg(target_os = "macos")]
#[tokio::test]
async fn a_key_the_bridge_does_not_delete_is_deleted_another_day() {
    let it = Forgotten::new().await;
    let mut list = it.opens();
    start_again(&mut list, Again::WasForgotten, &free).unwrap();
    drop(list);
    it.bridge.chip.lock().unwrap().keeps_orders = true;
    let new = it.opens().keys().identity();
    assert_ne!(new, it.old);
    assert!(it.has(READY));
    it.bridge.chip.lock().unwrap().keeps_orders = false;
    it.is_a_new_one();
    assert_eq!(it.opens().keys().identity(), new);
}

#[cfg(target_os = "macos")]
#[tokio::test]
async fn an_order_signed_before_is_worth_nothing_after() {
    use crate::order::{Action, Order};
    use crate::signing::Unsigned;

    let it = Forgotten::new().await;
    let mut list = it.opens();
    let before = list.keys().orders().unwrap().unwrap();
    let unsigned = Unsigned {
        from: it.old,
        to: it.by,
        action: Action::Stop,
        data: String::new(),
        nonce: Base64Bytes([3; 32]),
    };
    let signature = it.bridge.signs(it.old, &unsigned.text());
    start_again(&mut list, Again::WasForgotten, &free).unwrap();
    drop(list);
    let list = it.opens();
    let (new, key) = (list.keys().identity(), list.keys().orders().unwrap());
    let key = key.unwrap();
    assert_ne!(before, key);
    let order = Order {
        to: it.by,
        action: unsigned.action,
        data: String::new(),
        nonce: unsigned.nonce,
        signature: Base64Bytes(signature),
        confirmation: None,
    };
    assert!(order.is_signed_by(it.old, &before));
    assert!(!order.is_signed_by(new, &before) && !order.is_signed_by(new, &key));
}
