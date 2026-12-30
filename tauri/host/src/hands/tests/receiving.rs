use super::moving::{AGENT, There, id, not, talk_of};
use super::*;
use crate::crossing::bundle::Total;
use crate::crossing::ledger::{Landing, Phase};

pub(crate) fn receiver() -> There {
    let place = Place::new();
    place.with_choices();
    let there = There::at(place, true);
    there.agent().is_listed = false;
    there
}

pub(crate) fn landing() -> Landing {
    Landing {
        kind: AgentKind::Claude,
        name: "docs-1".to_owned(),
        preset: "docs".to_owned(),
        project: Some("side-project".to_owned()),
        creates: false,
        through: None,
    }
}

fn taking(digit: char, total: Total) -> Taking {
    Taking {
        crossing: id(digit),
        agent: AGENT.to_owned(),
        total,
        landing: landing(),
    }
}

async fn take(there: &There, taking: Taking) -> Outcome {
    let data = serde_json::to_string(&Moving::Take(taking)).unwrap();
    there.hands.act(MAC, Action::Move, &data, &|| true).await
}

const fn have(bytes: u64) -> Outcome {
    Outcome::Followed(Followed::Have(bytes))
}

const fn arrived(arrival: Arrival) -> Outcome {
    Outcome::Followed(Followed::Arrived(arrival))
}

async fn carry(from: &There, to: &There, digit: char) -> Total {
    let total = from.left(digit).await;
    assert_eq!(take(to, taking(digit, total)).await, have(0));
    let piece = from.hands.piece(MAC, &id(digit), 0).await.unwrap();
    let kept = to.hands.keep(MAC, &id(digit), 0, piece).await;
    assert_eq!(kept, Ok(total.bytes));
    total
}

fn land(digit: char) -> Following {
    Following::Land {
        crossing: id(digit),
        accepted: None,
    }
}

fn fate(digit: char) -> Following {
    Following::Fate {
        crossing: id(digit),
        agent: AGENT.to_owned(),
    }
}

fn resumed(there: &There) -> Vec<Call> {
    let mut calls = there.runner.calls();
    calls.retain(|call| call.arguments.iter().any(|word| word == "--resume"));
    calls
}

#[tokio::test(start_paused = true)]
async fn an_agent_goes_from_one_computer_to_the_other_and_wakes_once() {
    let (from, to) = (There::new(), receiver());
    let total = carry(&from, &to, 'a').await;
    assert_eq!(to.follow(OTHER, &land('a')).await, not(Why::CrossingClosed));
    assert_eq!(to.follow(MAC, &land('a')).await, arrived(Arrival::Awake));
    assert_eq!(to.follow(MAC, &land('a')).await, arrived(Arrival::Awake));
    assert_eq!(to.follow(MAC, &fate('a')).await, arrived(Arrival::Awake));
    let release = Following::Release {
        crossing: id('a'),
        total,
    };
    from.follow(MAC, &release).await;
    assert_eq!(from.did("rm"), 1);
    assert_eq!(fs::read_to_string(talk_of(&to.place)).unwrap(), "a\n");
    let calls = resumed(&to);
    assert_eq!(calls.len(), 1);
    let project = to.place.project().to_string_lossy().into_owned();
    let words = calls[0].arguments.join(" ");
    assert!(calls[0].folder.as_deref() == Some(&*project) || words.contains(&*project));
    assert!(words.contains(&format!("--resume {AGENT} --bg --name docs-1")));
    assert!(words.contains("claude-opus-5-6"), "{words}");
    assert!(!words.contains("dangerously"), "{words}");
}

#[tokio::test(start_paused = true)]
async fn a_lost_answer_never_leaves_two_awake() {
    let (from, to) = (There::new(), receiver());
    carry(&from, &to, 'a').await;
    assert_eq!(
        to.follow(MAC, &fate('a')).await,
        Outcome::Followed(Followed::NeverArrives)
    );
    assert_eq!(to.follow(MAC, &land('a')).await, not(Why::CrossingClosed));
    assert_eq!(to.did("--resume"), 0);
    assert!(!talk_of(&to.place).exists());
    let back = Following::Back { crossing: id('a') };
    assert_eq!(
        from.follow(MAC, &back).await,
        Outcome::Followed(Followed::Back)
    );
    carry(&from, &to, 'b').await;
    assert_eq!(to.follow(MAC, &land('b')).await, arrived(Arrival::Awake));
    assert_eq!(to.follow(MAC, &fate('b')).await, arrived(Arrival::Awake));
}

#[tokio::test(start_paused = true)]
async fn pieces_go_on_from_where_they_stopped() {
    let (from, to) = (There::new(), receiver());
    let total = from.left('a').await;
    take(&to, taking('a', total)).await;
    let piece = from.hands.piece(MAC, &id('a'), 0).await.unwrap();
    let (first, rest) = piece.split_at(7);
    let keep = |from, at, piece: &[u8]| to.hands.keep(from, &ID_A, at, piece.to_vec());
    assert_eq!(keep(MAC, 0, first).await, Ok(7));
    assert_eq!(keep(MAC, 0, first).await, Ok(7));
    assert_eq!(keep(MAC, 9, rest).await, Ok(7));
    assert_eq!(keep(OTHER, 7, rest).await, Err(Why::CrossingClosed));
    assert_eq!(to.follow(MAC, &land('a')).await, not(Why::TalkChanged));
    let again = Following::Have { crossing: id('a') };
    assert_eq!(to.follow(MAC, &again).await, have(0));
    assert_eq!(keep(MAC, 0, &piece).await, Ok(total.bytes));
    assert!(to.hands.expects(MAC) && !to.hands.expects(OTHER));
    assert_eq!(to.follow(MAC, &land('a')).await, arrived(Arrival::Awake));
    assert!(!to.hands.expects(MAC));
}

static ID_A: std::sync::LazyLock<CrossingId> = std::sync::LazyLock::new(|| id('a'));

#[tokio::test(start_paused = true)]
async fn what_cannot_be_received_is_told_before_a_byte_comes() {
    let from = There::new();
    let total = from.left('a').await;
    let mut closed = taking('a', total);
    closed.landing.preset = "fechado".to_owned();
    let mut outside = taking('a', total);
    outside.landing.project = Some("outro".to_owned());
    let mut dashed = taking('a', total);
    dashed.landing.name = "--all".to_owned();
    let mut stranger = taking('a', total);
    stranger.agent = "../x".to_owned();
    for (taking, why) in [
        (closed, Why::PresetClosed),
        (outside, Why::ProjectOutside),
        (dashed, Why::NotUnderstood),
        (stranger, Why::NotUnderstood),
    ] {
        let to = receiver();
        assert_eq!(take(&to, taking).await, not(why));
        assert_eq!(to.phase('a'), None);
    }
    let to = receiver();
    to.agent().says_no_room = true;
    assert_eq!(take(&to, taking('a', total)).await, not(Why::NoRoom));
    to.agent().says_no_room = false;
    to.agent().is_listed = true;
    to.agent().status = Some("idle");
    assert_eq!(take(&to, taking('a', total)).await, not(Why::StillRunning));
    assert_eq!(to.phase('a'), None);
}

#[tokio::test(start_paused = true)]
async fn one_that_wakes_here_meanwhile_keeps_its_talk() {
    let (from, to) = (There::new(), receiver());
    carry(&from, &to, 'a').await;
    fs::create_dir_all(talk_of(&to.place).parent().unwrap()).unwrap();
    fs::write(talk_of(&to.place), "outra\n").unwrap();
    to.agent().is_listed = true;
    to.agent().status = Some("busy");
    assert_eq!(to.follow(MAC, &land('a')).await, not(Why::StillRunning));
    assert_eq!(fs::read_to_string(talk_of(&to.place)).unwrap(), "outra\n");
    to.agent().status = None;
    assert_eq!(to.follow(MAC, &land('a')).await, not(Why::TalkNotTheSame));
    assert_eq!(fs::read_to_string(talk_of(&to.place)).unwrap(), "outra\n");
    assert_eq!(to.phase('a'), Some(Phase::Receiving));
    assert_eq!(to.did("rm"), 0);
    fs::write(talk_of(&to.place), "a\n").unwrap();
    assert_eq!(to.follow(MAC, &land('a')).await, arrived(Arrival::Awake));
    assert_eq!(to.did("rm"), 1);
}

#[tokio::test(start_paused = true)]
async fn one_that_does_not_wake_has_arrived_and_stays_asleep() {
    let (from, to) = (There::new(), receiver());
    carry(&from, &to, 'a').await;
    to.agent().comes_back = false;
    assert_eq!(to.follow(MAC, &land('a')).await, arrived(Arrival::Asleep));
    assert_eq!(to.follow(MAC, &fate('a')).await, arrived(Arrival::Asleep));
    assert_eq!(fs::read_to_string(talk_of(&to.place)).unwrap(), "a\n");
}

#[tokio::test(start_paused = true)]
async fn an_agent_goes_and_comes_back_twice() {
    let (home, away) = (There::new(), receiver());
    home.place.with_choices();
    let mut said = "a\n".to_owned();
    for (digit, back) in [('a', 'b'), ('c', 'd')] {
        for (from, to, digit) in [(&home, &away, digit), (&away, &home, back)] {
            let total = carry(from, to, digit).await;
            assert_eq!(to.follow(MAC, &land(digit)).await, arrived(Arrival::Awake));
            let release = Following::Release {
                crossing: id(digit),
                total,
            };
            from.follow(MAC, &release).await;
            said.push_str("mais\n");
            fs::write(talk_of(&to.place), &said).unwrap();
            tokio::time::sleep(LOOK_AGAIN).await;
        }
    }
    assert_eq!(fs::read_to_string(talk_of(&home.place)).unwrap(), said);
}

#[tokio::test(start_paused = true)]
async fn a_total_that_never_fits_leaves_the_way_free() {
    let (from, to) = (There::new(), receiver());
    let total = from.left('a').await;
    for bytes in [0, crate::crossing::bundle::MAX_TOTAL + 1] {
        let wrong = Total { bytes, ..total };
        assert_eq!(take(&to, taking('b', wrong)).await, not(Why::TalkTooBig));
        assert_eq!(to.phase('b'), None);
    }
    assert_eq!(take(&to, taking('a', total)).await, have(0));
}

#[tokio::test(start_paused = true)]
async fn one_left_half_awake_is_closed_with_what_the_list_says() {
    for is_awake in [true, false] {
        let (from, to) = (There::new(), receiver());
        carry(&from, &to, 'a').await;
        to.arrivals.prepare(&id('a'), MAC).unwrap();
        let project = to.place.project();
        to.arrivals.land(&id('a'), MAC, &project, 100).unwrap();
        to.agent().is_listed = is_awake;
        to.agent().status = is_awake.then_some("idle");
        let said = if is_awake {
            Arrival::Awake
        } else {
            Arrival::Asleep
        };
        assert_eq!(to.follow(MAC, &fate('a')).await, arrived(said));
        assert_eq!(to.phase('a'), Some(Phase::Arrived));
        assert_eq!(to.did("--resume"), 0);
    }
}

#[tokio::test(start_paused = true)]
async fn a_copy_that_does_not_stop_is_told() {
    let (from, to) = (There::new(), receiver());
    carry(&from, &to, 'a').await;
    to.agent().comes_as_copy = true;
    to.agent().can_stop = false;
    let told = to.follow(MAC, &land('a')).await;
    assert_eq!(told, arrived(Arrival::CopyAwake));
}

#[tokio::test(start_paused = true)]
async fn a_name_in_use_is_refused_before_a_byte_comes() {
    let (from, to) = (There::new(), receiver());
    let total = from.left('a').await;
    to.agent().copy_runs = true;
    assert_eq!(take(&to, taking('a', total)).await, not(Why::NameTaken));
    assert_eq!(to.phase('a'), None);
}
