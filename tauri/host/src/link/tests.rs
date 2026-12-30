use std::time::Duration;

use super::*;
use crate::order::{Action, Base64Bytes};
use crate::peers::MachineId;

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
    link: Arc<Link>,
    said: mpsc::Receiver<Vec<u8>>,
    tell: mpsc::Sender<Line>,
    end: tokio::task::JoinHandle<End>,
}

impl Bridge {
    async fn new() -> Self {
        let (say, said) = mpsc::channel(8);
        let (tell, heard) = mpsc::channel(8);
        let link = Link::new(say);
        let listening = Arc::clone(&link);
        let end = tokio::spawn(async move { listening.listen(heard).await });
        let mut bridge = Self {
            link,
            said,
            tell,
            end,
        };
        assert_eq!(bridge.reads().await["ready"]["version"], VERSION);
        bridge
    }

    async fn reads(&mut self) -> serde_json::Value {
        let line = self.said.recv().await.unwrap();
        assert_eq!(line.last(), Some(&b'\n'));
        serde_json::from_slice(&line).unwrap()
    }

    async fn says(&self, line: &str) {
        let line = Line::Whole(line.as_bytes().to_vec());
        self.tell.send(line).await.unwrap();
    }

    fn asks(&self) -> tokio::task::JoinHandle<Option<[u8; 64]>> {
        let link = Arc::clone(&self.link);
        tokio::spawn(async move { link.signer(5).sign(&order()).await })
    }
}

fn signed(number: &serde_json::Value, byte: u8, length: usize) -> String {
    let signature = Confirmation(vec![byte; length]);
    serde_json::json!({"signed": {"number": number, "signature": signature}}).to_string()
}

#[tokio::test]
async fn the_bridge_gets_the_parts_and_never_a_text_to_sign() {
    let mut bridge = Bridge::new().await;
    let asked = bridge.asks();
    let sign = bridge.reads().await["sign"].clone();
    assert_eq!(sign["errand"], 5);
    let parts = &sign["what"]["order"];
    assert_eq!(parts["action"], "stop");
    assert_eq!(parts["data"], order().data);
    assert!(!sign.to_string().contains("kiwibridge-host"));
    bridge.says(&signed(&sign["number"], 9, 64)).await;
    assert_eq!(asked.await.unwrap(), Some([9; 64]));
}

#[tokio::test]
async fn each_answer_goes_to_its_own_question_and_only_once() {
    let mut bridge = Bridge::new().await;
    let first = bridge.asks();
    let one = bridge.reads().await["sign"]["number"].clone();
    let second = bridge.asks();
    let two = bridge.reads().await["sign"]["number"].clone();
    bridge.says(&signed(&two, 2, 64)).await;
    bridge.says(&signed(&two, 3, 64)).await;
    bridge.says(&signed(&one, 1, 64)).await;
    assert_eq!(first.await.unwrap(), Some([1; 64]));
    assert_eq!(second.await.unwrap(), Some([2; 64]));
    assert!(!bridge.end.is_finished());
}

#[tokio::test]
async fn a_refusal_or_a_signature_of_another_size_signs_nothing() {
    let mut bridge = Bridge::new().await;
    for answer in ["null", "\"AAAA\""] {
        let asked = bridge.asks();
        let number = bridge.reads().await["sign"]["number"].clone();
        let line = format!(r#"{{"signed":{{"number":{number},"signature":{answer}}}}}"#);
        bridge.says(&line).await;
        assert_eq!(asked.await.unwrap(), None);
    }
}

#[tokio::test]
async fn whoever_gives_up_closes_the_box_in_the_bridge() {
    let mut bridge = Bridge::new().await;
    let asked = bridge.asks();
    let number = bridge.reads().await["sign"]["number"].clone();
    asked.abort();
    assert_eq!(bridge.reads().await["neverMind"]["number"], number);
    bridge.says(&signed(&number, 1, 64)).await;
    tokio::time::sleep(Duration::from_millis(20)).await;
    assert!(!bridge.end.is_finished());
}

#[tokio::test]
async fn what_nobody_understands_ends_it_and_signs_nothing() {
    for line in [
        "",
        "{",
        r#"{"open":{}}"#,
        r#"{"signed":{"number":99,"signature":null}}"#,
        r#"{"signed":{"number":1,"signature":null,"text":"a"}}"#,
    ] {
        let mut bridge = Bridge::new().await;
        let asked = bridge.asks();
        bridge.reads().await;
        bridge.says(line).await;
        assert_eq!(asked.await.unwrap(), None, "{line}");
        assert_eq!(bridge.end.await.unwrap(), End::NotUnderstood, "{line}");
    }
}

#[tokio::test]
async fn a_bridge_that_closes_ends_it_and_signs_nothing() {
    let mut bridge = Bridge::new().await;
    let asked = bridge.asks();
    bridge.reads().await;
    drop(bridge.tell);
    assert_eq!(asked.await.unwrap(), None);
    assert_eq!(bridge.end.await.unwrap(), End::BridgeGone);
}

#[test]
fn a_line_has_a_limit_and_half_a_line_is_not_a_line() {
    let long = vec![b'a'; LONGEST_LINE + 1];
    for (bytes, lines) in [
        (
            b"one\ntwo\n".to_vec(),
            vec![Line::Whole(b"one".into()), Line::Whole(b"two".into())],
        ),
        (
            b"one\ntw".to_vec(),
            vec![Line::Whole(b"one".into()), Line::TooLong],
        ),
        (long, vec![Line::TooLong]),
    ] {
        let (_say, mut heard) = over(io::Cursor::new(bytes), io::sink());
        let mut got = Vec::new();
        while let Some(line) = heard.blocking_recv() {
            got.push(line);
        }
        assert!(got == lines);
    }
}
