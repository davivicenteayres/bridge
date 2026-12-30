use std::io::{BufReader, PipeReader, PipeWriter, pipe};

use serde_json::{Value, json};

use super::*;
use crate::order::{Action, Base64Bytes};
use crate::peers::MachineId;

const OF: MachineId = MachineId::new([1; 32]);

fn order() -> Unsigned {
    Unsigned {
        from: MachineId::new([1; 32]),
        to: MachineId::new([2; 32]),
        action: Action::Stop,
        data: "{\"agent\":\"a\"}".to_owned(),
        nonce: Base64Bytes([7; 32]),
    }
}

struct Bridge {
    reads: BufReader<PipeReader>,
    says: PipeWriter,
}

impl Bridge {
    fn new() -> (Self, Arc<Link>, oneshot::Receiver<End>) {
        let (read, says) = pipe().unwrap();
        let (reads, write) = pipe().unwrap();
        let (link, end, _wishes) = Link::over(read, write);
        let mut bridge = Self {
            reads: BufReader::new(reads),
            says,
        };
        assert_eq!(bridge.reads()["ready"]["version"], VERSION);
        (bridge, link, end)
    }

    fn reads(&mut self) -> Value {
        let mut line = String::new();
        self.reads.read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap()
    }

    fn says(&mut self, line: &str) {
        self.says.write_all(format!("{line}\n").as_bytes()).unwrap();
    }

    fn answers(&mut self, number: &Value, answer: &Value) {
        self.says(&json!({"answers": {"number": number, "answer": answer}}).to_string());
    }

    fn then<T: Send + 'static>(
        mut self,
        act: impl FnOnce(&mut Self) -> T + Send + 'static,
    ) -> std::thread::JoinHandle<(Self, T)> {
        std::thread::spawn(move || {
            let done = act(&mut self);
            (self, done)
        })
    }
}

fn bytes(byte: u8, length: usize) -> Value {
    json!({"bytes": encoded::text(&vec![byte; length])})
}

#[tokio::test]
async fn the_bridge_gets_the_parts_and_never_a_text_to_sign() {
    let (bridge, link, _end) = Bridge::new();
    let bridge = bridge.then(|bridge| {
        let asks = bridge.reads()["asks"].clone();
        bridge.answers(&asks["number"], &bytes(9, 64));
        asks
    });
    let signature = link.signer(Some(5), "uma").sign(&order()).await;
    assert_eq!(signature, Some([9; 64]));
    let (_bridge, asks) = bridge.join().unwrap();
    assert_eq!(asks["errand"], 5);
    let parts = &asks["what"]["signOrder"];
    assert_eq!(parts["action"], "stop");
    assert_eq!(parts["data"], order().data);
    assert!(!asks.to_string().contains("kiwibridge-host"));
}

#[tokio::test]
async fn each_answer_goes_to_its_own_question_and_only_once() {
    let (bridge, link, mut end) = Bridge::new();
    let bridge = bridge.then(|bridge| {
        let one = bridge.reads()["asks"]["number"].clone();
        let two = bridge.reads()["asks"]["number"].clone();
        bridge.answers(&two, &bytes(2, 64));
        bridge.answers(&two, &bytes(3, 64));
        bridge.answers(&one, &bytes(1, 64));
    });
    let signer = link.signer(None, "uma");
    let order = order();
    let (first, second) = tokio::join!(signer.sign(&order), signer.sign(&order));
    assert_eq!((first, second), (Some([1; 64]), Some([2; 64])));
    let _bridge = bridge.join().unwrap();
    assert!(end.try_recv().is_err());
}

#[tokio::test]
async fn a_refusal_or_a_signature_of_another_size_signs_nothing() {
    for answer in [
        json!("nothing"),
        json!("failed"),
        json!("done"),
        bytes(1, 3),
    ] {
        let (bridge, link, _end) = Bridge::new();
        let bridge = bridge.then(move |bridge| {
            let number = bridge.reads()["asks"]["number"].clone();
            bridge.answers(&number, &answer);
        });
        assert_eq!(link.signer(None, "uma").sign(&order()).await, None);
        drop(bridge.join());
    }
}

#[tokio::test]
async fn whoever_gives_up_closes_the_box_in_the_bridge() {
    let (mut bridge, link, mut end) = Bridge::new();
    let asking = async { link.signer(Some(1), "uma").sign(&order()).await };
    let waited = tokio::time::timeout(Duration::from_millis(20), asking).await;
    assert!(waited.is_err());
    let number = bridge.reads()["asks"]["number"].clone();
    assert_eq!(bridge.reads()["neverMind"]["number"], number);
    bridge.answers(&number, &bytes(1, 64));
    std::thread::sleep(Duration::from_millis(20));
    assert!(end.try_recv().is_err());
}

#[tokio::test]
async fn a_question_that_holds_the_only_thread_still_hears_its_answer() {
    let (bridge, link, _end) = Bridge::new();
    let bridge = bridge.then(|bridge| {
        let asks = bridge.reads()["asks"].clone();
        assert_eq!(asks["what"], json!({"orderKey": {"of": OF}}));
        bridge.answers(&asks["number"], &bytes(4, 65));
    });
    let answer = link.ask_now(Question::OrderKey { of: OF }, QUICK);
    assert_eq!(answer, Ok(Answer::Bytes(vec![4; 65])));
    let (mut bridge, ()) = bridge.join().unwrap();
    let name = Question::ConfirmKey {
        bridge: "a1".repeat(16),
    };
    let late = link.ask_now(name, Duration::from_millis(20));
    assert_eq!(late, Err(CouldNotAsk));
    let number = bridge.reads()["asks"]["number"].clone();
    assert_eq!(bridge.reads()["neverMind"]["number"], number);
}

#[tokio::test]
async fn what_nobody_understands_ends_it_and_signs_nothing() {
    let long = "a".repeat(LONGEST_LINE + 1);
    for line in [
        "",
        "{",
        r#"{"open":{}}"#,
        r#"{"answers":{"number":99,"answer":"nothing"}}"#,
        r#"{"answers":{"number":0,"answer":"nothing"}}"#,
        r#"{"answers":{"number":1,"answer":"nothing","text":"a"}}"#,
        long.as_str(),
    ] {
        let (bridge, link, end) = Bridge::new();
        let line = line.to_owned();
        let bridge = bridge.then(move |bridge| {
            bridge.reads();
            bridge.says(&line);
        });
        assert_eq!(link.signer(None, "uma").sign(&order()).await, None);
        assert_eq!(end.await, Ok(End::NotUnderstood));
        assert_eq!(
            link.ask_now(Question::OrderKey { of: OF }, QUICK),
            Err(CouldNotAsk)
        );
        drop(bridge.join());
    }
}

#[tokio::test]
async fn a_bridge_that_closes_ends_it_and_signs_nothing() {
    let (mut bridge, link, end) = Bridge::new();
    let bridge = std::thread::spawn(move || {
        bridge.reads();
        drop(bridge);
    });
    assert_eq!(link.signer(None, "uma").sign(&order()).await, None);
    assert_eq!(end.await, Ok(End::BridgeGone));
    bridge.join().unwrap();
}

#[tokio::test]
async fn an_errand_is_heard_given_up_and_never_numbered_twice() {
    let (read, mut says) = pipe().unwrap();
    let (_reads, write) = pipe().unwrap();
    let (link, end, mut wishes) = Link::over(read, write);
    let wants = b"{\"wants\":{\"errand\":3,\"what\":\"crossings\"}}\n";
    says.write_all(wants).unwrap();
    let wish = wishes.recv().await.unwrap();
    assert_eq!((wish.errand, wish.is_given_up()), (3, false));
    says.write_all(b"{\"givesUp\":{\"errand\":3}}\n{\"givesUp\":{\"errand\":9}}\n")
        .unwrap();
    while !wish.is_given_up() {
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
    link.ended(3, Ended::NoRoad);
    says.write_all(wants).unwrap();
    assert!(!wishes.recv().await.unwrap().is_given_up());
    says.write_all(wants).unwrap();
    assert_eq!(end.await, Ok(End::NotUnderstood));
    assert!(wishes.recv().await.is_none());
}

#[tokio::test]
async fn only_the_first_number_typed_counts_and_only_while_it_was_asked() {
    let (read, mut says) = pipe().unwrap();
    let (_reads, write) = pipe().unwrap();
    let (link, _end, mut wishes) = Link::over(read, write);
    let early = b"{\"typed\":{\"errand\":3,\"number\":\"000000\"}}\n";
    says.write_all(early).unwrap();
    says.write_all(b"{\"wants\":{\"errand\":3,\"what\":\"join\"}}\n")
        .unwrap();
    let wish = wishes.recv().await.unwrap();
    let typed = wish.typed().unwrap();
    assert!(wish.typed().is_none());
    says.write_all(
        b"{\"typed\":{\"errand\":3,\"number\":\"042917\"}}\n{\"typed\":{\"errand\":3,\"number\":\"111111\"}}\n",
    )
    .unwrap();
    assert_eq!(typed.await, Ok("042917".to_owned()));
    link.ended(3, Ended::NoRoad);
}

#[tokio::test]
async fn it_is_known_when_the_screen_is_seen_and_a_person_asked_another_computer() {
    let (read, says) = pipe().unwrap();
    let (_reads, write) = pipe().unwrap();
    let (link, _end, mut wishes) = Link::over(read, write);
    let mut says = says;
    let (mut watched, mut far) = (link.watched(), link.far_errands());
    assert!(!*watched.borrow());
    writeln!(says, "{}", json!({"watch": true})).unwrap();
    watched.wait_for(|it| *it).await.unwrap();
    let on = MachineId::new([2; 32]);
    let there = json!({"agents": {"on": on}});
    for (errand, what) in [(1, json!("account")), (2, there)] {
        writeln!(
            says,
            "{}",
            json!({"wants": {"errand": errand, "what": what}})
        )
        .unwrap();
    }
    for _ in 0..2 {
        wishes.recv().await.unwrap();
    }
    assert_eq!(*far.borrow_and_update(), 1);
    link.ended(1, Ended::NoRoad);
    assert_eq!(*far.borrow_and_update(), 1);
    link.ended(2, Ended::NoRoad);
    assert_eq!(*far.borrow_and_update(), 0);
    let mut in_sight = link.in_sight();
    assert!(!*in_sight.borrow());
    writeln!(says, "{}", json!({"inSight": true})).unwrap();
    in_sight.wait_for(|it| *it).await.unwrap();
    writeln!(says, "{}", json!({"watch": false})).unwrap();
    watched.wait_for(|it| !*it).await.unwrap();
    assert!(*in_sight.borrow());
}

#[tokio::test]
async fn starting_again_is_known_before_the_bridge_sees_the_end() {
    let (read, mut says) = pipe().unwrap();
    let (mut reads, write) = pipe().unwrap();
    let (link, end, _wishes) = Link::over(read, write);
    let bridge = std::thread::spawn(move || {
        let mut left = Vec::new();
        reads.read_to_end(&mut left).unwrap();
        drop(says.write_all(b"\n"));
    });
    link.closes();
    assert_eq!(end.await, Ok(End::StartsAgain));
    bridge.join().unwrap();
}

async fn told_to_go_on(says: &str) -> Result<(), Because> {
    let (read, mut to_host) = pipe().unwrap();
    let (_reads, write) = pipe().unwrap();
    let (_link, _end, mut wishes) = Link::over(read, write);
    writeln!(to_host, r#"{{"wants":{{"errand":3,"what":"crossings"}}}}"#).unwrap();
    let wish = wishes.recv().await.unwrap();
    writeln!(to_host, "{says}").unwrap();
    wish.is_told_to_go_on().await
}

#[tokio::test]
async fn a_big_talk_goes_on_with_a_yes_and_stops_when_given_up() {
    let said = told_to_go_on(r#"{"goesOn":{"errand":3}}"#).await;
    assert_eq!(said, Ok(()));
    let said = told_to_go_on(r#"{"givesUp":{"errand":3}}"#).await;
    assert_eq!(said, Err(Because::Cancelled));
}

#[tokio::test(start_paused = true)]
async fn a_yes_to_another_errand_is_no_yes_and_the_wait_ends() {
    let said = told_to_go_on(r#"{"goesOn":{"errand":9}}"#).await;
    assert_eq!(said, Err(Because::NoAnswer));
}

#[test]
fn only_a_box_the_person_closed_counts_as_a_no() {
    assert_eq!(yes_of::<()>(Ok(Answer::Bytes(vec![7]))), Ok(vec![7]));
    assert_eq!(yes_of::<()>(Ok(Answer::Nothing)), Err(NoYes::SaidNo));
    for broken in [Ok(Answer::Failed), Ok(Answer::Done), Err(())] {
        assert_eq!(yes_of(broken), Err(NoYes::Failed));
    }
}
