use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write, pipe};
use std::sync::atomic::AtomicUsize;

use serde_json::{Value, json};
use tokio::time::timeout;

use super::road::Same;
use super::*;
use crate::client::Server;
use crate::errands;
use crate::hands::tests::conducting::{cut_short, pair};
use crate::hands::tests::moving::AGENT;
use crate::joining::tests::server::{NAME, line_to};
use crate::link::Link;
use crate::members::{Leaving, Members, Transcript};
use crate::order::encoded;
use crate::post::Post;
use crate::roads::{Addresses, Bridged, Bridges, Settler, Ways};
use crate::roster::RosterError;
use crate::signing::UnsignedPass;
use crate::touch::Touch;

const EXCHANGE: Transcript = [7; 32];

fn text_of(what: &Value) -> (String, &'static str) {
    let id = |value: &Value| serde_json::from_value::<MachineId>(value.clone()).unwrap();
    let nonce = |value: &Value| serde_json::from_value::<Nonce>(value.clone()).unwrap();
    if let Some(order) = what.get("signOrder") {
        let order = Unsigned {
            from: id(&order["from"]),
            to: id(&order["to"]),
            action: serde_json::from_value(order["action"].clone()).unwrap(),
            data: order["data"].as_str().unwrap().to_owned(),
            nonce: nonce(&order["nonce"]),
        };
        return (order.text(), "order");
    }
    let confirm = &what["confirm"];
    assert_eq!(confirm["bridge"], "uma");
    let pass = &confirm["what"]["pass"];
    let pass = ToConfirm::Pass(UnsignedPass {
        from: id(&pass["from"]),
        to: id(&pass["to"]),
        allows: serde_json::from_value(pass["allows"].clone()).unwrap(),
        nonce: nonce(&pass["nonce"]),
    });
    (pass.text(), "pass")
}

#[tokio::test]
async fn an_order_goes_from_the_bridge_to_the_other_computer_and_back() {
    for (exchange, end) in [(EXCHANGE, "done"), ([8; 32], "joinAgain")] {
        let (here, there) = pair(true);
        let rules = Rules {
            clock: Box::new(Moment::now),
            unproven_addresses: 8,
        };
        let house = House::hosting(rules, Box::new(there.hands.clone()), Arc::default()).await;
        house.host.keep_members(Box::new(Same));
        let (read, mut says) = pipe().unwrap();
        let (reads, write) = pipe().unwrap();
        let (link, _end, wishes) = Link::over(read, write);
        let addresses = Addresses::default();
        assert!(!addresses.put(MachineId::new([9; 32]), house.address.clone()));
        let known = house.there;
        let bridges = Bridges::default();
        let bridged = Bridged {
            there: Role::Controls,
            exchange,
            name: "uma".to_owned(),
            is_marked: false,
        };
        bridges.put(BTreeMap::from([(known, bridged)]));
        let ways = Ways {
            endpoint: house.door(house.mac.clone()).await,
            relays: Vec::new(),
            link: Arc::clone(&link),
            addresses: addresses.clone(),
            bridges,
            host: Arc::clone(&house.host),
        };
        tokio::spawn(errands::serve(
            link,
            here.hands.clone(),
            Arc::new(ways),
            None,
            wishes,
        ));
        let (key, finger, address) = (house.key.again(), house.finger.again(), house.address);
        let bridge = tokio::task::spawn_blocking(move || {
            let mut lines = BufReader::new(reads).lines().map(|line| {
                let line: Value = serde_json::from_str(&line.unwrap()).unwrap();
                line
            });
            assert!(lines.next().unwrap()["ready"].is_object());
            let what = json!({"stop": {"on": known, "agent": {"agent": AGENT}}});
            let mut signed = Vec::new();
            let mut ends = Vec::new();
            for errand in 1..=2 {
                let wants = json!({"wants": {"errand": errand, "what": what}});
                writeln!(says, "{wants}").unwrap();
                for line in lines.by_ref() {
                    if line["news"].is_object() {
                        ends.push(line["news"]["what"]["ended"].clone());
                        break;
                    }
                    assert_eq!(line["asks"]["errand"], errand);
                    let (text, which) = text_of(&line["asks"]["what"]);
                    let with = if which == "pass" { &finger } else { &key };
                    let bytes = encoded::text(&with.signs(&text).unwrap());
                    signed.push(which);
                    let number = &line["asks"]["number"];
                    let answers = json!({"number": number, "answer": {"bytes": bytes}});
                    writeln!(says, "{}", json!({"answers": answers})).unwrap();
                }
                assert!(addresses.put(known, address.clone()));
            }
            (ends, signed)
        });
        let (ends, signed) = bridge.await.unwrap();
        assert_eq!(ends[0], json!("noRoad"));
        if end == "done" {
            assert!(ends[1]["done"]["stopped"].is_object(), "{}", ends[1]);
            assert_eq!(signed, ["order", "pass", "order"]);
        } else {
            assert_eq!((&ends[1], signed.len()), (&json!(end), 0));
        }
        assert_eq!(there.did("stop"), usize::from(end == "done"));
    }
}

struct Late(AtomicUsize);

impl Members for Late {
    fn waiting(&self, _now: u64) -> Vec<MachineId> {
        Vec::new()
    }

    fn transcript_of(&self, _machine: MachineId) -> Option<Transcript> {
        let is_early = self.0.fetch_add(1, Ordering::Relaxed) == 0;
        Some(if is_early { [8; 32] } else { EXCHANGE })
    }

    fn met(&self, _: MachineId, _: &Transcript, _: u64) -> Result<Peer, RosterError> {
        Err(RosterError::NotThere)
    }

    fn leave(&self, _: MachineId, _: Leaving) -> Result<Vec<MachineId>, RosterError> {
        Err(RosterError::NotThere)
    }
}

#[tokio::test]
async fn a_move_cut_short_ends_when_the_other_answers_later_at_the_same_address() {
    let (here, there) = pair(false);
    let rules = Rules {
        clock: Box::new(Moment::now),
        unproven_addresses: 8,
    };
    let house = House::hosting(rules, Box::new(there.hands.clone()), Arc::default()).await;
    house.host.keep_members(Box::new(Late(AtomicUsize::new(0))));
    let known = house.there;
    cut_short(&here, &there, [id_of(&house.mac), known]).await;
    let (read, mut says) = pipe().unwrap();
    let (reads, write) = pipe().unwrap();
    let (link, _end, _wishes) = Link::over(read, write);
    let addresses = Addresses::default();
    assert!(addresses.put(known, house.address.clone()));
    let bridges = Bridges::default();
    let bridged = Bridged {
        there: Role::Controls,
        exchange: EXCHANGE,
        name: "uma".to_owned(),
        is_marked: false,
    };
    bridges.put(BTreeMap::from([(known, bridged)]));
    let endpoint = house.door(house.mac.clone()).await;
    let secret = house.mac.clone();
    let sign = move |text: &str| secret.sign(text.as_bytes()).to_bytes().to_vec();
    let nowhere = line_to("http://127.0.0.1:9", None);
    let server = Server::new(nowhere, NAME.to_owned(), id_of(&house.mac), sign);
    let ways = Arc::new(Ways {
        endpoint: endpoint.clone(),
        relays: Vec::new(),
        link,
        addresses: addresses.clone(),
        bridges: bridges.clone(),
        host: Arc::clone(&house.host),
    });
    let touch = Touch {
        host: Arc::clone(&house.host),
        endpoint,
        relays: Vec::new(),
        addresses,
        bridges,
        post: Post::new(server).unwrap(),
        settles: Some(Settler {
            hands: here.hands.clone(),
            ways,
        }),
        entered: Arc::default(),
        watched: tokio::sync::watch::Sender::default().subscribe(),
        stirred: tokio::sync::watch::Sender::default().subscribe(),
        server_is_back: Arc::default(),
        is_relayed: false,
        inside: None,
        about: None,
    };
    let key = house.key.again();
    let bridge = tokio::task::spawn_blocking(move || {
        for line in BufReader::new(reads).lines() {
            let line: Value = serde_json::from_str(&line.unwrap()).unwrap();
            if line["settled"].is_object() {
                return line["settled"]["how"].clone();
            }
            if line["asks"].is_object() {
                let (text, which) = text_of(&line["asks"]["what"]);
                assert_eq!(which, "order", "nobody is asked to confirm");
                let bytes = encoded::text(&key.signs(&text).unwrap());
                let number = &line["asks"]["number"];
                let answers = json!({"number": number, "answer": {"bytes": bytes}});
                writeln!(says, "{}", json!({"answers": answers})).unwrap();
            }
        }
        Value::Null
    });
    let ended = timeout(Duration::from_secs(40), async {
        tokio::select! {
            () = touch.keep(|_| ()) => Value::Null,
            how = bridge => how.unwrap(),
        }
    });
    let how = ended.await.unwrap();
    assert!(
        how["arrived"].is_string() || how["stayed"].is_string(),
        "{how}"
    );
    assert!(!here.hands.is_open_with(known));
}
