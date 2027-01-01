use aws_lc_rs::signature::{Ed25519KeyPair, KeyPair};
use data_encoding::BASE64;
use serde_json::json;

use super::*;

const NAME: &str = "https://ours.example";

fn contract() -> Value {
    serde_json::from_str(CONTRACT).unwrap()
}

fn signed(from: &str, nonce: &str, signature: &str) -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert("x-bridge-from", from.parse().unwrap());
    headers.insert("x-bridge-nonce", nonce.parse().unwrap());
    headers.insert("x-bridge-signature", signature.parse().unwrap());
    headers
}

struct Computer(Ed25519KeyPair);

impl Computer {
    fn new(seed: u8) -> Self {
        Self(Ed25519KeyPair::from_seed_unchecked(&[seed; 32]).unwrap())
    }

    fn id(&self) -> Id {
        self.0.public_key().as_ref().try_into().unwrap()
    }

    fn ask(&self, fake: &Fake, action: &str, body: &Value) -> Said {
        let (nonce, body) = (drawn().unwrap(), body.to_string());
        let new = (Instant::now(), false);
        fake.held().nonces.insert(nonce.clone(), new);
        let from = HEXLOWER.encode(&self.id());
        let hash = HEXLOWER.encode(digest(&SHA256, body.as_bytes()).as_ref());
        let text = format!(
            "kiwibridge-accounts-v1\nserver:{NAME}\nfrom:{from}\naction:{action}\nbody:{hash}\nnonce:{nonce}\n"
        );
        let signature = HEXLOWER.encode(self.0.sign(text.as_bytes()).as_ref());
        let headers = signed(&from, &nonce, &signature);
        let said = fake.answer(&headers, action, body.as_bytes());
        if let Ok(said) = &said {
            is_in_the_contract(action, said);
        }
        said
    }
}

fn shape(value: &Value) -> Value {
    match value {
        Value::Object(fields) => {
            let fields = fields.iter().map(|(name, it)| (name.clone(), shape(it)));
            Value::Object(fields.collect())
        }
        Value::Array(items) => items.iter().map(shape).collect(),
        Value::String(_) => json!("text"),
        Value::Number(_) => json!("number"),
        Value::Bool(_) => json!("bool"),
        Value::Null => Value::Null,
    }
}

fn is_in_the_contract(action: &str, said: &Value) -> usize {
    let contract = contract();
    let mut answers = contract["answers"].as_array().unwrap().iter();
    let is_it = |answer: &Value| {
        let body: Value = serde_json::from_str(answer["body"].as_str().unwrap()).unwrap();
        let may_miss = answer["mayMiss"].as_array().unwrap();
        let is_of_it = answer["actions"]
            .as_array()
            .unwrap()
            .contains(&json!(action));
        is_of_it && body["state"] == said["state"] && fits(&shape(&body), &shape(said), may_miss)
    };
    let found = answers.position(is_it);
    found.unwrap_or_else(|| panic!("{action} is not in the contract: {said}"))
}

fn fits(wanted: &Value, said: &Value, may_miss: &[Value]) -> bool {
    match (wanted, said) {
        (Value::Object(wanted), Value::Object(said)) => {
            let has_all = wanted.iter().all(|(name, it)| match said.get(name) {
                None | Some(Value::Null) => may_miss.contains(&json!(name)),
                Some(said) => fits(it, said, may_miss),
            });
            has_all && said.keys().all(|name| wanted.contains_key(name))
        }
        (Value::Array(wanted), Value::Array(said)) => said
            .iter()
            .all(|said| wanted.iter().any(|it| fits(it, said, may_miss))),
        (wanted, said) => wanted == said,
    }
}

#[test]
fn every_request_of_the_contract_is_signed_and_read() {
    let contract = contract();
    let from = contract["from"].as_str().unwrap();
    for asked in contract["requests"].as_array().unwrap() {
        let word = |name: &str| asked[name].as_str().unwrap();
        let (action, nonce) = (word("action"), word("nonce"));
        let headers = signed(from, nonce, word("signature"));
        let fake = Fake::new(NAME).unwrap();
        fake.enter(1, Computer::new(1).id());
        let ask = |fake: &Fake, body: &str| fake.answer(&headers, action, body.as_bytes());
        assert_eq!(ask(&fake, word("body")), Err("badNonce"));
        let new = (Instant::now(), false);
        fake.held().nonces.insert(nonce.to_owned(), new);
        assert_eq!(ask(&fake, " {}"), Err("badSignature"), "{action}");
        match ask(&fake, word("body")) {
            Ok(said) => drop(is_in_the_contract(action, &said)),
            Err(why) => {
                let unread = ["badBody", "unknownAction", "badSignature"];
                assert!(!unread.contains(&why), "{action}: {why}");
                assert!(fake.held().statuses.contains_key(why), "{action}: {why}");
            }
        }
        assert_eq!(ask(&fake, word("body")), Err("usedNonce"), "{action}");
        let other = Fake::new("https://other.example").unwrap();
        other.held().nonces.insert(nonce.to_owned(), new);
        assert_eq!(ask(&other, word("body")), Err("badSignature"), "{action}");
    }
}

#[test]
fn every_no_it_knows_is_in_the_contract() {
    let fake = Fake::new(NAME).unwrap();
    let source = [
        include_str!("lib.rs"),
        include_str!("house.rs"),
        include_str!("meet.rs"),
    ];
    let mut count = 0;
    for part in source.concat().split("Err(\"").skip(1) {
        let why = part.split('"').next().unwrap();
        assert!(fake.held().statuses.contains_key(why), "{why}");
        count += 1;
    }
    for part in source.concat().split("ok_or(\"").skip(1) {
        let why = part.split('"').next().unwrap();
        assert!(fake.held().statuses.contains_key(why), "{why}");
        count += 1;
    }
    assert!(count > 20, "{count}");
}

#[test]
fn a_field_it_does_not_know_is_refused() {
    let (fake, one) = (Fake::new(NAME).unwrap(), Computer::new(1));
    fake.enter(1, one.id());
    for asked in contract()["requests"].as_array().unwrap() {
        let action = asked["action"].as_str().unwrap();
        let mut body: Value = serde_json::from_str(asked["body"].as_str().unwrap()).unwrap();
        body["somethingNew"] = json!(1);
        assert_eq!(one.ask(&fake, action, &body), Err("badBody"), "{action}");
    }
}

#[test]
fn a_person_enters_by_the_browser_and_by_a_code() {
    let (fake, mac, linux) = (Fake::new(NAME).unwrap(), Computer::new(1), Computer::new(2));
    let hash = HEXLOWER.encode(digest(&SHA256, &[7; 32]).as_ref());
    let ask = json!({"provider": "github", "secretHash": hash, "port": 5000});
    let went = |fails: Option<&str>| {
        let said = mac.ask(&fake, "login", &ask).unwrap();
        is_in_the_contract("login", &said);
        let page = said["page"].as_str().unwrap();
        let ticket = page.strip_prefix("https://ours.example/go/").unwrap();
        fake.held().house.go(ticket, fails).unwrap()
    };
    let failed = "http://127.0.0.1:5000/entered?failed=saidNo";
    assert_eq!(went(Some("saidNo")), failed);
    let home = went(None);
    let pass = home
        .strip_prefix("http://127.0.0.1:5000/entered?pass=")
        .unwrap();
    let finish = |secret: u8| {
        let secret = HEXLOWER.encode(&[secret; 32]);
        json!({"pass": pass, "secret": secret, "system": "mac"})
    };
    let another = linux.ask(&fake, "login-finish", &finish(7));
    assert_eq!(another, Err("unknownLogin"));
    let wrong = mac.ask(&fake, "login-finish", &finish(8));
    assert_eq!(wrong, Err("unknownLogin"));
    let entered = mac.ask(&fake, "login-finish", &finish(7)).unwrap();
    is_in_the_contract("login-finish", &entered);
    assert_eq!(
        mac.ask(&fake, "login-finish", &finish(7)),
        Err("unknownLogin")
    );
    let me = json!({"system": "linux"});
    assert_eq!(linux.ask(&fake, "code-ask", &me), Err("unknownLogin"));
    let code = linux
        .ask(&fake, "code", &json!({"provider": "google"}))
        .unwrap();
    is_in_the_contract("code", &code);
    linux.ask(&fake, "code-ask", &me).unwrap();
    let seen = mac.ask(&fake, "account", &json!({})).unwrap();
    is_in_the_contract("account", &seen);
    assert_eq!(seen["machines"][1]["enteredByCode"], true);
    let joins = json!({"role": "controls"});
    assert_eq!(linux.ask(&fake, "join", &joins), Err("onlyReceives"));
}

#[test]
fn two_say_their_bridge_and_forgetting_cuts_it() {
    let (fake, mac, linux) = (Fake::new(NAME).unwrap(), Computer::new(1), Computer::new(2));
    let ids = [mac.id(), linux.id()];
    for id in ids {
        fake.enter(1, id);
    }
    let to = |it: Id| json!({"machine": HEXLOWER.encode(&it)});
    let letter = json!({"machine": HEXLOWER.encode(&ids[1]), "letter": "YQ=="});
    assert_eq!(mac.ask(&fake, "address-put", &letter), Err("noBridge"));
    mac.ask(&fake, "say-bridge", &to(ids[1])).unwrap();
    assert!(fake.may_relay(ids).is_empty());
    linux.ask(&fake, "say-bridge", &to(ids[0])).unwrap();
    assert_eq!(fake.may_relay(ids), BTreeSet::from(ids));
    mac.ask(&fake, "address-put", &letter).unwrap();
    let found = linux.ask(&fake, "addresses", &json!({})).unwrap();
    assert_eq!(found["with"][0]["letter"], "YQ==");
    linux
        .ask(&fake, "address-key", &json!({"key": "YQ=="}))
        .unwrap();
    mac.ask(&fake, "forget", &to(ids[1])).unwrap();
    assert!(fake.may_relay(ids).is_empty());
    let notice = json!({"machine": HEXLOWER.encode(&ids[1]), "notice": "YQ=="});
    mac.ask(&fake, "notice", &notice).unwrap();
    let addresses = linux.ask(&fake, "addresses", &json!({})).unwrap();
    assert_eq!(
        (&addresses["hasNotices"], &addresses["with"]),
        (&json!(true), &json!([]))
    );
    let notices = linux.ask(&fake, "notices", &json!({})).unwrap();
    is_in_the_contract("notices", &notices);
    let read = json!({"machine": HEXLOWER.encode(&ids[0]), "notice": "YQ=="});
    linux.ask(&fake, "notices-read", &read).unwrap();
    let addresses = linux.ask(&fake, "addresses", &json!({})).unwrap();
    assert_eq!(addresses["hasNotices"], false);
    mac.ask(&fake, "leave", &json!({})).unwrap();
    assert_eq!(mac.ask(&fake, "account", &json!({})), Err("leftTheAccount"));
    fake.end_the_account_of(ids[1]);
    assert_eq!(linux.ask(&fake, "account", &json!({})), Err("accountEnded"));
}

#[test]
fn the_links_of_all_are_seen_by_their_group_and_by_nobody_else() {
    let fake = Fake::new(NAME).unwrap();
    let [mac, tower, note, thief, accomplice, loose, server] =
        [1, 2, 3, 4, 5, 6, 7].map(Computer::new);
    for one in [&mac, &tower, &note, &thief, &accomplice, &loose] {
        fake.enter(100, one.id());
    }
    server
        .ask(&fake, "code", &json!({"provider": "github"}))
        .unwrap();
    server
        .ask(&fake, "code-ask", &json!({"system": "linux"}))
        .unwrap();
    let to = |it: &Computer| json!({"machine": HEXLOWER.encode(&it.id())});
    let say = |one: &Computer, other: &Computer| {
        let id = HEXLOWER.encode(&other.id());
        let body = json!({"machine": id, "otherControls": true});
        one.ask(&fake, "say-bridge", &body).unwrap();
    };
    for (one, other) in [
        (&mac, &tower),
        (&tower, &note),
        (&tower, &server),
        (&mac, &server),
        (&thief, &accomplice),
    ] {
        say(one, other);
        say(other, one);
    }
    say(&thief, &mac);
    let links = |it: &Computer| it.ask(&fake, "account", &json!({})).unwrap()["links"].clone();
    let whole = json!([[1, 2], [1, 7], [2, 3], [2, 7]]);
    for one in [&mac, &tower, &note] {
        assert_eq!(links(one), whole);
    }
    assert_eq!(links(&server), json!([[1, 7], [2, 7]]));
    assert_eq!(links(&thief), json!([[4, 5]]));
    assert_eq!(links(&loose), json!([]));
    note.ask(&fake, "leave", &json!({})).unwrap();
    assert_eq!(links(&mac), whole, "one that left still has its bridge");
    fake.enter(100, note.id());
    mac.ask(&fake, "forget", &to(&tower)).unwrap();
    assert_eq!(links(&mac), json!([[1, 7]]));
    assert_eq!(links(&tower), json!([]));
    assert_eq!(links(&note), json!([]));
}

#[test]
fn nobody_sees_the_links_of_others_through_a_linux_that_only_receives() {
    for (order, [mac, tower, linux, thief]) in
        [([0, 1, 2, 3], [1, 2, 3, 4]), ([2, 0, 1, 3], [2, 3, 1, 4])]
    {
        let links = links_with_a_taken_linux(order);
        let link = |one: u64, other: u64| json!([one.min(other), one.max(other)]);
        assert_eq!(links[3], json!([link(linux, thief)]));
        let mut of_linux = [[linux.min(mac), linux.max(mac)], [linux, thief]];
        of_linux.sort_unstable();
        assert_eq!(links[2], json!(of_linux));
        let mut ours = [[mac, tower], [linux.min(mac), linux.max(mac)]];
        ours.sort_unstable();
        assert_eq!([&links[0], &links[1]], [&json!(ours), &json!(ours)]);
    }
}

fn links_with_a_taken_linux(order: [usize; 4]) -> [Value; 4] {
    let fake = Fake::new(NAME).unwrap();
    let all = [1, 2, 3, 4].map(Computer::new);
    for at in order {
        fake.enter(1, all[at].id());
    }
    let [mac, tower, linux, thief] = &all;
    for (one, other, controls) in [
        (mac, tower, true),
        (tower, mac, true),
        (mac, linux, false),
        (linux, mac, true),
        (thief, linux, true),
        (linux, thief, true),
    ] {
        let body = json!({"machine": HEXLOWER.encode(&other.id()), "otherControls": controls});
        one.ask(&fake, "say-bridge", &body).unwrap();
    }
    all.each_ref()
        .map(|it| it.ask(&fake, "account", &json!({})).unwrap()["links"].clone())
}

#[test]
fn a_linux_that_only_receives_cuts_its_bridge_and_nothing_else() {
    let (fake, mac, linux) = (Fake::new(NAME).unwrap(), Computer::new(1), Computer::new(2));
    for id in [mac.id(), linux.id()] {
        fake.enter(1, id);
    }
    let to = |it: Id| json!({"machine": HEXLOWER.encode(&it)});
    let says = |it: Id, other_controls: bool| json!({"machine": HEXLOWER.encode(&it), "otherControls": other_controls});
    mac.ask(&fake, "say-bridge", &says(linux.id(), false))
        .unwrap();
    linux
        .ask(&fake, "say-bridge", &says(mac.id(), true))
        .unwrap();
    let seen = |who: &Computer| who.ask(&fake, "account", &json!({})).unwrap();
    assert_eq!(seen(&mac)["machines"][1]["isLinkedToYou"], true);
    assert_eq!(
        (&seen(&mac)["mayCancel"], &seen(&linux)["mayCancel"]),
        (&json!(true), &json!(false))
    );
    assert_eq!(seen(&mac)["deletesNow"], false, "a second one entered");
    linux.ask(&fake, "forget", &to(mac.id())).unwrap();
    assert_eq!(seen(&mac)["machines"][0]["isForgotten"], false);
    assert_eq!(seen(&mac)["mayCancel"], true);
    let again = mac.ask(&fake, "say-bridge", &says(linux.id(), false));
    assert_eq!(again, Err("forgotten"));
    mac.ask(&fake, "forget", &to(linux.id())).unwrap();
    assert_eq!(seen(&mac)["machines"][1]["isForgotten"], true);
}

#[tokio::test]
async fn it_opens_only_here_and_says_the_no_it_is_told_to() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let fake = Fake::new(NAME).unwrap();
    let (place, serving) = fake.serve(0).await.unwrap();
    assert!(place.ip().is_loopback());
    let says = async |asked: &str| {
        let mut line = tokio::net::TcpStream::connect(place).await.unwrap();
        let asked = format!("{asked}Host: x\r\nConnection: close\r\n\r\n");
        line.write_all(asked.as_bytes()).await.unwrap();
        let mut said = String::new();
        line.read_to_string(&mut said).await.unwrap();
        said
    };
    let account = "POST /v1/account HTTP/1.1\r\nContent-Length: 0\r\n";
    for refusal in contract()["refusals"].as_array().unwrap() {
        let why = refusal["why"].as_str().unwrap();
        fake.says_no_next(why);
        let said = says(account).await;
        let head = format!("HTTP/1.1 {} ", refusal["status"]);
        assert!(said.starts_with(&head), "{why}: {said}");
        assert!(said.ends_with(&format!(r#"{{"error":"{why}"}}"#)), "{said}");
    }
    assert!(says(account).await.ends_with(r#"{"error":"notSigned"}"#));
    assert!(
        says("GET /go/none HTTP/1.1\r\n")
            .await
            .starts_with("HTTP/1.1 400")
    );
    let nonce = says("GET /v1/nonce HTTP/1.1\r\n").await;
    assert_eq!(nonce.rsplit("\r\n").next().unwrap().len(), 64);
    serving.abort();
}

#[test]
fn every_kind_of_answer_it_gives_is_compared_with_the_contract() {
    let fake = Fake::new(NAME).unwrap();
    let [a, b, c] = [1, 2, 3].map(Computer::new);
    let mut seen = BTreeSet::new();
    let mut ask = |who: &Computer, action: &str, body: Value| {
        let said = who.ask(&fake, action, &body).unwrap();
        seen.insert(is_in_the_contract(action, &said));
        said
    };
    let me = json!({"system": "linux"});
    let to = |it: &Computer| json!({"machine": HEXLOWER.encode(&it.id())});
    for one in [&a, &b, &c] {
        ask(one, "code", json!({"provider": "github"}));
        ask(one, "code-ask", me.clone());
    }
    let hash = "0a".repeat(32);
    let login = json!({"provider": "google", "secretHash": hash, "port": 5000});
    ask(&a, "login", login);
    ask(&a, "say-bridge", to(&b));
    ask(&b, "say-bridge", to(&a));
    ask(&a, "address-key", json!({"key": "YQ=="}));
    let mut letter = to(&b);
    letter["letter"] = json!("YQ==");
    ask(&a, "address-put", letter);
    let found = ask(&b, "addresses", json!({}));
    assert_eq!(found["with"][0]["letter"], "YQ==");
    let joins = json!({"role": "receives"});
    assert_eq!(ask(&a, "join", joins.clone())["state"], "waiting");
    assert_eq!(ask(&b, "join", joins.clone())["message"], Value::Null);
    let others = ask(&c, "join", joins);
    assert_eq!(others["others"].as_array().unwrap().len(), 2);
    let message = BASE64.encode(br#"{"commitment":"x"}"#);
    ask(&a, "join-send", json!({"turn": 0, "message": message}));
    let met = ask(&b, "join-next", json!({"seen": 0}));
    assert_eq!(met["message"], message);
    ask(&a, "forget", to(&b));
    let mut notice = to(&b);
    notice["notice"] = json!("YQ==");
    ask(&a, "notice", notice);
    ask(&b, "notices", json!({}));
    ask(&c, "code", json!({"provider": "github"}));
    let later = ask(&c, "code-delete", json!({}));
    assert_eq!(later["state"], "deletedLater");
    let account = ask(&a, "account", json!({}));
    assert_eq!(account["deletion"]["askedBy"], 3);
    let alone = Fake::new(NAME).unwrap();
    a.ask(&alone, "code", &json!({"provider": "github"}))
        .unwrap();
    a.ask(&alone, "code-ask", &me).unwrap();
    a.ask(&alone, "code", &json!({"provider": "github"}))
        .unwrap();
    let deleted = a.ask(&alone, "code-delete", &json!({})).unwrap();
    seen.insert(is_in_the_contract("code-delete", &deleted));
    let contract = contract();
    let answers = contract["answers"].as_array().unwrap();
    let never: Vec<_> = (0..answers.len()).filter(|it| !seen.contains(it)).collect();
    let never: Vec<Value> = never
        .iter()
        .map(|it| serde_json::from_str(answers[*it]["body"].as_str().unwrap()).unwrap())
        .collect();
    let [waits, nameless, ownerless] = never.as_slice() else {
        panic!("{never:?}");
    };
    assert_eq!(*waits, json!({"state": "notYet"}));
    assert_eq!(nameless["profile"], json!({"name": null, "photo": null}));
    assert_eq!(ownerless["hasNoOwner"], true);
}

#[tokio::test]
async fn a_body_that_is_too_long_is_not_read() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let (place, serving) = Fake::new(NAME).unwrap().serve(0).await.unwrap();
    for (long, status) in [(LONGEST_BODY, "401"), (LONGEST_BODY + 1, "413")] {
        let mut line = tokio::net::TcpStream::connect(place).await.unwrap();
        let head = "POST /v1/account HTTP/1.1\r\nHost: x\r\nConnection: close";
        let asked = format!(
            "{head}\r\nContent-Length: {long}\r\n\r\n{}",
            "a".repeat(long)
        );
        line.write_all(asked.as_bytes()).await.unwrap();
        let mut said = [0; 12];
        line.read_exact(&mut said).await.unwrap();
        assert_eq!(said, format!("HTTP/1.1 {status}").as_bytes());
    }
    serving.abort();
}
