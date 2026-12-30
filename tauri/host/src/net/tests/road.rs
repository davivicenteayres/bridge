use super::*;
use crate::crossing::bundle::Total;
use crate::hands::tests::conducting::pair;
use crate::hands::tests::moving::{AGENT, There, talk_of};
use crate::hands::tests::receiving::landing;
use crate::hands::{Arrival, Because, Errand, Lost, Moved, Orders};
use crate::net::Road;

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
    let (from, to) = if brings {
        (&there, &here)
    } else {
        (&here, &there)
    };
    let talk = long_talk();
    std::fs::write(talk_of(&from.place), &talk).unwrap();
    let house = house_of(&there).await;
    let road = road(&house).await;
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
    };
    let hands = &here.hands;
    let moved = if brings {
        hands.bring_here(&road, AGENT, landing(), errand).await
    } else {
        hands.send_away(&road, AGENT, landing(), errand).await
    };
    assert_eq!(moved, Moved::Arrived(Arrival::Awake), "{brings} {cuts}");
    let arrived = std::fs::read_to_string(talk_of(&to.place)).unwrap();
    assert!(arrived == talk);
    assert!(from.agent().status.is_none() && to.agent().status.is_some());
    assert!(seen.lock().unwrap().len() >= 4);
    assert_eq!(house.host.lines_so_far() > 1, cuts, "{brings} {cuts}");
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
    };
    let moved = here.hands.send_away(&road, AGENT, landing(), errand).await;
    assert_eq!(moved, Moved::Stayed(Because::LineLost));
    assert_eq!(here.did("stop"), 0);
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
    };
    let moved = here.hands.send_away(&road, AGENT, landing(), errand).await;
    assert_eq!(moved, Moved::Arrived(Arrival::Awake));
    let which = serde_json::json!({"agent": AGENT}).to_string();
    let stopped = road.order(Action::Stop, &which).await;
    assert!(matches!(stopped, Ok(Outcome::Stopped(_))), "{stopped:?}");
}

#[tokio::test]
async fn looking_at_one_that_controls_asks_for_the_pass_and_a_refusal_sends_nothing() {
    for refuses in [false, true] {
        let (_here, there) = pair(true);
        let house = house_of(&there).await;
        let endpoint = house.door(house.mac.clone()).await;
        let address = house.address.clone();
        let which = serde_json::json!({"agent": AGENT}).to_string();
        let key = house.key.again();
        let stopped = if refuses {
            let road = Road::new(endpoint, address, Vec::new(), Role::Controls, key, Nobody);
            road.order(Action::Stop, &which).await
        } else {
            let finger = house.finger.again();
            let road = Road::new(endpoint, address, Vec::new(), Role::Controls, key, finger);
            road.order(Action::Stop, &which).await
        };
        assert_eq!(stopped == Err(Lost::NotConfirmed), refuses, "{stopped:?}");
        assert_eq!(there.did("stop"), usize::from(!refuses));
    }
}
