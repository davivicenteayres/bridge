use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write, pipe};

use serde_json::{Value, json};

use super::*;
use crate::errands;
use crate::hands::tests::conducting::pair;
use crate::hands::tests::moving::AGENT;
use crate::link::Link;
use crate::members::{Leaving, Members, Transcript};
use crate::order::encoded;
use crate::roads::{Addresses, Bridged, Bridges, Ways};
use crate::roster::RosterError;
use crate::signing::UnsignedPass;

const EXCHANGE: Transcript = [7; 32];

pub(super) struct Same;

impl Members for Same {
    fn waiting(&self, _now: u64) -> Vec<MachineId> {
        Vec::new()
    }

    fn transcript_of(&self, _machine: MachineId) -> Option<Transcript> {
        Some(EXCHANGE)
    }

    fn met(&self, _: MachineId, _: &Transcript, _: u64) -> Result<Peer, RosterError> {
        Err(RosterError::NotThere)
    }

    fn leave(&self, _: MachineId, _: Leaving) -> Result<Vec<MachineId>, RosterError> {
        Err(RosterError::NotThere)
    }
}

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
    for (exchange, end) in [(EXCHANGE, "done"), ([8; 32], "notSent")] {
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
        };
        bridges.put(BTreeMap::from([(known, bridged)]));
        let ways = Ways {
            endpoint: house.door(house.mac.clone()).await,
            relays: Vec::new(),
            link: Arc::clone(&link),
            addresses: addresses.clone(),
            bridges,
        };
        tokio::spawn(errands::serve(
            link,
            here.hands.clone(),
            Arc::new(ways),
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
