use std::cell::{Cell, RefCell};
use std::rc::Rc;

use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use super::*;
use crate::client::{Call, Said};
use crate::confirm::Role;
use crate::joining::tests::server::{Loses, NAME, Scene, scene};

type Answers = Box<dyn Fn(&str, &Value) -> Option<Result<Value, &'static str>>>;

struct Fake {
    answers: Answers,
    asked: RefCell<Vec<String>>,
    port: Cell<u16>,
    slow: Duration,
}

impl Line for Fake {
    async fn call(&self, call: Call) -> Option<Said> {
        let Some(signed) = call.signed else {
            let body = b"00".to_vec();
            return Some(Said {
                is_good: true,
                body,
            });
        };
        let action = call.path.strip_prefix("/v1/").unwrap();
        let body: Value = serde_json::from_slice(&signed.body).unwrap();
        self.asked.borrow_mut().push(action.to_owned());
        if action == "login" {
            let port = body["port"].as_u64().unwrap();
            self.port.set(u16::try_from(port).unwrap());
            let page = format!("{NAME}/go/{}", "ab".repeat(32));
            let body = json!({"page": page}).to_string().into_bytes();
            return Some(Said {
                is_good: true,
                body,
            });
        }
        let answer = (self.answers)(action, &body);
        sleep(self.slow).await;
        let answer = answer?;
        let is_good = answer.is_ok();
        let body = answer.unwrap_or_else(|why| json!({"error": why}));
        let body = body.to_string().into_bytes();
        Some(Said { is_good, body })
    }
}

fn desk(answers: Answers) -> Desk<Fake> {
    let line = Fake {
        answers,
        asked: RefCell::default(),
        port: Cell::new(0),
        slow: Duration::ZERO,
    };
    let signs: Signs = Box::new(|_| vec![0; 64]);
    let ours = MachineId::new([1; 32]);
    Desk::new(Server::new(line, NAME.to_owned(), ours, signs))
}

async fn comes_back(desk: &Desk<Fake>, with: &str) {
    let port = loop {
        let port = desk.server.line().port.get();
        if port != 0 {
            break port;
        }
        sleep(Duration::from_millis(5)).await;
    };
    let mut line = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    let request = format!("GET /entered?{with} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n");
    line.write_all(request.as_bytes()).await.unwrap();
    line.read_to_end(&mut Vec::new()).await.unwrap();
}

fn pass() -> String {
    format!("pass={}", "cd".repeat(32))
}

const SEEN: &str = r#"{"hasNoOwner":false,"deletesNow":true,"mayCancel":true,"deletion":{"at":9,"askedBy":1},"notDelivered":[],"machines":[]}"#;

#[tokio::test]
async fn the_person_enters_and_the_name_comes_clean() {
    let desk = desk(Box::new(|action, body| {
        assert_eq!(action, "login-finish");
        assert_eq!(body["system"], json!(System::here()));
        let profile = json!({"name": "Some\u{202e} One\n", "photo": null});
        Some(Ok(json!({"state": "entered", "profile": profile})))
    }));
    let opened = RefCell::new(Vec::new());
    let opens = |page| opened.borrow_mut().push(page);
    let enters = desk.enter(Provider::GitHub, opens, || false);
    let with = pass();
    let (done, ()) = tokio::join!(enters, comes_back(&desk, &with));
    let name = Some("Some One".to_owned());
    assert_eq!(done, Done::Entered { name });
    assert_eq!(opened.borrow().len(), 1);
    assert_eq!(
        *desk.server.line().asked.borrow(),
        ["login", "login-finish"]
    );
}

async fn both(desk: &Desk<Fake>, deletes: bool, gives_up: impl Fn() -> bool) -> Done {
    let with = pass();
    let back = comes_back(desk, &with);
    if deletes {
        tokio::join!(desk.delete(Provider::Google, |_| (), gives_up), back).0
    } else {
        tokio::join!(desk.enter(Provider::Google, |_| (), gives_up), back).0
    }
}

#[tokio::test]
async fn a_lost_answer_is_looked_up_and_never_guessed() {
    let later = Done::AccountDeletedLater { at: 9 };
    for (deletes, account, wanted) in [
        (false, Some(Ok(())), Done::Unknown),
        (false, Some(Err(OUT)), Done::NotDone(Why::NoAnswer)),
        (false, None, Done::Unknown),
        (true, Some(Ok(())), later),
        (true, Some(Err(OUT)), Done::AccountDeleted),
        (true, None, Done::Unknown),
    ] {
        let desk = desk(Box::new(move |action, _| match action {
            "account" => account.map(|it| it.map(|()| serde_json::from_str(SEEN).unwrap())),
            _ => None,
        }));
        assert_eq!(both(&desk, deletes, || false).await, wanted);
    }
}

#[tokio::test]
async fn a_login_that_never_began_says_nothing_about_the_account() {
    let scene = scene([Role::Controls, Role::Receives]).await;
    let opens = |_| unreachable!("the browser opened");
    for deletes in [true, false] {
        let mac = real(&scene, 0, Some("/v1/login"));
        let done = if deletes {
            mac.delete(Provider::GitHub, opens, || false).await
        } else {
            mac.enter(Provider::GitHub, opens, || false).await
        };
        assert_eq!(done, Done::NotDone(Why::NoAnswer));
        let heard = mac.server.line().heard.borrow();
        assert!(heard.iter().all(|path| path != "/v1/account"));
    }
}

#[tokio::test]
async fn with_the_pass_in_hand_closing_the_screen_waits_for_the_true_end() {
    for deletes in [true, false] {
        let is_out = Rc::new(Cell::new(false));
        let seen = Rc::clone(&is_out);
        let mut desk = desk(Box::new(move |action, _| {
            assert!(matches!(action, "delete" | "login-finish"), "{action}");
            seen.set(true);
            Some(Ok(match action {
                "delete" => json!({"state": "deleted"}),
                _ => json!({"state": "entered", "profile": {"name": null, "photo": null}}),
            }))
        }));
        desk.server.line_mut().slow = LOOKS_EVERY * 5;
        let done = both(&desk, deletes, || is_out.get()).await;
        let wanted = if deletes {
            Done::AccountDeleted
        } else {
            Done::Entered { name: None }
        };
        assert_eq!(done, wanted);
    }
}

#[tokio::test]
async fn a_second_login_begins_only_after_the_first_gave_up() {
    let mut desk = desk(Box::new(|_, _| Some(Ok(json!({})))));
    desk.server.line_mut().slow = LOOKS_EVERY;
    let (first, second) = (Cell::new(false), Cell::new(false));
    let opens = |_| first.set(true);
    let one = desk.enter(Provider::GitHub, opens, || first.get());
    let two = desk.enter(Provider::GitHub, |_| second.set(true), || second.get());
    let impatient = desk.enter(Provider::GitHub, |_| unreachable!("it opened"), || true);
    let done = tokio::join!(one, two, impatient);
    assert_eq!(done, (Done::GivenUp, Done::GivenUp, Done::GivenUp));
    let asked = ["login", "login-give-up", "login", "login-give-up"];
    assert_eq!(*desk.server.line().asked.borrow(), asked);
}

#[tokio::test]
async fn closing_the_screen_tells_the_server() {
    let desk = desk(Box::new(|_, _| Some(Ok(json!({})))));
    let is_given_up = Cell::new(false);
    let opens = |_| is_given_up.set(true);
    let done = desk.enter(Provider::GitHub, opens, || is_given_up.get());
    assert_eq!(done.await, Done::GivenUp);
    assert_eq!(
        *desk.server.line().asked.borrow(),
        ["login", "login-give-up"]
    );
}

#[tokio::test]
async fn only_the_reasons_we_know_are_said() {
    for (word, why) in [
        ("saidNo", Why::SaidNo),
        ("providerBusy", Why::ProviderBusy),
        ("somethingNew", Why::Failed),
    ] {
        let desk = desk(Box::new(|_, _| Some(Ok(json!({})))));
        let with = format!("failed={word}");
        let enters = desk.enter(Provider::GitHub, |_| (), || false);
        let (done, ()) = tokio::join!(enters, comes_back(&desk, &with));
        assert_eq!(done, Done::NotDone(why), "{word}");
    }
}

fn real(scene: &Scene, at: usize, lost: Option<&'static str>) -> Desk<Loses> {
    let safe = scene.safes[at].secret_for_tests();
    let signs: Signs = Box::new(move |text| safe.sign(text.as_bytes()).to_bytes().to_vec());
    let ours = MachineId::new(*safe_id(scene, at).bytes());
    Desk::new(Server::new(scene.line(lost), NAME.to_owned(), ours, signs))
}

fn safe_id(scene: &Scene, at: usize) -> MachineId {
    crate::roster::Keys::identity(&scene.safes[at])
}

#[tokio::test]
async fn the_real_server_is_understood() {
    let scene = scene([Role::Controls, Role::Receives]).await;
    let (mac, linux) = (real(&scene, 0, None), real(&scene, 1, None));
    let Done::Account(seen) = mac.see().await else {
        unreachable!("no account");
    };
    let shown: Vec<_> = seen
        .machines
        .iter()
        .map(|it| (it.number, it.is_you))
        .collect();
    assert_eq!(shown, [(1, true), (2, false)]);
    assert_eq!(seen.machines[0].machine, Some(safe_id(&scene, 0)));
    assert_eq!(seen.machines[1].machine, None, "they never met");
    assert_eq!(linux.was_not_me(1).await, Done::NotDone(Why::NotNewer));
    let may_not = Done::NotDone(Why::MayNotCancel);
    assert_eq!(linux.cancel_the_deletion().await, may_not);
    assert_eq!(mac.was_not_me(2).await, Done::AccountChanged);
    let out = Done::NotDone(Why::NotInAnAccount);
    assert_eq!(linux.see().await, out);
    assert_eq!(mac.leave().await, Done::LeftAccount);
    assert_eq!(mac.see().await, out);
}

#[tokio::test]
async fn what_was_done_is_told_even_when_the_answer_is_lost() {
    let scene = scene([Role::Controls, Role::Receives]).await;
    let mac = real(&scene, 0, Some("/v1/was-not-me"));
    assert_eq!(mac.was_not_me(2).await, Done::AccountChanged);
    let linux = real(&scene, 1, None).see().await;
    assert_eq!(linux, Done::NotDone(Why::NotInAnAccount));
    let mac = real(&scene, 0, Some("/v1/delete-cancel"));
    assert_eq!(mac.cancel_the_deletion().await, Done::AccountChanged);
    let mac = real(&scene, 0, Some("/v1/leave"));
    assert_eq!(mac.leave().await, Done::LeftAccount);
}

#[tokio::test]
async fn what_was_not_done_or_is_not_known_is_told_as_such() {
    let thief = |is_forgotten: bool| {
        let row = |number: u64, is_you: bool| {
            json!({
                "number": number, "since": 1, "saysItIs": "linux", "machine": null, "isYou": is_you, "isLinkedToYou": is_you,
                "isLoose": false, "isForgotten": is_you && is_forgotten, "enteredByCode": false,
            })
        };
        let mut machines = vec![row(1, true)];
        if !is_forgotten {
            machines.push(row(2, false));
        }
        json!({"hasNoOwner": false, "deletesNow": true, "mayCancel": true, "deletion": {"at": 9, "askedBy": 2}, "notDelivered": [], "machines": machines})
    };
    let no_answer = Done::NotDone(Why::NoAnswer);
    let out = Done::NotDone(Why::NotInAnAccount);
    for (account, changes, leaves) in [
        (Some(Ok(thief(false))), &no_answer, &no_answer),
        (Some(Ok(thief(true))), &no_answer, &no_answer),
        (Some(Err(OUT)), &out, &Done::LeftAccount),
        (None, &Done::Unknown, &Done::Unknown),
    ] {
        let desk = desk(Box::new(move |action, _| match action {
            "account" => account.clone(),
            _ => None,
        }));
        assert_eq!(desk.was_not_me(2).await, *changes);
        assert_eq!(desk.cancel_the_deletion().await, *changes);
        assert_eq!(desk.leave().await, *leaves);
    }
}
