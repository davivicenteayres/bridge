use std::collections::BTreeMap;

use super::*;
use crate::crossing::bundle::Total;
use crate::hands::tests::conducting::pair;
use crate::hands::tests::moving::{AGENT, There, talk_of};
use crate::hands::tests::receiving::landing;
use crate::hands::{Arrival, Because, Errand, Far, Lost, Moved, Orders, WithCode};
use crate::marks::Stopped;
use crate::members::{Leaving, Members, Transcript};
use crate::net::Road;
use crate::roads::{Bridged, Bridges};
use crate::roster::RosterError;

const LONG: usize = PIECE * 3 + 77;

fn long_talk() -> String {
    let line = "uma linha da conversa, e outra\n";
    line.repeat(LONG / line.len() + 1)
}

async fn house_of(there: &There) -> House {
    let rules = Rules {
        clock: Box::new(Moment::now),
        unproven_addresses: 8,
    };
    House::hosting(rules, Box::new(there.hands.clone()), Arc::default()).await
}

async fn road(house: &House) -> Road<TestKey, TestKey> {
    road_to(house, Role::Controls).await
}

async fn road_to(house: &House, there: Role) -> Road<TestKey, TestKey> {
    house.host.set_role(there);
    let endpoint = house.door(house.mac.clone()).await;
    let address = house.address.clone();
    let (key, finger) = (house.key.again(), house.finger.again());
    Road::new(endpoint, address, Vec::new(), there, key, finger)
}

async fn cross(brings: bool, cuts: bool) {
    let (here, there) = pair(brings);
    let house = house_of(&there).await;
    let road = road(&house).await;
    let step = crossed([&here, &there], brings, cuts, &house, &road).await;
    assert_eq!(step, PIECE as u64);
}

pub(super) async fn crossed(
    [here, there]: [&There; 2],
    brings: bool,
    cuts: bool,
    house: &House,
    road: &Road<TestKey, TestKey>,
) -> u64 {
    let (from, to) = if brings { (there, here) } else { (here, there) };
    let lines = house.host.lines_so_far();
    let talk = long_talk();
    std::fs::write(talk_of(&from.place), &talk).unwrap();
    let seen = Mutex::new(Vec::new());
    let host = house.host.clone();
    let told = |at: u64, _: Total| {
        let is_first_time = !seen.lock().unwrap().contains(&at);
        seen.lock().unwrap().push(at);
        if cuts && is_first_time && at > 0 {
            let host = host.clone();
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(1)).await;
                host.cut_every_line();
            });
        }
    };
    let errand = Errand {
        told: &told,
        is_cancelled: &|| false,
        opens_without: &|_| {},
        big: u64::MAX,
        goes_big: &|_| Box::pin(std::future::ready(Ok(()))),
        code: None,
    };
    let hands = &here.hands;
    let moved = if brings {
        hands.bring_here(road, AGENT, landing(), errand).await
    } else {
        hands.send_away(road, AGENT, landing(), errand).await
    };
    assert_eq!(moved, Moved::Arrived(Arrival::Awake), "{brings} {cuts}");
    let arrived = std::fs::read_to_string(talk_of(&to.place)).unwrap();
    assert!(arrived == talk);
    assert!(from.agent().status.is_none() && to.agent().status.is_some());
    assert!(seen.lock().unwrap().len() >= 4);
    let lines = house.host.lines_so_far() - lines;
    assert_eq!(lines > 1, cuts, "{brings} {cuts}");
    let seen = seen.into_inner().unwrap();
    let steps = seen.windows(2).map(|it| it[1].saturating_sub(it[0]));
    steps.max().unwrap()
}

#[tokio::test]
async fn a_long_talk_goes_and_comes_over_a_real_line() {
    for brings in [false, true] {
        cross(brings, false).await;
    }
}

#[tokio::test]
async fn a_line_cut_in_the_middle_is_opened_again_and_the_agent_arrives() {
    for brings in [false, true] {
        cross(brings, true).await;
    }
}

#[tokio::test]
async fn a_computer_that_does_not_answer_never_stops_the_agent() {
    let (here, there) = pair(false);
    let house = house_of(&there).await;
    let road = road(&house).await;
    house.host.forget(id_of(&house.mac));
    let errand = Errand {
        told: &|_, _| {},
        is_cancelled: &|| false,
        opens_without: &|_| {},
        big: u64::MAX,
        goes_big: &|_| Box::pin(std::future::ready(Ok(()))),
        code: None,
    };
    let moved = here.hands.send_away(&road, AGENT, landing(), errand).await;
    assert_eq!(moved, Moved::Stayed(Because::LineLost));
    assert_eq!(here.did("stop"), 0);
}

#[tokio::test]
async fn a_line_that_does_not_open_is_never_told_as_not_direct() {
    let (_here, there) = pair(false);
    let house = house_of(&there).await;
    let endpoint = house.door(house.mac.clone()).await;
    let (key, finger) = (house.key.again(), house.finger.again());
    let (door, address) = (endpoint.clone(), house.address.clone());
    let road = Road::new(door, address, Vec::new(), Role::Controls, key, finger);
    assert_eq!(road.is_direct().await, Ok(true));
    endpoint.close().await;
    assert_eq!(road.is_direct().await, Err(Lost::Line));
}

#[tokio::test]
async fn one_that_only_receives_asks_once_a_day_and_an_agent_still_goes_there() {
    let (here, there) = pair(false);
    let house = house_of(&there).await;
    let road = road_to(&house, Role::Receives).await;
    let errand = Errand {
        told: &|_, _| {},
        is_cancelled: &|| false,
        opens_without: &|_| {},
        big: u64::MAX,
        goes_big: &|_| Box::pin(std::future::ready(Ok(()))),
        code: None,
    };
    let moved = here.hands.send_away(&road, AGENT, landing(), errand).await;
    assert_eq!(moved, Moved::Arrived(Arrival::Awake));
    let which = serde_json::json!({"agent": AGENT}).to_string();
    let stopped = road.order(Action::Stop, &which, &|| false).await;
    assert!(matches!(stopped, Ok(Outcome::Stopped(_))), "{stopped:?}");
}

struct Signs(TestKey, Arc<Mutex<Vec<Action>>>);

impl OrderSigner for Signs {
    async fn sign(&self, order: &Unsigned) -> Option<[u8; 64]> {
        self.1.lock().unwrap().push(order.action);
        self.0.sign(order).await
    }
}

struct Presses(Result<TestKey, NoYes>, Arc<AtomicU64>);

impl Confirmer for Presses {
    async fn confirm(&self, what: &ToConfirm) -> Result<Vec<u8>, NoYes> {
        self.1.fetch_add(1, Ordering::Relaxed);
        match &self.0 {
            Ok(finger) => finger.confirm(what).await,
            Err(why) => Err(*why),
        }
    }
}

#[tokio::test]
async fn the_true_order_is_signed_once_with_or_without_the_pass() {
    for role in [Role::Controls, Role::Receives] {
        let (_here, there) = pair(true);
        let house = house_of(&there).await;
        house.host.set_role(role);
        let (signed, pressed) = (Arc::default(), Arc::new(AtomicU64::new(0)));
        let which = serde_json::json!({"agent": AGENT}).to_string();
        let road = |finger| {
            let key = Signs(house.key.again(), Arc::clone(&signed));
            let finger = Presses(finger, Arc::clone(&pressed));
            let (address, mac) = (house.address.clone(), house.mac.clone());
            let door = house.door(mac);
            async move { Road::new(door.await, address, Vec::new(), role, key, finger) }
        };
        let signs = || {
            let signed = signed.lock().unwrap();
            signed
                .iter()
                .filter(|action| **action == Action::Stop)
                .count()
        };
        for (no_yes, lost) in [
            (NoYes::SaidNo, Lost::NotConfirmed),
            (NoYes::Failed, Lost::BoxFailed),
        ] {
            let refused = road(Err(no_yes)).await;
            let stopped = refused.order(Action::Stop, &which, &|| false).await;
            assert_eq!((stopped, signs()), (Err(lost), 0));
        }
        let road = road(Ok(house.finger.again())).await;
        let is_past_the_box = || pressed.load(Ordering::Relaxed) == 3;
        let stopped = road.order(Action::Stop, &which, &is_past_the_box).await;
        assert_eq!((stopped, signs()), (Err(Lost::NeverSent), 0));
        assert_eq!(there.did("stop"), 0);
        for times in 1..=2 {
            there.agent().status = Some("idle");
            there.agent().is_listed = true;
            let stopped = road.order(Action::Stop, &which, &|| false).await;
            assert!(matches!(stopped, Ok(Outcome::Stopped(_))), "{stopped:?}");
            assert_eq!((signs(), there.did("stop")), (times, times));
        }
        assert_eq!(pressed.load(Ordering::Relaxed), 3);
    }
}

#[tokio::test]
async fn cancelling_a_move_with_the_box_open_sends_nothing() {
    for (brings, role) in [
        (false, Role::Receives),
        (true, Role::Receives),
        (false, Role::Controls),
        (true, Role::Controls),
    ] {
        let (here, there) = pair(brings);
        let house = house_of(&there).await;
        house.host.set_role(role);
        let (signed, pressed) = (Arc::default(), Arc::new(AtomicU64::new(0)));
        let key = Signs(house.key.again(), Arc::clone(&signed));
        let finger = Presses(Ok(house.finger.again()), Arc::clone(&pressed));
        let door = house.door(house.mac.clone()).await;
        let address = house.address.clone();
        let road = Road::new(door, address, Vec::new(), role, key, finger);
        let is_past_the_box = || pressed.load(Ordering::Relaxed) == 1;
        let errand = Errand {
            told: &|_, _| {},
            is_cancelled: &is_past_the_box,
            opens_without: &|_| {},
            big: u64::MAX,
            goes_big: &|_| Box::pin(std::future::ready(Ok(()))),
            code: None,
        };
        let hands = &here.hands;
        let moved = if brings {
            hands.bring_here(&road, AGENT, landing(), errand).await
        } else {
            hands.send_away(&road, AGENT, landing(), errand).await
        };
        assert_eq!(moved, Moved::Stayed(Because::Cancelled), "{brings}");
        assert!(is_past_the_box());
        let has_signed = signed.lock().unwrap().contains(&Action::Move);
        assert!(role == Role::Controls || !has_signed);
        assert_eq!(there.did("stop"), 0);
        let from = if brings { &there } else { &here };
        assert!(from.agent().status.is_some());
    }
}

pub(super) struct Same;

impl Members for Same {
    fn waiting(&self, _now: u64) -> Vec<MachineId> {
        Vec::new()
    }

    fn transcript_of(&self, _machine: MachineId) -> Option<Transcript> {
        Some([7; 32])
    }

    fn met(&self, _: MachineId, _: &Transcript, _: u64) -> Result<Peer, RosterError> {
        Err(RosterError::NotThere)
    }

    fn leave(&self, _: MachineId, _: Leaving) -> Result<Vec<MachineId>, RosterError> {
        Err(RosterError::NotThere)
    }
}

fn bridged(house: &House, there: Role) -> Bridges {
    let bridges = Bridges::default();
    let bridged = Bridged {
        there,
        exchange: [7; 32],
        name: "uma".to_owned(),
        is_marked: false,
    };
    bridges.put(BTreeMap::from([(house.there, bridged)]));
    bridges
}

struct Forgets(TestKey, Bridges, MachineId);

impl Confirmer for Forgets {
    async fn confirm(&self, what: &ToConfirm) -> Result<Vec<u8>, NoYes> {
        self.1.cut(self.2);
        tokio::task::yield_now().await;
        self.0.confirm(what).await
    }
}

#[tokio::test]
async fn forgetting_with_the_box_open_sends_no_true_order() {
    for role in [Role::Receives, Role::Controls] {
        let (here, there) = pair(false);
        let house = house_of(&there).await;
        house.host.set_role(role);
        house.host.keep_members(Box::new(Same));
        let bridges = bridged(&house, role);
        let signed = Arc::default();
        let key = Signs(house.key.again(), Arc::clone(&signed));
        let finger = Forgets(house.finger.again(), bridges.clone(), house.there);
        let door = house.door(house.mac.clone()).await;
        let address = house.address.clone();
        let road = Road::new(door, address, Vec::new(), role, key, finger);
        let met = bridges.of(house.there).unwrap();
        let road = road.of_bridge(bridges, met);
        let errand = Errand {
            told: &|_, _| {},
            is_cancelled: &|| false,
            opens_without: &|_| {},
            big: u64::MAX,
            goes_big: &|_| Box::pin(std::future::ready(Ok(()))),
            code: None,
        };
        let moved = here.hands.send_away(&road, AGENT, landing(), errand).await;
        assert_eq!(moved, Moved::Stayed(Because::Forgotten));
        assert!(here.agent().status.is_some() && there.agent().status.is_none());
        assert!(!signed.lock().unwrap().contains(&Action::Move));
    }
}

#[tokio::test]
async fn forgetting_between_pieces_stops_them_and_the_agent_is_back() {
    let (here, there) = pair(false);
    std::fs::write(talk_of(&here.place), long_talk()).unwrap();
    let house = house_of(&there).await;
    house.host.keep_members(Box::new(Same));
    let bridges = bridged(&house, Role::Controls);
    let met = bridges.of(house.there).unwrap();
    let road = road(&house).await.of_bridge(bridges.clone(), met);
    let seen = Mutex::new(Vec::new());
    let told = |at: u64, _: Total| {
        seen.lock().unwrap().push(at);
        if at > 0 {
            bridges.cut(house.there);
        }
    };
    let errand = Errand {
        told: &told,
        is_cancelled: &|| false,
        opens_without: &|_| {},
        big: u64::MAX,
        goes_big: &|_| Box::pin(std::future::ready(Ok(()))),
        code: None,
    };
    let moved = here.hands.send_away(&road, AGENT, landing(), errand).await;
    assert_eq!(moved, Moved::Stayed(Because::Forgotten));
    assert_eq!(*seen.lock().unwrap(), [0, PIECE as u64]);
    assert!(here.agent().status.is_some() && there.agent().status.is_none());
}

#[tokio::test]
async fn an_older_bridge_there_is_told_as_older_and_not_as_a_lost_line() {
    let (here, there) = pair(true);
    let house = house_of(&there).await;
    let road = road(&house).await;
    house.host.knows_no_code.store(true, Ordering::Relaxed);
    let seen = serde_json::from_value("ab".repeat(20).into()).unwrap();
    let errand = Errand {
        told: &|_, _| {},
        is_cancelled: &|| false,
        opens_without: &|_| {},
        big: u64::MAX,
        goes_big: &|_| Box::pin(std::future::ready(Ok(()))),
        code: Some(WithCode {
            seen: &seen,
            accepts: &|_| Box::pin(std::future::ready(true)),
        }),
    };
    let moved = here.hands.bring_here(&road, AGENT, landing(), errand).await;
    let why = Because::Refused(crate::hands::Why::OlderThere);
    assert_eq!(moved, Moved::Stayed(why));
    assert_eq!(there.did("stop"), 0);
    assert!(there.agent().status.is_some());
}

#[tokio::test]
async fn a_copy_caught_between_pieces_erases_nothing_where_the_agent_was() {
    for brings in [false, true] {
        let (here, there) = pair(brings);
        let from = if brings { &there } else { &here };
        std::fs::write(talk_of(&from.place), long_talk()).unwrap();
        let house = house_of(&there).await;
        house.host.keep_members(Box::new(Same));
        let bridges = bridged(&house, Role::Controls);
        let met = bridges.of(house.there).unwrap();
        let exchange = met.exchange;
        let road = road(&house).await.of_bridge(bridges.clone(), met);
        let seen = Mutex::new(Vec::new());
        let told = |at: u64, _: Total| {
            seen.lock().unwrap().push(at);
            if at > 0 {
                bridges.marks().stops(house.there, Stopped::TwoOfIt);
                bridges.close(false);
            }
        };
        let errand = Errand {
            told: &told,
            is_cancelled: &|| false,
            opens_without: &|_| {},
            big: u64::MAX,
            goes_big: &|_| Box::pin(std::future::ready(Ok(()))),
            code: None,
        };
        let moved = if brings {
            here.hands.bring_here(&road, AGENT, landing(), errand).await
        } else {
            here.hands.send_away(&road, AGENT, landing(), errand).await
        };
        assert!(
            bridges.of(house.there).is_none(),
            "{brings} {exchange:?} is stopped"
        );
        let ended = Moved::Unsettled(Because::LineLost);
        assert_eq!(moved, ended, "{brings}");
        let last = seen.lock().unwrap().iter().max().copied();
        assert_eq!(last, Some(PIECE as u64), "{brings}");
        let kept = std::fs::read_to_string(talk_of(&from.place)).unwrap();
        assert!(kept == long_talk(), "{brings}");
    }
}
