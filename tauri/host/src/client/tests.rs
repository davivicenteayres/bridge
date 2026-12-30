use aws_lc_rs::signature::{Ed25519KeyPair, KeyPair};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

use super::*;
use crate::account::not_done;

struct Gives {
    nonce: String,
}

impl Line for Gives {
    async fn call(&self, call: Call) -> Option<Said> {
        assert_eq!(call.path, "/v1/nonce");
        Some(Said {
            is_good: true,
            body: self.nonce.clone().into_bytes(),
        })
    }
}

pub(crate) fn contract() -> Value {
    serde_json::from_str(include_str!("../../../../Tests/shared/accounts/cases.json")).unwrap()
}

#[tokio::test]
async fn every_request_goes_as_the_contract_says() {
    let contract = contract();
    let name = contract["server"].as_str().unwrap();
    let key = Ed25519KeyPair::from_seed_unchecked(&[1; 32]).unwrap();
    let ours = MachineId::new(key.public_key().as_ref().try_into().unwrap());
    assert_eq!(contract["seed"], "01".repeat(32));
    assert_eq!(contract["from"], ours.to_string());
    let sign = |text: &str| key.sign(text.as_bytes()).as_ref().to_vec();
    let requests = contract["requests"].as_array().unwrap();
    for asked in requests {
        let word = |name: &str| asked[name].as_str().unwrap();
        let (action, body, nonce) = (word("action"), word("body"), word("nonce"));
        let text = signed_text(name, ours, action, body.as_bytes(), nonce);
        assert_eq!(hex(&sign(&text)), word("signature"), "{action}");
        if body != "{}" {
            continue;
        }
        let nonce = nonce.to_owned();
        let server = Server::new(Gives { nonce }, name.to_owned(), ours, sign);
        let call = server.signed(action, &Nothing {}).await.unwrap();
        let signed = call.signed.unwrap();
        assert_eq!(call.path, format!("/v1/{action}"));
        assert_eq!(signed.from, ours.to_string());
        assert_eq!(signed.nonce, word("nonce"));
        assert_eq!(signed.signature, word("signature"), "{action}");
        assert_eq!(signed.body, b"{}");
    }
}

async fn hears(status: u16, answer: &str) -> ServerError {
    let door = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let place = format!("http://{}", door.local_addr().unwrap());
    let long = answer.len();
    let answers = [(200, 2, "00"), (status, long, answer)];
    let serving = async {
        for (status, long, body) in answers {
            let (mut line, _) = door.accept().await.unwrap();
            let mut asked = Vec::new();
            while !asked.ends_with(b"\r\n\r\n") && !asked.ends_with(b"{}") {
                asked.push(line.read_u8().await.unwrap());
            }
            let head = format!("HTTP/1.1 {status} X\r\nconnection: close");
            let said = format!("{head}\r\ncontent-length: {long}\r\n\r\n{body}");
            line.write_all(said.as_bytes()).await.unwrap();
        }
    };
    let ours = MachineId::new([1; 32]);
    let name = "https://ours.example".to_owned();
    let server = Server::new(Web::plain(&place), name, ours, |_: &str| vec![0; 64]);
    let nothing = Nothing {};
    let asking = server.ask::<Nothing>("account", &nothing);
    let (said, ()) = tokio::join!(asking, serving);
    said.err().unwrap()
}

async fn told(status: u16, why: &str) -> Value {
    let answer = json!({ "error": why, "limit": 2 }).to_string();
    serde_json::to_value(not_done(hears(status, &answer).await)).unwrap()
}

#[tokio::test]
async fn every_no_of_the_contract_is_told_as_it_says() {
    for refusal in contract()["refusals"].as_array().unwrap() {
        let why = refusal["why"].as_str().unwrap();
        let status = u16::try_from(refusal["status"].as_u64().unwrap()).unwrap();
        let told = told(status, why).await;
        assert_eq!(told, json!({ "notDone": refusal["app"] }), "{why}");
    }
}

#[tokio::test]
async fn the_server_cannot_say_what_only_this_app_may_say() {
    for word in [
        "wrongNumber",
        "wrongNumberThere",
        "otherStopped",
        "incomplete",
        "notAccepted",
        "moving",
        "forgottenHere",
        "needsAVouch",
        "notVouched",
        "answeredElsewhere",
        "tooManyTries",
        "noKey",
        "noPort",
        "noServer",
        "noAnswer",
    ] {
        let told = told(409, word).await;
        assert_eq!(told, json!({ "notDone": "needsUpdate" }), "{word}");
    }
}

#[tokio::test]
async fn a_door_with_no_server_behind_it_is_no_answer() {
    assert_eq!(hears(502, "").await, ServerError::NoAnswer);
    assert_eq!(hears(409, "").await, ServerError::Strange);
}

pub(crate) fn writes(action: &str, what: &impl Serialize) {
    let contract = contract();
    let mut requests = contract["requests"].as_array().unwrap().iter();
    let asked = requests.find(|it| it["action"] == action).unwrap();
    let body = serde_json::to_string(what).unwrap();
    assert_eq!(asked["body"], body, "{action}");
}

fn objects(value: &Value, at: &str, found: &mut Vec<String>) {
    match value {
        Value::Object(fields) => {
            found.push(at.to_owned());
            for (name, field) in fields {
                objects(field, &format!("{at}/{name}"), found);
            }
        }
        Value::Array(items) => {
            for (number, item) in items.iter().enumerate() {
                objects(item, &format!("{at}/{number}"), found);
            }
        }
        _ => {}
    }
}

pub(crate) fn reads<T: DeserializeOwned>(action: &str) {
    let contract = contract();
    let answers = contract["answers"].as_array().unwrap().iter();
    let ours = answers.filter(|it| it["actions"].as_array().unwrap().contains(&json!(action)));
    let mut count = 0;
    for answer in ours {
        count += 1;
        let body: Value = serde_json::from_str(answer["body"].as_str().unwrap()).unwrap();
        let is_read = |body: Value| serde_json::from_value::<T>(body).is_ok();
        assert!(is_read(body.clone()), "{action}: {body}");
        let mut places = Vec::new();
        objects(&body, "", &mut places);
        for place in places {
            let mut more = body.clone();
            more.pointer_mut(&place).unwrap()["somethingNew"] = json!([1]);
            assert!(is_read(more), "{action}: one more in {place:?}");
            let fields = body.pointer(&place).unwrap().as_object().unwrap();
            for name in fields.keys() {
                let mut less = body.clone();
                let there = less.pointer_mut(&place).unwrap();
                there.as_object_mut().unwrap().remove(name);
                let may = answer["mayMiss"].as_array().unwrap().contains(&json!(name));
                assert_eq!(is_read(less), may, "{action}: {place} without {name}");
                let mut strange = body.clone();
                strange.pointer_mut(&place).unwrap()[name] = json!(1.5);
                assert!(!is_read(strange), "{action}: {place} with a strange {name}");
            }
        }
    }
    assert!(count > 0, "{action}");
}

pub(crate) fn newer<T: DeserializeOwned>(action: &str) -> Vec<T> {
    let contract = contract();
    let answers = contract["newer"].as_array().unwrap().iter();
    let ours = answers.filter(|it| it["actions"].as_array().unwrap().contains(&json!(action)));
    ours.map(|it| serde_json::from_str(it["body"].as_str().unwrap()).unwrap())
        .collect()
}

#[test]
fn a_system_we_do_not_know_yet_is_still_shown() {
    let read = newer::<Joining>("join-next");
    assert_eq!(read.len(), 3);
    for one in read {
        let shown = match one {
            Joining::Waiting => Vec::new(),
            Joining::TwoOthers { others } => others,
            Joining::Met { with, .. } => vec![with],
        };
        assert!(!shown.is_empty());
        assert!(shown.iter().all(|it| it.says_it_is == System::Unknown));
    }
    assert_ne!(System::here(), System::Unknown, "we never say it");
}

#[test]
fn joining_is_as_the_contract_says() {
    writes("join", &Join { role: "controls" });
    writes("join-next", &JoinNext { seen: 0 });
    let message = Bytes(b"a message".to_vec());
    writes("join-send", &JoinSend { turn: 0, message });
    reads::<Joining>("join");
    reads::<Joining>("join-next");
    for action in ["join-send", "join-give-up"] {
        reads::<Nothing>(action);
    }
}
