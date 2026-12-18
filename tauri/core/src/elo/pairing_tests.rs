use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};

use super::tests::{FakeMac, wire};
use super::*;

const PAIRING_HELLO: &str =
    r#"{"elo":1,"type":"hello","side":"mac","bridge":"0.3.0","actions":["mac.status","elo.pair"]}"#;
const OLD_HELLO: &str =
    r#"{"elo":1,"type":"hello","side":"mac","bridge":"0.2.0","actions":["mac.status"]}"#;

#[derive(Default)]
struct FakeKeys {
    unsupported: bool,
    key: Mutex<Option<Vec<u8>>>,
    created: AtomicUsize,
    deleted: AtomicUsize,
    refuse: Option<&'static str>,
    refuse_delete: Option<&'static str>,
    unreadable: Option<&'static str>,
}

impl HelloKeys for FakeKeys {
    type Error = String;

    fn supported(&self) -> bool {
        !self.unsupported
    }

    fn public_key(&self) -> Result<Option<Vec<u8>>, String> {
        if let Some(why) = self.unreadable {
            return Err(why.to_owned());
        }
        Ok(self.key.lock().unwrap().clone())
    }

    fn create_key(&self) -> Result<Vec<u8>, String> {
        if let Some(why) = self.refuse {
            return Err(why.to_owned());
        }
        let made = self.created.fetch_add(1, Ordering::SeqCst) + 1;
        let spki = vec![u8::try_from(made).unwrap(); 8];
        *self.key.lock().unwrap() = Some(spki.clone());
        Ok(spki)
    }

    fn delete_key(&self) -> Result<(), String> {
        if let Some(why) = self.refuse_delete {
            return Err(why.to_owned());
        }
        self.deleted.fetch_add(1, Ordering::SeqCst);
        *self.key.lock().unwrap() = None;
        Ok(())
    }
}

#[derive(serde::Deserialize)]
struct Asked {
    id: String,
    action: String,
    args: PairArgs,
}

#[derive(serde::Deserialize)]
struct PairArgs {
    key: String,
    #[serde(rename = "publicKey")]
    public_key: String,
}

async fn linked(hello: &str) -> (FakeMac, EloClient) {
    let (mut mac, reader, writer) = wire();
    mac.say(hello).await;
    let Ok((client, connection)) = connect(reader, writer, "0.1.0").await else {
        panic!("the hello failed");
    };
    mac.hear().await;
    tokio::spawn(async move { connection.serve().await.0 });
    (mac, client)
}

fn nonce() -> String {
    URL_SAFE_NO_PAD.encode([7u8; 32])
}

async fn answer_the_pair(mac: &mut FakeMac) -> Vec<u8> {
    let asked: Asked = serde_json::from_str(&mac.hear().await).unwrap();
    assert_eq!(asked.action, "elo.pair");
    assert_eq!(asked.args.key, MAC_KEY_NAME);
    mac.say(&format!(
        r#"{{"elo":1,"type":"response","id":"{}","ok":true,"result":{{"pairNonce":"{}"}}}}"#,
        asked.id,
        nonce()
    ))
    .await;
    STANDARD.decode(asked.args.public_key).unwrap()
}

fn keys(with: Option<Vec<u8>>) -> Arc<FakeKeys> {
    Arc::new(FakeKeys {
        key: Mutex::new(with),
        ..FakeKeys::default()
    })
}

#[tokio::test]
async fn a_key_that_already_exists_is_sent_again_without_a_new_one() {
    let (mut mac, client) = linked(PAIRING_HELLO).await;
    let keys = keys(Some(vec![9; 8]));
    let asking = tokio::spawn({
        let keys = Arc::clone(&keys);
        async move { register(Some(client), &keys, false).await }
    });
    let sent = answer_the_pair(&mut mac).await;
    assert_eq!(sent, vec![9; 8]);
    assert_eq!(
        asking.await.unwrap(),
        Ok(pair_code(&sent, &nonce()).unwrap())
    );
    assert_eq!(keys.created.load(Ordering::SeqCst), 0);
    assert_eq!(keys.deleted.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn with_no_key_one_is_made_and_its_code_matches_the_mac() {
    let (mut mac, client) = linked(PAIRING_HELLO).await;
    let keys = keys(None);
    let asking = tokio::spawn({
        let keys = Arc::clone(&keys);
        async move { register(Some(client), &keys, false).await }
    });
    let sent = answer_the_pair(&mut mac).await;
    assert_eq!(sent, vec![1; 8]);
    assert_eq!(
        asking.await.unwrap(),
        Ok(pair_code(&sent, &nonce()).unwrap())
    );
    assert_eq!(keys.created.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn registering_again_throws_the_old_key_away_and_sends_a_new_one() {
    let (mut mac, client) = linked(PAIRING_HELLO).await;
    let keys = keys(Some(vec![9; 8]));
    let asking = tokio::spawn({
        let keys = Arc::clone(&keys);
        async move { register(Some(client), &keys, true).await }
    });
    let sent = answer_the_pair(&mut mac).await;
    assert_eq!(sent, vec![1; 8]);
    assert!(asking.await.unwrap().is_ok());
    assert_eq!(keys.deleted.load(Ordering::SeqCst), 1);
    assert_eq!(keys.created.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn without_the_link_nothing_touches_the_hello() {
    let keys = keys(None);
    assert_eq!(register(None, &keys, true).await, Err(PairProblem::NoLink));
    assert_eq!(keys.created.load(Ordering::SeqCst), 0);
    assert_eq!(keys.deleted.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn a_mac_that_does_not_take_keys_is_told_apart_before_the_hello() {
    let (_mac, client) = linked(OLD_HELLO).await;
    let keys = keys(None);
    assert_eq!(
        register(Some(client), &keys, false).await,
        Err(PairProblem::MacTooOld)
    );
    assert_eq!(keys.created.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn a_windows_without_hello_or_a_hello_that_says_no_never_reaches_the_mac() {
    let (_mac, client) = linked(PAIRING_HELLO).await;
    let none = Arc::new(FakeKeys {
        unsupported: true,
        ..FakeKeys::default()
    });
    assert_eq!(
        register(Some(client.clone()), &none, false).await,
        Err(PairProblem::NoHello)
    );
    let canceled = Arc::new(FakeKeys {
        refuse: Some("o pedido do Windows Hello foi cancelado"),
        ..FakeKeys::default()
    });
    let problem = register(Some(client), &canceled, false).await.unwrap_err();
    assert_eq!(
        problem.to_string(),
        "Não deu pra usar o Windows Hello: o pedido do Windows Hello foi cancelado."
    );
}

#[tokio::test]
async fn the_mac_refusal_is_shown_in_its_own_words() {
    let (mut mac, client) = linked(PAIRING_HELLO).await;
    let keys = keys(Some(vec![9; 8]));
    let asking = tokio::spawn({
        let keys = Arc::clone(&keys);
        async move { register(Some(client), &keys, false).await }
    });
    let asked: Asked = serde_json::from_str(&mac.hear().await).unwrap();
    mac.say(&format!(
        r#"{{"elo":1,"type":"response","id":"{}","ok":false,"error":{{"code":"not_allowed","message":"Chegaram dois pedidos de registro ao mesmo tempo."}}}}"#,
        asked.id
    ))
    .await;
    let problem = asking.await.unwrap().unwrap_err();
    assert_eq!(
        problem.to_string(),
        "Chegaram dois pedidos de registro ao mesmo tempo."
    );
}

#[tokio::test]
async fn the_key_state_says_whether_this_windows_has_a_key() {
    assert_eq!(
        key_state(&keys(None)).await,
        KeyState {
            supported: true,
            has_key: false,
            sha256: None,
            problem: None
        }
    );
    assert_eq!(
        key_state(&keys(Some(vec![1]))).await,
        KeyState {
            supported: true,
            has_key: true,
            sha256: Some(key_digest(&[1])),
            problem: None
        }
    );
    assert_eq!(
        serde_json::to_string(&KeyState {
            supported: true,
            has_key: false,
            sha256: None,
            problem: None
        })
        .unwrap(),
        r#"{"supported":true,"hasKey":false,"sha256":null,"problem":null}"#
    );
}

#[tokio::test]
async fn removing_the_key_deletes_it_from_the_hello_and_says_there_is_none() {
    let with = keys(Some(vec![7; 8]));
    assert_eq!(
        remove_key(&with).await,
        Ok(KeyState {
            supported: true,
            has_key: false,
            sha256: None,
            problem: None
        })
    );
    assert_eq!(with.deleted.load(Ordering::SeqCst), 1);
    assert_eq!(with.public_key(), Ok(None));
}

#[tokio::test]
async fn removing_with_no_key_still_asks_the_hello_which_has_nothing_to_delete() {
    let without = keys(None);
    assert_eq!(
        remove_key(&without).await,
        Ok(KeyState {
            supported: true,
            has_key: false,
            sha256: None,
            problem: None
        })
    );
    assert_eq!(without.deleted.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn a_key_that_cannot_be_read_is_still_deleted_never_taken_for_gone() {
    let hidden = Arc::new(FakeKeys {
        key: Mutex::new(Some(vec![7; 8])),
        unreadable: Some("o Windows Hello está bloqueado por tentativas erradas"),
        ..FakeKeys::default()
    });
    assert!(remove_key(&hidden).await.is_ok());
    assert_eq!(hidden.deleted.load(Ordering::SeqCst), 1);
    assert_eq!(*hidden.key.lock().unwrap(), None);
}

#[tokio::test]
async fn a_hello_that_will_not_delete_says_why_and_keeps_the_key() {
    let stubborn = Arc::new(FakeKeys {
        key: Mutex::new(Some(vec![7; 8])),
        refuse_delete: Some("o Windows Hello disse não"),
        ..FakeKeys::default()
    });
    assert_eq!(
        remove_key(&stubborn).await,
        Err(PairProblem::Hello("o Windows Hello disse não".to_owned()))
    );
    assert!(stubborn.public_key().unwrap().is_some());
}

#[tokio::test]
async fn a_key_that_cannot_be_read_is_a_problem_never_no_key() {
    let locked = Arc::new(FakeKeys {
        key: Mutex::new(Some(vec![7; 8])),
        unreadable: Some("o Windows Hello está bloqueado por tentativas erradas"),
        ..FakeKeys::default()
    });
    assert_eq!(
        key_state(&locked).await,
        KeyState {
            supported: true,
            has_key: false,
            sha256: None,
            problem: Some("o Windows Hello está bloqueado por tentativas erradas".to_owned()),
        }
    );
    assert_eq!(
        serde_json::to_string(&key_state(&locked).await).unwrap(),
        r#"{"supported":true,"hasKey":false,"sha256":null,"problem":"o Windows Hello está bloqueado por tentativas erradas"}"#
    );
}

#[tokio::test]
async fn a_windows_without_hello_is_not_read_at_all() {
    let none = Arc::new(FakeKeys {
        unsupported: true,
        unreadable: Some("não devia ler"),
        ..FakeKeys::default()
    });
    assert_eq!(key_state(&none).await, KeyState::without_key(false));
}

#[tokio::test]
async fn registering_over_a_key_that_cannot_be_read_stops_before_the_mac_and_makes_nothing() {
    let (_mac, client) = linked(PAIRING_HELLO).await;
    let locked = Arc::new(FakeKeys {
        key: Mutex::new(Some(vec![7; 8])),
        unreadable: Some("o Windows Hello está bloqueado por tentativas erradas"),
        ..FakeKeys::default()
    });
    assert_eq!(
        register(Some(client), &locked, false).await,
        Err(PairProblem::Hello(
            "o Windows Hello está bloqueado por tentativas erradas".to_owned()
        ))
    );
    assert_eq!(locked.created.load(Ordering::SeqCst), 0);
    assert_eq!(locked.deleted.load(Ordering::SeqCst), 0);
    assert_eq!(*locked.key.lock().unwrap(), Some(vec![7; 8]));
}

fn shared_vector(name: &str) -> String {
    include_str!("windows-hello-sha256.txt")
        .lines()
        .find_map(|line| line.strip_prefix(name)?.strip_prefix(':'))
        .unwrap()
        .to_owned()
}

#[tokio::test]
async fn the_digest_of_this_windows_key_is_the_one_the_mac_sends_for_the_same_key() {
    let spki = STANDARD.decode(shared_vector("spki")).unwrap();
    let state = key_state(&keys(Some(spki))).await;
    assert_eq!(state.sha256, Some(shared_vector("sha256")));
    assert_eq!(
        key_digest(&[1]),
        "4bf5122f344554c53bde2ebb8cd2b7e3d1600ad631c385a5d7cce23c7785459a"
    );
}
