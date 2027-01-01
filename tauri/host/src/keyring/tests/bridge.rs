use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufRead, BufReader, Write, pipe};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use aws_lc_rs::rand::SystemRandom;
use aws_lc_rs::signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, KeyPair};
use serde_json::{Value, json};

use super::*;
use crate::confirm::{confirm_text, pass_text};
use crate::join::tests::text_from;
use crate::join::{Proof, Session, Side};
use crate::order::{Base64Bytes, LIST_HEADER, encoded, is_list_text, signed_text};
use crate::roster::KeptCard;
use crate::roster::tests::Folder;

#[derive(Default)]
pub(super) struct Chip {
    pub(super) orders: BTreeMap<String, EcdsaKeyPair>,
    pub(super) made: BTreeMap<String, EcdsaKeyPair>,
    pub(super) kept: BTreeSet<String>,
    pub(super) keeps_orders: bool,
    pub(super) declines: bool,
    pub(super) asked: BTreeMap<String, usize>,
}

#[derive(Clone, Default)]
pub(super) struct Bridge {
    pub(super) chip: Arc<Mutex<Chip>>,
    is_silent: Arc<AtomicBool>,
    errands: Arc<Mutex<Vec<Value>>>,
}

fn new_key() -> EcdsaKeyPair {
    EcdsaKeyPair::generate(&ECDSA_P256_SHA256_FIXED_SIGNING).unwrap()
}

fn public(key: &EcdsaKeyPair) -> Value {
    json!({"bytes": encoded::text(key.public_key().as_ref())})
}

fn signed(key: &EcdsaKeyPair, text: &str) -> Value {
    let signature = key.sign(&SystemRandom::new(), text.as_bytes()).unwrap();
    json!({"bytes": encoded::text(signature.as_ref())})
}

fn text_of(joining: &Value) -> String {
    let opening = |which: &str| {
        let card: KeptCard = serde_json::from_value(joining[which].clone()).unwrap();
        card.read().unwrap()
    };
    let session: Base64Bytes<32> = serde_json::from_value(joining["session"].clone()).unwrap();
    let is_side_a = joining["isSideA"].as_bool().unwrap();
    let side = if is_side_a { Side::A } else { Side::B };
    text_from(Session(session.0), side, opening("ours"), opening("theirs"))
}

fn text_to_vouch(asked: &Value) -> String {
    let joining = &asked["joining"];
    let opening = |which: &str| part::<KeptCard>(joining, which).read().unwrap();
    let is_side_a: bool = part(joining, "isSideA");
    let proof = Proof {
        session: Session(part::<Base64Bytes<32>>(joining, "session").0),
        side: if is_side_a { Side::A } else { Side::B },
        ours: opening("ours"),
        theirs: opening("theirs"),
        signed_here: Vec::new(),
        signed_there: Vec::new(),
    };
    proof.text_to_vouch(part(asked, "by"))
}

fn part<T: serde::de::DeserializeOwned>(of: &Value, name: &str) -> T {
    serde_json::from_value(of[name].clone()).unwrap()
}

fn order(it: &Value) -> String {
    let (from, to) = (part(it, "from"), part(it, "to"));
    let data: String = part(it, "data");
    signed_text(from, to, part(it, "action"), &data, &part(it, "nonce"))
}

fn to_confirm(what: &Value) -> String {
    let it = &what["pass"];
    if it.is_object() {
        let (from, to) = (part(it, "from"), part(it, "to"));
        return pass_text(from, to, part(it, "allows"), &part(it, "nonce"));
    }
    let it = &what["order"];
    let (from, to) = (part(it, "from"), part(it, "to"));
    let data: String = part(it, "data");
    confirm_text(from, to, part(it, "action"), &data, &part(it, "nonce"))
}

impl Bridge {
    #[cfg(target_os = "macos")]
    pub(super) fn signs(&self, of: MachineId, text: &str) -> [u8; 64] {
        let chip = self.chip.lock().unwrap();
        let key = &chip.orders[&of.to_string()];
        let signed = key.sign(&SystemRandom::new(), text.as_bytes()).unwrap();
        signed.as_ref().try_into().unwrap()
    }

    pub(super) fn link(&self) -> Arc<Link> {
        let (read, mut says) = pipe().unwrap();
        let (reads, write) = pipe().unwrap();
        let (link, _end, _wishes) = Link::over(read, write);
        let bridge = self.clone();
        std::thread::spawn(move || {
            for line in BufReader::new(reads).lines().map_while(Result::ok) {
                let line: Value = serde_json::from_str(&line).unwrap();
                let Some(said) = bridge.answers(&line) else {
                    continue;
                };
                if says.write_all(format!("{said}\n").as_bytes()).is_err() {
                    return;
                }
            }
        });
        link
    }

    pub(super) fn answers(&self, line: &Value) -> Option<Value> {
        let asks = &line["asks"];
        if asks.is_null() || self.is_silent.load(Ordering::Relaxed) {
            return None;
        }
        self.errands.lock().unwrap().push(asks["errand"].clone());
        let answer = self.answer(&asks["what"]);
        Some(json!({"answers": {"number": asks["number"], "answer": answer}}))
    }

    fn answer(&self, what: &Value) -> Value {
        let mut chip = self.chip.lock().unwrap();
        let (asked, parts) = what.as_object().unwrap().iter().next().unwrap();
        *chip.asked.entry(asked.clone()).or_default() += 1;
        let name = parts["bridge"].as_str().unwrap_or_default().to_owned();
        let of = parts["of"].as_str().unwrap_or_default().to_owned();
        match asked.as_str() {
            "orderKey" => chip.orders.get(&of).map_or(json!("nothing"), public),
            "makeOrderKey" => {
                let key = new_key();
                let made = public(&key);
                assert!(chip.orders.insert(of, key).is_none());
                made
            }
            "deleteOrderKey" if chip.keeps_orders => json!("failed"),
            "deleteOrderKey" => {
                chip.orders.remove(&of);
                json!("done")
            }
            "signList" => {
                let text = parts["text"].as_str().unwrap();
                assert!(text.starts_with(LIST_HEADER) || is_list_text(text));
                let key = chip.orders.get(&of);
                key.map_or(json!("nothing"), |key| signed(key, text))
            }
            "makeConfirmKey" => {
                let key = new_key();
                let made = public(&key);
                chip.made.insert(name, key);
                made
            }
            "keepConfirmKey" => {
                chip.kept.insert(name);
                json!("done")
            }
            "confirmKey" => match chip.made.get(&name) {
                Some(key) if chip.kept.contains(&name) => public(key),
                _ => json!("nothing"),
            },
            "deleteConfirmKey" => {
                chip.made.remove(&name);
                chip.kept.remove(&name);
                json!("done")
            }
            "signOrder" => signed(&chip.orders[parts["from"].as_str().unwrap()], &order(parts)),
            "confirm" if chip.declines => json!("nothing"),
            "confirm" => signed(&chip.made[&name], &to_confirm(&parts["what"])),
            "vouch" => signed(&chip.made[&name], &text_to_vouch(parts)),
            "acceptJoin" if chip.declines => json!("nothing"),
            "acceptJoin" => signed(&chip.made[&name], &text_of(&parts["joining"])),
            other => panic!("nobody asks {other}"),
        }
    }
}

fn keys(folder: &Folder, bridge: &Bridge) -> Keyring {
    let mut keys = Keyring::at(&folder.0).unwrap();
    keys.link = Some(bridge.link());
    keys
}

#[cfg(target_os = "macos")]
#[tokio::test]
async fn a_mac_joins_and_opens_its_list_again_with_the_keys_of_the_bridge() {
    use crate::join::tests::NOW;
    use crate::joining::tests::{Safe, joins, list_of};

    let (here, there, bridge) = (Folder::new(), Folder::new(), Bridge::default());
    let list = Roster::open(&here.0, role_here(), keys(&here, &bridge)).unwrap();
    let ours = Mutex::new(list);
    let safe = Safe::new(Role::Controls);
    let theirs = list_of(&there, &safe);
    let [joined, _] = joins((&ours, None), &theirs, &|| NOW).await;
    assert_eq!(joined, Ok(safe.identity()));
    assert_eq!(bridge.chip.lock().unwrap().kept.len(), 1);
    drop(ours);

    let again = list_at(&here.0, Some(bridge.link()), NOW + 1);
    assert_eq!(again.unwrap().unwrap().waiting(NOW + 1).count(), 1);

    bridge.is_silent.store(true, Ordering::Relaxed);
    let silent = list_at(&here.0, Some(bridge.link()), NOW + 1).err();
    assert_eq!(silent, Some(ListError::List(RosterError::CouldNotAsk)));

    bridge.is_silent.store(false, Ordering::Relaxed);
    bridge.chip.lock().unwrap().kept.clear();
    let gone = list_at(&here.0, Some(bridge.link()), NOW + 1).err();
    assert_eq!(gone, Some(ListError::List(RosterError::Tampered)));
}

#[test]
fn a_bridge_that_does_not_answer_is_never_taken_for_no_key() {
    let (folder, bridge) = (Folder::new(), Bridge::default());
    let keys = keys(&folder, &bridge);
    assert_eq!(keys.orders(), Ok(None));
    assert!(keys.sign_list(LIST_HEADER).is_some(), "signed as identity");
    bridge.is_silent.store(true, Ordering::Relaxed);
    assert_eq!(keys.orders(), Err(CouldNotAsk));
    assert_eq!(keys.sign_list(LIST_HEADER), None);
    assert!(!keys.delete_confirm("one"));
}

#[cfg(target_os = "macos")]
#[tokio::test]
async fn what_joining_asks_the_bridge_says_whose_request_it_is() {
    let (here, bridge) = (Folder::new(), Bridge::default());
    let keys = keys(&here, &bridge).asked_in(Some(7));
    assert_eq!(keys.orders(), Ok(None));
    let name = "ab".repeat(16);
    assert!(keys.make_confirm(&name).await.is_some());
    assert!(keys.keep_confirm(&name).await);
    let [proof, _] = crate::join::tests::known_vouching();
    let what = crate::vouching::giving::ToVouch {
        by: keys.identity(),
        proof: &proof,
        text: "",
    };
    assert!(keys.vouch(&name, &what).await.is_ok());
    let said = [
        json!(null),
        json!(null),
        json!(7),
        json!(7),
        json!(7),
        json!(7),
    ];
    assert_eq!(*bridge.errands.lock().unwrap(), said);
}
