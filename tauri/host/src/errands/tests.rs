use std::io::{BufRead, BufReader, PipeReader, PipeWriter, Write, pipe};

use serde_json::{Value, json};

use super::*;
use crate::hands::tests::conducting::{left_unsure, pair, two_awake};
use crate::hands::tests::moving::{AGENT, There};
use crate::hands::{Cancelled, Following, Hands, Looking, Lost, Moving, Outcome};
use crate::link::Question;
use crate::order::{Action, Base64Bytes, Order};
use crate::signing::{NoYes, Unsigned};

const HERE: MachineId = MachineId::new([1; 32]);
const THERE: MachineId = MachineId::new([2; 32]);

struct Direct(CoreHands, Option<Lost>, Option<CrossingId>);

impl Direct {
    async fn act(&self, action: Action, data: String) -> Result<Outcome, Lost> {
        let is_slow = |id: &CrossingId| data.contains(id.as_str());
        if self.2.as_ref().is_some_and(is_slow) {
            tokio::time::sleep(Duration::from_secs(20)).await;
        }
        match self.1 {
            Some(lost) => Err(lost),
            None => Ok(self.0.act(HERE, action, &data, &|| true).await),
        }
    }
}

impl Orders for Direct {
    async fn order(
        &self,
        action: Action,
        data: &str,
        _is_cancelled: Cancelled<'_>,
    ) -> Result<Outcome, Lost> {
        self.act(action, data.to_owned()).await
    }
}

impl Far for Direct {
    fn machine(&self) -> MachineId {
        THERE
    }

    async fn begin(&self, moving: &Moving, _is_cancelled: Cancelled<'_>) -> Result<Outcome, Lost> {
        self.act(Action::Move, serde_json::to_string(moving).unwrap())
            .await
    }

    async fn follow(&self, following: &Following) -> Result<Outcome, Lost> {
        self.act(Action::Follow, serde_json::to_string(following).unwrap())
            .await
    }

    async fn look(&self, looking: &Looking, _is_cancelled: Cancelled<'_>) -> Result<Outcome, Lost> {
        self.act(Action::Code, serde_json::to_string(looking).unwrap())
            .await
    }

    async fn piece(&self, crossing: &CrossingId, at: u64) -> Result<Result<Vec<u8>, Why>, Lost> {
        Ok(self.0.piece(HERE, crossing, at).await)
    }

    async fn give_piece(
        &self,
        crossing: &CrossingId,
        at: u64,
        piece: &[u8],
    ) -> Result<Result<u64, Why>, Lost> {
        Ok(self.0.keep(HERE, crossing, at, piece.to_vec()).await)
    }

    async fn is_direct(&self) -> Result<bool, Lost> {
        Ok(true)
    }
}

struct OneRoad(CoreHands, Option<Lost>, Option<CrossingId>);

impl Roads for OneRoad {
    type Road = Direct;

    fn to(&self, machine: MachineId, _errand: Option<u64>) -> Option<Direct> {
        (machine == THERE).then(|| Direct(self.0.clone(), self.1, self.2.clone()))
    }

    async fn forget(
        &self,
        machine: MachineId,
        _errand: u64,
        _is_cancelled: Cancelled<'_>,
    ) -> Result<bool, NoYes> {
        match machine {
            THERE => Ok(true),
            HERE => Err(NoYes::SaidNo),
            _ => Err(NoYes::Failed),
        }
    }

    async fn name(&self, machine: MachineId, name: String) -> Result<(), account::Why> {
        let is_right = machine == THERE && name == "Sala";
        is_right.then_some(()).ok_or(account::Why::NotThere)
    }

    async fn start_again(&self, is_free: IsFree) -> Result<(), RosterError> {
        is_free(&std::collections::BTreeSet::from([THERE]))
            .map(drop)
            .ok_or(RosterError::Moving)
    }
}

struct Bridge {
    reads: BufReader<PipeReader>,
    says: PipeWriter,
}

impl Bridge {
    fn of(here: &There, there: &There) -> Self {
        Self::over(here, OneRoad(there.hands.clone(), None, None))
    }

    fn over(here: &There, road: OneRoad) -> Self {
        let (read, says) = pipe().unwrap();
        let (reads, write) = pipe().unwrap();
        let (link, _end, wishes) = Link::over(read, write);
        let roads = Arc::new(road);
        tokio::spawn(serve(link, here.hands.clone(), roads, None, wishes));
        let mut bridge = Self {
            reads: BufReader::new(reads),
            says,
        };
        assert!(bridge.line()["ready"].is_object());
        bridge
    }

    fn line(&mut self) -> Value {
        let mut line = String::new();
        self.reads.read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap()
    }

    async fn asks(mut self, errand: u64, what: Value) -> (Self, Vec<Value>, Value) {
        let asking = tokio::task::spawn_blocking(move || {
            let line = json!({"wants": {"errand": errand, "what": what}});
            self.says.write_all(format!("{line}\n").as_bytes()).unwrap();
            let mut news = Vec::new();
            loop {
                let line = self.line()["news"].clone();
                assert_eq!(line["errand"], errand);
                if !line["what"]["ended"].is_null() {
                    return (self, news, line["what"]["ended"].clone());
                }
                news.push(line["what"].clone());
            }
        });
        asking.await.unwrap()
    }
}

fn landing() -> Value {
    json!({"kind": "claude", "name": "docs-1", "preset": "docs", "project": "side-project"})
}

#[tokio::test]
async fn the_person_sends_and_brings_through_the_bridge_and_sees_it_go() {
    for (brings, what) in [
        (
            false,
            json!({"sendAway": {"to": THERE, "agent": AGENT, "landing": landing()}}),
        ),
        (
            true,
            json!({"bringHere": {"from": THERE, "agent": AGENT, "landing": landing()}}),
        ),
    ] {
        let (here, there) = pair(brings);
        let (bridge, news, ended) = Bridge::of(&here, &there).asks(7, what).await;
        assert_eq!(ended["moved"]["arrived"], "awake", "{ended}");
        assert!(news[0]["opensWithout"].is_object());
        assert!(news.iter().any(|one| one["goes"]["at"] == 0));
        let (_bridge, _, ended) = bridge.asks(8, json!("crossings")).await;
        assert_eq!(ended["crossings"]["known"].as_array().unwrap().len(), 1);
        assert_eq!(ended["crossings"]["unreadable"], 0);
    }
}

fn card(here: &There) -> Value {
    let known = here.arrivals.ledger().all().unwrap().remove(0);
    json!({"turnOnHere": {"crossing": known.id, "may": "turnOnAnyway"}})
}

#[tokio::test]
async fn an_old_card_never_turns_on_a_second_one() {
    for is_in_time in [false, true] {
        let (here, there) = pair(false);
        left_unsure(&here, &there, 3).await;
        let pressed = card(&here);
        let road = Direct(there.hands.clone(), None, None);
        let bridge = Bridge::of(&here, &there);
        let ended = if is_in_time {
            let (_, (_bridge, _, ended)) =
                tokio::join!(here.hands.settle(&road), bridge.asks(7, pressed));
            ended
        } else {
            let settled = here.hands.settle(&road).await;
            assert_eq!(settled.len(), 1);
            bridge.asks(7, pressed).await.2
        };
        assert_eq!(ended["moved"]["arrived"], "awake", "{is_in_time}: {ended}");
        assert!(here.agent().status.is_none() && there.agent().status.is_some());
    }
}

#[tokio::test]
async fn before_turning_it_on_here_the_other_computer_is_asked() {
    for has_arrived in [true, false] {
        let (here, there) = pair(false);
        let step = if has_arrived { 3 } else { 1 };
        left_unsure(&here, &there, step).await;
        let (_bridge, _, ended) = Bridge::of(&here, &there).asks(7, card(&here)).await;
        let is_here = here.agent().status.is_some();
        assert_eq!(
            (is_here, there.agent().status.is_some()),
            (!has_arrived, has_arrived)
        );
        if has_arrived {
            assert_eq!(ended["moved"]["arrived"], "awake", "{ended}");
        } else {
            assert_eq!(ended["here"], "back", "{ended}");
        }
    }
}

#[tokio::test]
async fn one_that_will_never_answer_leaves_the_choice_to_the_person() {
    for lost in [Lost::Forgotten, Lost::JoinAgain] {
        let (here, there) = pair(false);
        left_unsure(&here, &there, 3).await;
        let bridge = Bridge::over(&here, OneRoad(there.hands.clone(), Some(lost), None));
        let (_bridge, _, ended) = bridge.asks(7, card(&here)).await;
        assert_eq!(ended["here"], "back", "{lost:?}: {ended}");
        assert!(here.agent().status.is_some());
    }
}

#[tokio::test(start_paused = true)]
async fn one_whose_line_is_down_is_given_up_on_in_15_seconds() {
    let (here, there) = pair(false);
    left_unsure(&here, &there, 3).await;
    let road = OneRoad(there.hands.clone(), Some(Lost::Line), None);
    let crossing = here.arrivals.ledger().all().unwrap().remove(0).id;
    let begun = tokio::time::Instant::now();
    let may = May::TurnOnAnyway;
    let ended = turns_on(&here.hands, &road, 7, &crossing, may).await;
    assert_eq!(ended, Ended::Here(Followed::Back));
    assert!(begun.elapsed() <= ASKS_FOR + Duration::from_secs(1));
}

#[tokio::test(start_paused = true)]
async fn another_slow_move_never_makes_the_card_turn_on_a_second_one() {
    for digit in ["0", "f"] {
        for is_settling in [false, true] {
            let (here, there) = pair(false);
            left_unsure(&here, &there, 3).await;
            let ledger = here.arrivals.ledger();
            let card = ledger.all().unwrap().remove(0).id;
            let slow = CrossingId::new(&digit.repeat(32)).unwrap();
            let other = "0f0f0f0f-b982-4015-a022-6f47f914e501";
            let to = serde_json::from_value(landing()).unwrap();
            ledger.asking(&slow, THERE, other, to, 1).unwrap();
            let road = OneRoad(there.hands.clone(), None, Some(slow.clone()));
            let far = road.to(THERE, None).unwrap();
            let begun = tokio::time::Instant::now();
            let pressed = turns_on(&here.hands, &road, 7, &card, May::TurnOnAnyway);
            let ended = if is_settling {
                tokio::join!(here.hands.settle(&far), pressed).1
            } else {
                let ended = pressed.await;
                assert!(begun.elapsed() < Duration::from_secs(1));
                assert!(here.hands.crossing(&slow).unwrap().is_open());
                ended
            };
            let has_arrived = ended == Ended::Moved(Moved::Arrived(Arrival::Awake));
            let is_busy = is_settling && ended == Ended::Refused(Why::OneAtATime);
            assert!(has_arrived || is_busy, "{digit} {is_settling}: {ended:?}");
            assert!(here.agent().status.is_none() && there.agent().status.is_some());
        }
    }
}

#[tokio::test]
async fn a_computer_with_no_road_never_stops_the_agent() {
    let (here, there) = pair(false);
    let to = MachineId::new([5; 32]);
    let what = json!({"sendAway": {"to": to, "agent": AGENT, "landing": landing()}});
    let (_bridge, news, ended) = Bridge::of(&here, &there).asks(1, what).await;
    assert_eq!((news.len(), ended), (0, json!("noRoad")));
    assert_eq!(here.did("stop"), 0);
}

#[tokio::test]
async fn what_cannot_be_done_is_said_and_the_link_goes_on() {
    let (here, there) = pair(false);
    let bridge = Bridge::of(&here, &there);
    let what = json!({"turnOnHere": {"crossing": "a".repeat(32), "may": "turnOn"}});
    let (bridge, _, ended) = bridge.asks(1, what).await;
    assert_eq!(ended["refused"], "crossingClosed");
    let (_bridge, _, ended) = bridge.asks(2, json!("setUnreadableAside")).await;
    assert_eq!(ended["setAside"], 0);
}

#[tokio::test(start_paused = true)]
async fn two_awake_are_told_even_when_nobody_asked() {
    let (here, there) = two_awake(false).await;
    let known = here.arrivals.ledger().all().unwrap().remove(0);
    let (read, _says) = pipe().unwrap();
    let (reads, write) = pipe().unwrap();
    let (link, _end, _wishes) = Link::over(read, write);
    settle(&link, &here.hands, &Direct(there.hands.clone(), None, None)).await;
    let mut lines = BufReader::new(reads).lines();
    lines.next().unwrap().unwrap();
    let told: Value = serde_json::from_str(&lines.next().unwrap().unwrap()).unwrap();
    assert_eq!(told["settled"]["crossing"], json!(known.id));
    assert_eq!(told["settled"]["how"], json!({"unsettled": "twoAwake"}));
}

#[tokio::test]
async fn stopping_opening_and_talking_go_through_the_bridge_too() {
    let (here, there) = pair(true);
    there.place.with_choices();
    let bridge = Bridge::of(&here, &there);
    let (bridge, _, ended) = bridge.asks(1, json!({"agents": {"on": THERE}})).await;
    assert_eq!(
        ended["done"]["agents"]["agents"].as_array().unwrap().len(),
        1
    );
    let nobody = "4c86d518-b982-4015-a022-6f47f914e5ff";
    let mut bridge = bridge;
    for (agent, text, why) in [(AGENT, " ", "badMessage"), (nobody, "oi", "notFound")] {
        let saying = json!({"agent": agent, "text": text});
        let what = json!({"say": {"on": THERE, "saying": saying}});
        let (same, _, ended) = bridge.asks(2, what).await;
        assert_eq!(ended["done"]["notDone"], why, "{ended}");
        bridge = same;
    }
    let what = json!({"stop": {"on": THERE, "agent": {"agent": AGENT}}});
    let (bridge, _, ended) = bridge.asks(3, what).await;
    assert!(ended["done"]["stopped"].is_object(), "{ended}");
    let opening = json!({"kind": "claude", "preset": "fechado", "name": "b1"});
    let what = json!({"open": {"on": THERE, "opening": opening}});
    let (bridge, _, ended) = bridge.asks(4, what).await;
    assert_eq!(ended["done"]["notDone"], "presetClosed");
    let what = json!({"agents": {"on": MachineId::new([5; 32])}});
    let (_bridge, _, ended) = bridge.asks(5, what).await;
    assert_eq!(ended, json!("noRoad"));
}

#[test]
fn what_the_person_wrote_is_in_no_printed_form() {
    let secret = "o texto da pessoa";
    let to = THERE;
    let opening =
        json!({"on": to, "opening": {"kind": "claude", "preset": "docs", "message": secret}});
    let saying = json!({"on": to, "saying": {"agent": AGENT, "text": secret}});
    for what in [json!({"open": opening}), json!({"say": saying})] {
        let wanted: Wanted = serde_json::from_value(what).unwrap();
        assert!(!format!("{wanted:?}").contains(secret));
    }
    let order = Unsigned {
        from: HERE,
        to,
        action: Action::Message,
        data: secret.to_owned(),
        nonce: Base64Bytes([1; 32]),
    };
    let asked = Question::SignOrder(order);
    assert!(!format!("{asked:?}").contains(secret));
    let order = Order {
        to,
        action: Action::Message,
        data: secret.to_owned(),
        nonce: Base64Bytes([1; 32]),
        signature: Base64Bytes([0; 64]),
        confirmation: None,
    };
    assert!(!format!("{order:?}").contains(secret));
}

#[tokio::test]
async fn starting_again_is_said_and_only_then_the_link_closes() {
    for is_moving in [false, true] {
        let (here, there) = if is_moving {
            two_awake(false).await
        } else {
            pair(false)
        };
        let bridge = Bridge::of(&here, &there);
        let (mut bridge, _, ended) = bridge.asks(3, json!("startAgain")).await;
        if is_moving {
            assert_eq!(ended, json!({"notDone": "moving"}));
            let (_bridge, _, ended) = bridge.asks(4, json!("crossings")).await;
            assert!(ended["crossings"].is_object());
            continue;
        }
        assert_eq!(ended, "startAgain");
        let mut left = String::new();
        let closed = tokio::task::spawn_blocking(move || bridge.reads.read_line(&mut left));
        let closed = tokio::time::timeout(std::time::Duration::from_secs(5), closed).await;
        assert_eq!(closed.unwrap().unwrap().unwrap(), 0);
    }
}

#[tokio::test]
async fn without_a_server_nobody_switches_account_and_the_link_stays() {
    let (here, there) = pair(false);
    let bridge = Bridge::of(&here, &there);
    let (bridge, _, ended) = bridge.asks(3, json!("switchAccount")).await;
    assert_eq!(ended, json!({"notDone": "noServer"}));
    let (_bridge, _, ended) = bridge.asks(4, json!("crossings")).await;
    assert!(ended["crossings"].is_object());
}

#[test]
fn each_change_of_the_person_says_how_it_ended() {
    use crate::account::{Done, Why};
    let ends = |how| you(None, |_| how);
    assert_eq!(ends(Ok(())), Done::NotDone(Why::OnlyReceives));
    let folder = std::env::temp_dir().join("kb-you-that-does-not-exist");
    let fetches = Box::new(|_| -> std::pin::Pin<Box<dyn Future<Output = _> + Send>> {
        Box::pin(std::future::pending())
    });
    let about = AboutYou::at(&folder, HERE, Box::new(|| 1), fetches);
    for (how, end) in [
        (Ok(()), Done::YouChanged),
        (Err(NotKept::NoName), Done::NotDone(Why::Failed)),
        (Err(NotKept::Disk), Done::NotDone(Why::Failed)),
        (Err(NotKept::NoAccountPhoto), Done::NotDone(Why::NotThere)),
    ] {
        assert_eq!(you(Some(&*about), |_| how), end);
    }
}

#[tokio::test]
async fn a_name_goes_to_the_computer_the_person_chose() {
    let (here, there) = pair(false);
    let bridge = Bridge::of(&here, &there);
    let names = |machine| json!({"nameComputer": {"machine": machine, "name": "Sala"}});
    let (bridge, _, ended) = bridge.asks(3, names(THERE)).await;
    assert_eq!(ended, "computerNamed");
    let (_bridge, _, ended) = bridge.asks(4, names(HERE)).await;
    assert_eq!(ended, json!({"notDone": "notThere"}));
}

fn is_awake(side: &There) -> bool {
    side.agent().status.is_some()
}

fn two_with_names((here, there): (There, There)) -> (There, There, CrossingId) {
    here.hands.is_here(HERE);
    there.hands.is_here(THERE);
    let id = here.arrivals.ledger().all().unwrap().remove(0).id;
    (here, there, id)
}

#[tokio::test]
async fn the_person_says_who_stays_and_later_turns_the_other_on() {
    for stays in ["here", "there"] {
        let (here, there, crossing) = two_with_names(two_awake(false).await);
        let bridge = Bridge::of(&here, &there);
        let what = json!({"choose": {"crossing": crossing, "stays": stays}});
        let (bridge, _, ended) = bridge.asks(1, what.clone()).await;
        assert!(ended["refused"].is_null(), "{stays}: {ended}");
        let expected = (stays == "here", stays == "there");
        assert_eq!((is_awake(&here), is_awake(&there)), expected, "{ended}");
        let (bridge, _, _) = bridge.asks(2, what).await;
        assert_eq!((is_awake(&here), is_awake(&there)), expected);
        if stays == "here" {
            continue;
        }
        let back = json!({"turnOnHere": {"crossing": crossing, "may": "takeBack"}});
        let (bridge, _, ended) = bridge.asks(3, back.clone()).await;
        assert_eq!(ended["refused"], "stillRunning", "{ended}");
        assert!(!is_awake(&here));
        there.agent().status = None;
        let (_bridge, _, ended) = bridge.asks(4, back).await;
        assert_eq!(ended["here"], "back", "{ended}");
        assert!(is_awake(&here) && !is_awake(&there));
    }
}

#[tokio::test]
async fn no_answer_turns_nobody_on_until_the_person_insists() {
    let (here, there, crossing) = two_with_names(two_awake(false).await);
    let bridge = Bridge::of(&here, &there);
    let what = json!({"choose": {"crossing": crossing, "stays": "there"}});
    let (bridge, _, _) = bridge.asks(1, what).await;
    drop(bridge);
    there.agent().status = None;
    let off = OneRoad(there.hands.clone(), Some(Lost::NeverSent), None);
    let bridge = Bridge::over(&here, off);
    let on = |may: &str| json!({"turnOnHere": {"crossing": crossing, "may": may}});
    let (bridge, _, ended) = bridge.asks(1, on("takeBack")).await;
    assert_eq!(ended["moved"]["unsettled"], "lineLost", "{ended}");
    assert!(!is_awake(&here));
    let (_bridge, _, ended) = bridge.asks(2, on("turnOnAnyway")).await;
    assert_eq!(ended["here"], "back", "{ended}");
    assert!(is_awake(&here));
}

#[tokio::test(start_paused = true)]
async fn the_other_is_asked_once_a_minute_at_most_and_only_what_changed_is_told() {
    let (here, there, crossing) = two_with_names(two_awake(false).await);
    let road = Direct(there.hands.clone(), None, None);
    here.hands.settle(&road).await;
    here.agent().status = None;
    here.hands.settle(&road).await;
    assert!(here.hands.asks_how_it_stands(&road).await.is_empty());
    there.agent().status = None;
    let news = here.hands.asks_how_it_stands(&road).await;
    assert_eq!(news, [(crossing, Moved::Stayed(Because::LineLost))]);
    assert!(here.hands.may_ask(THERE) && !here.hands.may_ask(THERE));
    tokio::time::advance(Duration::from_secs(61)).await;
    assert!(here.hands.may_ask(THERE));
}

#[tokio::test(start_paused = true)]
async fn a_slow_start_is_never_cut_nor_begun_twice_once_the_other_gave_way() {
    for may in [May::TakeBack, May::TurnOnAnyway] {
        for waits_for_a_turn in [false, true] {
            let (here, there, crossing) = two_with_names(two_awake(false).await);
            here.hands
                .settle(&Direct(there.hands.clone(), None, None))
                .await;
            here.agent().status = None;
            there.agent().status = None;
            here.runner.is_slow_to("--resume", ASKS_FOR * 2);
            let before = here.did("--resume");
            let road = OneRoad(there.hands.clone(), None, None);
            let on = async {
                if waits_for_a_turn {
                    here.hands.is_busy_for(ASKS_FOR * 2).await;
                }
            };
            let asked = turns_on(&here.hands, &road, 7, &crossing, may);
            let ((), ended) = tokio::join!(on, asked);
            assert_eq!(ended, Ended::Here(Followed::Back), "{may:?}");
            assert_eq!(here.did("--resume"), before + 1, "{may:?}");
            assert!(is_awake(&here) && !is_awake(&there));
            let known = there.arrivals.ledger().get(&crossing).unwrap().unwrap();
            assert_eq!(known.phase, Phase::GaveWay, "{may:?}");
        }
    }
}

#[tokio::test(start_paused = true)]
async fn a_line_that_is_down_is_given_up_on_in_15_seconds_by_who_takes_back() {
    let (here, there, crossing) = two_with_names(two_awake(false).await);
    here.hands
        .settle(&Direct(there.hands.clone(), None, None))
        .await;
    here.agent().status = None;
    let road = OneRoad(there.hands.clone(), None, Some(crossing.clone()));
    let begun = tokio::time::Instant::now();
    let ended = turns_on(&here.hands, &road, 7, &crossing, May::TakeBack).await;
    assert_eq!(ended, Ended::Moved(Moved::Unsettled(Because::LineLost)));
    assert!(begun.elapsed() <= ASKS_FOR + Duration::from_secs(1));
    assert!(!is_awake(&here));
}
