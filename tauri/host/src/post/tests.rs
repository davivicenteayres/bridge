use std::cell::{Cell, RefCell};
use std::rc::Rc;

use aws_lc_rs::signature::{Ed25519KeyPair, KeyPair};

use super::*;
use crate::client::{Call, Said};
use crate::confirm::Role;
use crate::inside::Word;
use crate::joining::tests::server::{Loses, Scene, accounts_with, line_to, scene};
use crate::roster::Keys;

const NOW: u64 = 1_000 * LIFE_MILLIS;
const HOUR: u64 = 60 * 60 * 1000;

fn address_of(machine: MachineId, port: u16) -> EndpointAddr {
    let id = PublicKey::from_bytes(machine.bytes()).unwrap();
    let relay: RelayUrl = "https://relay.example./".parse().unwrap();
    let direct = SocketAddr::from(([192, 0, 2, 1], port));
    EndpointAddr::new(id)
        .with_relay_url(relay)
        .with_ip_addr(direct)
}

fn post(scene: &Scene, at: usize) -> Post<Loses, impl Fn(&str) -> Vec<u8>> {
    Post::new(scene.server(at, None)).unwrap()
}

struct Two {
    scene: Scene,
    ids: [MachineId; 2],
    who_controls: BTreeMap<MachineId, bool>,
}

impl Two {
    async fn new() -> Self {
        let scene = scene([Role::Controls, Role::Receives]).await;
        let ids = [0, 1].map(|at| scene.safes[at].identity());
        let who_controls = BTreeMap::from([(ids[0], true), (ids[1], false)]);
        Self {
            scene,
            ids,
            who_controls,
        }
    }

    async fn round<L: Line, S: Fn(&str) -> Vec<u8>>(
        &self,
        at: usize,
        post: &mut Post<L, S>,
        now: u64,
    ) -> Round {
        let bridges = BTreeSet::from([self.ids[1 - at]]);
        let ours = address_of(self.ids[at], 5000);
        let with = With {
            bridges: &bridges,
            who_controls: &self.who_controls,
            out: &BTreeSet::new(),
            mail: &BTreeMap::new(),
        };
        post.round(&with, &ours, now).await
    }
}

fn puts<S>(post: &Post<Loses, S>) -> usize {
    let heard = post.server.line().heard.take();
    let puts = heard.iter().filter(|path| *path == "/v1/address-put");
    puts.count()
}

#[tokio::test]
async fn both_get_the_address_and_nothing_is_sent_twice() {
    let two = Two::new().await;
    let (mut mac, mut linux) = (post(&two.scene, 0), post(&two.scene, 1));
    let mut arrived = [Vec::new(), Vec::new()];
    for _ in 0..4 {
        arrived[0].extend(two.round(0, &mut mac, NOW).await.arrived);
        arrived[1].extend(two.round(1, &mut linux, NOW).await.arrived);
    }
    for at in [0, 1] {
        let other = two.ids[1 - at];
        assert_eq!(arrived[at], [(other, address_of(other, 5000))]);
    }
    assert_eq!((puts(&mac), puts(&linux)), (1, 1));
}

#[tokio::test]
async fn a_new_key_gets_a_new_letter_at_once() {
    let two = Two::new().await;
    let (mut mac, mut linux) = (post(&two.scene, 0), post(&two.scene, 1));
    for _ in 0..3 {
        two.round(0, &mut mac, NOW).await;
        two.round(1, &mut linux, NOW).await;
    }
    puts(&mac);
    let mut opened_again = post(&two.scene, 1);
    let first = two.round(1, &mut opened_again, NOW).await;
    assert!(first.arrived.is_empty(), "sealed for the key of before");
    two.round(0, &mut mac, NOW).await;
    assert_eq!(puts(&mac), 1);
    let then = two.round(1, &mut opened_again, NOW).await;
    assert_eq!(then.arrived.len(), 1);
}

#[tokio::test]
async fn a_wrong_clock_is_said_as_such() {
    let two = Two::new().await;
    let (mut mac, mut linux) = (post(&two.scene, 0), post(&two.scene, 1));
    let mut last = Round::default();
    for _ in 0..3 {
        two.round(0, &mut mac, NOW + 3 * HOUR).await;
        last = two.round(1, &mut linux, NOW).await;
    }
    assert!(last.arrived.is_empty());
    assert_eq!(last.wrong_clocks, BTreeSet::from([two.ids[0]]));
}

struct Lies {
    line: Loses,
    adds: String,
    loses_ours: Cell<bool>,
    asked: RefCell<Vec<(String, String)>>,
}

impl Line for Lies {
    async fn call(&self, call: Call) -> Option<Said> {
        let path = call.path.clone();
        let body = call.signed.as_ref().map(|it| it.body.clone());
        let body = String::from_utf8(body.unwrap_or_default()).unwrap();
        self.asked.borrow_mut().push((path.clone(), body));
        let mut said = self.line.call(call).await?;
        if path == "/v1/addresses" {
            let mut text = String::from_utf8(said.body).unwrap();
            let glue = if text.contains("\"with\":[]") {
                ""
            } else {
                ","
            };
            text = text.replace("\"with\":[", &format!("\"with\":[{}{glue}", self.adds));
            if self.loses_ours.get() {
                text = text.replace("\"hasYours\":true", "\"hasYours\":false");
                text = text.replace("\"hasYourKey\":true", "\"hasYourKey\":false");
            }
            said.body = text.into_bytes();
        }
        Some(said)
    }
}

#[tokio::test]
async fn a_machine_the_server_adds_gets_nothing_and_what_it_lost_is_sent_again() {
    let two = Two::new().await;
    let key = Ed25519KeyPair::from_seed_unchecked(&[9; 32]).unwrap();
    let id = MachineId::new(key.public_key().as_ref().try_into().unwrap());
    let sign = |text: &str| key.sign(text.as_bytes()).as_ref().to_vec();
    let mut intruder = LetterBox::new(id).unwrap();
    let mut linux = post(&two.scene, 1);
    let good = intruder.key(NOW, sign).unwrap();
    let ours = {
        let ours = Post::new(two.scene.server(0, None)).unwrap();
        let key = ours.letters.key(NOW, |text| ours.server.sign(text));
        (key.unwrap(), ours.letters)
    };
    let (our_key, our_letters) = ours;
    let our_key = TheirKey::read(&our_key, two.ids[0], NOW).unwrap();
    let theirs = serde_json::to_vec(&packed(&address_of(id, 6000))).unwrap();
    let letter = intruder.seal(&theirs, &our_key, NOW, sign).unwrap();
    let text = |bytes: &[u8]| serde_json::to_string(&Bytes(bytes.to_vec())).unwrap();
    let adds = format!(
        r#"{{"machine":"{id}","key":{},"letter":{},"hasYours":false}}"#,
        text(&good),
        text(&letter)
    );
    let safe = std::rc::Rc::clone(&two.scene.safes[0]);
    let sign_ours = move |text: &str| safe.sign_as_identity(text);
    let line = Lies {
        line: two.scene.line(None),
        adds,
        loses_ours: Cell::new(false),
        asked: RefCell::default(),
    };
    let server = Server::new(
        line,
        crate::joining::tests::server::NAME.to_owned(),
        two.ids[0],
        sign_ours,
    );
    let mut mac = Post::new(server).unwrap();
    mac.letters = our_letters;
    let mut arrived = Vec::new();
    for _ in 0..3 {
        arrived.extend(two.round(0, &mut mac, NOW).await.arrived);
        two.round(1, &mut linux, NOW).await;
    }
    arrived.extend(two.round(0, &mut mac, NOW).await.arrived);
    assert_eq!(arrived, [(two.ids[1], address_of(two.ids[1], 5000))]);
    let asked = mac.server.line().asked.take();
    assert!(
        asked
            .iter()
            .all(|(_, body)| !body.contains(&id.to_string()))
    );
    mac.server.line().loses_ours.set(true);
    two.round(0, &mut mac, NOW).await;
    let asked = mac.server.line().asked.take();
    let paths = asked.iter().map(|(path, _)| path.as_str());
    let paths: Vec<_> = paths.filter(|path| path.contains("address-")).collect();
    assert_eq!(paths, ["/v1/address-key", "/v1/address-put"]);
}

#[test]
fn too_many_addresses_keep_the_relay_and_what_fits() {
    let id = MachineId::new(*iroh::SecretKey::from_bytes(&[3; 32]).public().as_bytes());
    let mut many = address_of(id, 1);
    for port in 1..200 {
        let direct = SocketAddr::from(([0x2001, 0xdb8, 1, 2, 3, 4, 5, 6], port));
        many = many.with_ip_addr(direct);
    }
    let kept = packed(&many);
    let length = serde_json::to_vec(&kept).unwrap().len();
    assert!(length <= LONGEST_ADDRESS && length > LONGEST_ADDRESS - 60);
    let read = unpacked(id, &kept).unwrap();
    assert_eq!(read.relay_urls().count(), 1);
    assert!(read.ip_addrs().count() > 10);
}

#[test]
fn what_is_not_an_address_is_nothing() {
    let id = MachineId::new(*iroh::SecretKey::from_bytes(&[3; 32]).public().as_bytes());
    for all in [&[][..], &["what".to_owned()], &[String::new()]] {
        assert_eq!(unpacked(id, all), None);
    }
}

#[tokio::test]
async fn an_address_that_arrived_is_not_lost_when_the_rest_fails() {
    for lost in ["/v1/address-key", "/v1/address-put"] {
        let two = Two::new().await;
        let mut linux = post(&two.scene, 1);
        let mut before = post(&two.scene, 0);
        two.round(0, &mut before, NOW).await;
        let mut mac = Post::new(two.scene.server(0, Some(lost))).unwrap();
        mac.letters = before.letters;
        two.round(1, &mut linux, NOW).await;
        two.round(1, &mut linux, NOW).await;
        let first = two.round(0, &mut mac, NOW).await;
        assert_eq!(first.failed, Some(ServerError::NoAnswer), "{lost}");
        let other = two.ids[1];
        assert_eq!(first.arrived, [(other, address_of(other, 5000))], "{lost}");
        let then = two.round(0, &mut mac, NOW).await;
        let quiet = Round {
            may_relay: Some(true),
            has_news: then.has_news,
            word: Some(Word::Known),
            account: then.account.clone(),
            ..Round::default()
        };
        assert_eq!(then, quiet, "{lost}");
        assert!(!two.round(0, &mut mac, NOW).await.has_news, "{lost}");
    }
}

#[tokio::test]
async fn after_the_account_is_deleted_and_entered_again_the_two_find_each_other() {
    let two = Two::new().await;
    let (mut mac, mut linux) = (post(&two.scene, 0), post(&two.scene, 1));
    let mut has = [false, false];
    for _ in 0..3 {
        has[0] |= !two.round(0, &mut mac, NOW).await.arrived.is_empty();
        has[1] |= !two.round(1, &mut linux, NOW).await.arrived.is_empty();
    }
    assert_eq!(has, [true, true]);
    let (place, _fake) = accounts_with(two.ids).await;
    *mac.server.line_mut() = line_to(&place, None);
    *linux.server.line_mut() = line_to(&place, None);
    let mut has = [false, false];
    let later = NOW + SAY_AGAIN_AFTER;
    for _ in 0..3 {
        has[0] |= !two.round(0, &mut mac, later).await.arrived.is_empty();
        has[1] |= !two.round(1, &mut linux, later).await.arrived.is_empty();
    }
    assert_eq!(has, [true, true], "nobody joined them again");
}

#[tokio::test]
async fn the_server_hears_who_only_receives() {
    let two = Two::new().await;
    let (place, fake) = accounts_with(two.ids).await;
    let (mut mac, mut linux) = (post(&two.scene, 0), post(&two.scene, 1));
    *mac.server.line_mut() = line_to(&place, None);
    *linux.server.line_mut() = line_to(&place, None);
    for _ in 0..2 {
        two.round(0, &mut mac, NOW).await;
        two.round(1, &mut linux, NOW).await;
    }
    let machine = two.ids[0];
    let forgets = linux.server.ask("forget", &Other { machine }).await;
    assert_eq!(is_done(forgets), Ok(true));
    let seen = mac.server.ask("account", &Nothing {}).await;
    let seen: serde_json::Value = seen.unwrap();
    assert_eq!(seen["machines"][0]["isForgotten"], false, "{seen}");
    assert_eq!(seen["mayCancel"], true);
    drop(fake);
}

#[tokio::test]
async fn a_bridge_whose_role_is_not_known_is_not_said() {
    let mut two = Two::new().await;
    let known = std::mem::take(&mut two.who_controls);
    let (place, _fake) = accounts_with(two.ids).await;
    let mut mac = post(&two.scene, 0);
    *mac.server.line_mut() = line_to(&place, None);
    let heard = Rc::clone(&mac.server.line().heard);
    let has_said = || heard.borrow().iter().any(|it| it == "/v1/say-bridge");
    two.round(0, &mut mac, NOW).await;
    assert!(!has_said());
    two.who_controls = known;
    two.round(0, &mut mac, NOW).await;
    assert!(has_said(), "said as soon as it is known");
}

#[test]
fn the_post_is_as_the_contract_says() {
    use crate::client::tests::{contract, reads, writes};
    let contract = contract();
    let mut requests = contract["requests"].as_array().unwrap().iter();
    let forget = requests.find(|it| it["action"] == "forget").unwrap();
    let forget: serde_json::Value = serde_json::from_str(forget["body"].as_str().unwrap()).unwrap();
    let machine: MachineId = serde_json::from_value(forget["machine"].clone()).unwrap();
    let bytes = |text: &str| Bytes(text.as_bytes().to_vec());
    let notice = || bytes("a notice");
    let bridged = Bridged {
        machine,
        other_controls: true,
    };
    writes("say-bridge", &bridged);
    for action in ["undo-bridge", "forget"] {
        writes(action, &Other { machine });
    }
    for action in ["notice", "notices-read"] {
        let notice = notice();
        writes(action, &Leave { machine, notice });
    }
    writes(
        "address-key",
        &AddressKey {
            key: bytes("a key"),
        },
    );
    let letter = bytes("a letter");
    writes("address-put", &AddressPut { machine, letter });
    reads::<Addresses>("addresses");
    reads::<Notices>("notices");
    for action in [
        "say-bridge",
        "undo-bridge",
        "forget",
        "notice",
        "notices-read",
        "address-key",
        "address-put",
    ] {
        reads::<Nothing>(action);
    }
}
