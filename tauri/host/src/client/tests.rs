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

fn contract() -> Value {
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
    let answer = json!({ "error": why }).to_string();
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
        assert_eq!(told, json!({ "notDone": "failed" }), "{word}");
    }
}

#[tokio::test]
async fn a_door_with_no_server_behind_it_is_no_answer() {
    assert_eq!(hears(502, "").await, ServerError::NoAnswer);
    assert_eq!(hears(409, "").await, ServerError::Strange);
}
