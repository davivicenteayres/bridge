use serde_json::Value;

use super::*;
use crate::confirm::Allows;
use crate::crossing::bundle::Total;
use crate::crossing::ledger::Landing;
use crate::hands::{Giving, Moving, Opening, Saying, Taking, Which};
use crate::order::{Action, Base64Bytes};
use crate::peers::MachineId;
use crate::signing::UnsignedPass;

const FROM: MachineId = MachineId::new([1; 32]);
const TO: MachineId = MachineId::new([2; 32]);
const AGENT: &str = "4c86d518-b982-4015-a022-6f47f914e501";

fn shared(part: &str) -> Vec<Value> {
    let cases = include_str!("../../../../Tests/shared/host-link.json");
    let cases: Value = serde_json::from_str(cases).unwrap();
    cases[part].as_array().unwrap().clone()
}

fn landing(through: Option<MachineId>) -> Landing {
    Landing {
        name: "docs-1".to_owned(),
        preset: "docs".to_owned(),
        project: Some("side-project".to_owned()),
        through,
    }
}

fn opening() -> Opening {
    Opening {
        preset: "docs".to_owned(),
        project: None,
        name: "b1".to_owned(),
        message: "olá, \"mundo\"\n/ fim".to_owned(),
    }
}

fn saying() -> Saying {
    Saying {
        agent: AGENT.to_owned(),
        text: "duas linhas\ne um é".to_owned(),
    }
}

fn which() -> Which {
    Which {
        agent: AGENT.to_owned(),
    }
}

#[test]
fn both_sides_read_and_sign_the_same_words() {
    let crossing = CrossingId::new(&"a".repeat(32)).unwrap();
    let agent = AGENT.to_owned();
    let taking = Moving::Take(Taking {
        crossing: crossing.clone(),
        agent: agent.clone(),
        total: Total {
            bytes: 10,
            sha256: Base64Bytes([3; 32]),
        },
        landing: landing(Some(MachineId::new([5; 32]))),
    });
    let giving = Moving::Give(Giving { crossing, agent });
    let mut asked = Vec::new();
    for (action, data) in [
        (Action::Agents, String::new()),
        (Action::Stop, serde_json::to_string(&which()).unwrap()),
        (Action::Open, serde_json::to_string(&opening()).unwrap()),
        (Action::Message, serde_json::to_string(&saying()).unwrap()),
        (Action::Move, serde_json::to_string(&taking).unwrap()),
        (Action::Move, serde_json::to_string(&giving).unwrap()),
    ] {
        let order = Unsigned {
            from: FROM,
            to: TO,
            action,
            data,
            nonce: Base64Bytes([3; 32]),
        };
        asked.push((Question::SignOrder(order.clone()), order.text()));
        if !matches!(action, Action::Agents | Action::Stop) {
            asked.push(confirms(ToConfirm::Order(order)));
        }
    }
    for allows in [Allows::LookAndStop, Allows::Everything] {
        asked.push(confirms(ToConfirm::Pass(UnsignedPass {
            from: FROM,
            to: TO,
            allows,
            nonce: Base64Bytes([3; 32]),
        })));
    }
    let shared = shared("asks");
    assert_eq!(shared.len(), asked.len());
    for (shared, (what, text)) in shared.iter().zip(asked) {
        let line = ToBridge::Asks {
            number: 1,
            errand: Some(7),
            what,
        };
        assert_eq!(shared["line"], serde_json::to_value(line).unwrap());
        assert_eq!(shared["text"], text);
    }
}

fn confirms(what: ToConfirm) -> (Question, String) {
    let text = what.text();
    let bridge = "ab".repeat(16);
    (Question::Confirm { bridge, what }, text)
}

#[test]
fn what_the_bridge_wants_is_read_as_it_was_meant() {
    let agent = AGENT.to_owned();
    let wanted = [
        Wanted::Agents { on: TO },
        Wanted::Stop {
            on: TO,
            agent: which(),
        },
        Wanted::Open {
            on: TO,
            opening: opening(),
        },
        Wanted::Say {
            on: TO,
            saying: saying(),
        },
        Wanted::SendAway {
            to: TO,
            agent: agent.clone(),
            landing: landing(None),
        },
        Wanted::BringHere {
            from: TO,
            agent: agent.clone(),
            landing: landing(None),
        },
        Wanted::TurnOnHere { agent },
        Wanted::CancelComing {
            crossing: CrossingId::new(&"a".repeat(32)).unwrap(),
        },
        Wanted::Crossings,
        Wanted::SetUnreadableAside,
    ];
    let shared = shared("wants");
    assert_eq!(shared.len(), wanted.len());
    for (shared, what) in shared.into_iter().zip(wanted) {
        let read: FromBridge = serde_json::from_value(shared).unwrap();
        assert_eq!(read, FromBridge::Wants { errand: 7, what });
    }
}
