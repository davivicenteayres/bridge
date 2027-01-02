use crate::about_you::{OpenedPhoto, ToOpen, You};
use crate::hands::KeptHere;
use crate::photo::{Kind, Photo, Unopened};
use crate::told_names::ToldName;
use std::collections::BTreeSet;

use bridge_core::agents::Shown;
use bridge_core::sessions::Up;
use serde_json::Value;

use super::*;
use crate::account::{self, Computer, Done, Seen, Waiting as Deletion};
use crate::client::{Short, System};
use crate::code::guarded::{self, Change, Line, Sign};
use crate::code::repo::Sha;
use crate::computers::{ForgotYou, Forgotten, Gone, Listed};
use crate::confirm::Allows;
use crate::crossing::bundle::Total;
use crate::crossing::ledger::{Crossing, Landing, LeftOut, Phase, Stands, WhyLeftOut};
use crate::errands::Stays;
use crate::forgetting;
use crate::frozen::Names;
use crate::hands::{
    Agent, AgentKind, AgentList, Arrival, Because, BothStand, CodeThere, Ending, Followed, Giving,
    LastMessage, Looking, May, Moving, Offer, OpenPreset, Opened, Opening, Outcome, Said, Saying,
    Stopped, Stuck, Taking, Which, Why,
};
use crate::inside::Standing;
use crate::login::Provider;
use crate::order::{Action, Base64Bytes};
use crate::peers::MachineId;
use crate::signing::UnsignedPass;
use crate::touch::{Answers, Reach};
use crate::uses::{Road, Times, Used, Went, What};
use crate::visits::{How, Path};
use crate::vouching::VouchAsked;

const FROM: MachineId = MachineId::new([1; 32]);
const TO: MachineId = MachineId::new([2; 32]);
const AGENT: &str = "4c86d518-b982-4015-a022-6f47f914e501";

fn shared(part: &str) -> Vec<Value> {
    let cases = include_str!("../../../../Tests/shared/host-link.json");
    let cases = cases.replace("\"PHOTO\"", &format!("\"{}\"", "BwcH".repeat(16_384)));
    let cases: Value = serde_json::from_str(&cases).unwrap();
    cases[part].as_array().unwrap().clone()
}

fn tree() -> Sha {
    serde_json::from_value("ab".repeat(20).into()).unwrap()
}

fn photo() -> Photo {
    Photo::of(vec![7; 128 * 128 * 3]).unwrap()
}

fn landing(through: Option<MachineId>) -> Landing {
    Landing {
        kind: AgentKind::Claude,
        name: "docs-1".to_owned(),
        preset: "docs".to_owned(),
        project: Some("side-project".to_owned()),
        creates: false,
        through,
    }
}

fn opening() -> Opening {
    Opening {
        kind: AgentKind::Claude,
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
fn a_new_project_is_written_as_the_guard_writes_it() {
    let made = Landing {
        project: Some("novo".to_owned()),
        creates: true,
        ..landing(Some(MachineId::new([5; 32])))
    };
    let long = "05".repeat(32);
    let written = format!(
        r#"{{"kind":"claude","name":"docs-1","preset":"docs","project":"novo","creates":true,"through":"{long}"}}"#
    );
    assert_eq!(serde_json::to_string(&made).unwrap(), written);
}

#[test]
fn every_refusal_has_a_phrase_and_every_phrase_a_refusal() {
    let phrases = include_str!("../../../../Resources/words/host.json");
    let phrases: Value = serde_json::from_str(phrases).unwrap();
    let phrases = phrases["why"].as_object().unwrap().keys();
    let phrases: BTreeSet<&str> = phrases.map(String::as_str).collect();
    let mut refusals = BTreeSet::from(["failed"]);
    let told = crate::hands::Why::deserialize(Names(&mut refusals));
    assert!(told.is_err() && refusals.len() > 1);
    assert_eq!(refusals, phrases);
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
    let giving = |code| {
        Moving::Give(Giving {
            kind: AgentKind::Claude,
            crossing: crossing.clone(),
            agent: agent.clone(),
            code,
        })
    };
    let with_code = giving(Some(crate::hands::Wanted {
        seen: tree(),
        haves: vec![tree()],
        branch: None,
        accepted: Some(Base64Bytes([3; 32])),
    }));
    let looking = Looking::There {
        agent: agent.clone(),
    };
    let mut asked = Vec::new();
    for (action, data) in [
        (Action::Agents, String::new()),
        (Action::Stop, serde_json::to_string(&which()).unwrap()),
        (Action::Open, serde_json::to_string(&opening()).unwrap()),
        (Action::Message, serde_json::to_string(&saying()).unwrap()),
        (Action::Move, serde_json::to_string(&taking).unwrap()),
        (Action::Move, serde_json::to_string(&giving(None)).unwrap()),
        (Action::Move, serde_json::to_string(&with_code).unwrap()),
        (Action::Code, serde_json::to_string(&looking).unwrap()),
    ] {
        let order = Unsigned {
            from: FROM,
            to: TO,
            action,
            data,
            nonce: Base64Bytes([3; 32]),
        };
        assert_eq!(order.crossing().is_some(), action == Action::Move);
        asked.push((Question::SignOrder(order.clone()), order.text()));
        if !matches!(action, Action::Agents | Action::Stop | Action::Code) {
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
    asked.push(confirms(ToConfirm::Forget(forgetting::Standing {
        at: TO,
        by: FROM,
        gone: MachineId::new([5; 32]),
        bridge: [7; 32],
    })));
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

#[test]
fn both_sides_sign_the_same_words_to_join() {
    let said = crate::join::tests::known_accepting().map(|accepting| {
        let line = ToBridge::Asks {
            number: 1,
            errand: Some(7),
            what: Question::AcceptJoin {
                bridge: "ab".repeat(16),
                joining: Box::new(Joining::of(&accepting)),
            },
        };
        serde_json::json!({"line": line, "text": accepting.to_sign()})
    });
    assert_eq!(said.to_vec(), shared("joins"));
}

#[test]
fn both_sides_sign_the_same_words_to_vouch() {
    let said = crate::join::tests::known_vouching().map(|proof| {
        let by = MachineId::new([3; 32]);
        let typed = proof.shown_there();
        let line = ToBridge::Asks {
            number: 1,
            errand: Some(7),
            what: Question::Vouch {
                bridge: "ab".repeat(16),
                by,
                joining: Box::new(Joining::of_proof(&proof)),
            },
        };
        let text = proof.text_to_vouch(by);
        serde_json::json!({"line": line, "typed": typed, "text": text})
    });
    assert_eq!(said.to_vec(), shared("vouches"));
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
            code: None,
        },
        Wanted::BringHere {
            from: TO,
            agent: agent.clone(),
            landing: landing(None),
            code: None,
        },
        Wanted::SendAway {
            to: TO,
            agent: agent.clone(),
            landing: landing(None),
            code: Some(tree()),
        },
        Wanted::BringHere {
            from: TO,
            agent: agent.clone(),
            landing: landing(None),
            code: Some(tree()),
        },
        Wanted::Code {
            on: None,
            agent: agent.clone(),
        },
        Wanted::Code {
            on: Some(TO),
            agent: agent.clone(),
        },
        Wanted::TurnOnHere {
            crossing: CrossingId::new(&"a".repeat(32)).unwrap(),
            may: May::TurnOnAnyway,
        },
        Wanted::TurnOnHere {
            crossing: CrossingId::new(&"a".repeat(32)).unwrap(),
            may: May::TakeBack,
        },
        Wanted::Choose {
            crossing: CrossingId::new(&"a".repeat(32)).unwrap(),
            stays: Stays::Here,
        },
        Wanted::Choose {
            crossing: CrossingId::new(&"a".repeat(32)).unwrap(),
            stays: Stays::There,
        },
        Wanted::CancelComing {
            crossing: CrossingId::new(&"a".repeat(32)).unwrap(),
        },
        Wanted::Crossings,
        Wanted::SawKeptAside {
            crossing: CrossingId::new(&"b".repeat(32)).unwrap(),
            is_talk: false,
        },
        Wanted::SawKeptAside {
            crossing: CrossingId::new(&"b".repeat(32)).unwrap(),
            is_talk: true,
        },
        Wanted::SetUnreadableAside,
        Wanted::Login {
            with: Provider::GitHub,
        },
        Wanted::Login {
            with: Provider::Google,
        },
        Wanted::Logout,
        Wanted::Account,
        Wanted::WasNotMe { number: 3 },
        Wanted::DeleteAccount {
            with: Provider::Google,
        },
        Wanted::CancelDeletion,
        Wanted::Join,
        Wanted::Forget { machine: TO },
        Wanted::StartAgain,
        Wanted::SwitchAccount,
        Wanted::RenameMe {
            name: "Meu".to_owned(),
        },
        Wanted::ChoosePhoto { pixels: photo() },
        Wanted::UseAccountPhoto,
        Wanted::RemovePhoto,
        Wanted::NameComputer {
            machine: TO,
            name: "Sala".to_owned(),
        },
        Wanted::Vouch {
            request: 4,
            typed: Some("042917".to_owned()),
        },
        Wanted::Vouch {
            request: 4,
            typed: None,
        },
    ];
    let shared = shared("wants");
    assert_eq!(shared.len(), wanted.len());
    for (shared, what) in shared.into_iter().zip(wanted) {
        let read: FromBridge = serde_json::from_value(shared).unwrap();
        assert_eq!(read, FromBridge::Wants { errand: 7, what });
    }
}

fn left_out(why: Option<WhyLeftOut>, skips_permissions: bool, reads_outside: bool) -> LeftOut {
    LeftOut {
        why,
        skips_permissions,
        reads_outside,
    }
}

fn news() -> Vec<News> {
    let total = Total {
        bytes: 10,
        sha256: Base64Bytes([3; 32]),
    };
    let known = Crossing {
        id: CrossingId::new(&"a".repeat(32)).unwrap(),
        with: TO,
        agent: AGENT.to_owned(),
        total: Some(total),
        phase: Phase::Arrived,
        since: 5,
        is_asleep: true,
        has_woken: false,
        back_by: None,
        process: None,
        code: None,
        landing: Some(landing(None)),
        is_brought: true,
        is_told: false,
        stood: None,
        left_out: left_out(Some(WhyLeftOut::ClaudeCodeWontRead), false, true),
        kept_aside: None,
        has_code: false,
        two: None,
        kept_talk: None,
    };
    let agents = AgentList {
        agents: vec![Agent {
            kind: AgentKind::Claude,
            id: AGENT.to_owned(),
            name: "docs-1".to_owned(),
            project: "docs".to_owned(),
            shown: Shown::NeedsYou,
            in_terminal: false,
            can_stop: true,
            running_since_ms: Some(3.5),
            messages_waiting: 1,
            is_moving: false,
        }],
        left_out: 0,
        presets: vec![OpenPreset {
            kind: AgentKind::Claude,
            id: "docs".to_owned(),
            name: "Docs".to_owned(),
            skips_permissions: false,
        }],
        projects: vec!["docs".to_owned()],
        last_messages: vec![LastMessage {
            agent: AGENT.to_owned(),
            ending: Ending::Lost(Why::Stopped),
            how_many: 2,
        }],
    };
    let ended = [
        Ended::Moved(Moved::Arrived(Arrival::Awake)),
        Ended::Moved(Moved::Stayed(Because::Refused(Why::Busy))),
        Ended::Moved(Moved::Unsettled(Because::TwoAwake)),
        Ended::Here(Followed::BackAsleep),
        Ended::Here(Followed::Arrived(Arrival::Asleep)),
        Ended::Crossings {
            known: vec![known],
            unreadable: 1,
            stuck: [
                May::TurnOn,
                May::TurnOnAnyway,
                May::Cancel,
                May::TakeBack,
                May::Choose,
            ]
            .map(stuck)
            .to_vec(),
            kept: [("/work/docs", Some(tree())), ("/work/kept", None)]
                .map(|(folder, commit)| KeptHere {
                    crossing: CrossingId::new(&"b".repeat(32)).unwrap(),
                    name: Some("docs-1".to_owned()),
                    folder: folder.to_owned(),
                    commit,
                })
                .to_vec(),
        },
        Ended::SetAside(2),
        Ended::Refused(Why::CrossingClosed),
        Ended::Done(Outcome::Agents(agents)),
        Ended::Done(Outcome::Stopped(Stopped { still_listed: true })),
        Ended::Done(Outcome::Opened(Opened {
            name: "b1".to_owned(),
            without_reading: true,
            seen: Up::Running,
        })),
        Ended::Done(Outcome::Opened(Opened {
            name: "b1".to_owned(),
            without_reading: false,
            seen: Up::NotYet,
        })),
        Ended::Done(Outcome::Opened(Opened {
            name: "b1".to_owned(),
            without_reading: false,
            seen: Up::Failed,
        })),
        Ended::Done(Outcome::Opened(Opened {
            name: "b1".to_owned(),
            without_reading: false,
            seen: Up::Unseen,
        })),
        Ended::Done(Outcome::Said(Said::Queued)),
        Ended::Done(Outcome::Said(Said::QueuedBehindPermission)),
        Ended::Done(Outcome::NotDone(Why::PresetClosed)),
        Ended::Done(Outcome::NotDone(Why::NoClaude)),
        Ended::Done(Outcome::NotDone(Why::NoClaudeOnServer)),
        Ended::Moved(Moved::Stayed(Because::Refused(Why::NoClaudeOnServer))),
        Ended::Moved(Moved::Stayed(Because::Refused(Why::NoClaudeHere))),
        Ended::NoRoad,
        Ended::NotSent,
        Ended::NotConfirmed,
        Ended::Cancelled,
        Ended::Unsure,
        Ended::Forgotten,
        Ended::JoinAgain,
        Ended::Forgot,
        Ended::NotForgot,
        Ended::StartAgain,
        Ended::SwitchedAccount { has_left: true },
        Ended::SwitchedAccount { has_left: false },
    ];
    let mut news = vec![
        News::Goes { at: 4, total },
        News::OpensWithout(left_out(Some(WhyLeftOut::Through(TO)), true, false)),
        News::OpensWithout(left_out(Some(WhyLeftOut::NotOpenFromOutside), true, true)),
        News::OpensWithout(LeftOut::default()),
    ];
    news.extend(ended.map(News::Ended));
    news.push(News::OpenPage {
        url: "https://ours.example/go/ab".to_owned(),
    });
    news.extend(of_account().map(|done| News::Ended(Ended::OfAccount(done))));
    news.extend(of_joining());
    news.extend([None, Some(1_801_440_000)].map(|slow_until| News::IsBig {
        bytes: 94_371_841,
        slow_until,
    }));
    let line = |sign, text: &str| Line {
        sign,
        text: text.to_owned(),
    };
    let still_listed = Moved::ArrivedStillListed(Arrival::Awake);
    news.push(News::Ended(Ended::Moved(still_listed)));
    news.push(News::OrdersClaude {
        changes: vec![
            Change {
                path: ".claude/settings.json".to_owned(),
                kind: guarded::Kind::Edited,
                lines: vec![
                    line(Sign::Skips, ""),
                    line(Sign::Stays, "{"),
                    line(Sign::Goes, "  \"a\": 1"),
                    line(Sign::Comes, "  \"a\": 2"),
                ],
                come: 5,
                go: 1,
                is_cut: true,
            },
            Change {
                path: ".mcp.json".to_owned(),
                kind: guarded::Kind::Added,
                lines: vec![line(Sign::Comes, "{}")],
                come: 1,
                go: 0,
                is_cut: false,
            },
        ],
        seconds_left: 600,
    });
    news.push(News::Ended(Ended::Code(CodeThere {
        folder: "side-project".to_owned(),
        offer: Offer {
            branch: "work".to_owned(),
            base: tree(),
            roots: vec![tree()],
            shape: crate::code::snapshot::Shape::default(),
        },
        seen: tree(),
        new: vec!["docs/new.md".to_owned()],
        more_new: 3,
        others: 2,
        guards: Base64Bytes([3; 32]),
        someone_else: true,
        through: vec![MachineId::new([2; 32])],
    })));
    news.push(News::Ended(Ended::Moved(Moved::Stayed(Because::NoAnswer))));
    let closed = Done::NotDone(account::Why::ProviderClosed);
    news.push(News::Ended(Ended::OfAccount(closed)));
    news.push(News::Ended(Ended::Moved(Moved::Stayed(Because::BoxFailed))));
    news.push(News::Ended(Ended::BoxFailed));
    let unknown = Outcome::NotDone(Why::KindUnknown);
    news.push(News::Ended(Ended::Done(unknown)));
    let old = Done::NotDone(account::Why::NeedsUpdate);
    news.push(News::Ended(Ended::OfAccount(old)));
    news.push(News::Met {
        number: "042917".to_owned(),
        seconds_left: 300,
        with: Short {
            number: 2,
            since: 5,
            says_it_is: System::Unknown,
            entered_by_code: true,
        },
    });
    news
}

fn of_joining() -> Vec<News> {
    let with = Short {
        number: 2,
        since: 5,
        says_it_is: System::Linux,
        entered_by_code: true,
    };
    let mut news = vec![
        News::WaitsForOther,
        News::Met {
            number: "042917".to_owned(),
            seconds_left: 300,
            with,
        },
        News::WaitsForTheirYes,
    ];
    let mut ends = vec![Done::Joined { machine: TO }];
    ends.extend(
        [
            account::Why::TwoOthers,
            account::Why::OnlyReceives,
            account::Why::WrongNumber,
            account::Why::OtherStopped,
            account::Why::Incomplete,
            account::Why::NotAccepted,
            account::Why::Moving,
            account::Why::NeedsAVouch,
            account::Why::TooManyTries,
            account::Why::NoKey,
            account::Why::ForgottenHere,
            account::Why::NotOpenYet,
        ]
        .map(Done::NotDone),
    );
    ends.extend([Done::YouChanged, Done::ComputerNamed]);
    news.extend(
        ends.into_iter()
            .map(|done| News::Ended(Ended::OfAccount(done))),
    );
    news.extend([vec![TO], Vec::new()].map(|by| News::WaitsForAVouch {
        seconds_left: 240,
        by,
    }));
    let vouched = [
        Done::Vouched,
        Done::NotDone(account::Why::WrongNumberThere),
        Done::NotDone(account::Why::NotVouched),
        Done::NotDone(account::Why::AnsweredElsewhere),
    ];
    news.extend(vouched.map(|done| News::Ended(Ended::OfAccount(done))));
    news
}

#[test]
fn an_agent_of_a_newer_bridge_does_not_take_the_others_with_it() {
    let [list] = shared("newer").try_into().unwrap();
    let told: Outcome = serde_json::from_value(list["told"].clone()).unwrap();
    let Outcome::Agents(AgentList {
        agents, presets, ..
    }) = &told
    else {
        panic!("{told:?}");
    };
    let kinds = [AgentKind::Claude, AgentKind::Unknown];
    assert_eq!([agents[0].kind, agents[1].kind], kinds);
    assert_eq!([presets[0].kind, presets[1].kind], kinds);
    assert_eq!(agents[1].shown, Shown::Unknown);
    assert_eq!(serde_json::to_value(told).unwrap(), list["passes"]);
}

#[test]
fn the_number_the_person_types_is_read_as_text() {
    let [line] = shared("typed").try_into().unwrap();
    let number = "042917".to_owned();
    let typed: FromBridge = serde_json::from_value(line).unwrap();
    assert_eq!(typed, FromBridge::Typed { errand: 7, number });
}

#[test]
fn the_yes_to_a_big_talk_names_its_errand() {
    let [line] = shared("goesOn").try_into().unwrap();
    let goes_on: FromBridge = serde_json::from_value(line).unwrap();
    assert_eq!(goes_on, FromBridge::GoesOn { errand: 7 });
}

#[test]
fn the_bridge_says_whether_its_screen_is_seen() {
    let said = shared("watch").into_iter();
    let said: Vec<FromBridge> = said.map(|it| serde_json::from_value(it).unwrap()).collect();
    let meant = [
        FromBridge::Watch(true),
        FromBridge::Watch(false),
        FromBridge::InSight(true),
        FromBridge::InSight(false),
    ];
    assert_eq!(said, meant);
}

#[test]
fn the_bridge_says_it_told_the_person_of_a_use() {
    let said = shared("toldOfUse").into_iter();
    let said: Vec<FromBridge> = said.map(|it| serde_json::from_value(it).unwrap()).collect();
    assert_eq!(said, [FromBridge::ToldOfUse(TO)]);
}

#[test]
fn the_bridge_says_what_it_opened() {
    let said = shared("opened").into_iter();
    let said: Vec<FromBridge> = said.map(|it| serde_json::from_value(it).unwrap()).collect();
    let opened = |pixels| FromBridge::OpenedPhoto(OpenedPhoto { number: 3, pixels });
    assert_eq!(said, [opened(Some(photo())), opened(None)]);
}

fn of_account() -> [Done; 11] {
    let mac = Computer {
        number: 1,
        since: 5,
        says_it_is: System::Mac,
        machine: Some(TO),
        is_you: true,
        is_linked_to_you: true,
        is_loose: false,
        is_forgotten: false,
        entered_by_code: false,
    };
    let linux = Computer {
        number: 2,
        says_it_is: System::Linux,
        machine: None,
        is_you: false,
        is_linked_to_you: false,
        is_loose: true,
        entered_by_code: true,
        ..mac
    };
    [
        Done::Entered {
            name: Some("Some One".to_owned()),
        },
        Done::Entered { name: None },
        Done::LeftAccount,
        Done::Account(Seen {
            account: None,
            has_no_owner: false,
            deletes_now: true,
            may_cancel: false,
            slow_until: None,
            deletion: Some(Deletion { at: 9, asked_by: 2 }),
            not_delivered: vec![2],
            links: Some(Box::new([[2, 3]].into())),
            machines: vec![mac, linux],
        }),
        Done::AccountChanged,
        Done::AccountDeleted,
        Done::AccountDeletedLater { at: 9 },
        Done::GivenUp,
        Done::Unknown,
        Done::NotDone(account::Why::NoServer),
        Done::NotDone(account::Why::Failed),
    ]
}

#[test]
fn the_bridge_reads_every_line_as_the_host_says_it() {
    let bridge = "ab".repeat(16);
    let asks = [
        Question::OrderKey { of: FROM },
        Question::MakeOrderKey { of: FROM },
        Question::DeleteOrderKey { of: FROM },
        Question::SignList {
            of: FROM,
            text: "kiwibridge-host-list-v1\n1".to_owned(),
        },
        Question::MakeConfirmKey {
            bridge: bridge.clone(),
        },
        Question::KeepConfirmKey {
            bridge: bridge.clone(),
        },
        Question::ConfirmKey {
            bridge: bridge.clone(),
        },
        Question::DeleteConfirmKey { bridge },
    ];
    let mut others = vec![
        ToBridge::Ready { version: VERSION },
        ToBridge::Settled {
            crossing: CrossingId::new(&"a".repeat(32)).unwrap(),
            how: Moved::Unsettled(Because::TwoAwake),
        },
        ToBridge::NeverMind { number: 3 },
        ToBridge::Computers(vec![
            Listed {
                machine: TO,
                name: Some("Some Computer".to_owned()),
                system: Some(System::Linux),
                controls: false,
                waiting: false,
                vouched: BTreeSet::from([FROM]),
                stopped: Some(crate::marks::Stopped::TwoOfIt),
            },
            Listed {
                machine: FROM,
                name: None,
                system: None,
                controls: true,
                waiting: true,
                vouched: BTreeSet::new(),
                stopped: None,
            },
        ]),
        ToBridge::ToldNames(vec![ToldName {
            number: 4,
            name: "Another Computer".to_owned(),
        }]),
        ToBridge::Forgotten(vec![Forgotten {
            machine: FROM,
            not_told: BTreeSet::from([TO]),
        }]),
        ToBridge::ForgotYou(vec![
            ForgotYou {
                machine: TO,
                controls: true,
                by: None,
            },
            ForgotYou {
                machine: FROM,
                controls: false,
                by: Some(MachineId::new([5; 32])),
            },
        ]),
        ToBridge::Gone(vec![
            Gone {
                machine: FROM,
                is_from_here: true,
            },
            Gone {
                machine: TO,
                is_from_here: false,
            },
        ]),
        ToBridge::Path(Path {
            machine: TO,
            how: How::Direct,
            last_seen: Some(9),
        }),
        ToBridge::Path(Path {
            machine: FROM,
            how: How::None,
            last_seen: None,
        }),
        ToBridge::Reach(Reach {
            server: Answers::NoAnswer,
            wrong_clocks: BTreeSet::from([TO]),
        }),
        ToBridge::Standing(Standing::Fine),
        ToBridge::Standing(Standing::LoosensAt(1_798_000_000)),
        ToBridge::Standing(Standing::Cut),
        ToBridge::Standing(Standing::AnotherAccount),
    ];
    let asked = vec![
        VouchAsked {
            request: 4,
            on: TO,
            seconds_left: 240,
            joins: Some(FROM),
            answered: false,
        },
        VouchAsked {
            request: 5,
            on: FROM,
            seconds_left: 9,
            joins: None,
            answered: true,
        },
    ];
    others.extend([asked, Vec::new()].map(ToBridge::VouchAsked));
    others.extend([2, 0].map(ToBridge::Guests));
    others.push(ToBridge::Used(Used {
        machine: TO,
        name: Some("Some Computer".to_owned()),
        times: vec![
            Times {
                what: What::Brought,
                road: Road::Internet,
                went: Went::Unknown,
                first: 1_798_000_060,
                last: 1_798_000_060,
                count: 1,
            },
            Times {
                what: What::Wrote,
                road: Road::Direct,
                went: Went::Done,
                first: 1_798_000_000,
                last: 1_798_000_030,
                count: 2,
            },
        ],
        cut: Some(1_797_000_000),
        lost: Some(1_797_000_001),
        unread: Some(1_797_000_002),
        owes_notice: true,
    }));
    others.push(ToBridge::Used(Used {
        machine: FROM,
        name: None,
        times: Vec::new(),
        cut: None,
        lost: None,
        unread: None,
        owes_notice: false,
    }));
    let you = [
        You {
            machine: TO,
            name: Some("Meu".to_owned()),
            provider: Some(Provider::GitHub),
            photo: Some(photo()),
            has_account_photo: true,
            uses_account_photo: false,
        },
        You {
            machine: TO,
            name: None,
            provider: None,
            photo: None,
            has_account_photo: false,
            uses_account_photo: false,
        },
    ];
    others.extend(asks.map(|what| ToBridge::Asks {
        number: 2,
        errand: None,
        what,
    }));
    others.extend(you.map(ToBridge::You));
    others.push(ToBridge::AccountPhoto(ToOpen {
        number: 3,
        photo: Unopened {
            kind: Kind::Jpeg,
            bytes: vec![0xff, 0xd8, 0xff],
        },
    }));
    let news = news()
        .into_iter()
        .map(|what| ToBridge::News { errand: 7, what });
    let windows = vec![
        ToBridge::Crosses {
            errand: 7,
            crossing: CrossingId::new(&"a".repeat(32)).unwrap(),
        },
        ToBridge::Confirming {
            errand: 7,
            is_open: true,
        },
    ];
    let parts = [
        ("news", news.collect()),
        ("others", others),
        ("windows", windows),
    ];
    for (part, lines) in parts {
        let lines: Vec<ToBridge> = lines;
        let said: Vec<Value> = lines
            .iter()
            .map(|line| serde_json::to_value(line).unwrap())
            .collect();
        assert_eq!(said, shared(part), "{part}");
    }
}

fn stuck(may: May) -> Stuck {
    Stuck {
        crossing: CrossingId::new(&"a".repeat(32)).unwrap(),
        with: TO,
        agent: AGENT.to_owned(),
        name: (may != May::Cancel).then(|| "docs-1".to_owned()),
        may,
        two: matches!(may, May::TakeBack | May::Choose).then(|| {
            let stands = |changed, messages| Stands {
                is_awake: may == May::Choose,
                changed: Some(changed),
                messages,
            };
            BothStand {
                here: stands(1_700_000_000, Some(3)),
                there: stands(1_700_000_600, None),
            }
        }),
    }
}
