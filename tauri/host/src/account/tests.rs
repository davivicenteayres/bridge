use std::cell::{Cell, RefCell};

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
        let answer = (self.answers)(action, &body)?;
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

const SEEN: &str =
    r#"{"hasNoOwner":false,"deletion":{"at":9,"askedBy":1},"notDelivered":[],"machines":[]}"#;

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

#[tokio::test]
async fn a_lost_answer_is_looked_up_and_never_guessed() {
    let entered = Done::Entered { name: None };
    let later = Done::AccountDeletedLater { at: 9 };
    let out = "notInAnAccount";
    for (deletes, account, wanted) in [
        (false, Some(Ok(())), entered),
        (false, Some(Err(out)), Done::NotDone(Why::NoAnswer)),
        (false, None, Done::Unknown),
        (true, Some(Ok(())), later),
        (true, Some(Err(out)), Done::AccountDeleted),
        (true, None, Done::Unknown),
    ] {
        let desk = desk(Box::new(move |action, _| match action {
            "account" => account.map(|it| it.map(|()| serde_json::from_str(SEEN).unwrap())),
            _ => None,
        }));
        let with = pass();
        let back = comes_back(&desk, &with);
        let done = if deletes {
            tokio::join!(desk.delete(Provider::Google, |_| (), || false), back).0
        } else {
            tokio::join!(desk.enter(Provider::Google, |_| (), || false), back).0
        };
        assert_eq!(done, wanted);
    }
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

fn real(scene: &Scene, at: usize) -> Desk<Loses> {
    let safe = scene.safes[at].secret_for_tests();
    let signs: Signs = Box::new(move |text| safe.sign(text.as_bytes()).to_bytes().to_vec());
    let ours = MachineId::new(*safe_id(scene, at).bytes());
    Desk::new(Server::new(scene.line(None), NAME.to_owned(), ours, signs))
}

fn safe_id(scene: &Scene, at: usize) -> MachineId {
    crate::roster::Keys::identity(&scene.safes[at])
}

#[tokio::test]
async fn the_real_server_is_understood() {
    let scene = scene([Role::Controls, Role::Receives]).await;
    let (mac, linux) = (real(&scene, 0), real(&scene, 1));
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
