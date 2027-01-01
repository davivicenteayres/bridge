use std::cell::{Cell, RefCell};
use std::rc::Rc;

use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use super::*;
use crate::client::{Call, Said};
use crate::confirm::Role;
use crate::hands::CoreHands;
use crate::inside::Standing;
use crate::joining::tests::server::{Loses, NAME, Scene, scene};
use crate::net::Host;
use crate::peers::Peers;
use crate::roads::Bridges;
use crate::roster::tests::Folder;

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
    Desk::new(Server::new(line, NAME.to_owned(), ours, signs), None, None)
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

const OUT: &str = "accountEnded";

const SEEN: &str = r#"{"hasNoOwner":false,"deletesNow":true,"mayCancel":true,"deletion":{"at":9,"askedBy":1},"notDelivered":[],"machines":[]}"#;

#[tokio::test]
async fn the_month_is_slow_only_when_the_server_says_so() {
    let mut seen: Value = serde_json::from_str(SEEN).unwrap();
    seen["slowUntil"] = json!(9);
    let answers = [
        (Some(Ok(seen)), Some(9)),
        (Some(Ok(serde_json::from_str(SEEN).unwrap())), None),
        (Some(Err(OUT)), None),
        (None, None),
    ];
    for (answer, wanted) in answers {
        let desk = desk(Box::new(move |_, _| answer.clone()));
        assert_eq!(desk.slow_until().await, wanted);
    }
}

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
        ("providerClosed", Why::ProviderClosed),
        ("somethingNew", Why::NeedsUpdate),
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
    Desk::new(
        Server::new(scene.line(lost), NAME.to_owned(), ours, signs),
        None,
        None,
    )
}

fn safe_id(scene: &Scene, at: usize) -> MachineId {
    crate::roster::Keys::identity(&scene.safes[at])
}

#[tokio::test]
async fn the_server_is_understood() {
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

fn about(folder: &Folder, account: &str) -> Arc<AboutYou> {
    std::fs::create_dir_all(&folder.0).unwrap();
    let fetches = Box::new(|_| -> Pin<Box<dyn Future<Output = _> + Send>> {
        Box::pin(std::future::pending())
    });
    let here = MachineId::new([1; 32]);
    let about = AboutYou::at(&folder.0, here, Box::new(|| 1000), fetches);
    about.entered(Entered {
        account: Some(account.to_owned()),
        with: Provider::GitHub,
        name: None,
        photo: None,
    });
    about.rename("Meu").unwrap();
    about
}

#[tokio::test]
async fn the_name_goes_when_the_account_is_gone_and_stays_when_the_person_only_leaves() {
    let is_gone = json!({"state": "deletedLater", "at": 9});
    for leaves in [false, true] {
        let folder = Folder::new();
        let about = about(&folder, "one");
        let later = is_gone.clone();
        let is_out = Cell::new(false);
        let mut desk = desk(Box::new(move |action, _| match action {
            "leave" => {
                is_out.set(true);
                Some(Ok(json!({})))
            }
            "delete" => {
                is_out.set(true);
                Some(Ok(later.clone()))
            }
            "account" if is_out.get() && leaves => Some(Err("leftTheAccount")),
            "account" if is_out.get() => Some(Err("accountEnded")),
            "account" => Some(Ok(serde_json::from_str(SEEN).unwrap())),
            _ => Some(Ok(json!({}))),
        }));
        desk.about = Some(Arc::clone(&about));
        assert!(matches!(desk.see().await, Done::Account(_)));
        assert_eq!(about.you().name.as_deref(), Some("Meu"));
        if leaves {
            assert_eq!(desk.leave().await, Done::LeftAccount);
        } else {
            let with = pass();
            let deletes = desk.delete(Provider::GitHub, |_| (), || false);
            let (done, ()) = tokio::join!(deletes, comes_back(&desk, &with));
            assert_eq!(done, Done::AccountDeletedLater { at: 9 });
            assert_eq!(about.you().name.as_deref(), Some("Meu"));
        }
        assert_eq!(desk.see().await, Done::NotDone(Why::NotInAnAccount));
        assert_eq!(about.you().name.is_some(), leaves);
    }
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

#[tokio::test]
async fn only_links_between_two_others_we_see_are_told() {
    let row = |number: u64| {
        json!({
            "number": number, "since": 1, "saysItIs": "linux", "isYou": number == 1, "isLinkedToYou": true,
            "isLoose": false, "isForgotten": number == 4, "enteredByCode": false,
        })
    };
    let machines: Vec<_> = (1..=4).map(row).collect();
    let told = async |links: Value| {
        let account = json!({
            "hasNoOwner": false, "deletesNow": true, "mayCancel": true, "deletion": null, "notDelivered": [],
            "links": links, "machines": machines,
        });
        match desk(Box::new(move |_, _| Some(Ok(account.clone()))))
            .see()
            .await
        {
            Done::Account(seen) => seen.links,
            other => unreachable!("{other:?}"),
        }
    };
    let lies = json!([[3, 2], [2, 3], [1, 2], [2, 2], [2, 4], [3, 9]]);
    assert_eq!(told(lies).await, Some(Box::new([[2, 3]].into())));
    assert_eq!(told(json!([])).await, Some(Box::default()));
    assert_eq!(told(Value::Null).await, None);
}

type Answered = Option<Result<Value, &'static str>>;

fn by_code(says: Vec<Answered>, account: Answered) -> Desk<Fake> {
    let says = RefCell::new(says.into_iter());
    desk(Box::new(move |action, body| match action {
        "code" => {
            assert_eq!(*body, json!({"provider": "github"}));
            let page = "https://github.com/login/device";
            Some(Ok(
                json!({"code": "AB-CD", "page": page, "life": 900, "wait": 5}),
            ))
        }
        "code-ask" => {
            assert_eq!(*body, json!({"system": System::here()}));
            says.borrow_mut().next().unwrap()
        }
        "account" => account.clone(),
        _ => Some(Ok(json!({}))),
    }))
}

#[tokio::test(start_paused = true)]
async fn a_code_is_shown_and_asked_about_until_the_person_enters() {
    let entered = json!({"state": "entered", "profile": {"name": "Some One", "photo": null}});
    let not_yet = json!({"state": "notYet"});
    let seen = serde_json::from_str::<Value>(SEEN).unwrap();
    let all = Done::Entered { name: None };
    let no = |why| Done::NotDone(why);
    let ways: [(Vec<Answered>, Answered, Done, u64); 6] = [
        (
            vec![Some(Ok(not_yet.clone())), Some(Ok(entered.clone()))],
            None,
            all.clone(),
            10,
        ),
        (
            vec![
                Some(Err("tooSoon")),
                Some(Err("providerNoAnswer")),
                Some(Err("providerStrange")),
                Some(Ok(entered)),
            ],
            None,
            all,
            35,
        ),
        (vec![Some(Err("saidNo"))], None, no(Why::SaidNo), 5),
        (vec![Some(Err("expired"))], None, no(Why::Expired), 5),
        (
            vec![None, Some(Err("unknownLogin"))],
            Some(Ok(seen)),
            Done::Unknown,
            10,
        ),
        (
            vec![None, Some(Err("unknownLogin"))],
            Some(Err(OUT)),
            no(Why::NoAnswer),
            10,
        ),
    ];
    for (says, account, wanted, seconds) in ways {
        let desk = by_code(says, account);
        let shown = RefCell::new(Vec::new());
        let shows = |code: Code| shown.borrow_mut().push(code.code);
        let start = Instant::now();
        let done = desk.enter_by_code(Provider::GitHub, shows, || false).await;
        assert_eq!(done, wanted);
        assert_eq!(start.elapsed().as_secs(), seconds, "{wanted:?}");
        assert_eq!(*shown.borrow(), ["AB-CD"]);
    }
}

#[tokio::test(start_paused = true)]
async fn a_code_given_up_is_given_back_and_one_nobody_types_runs_out() {
    let not_yet = || Some(Ok(json!({"state": "notYet"})));
    let desk = by_code(vec![not_yet(); 200], None);
    let start = Instant::now();
    let closes = || start.elapsed() > Duration::from_secs(12);
    let done = desk.enter_by_code(Provider::GitHub, |_| (), closes).await;
    assert_eq!(done, Done::GivenUp);
    let asked = desk.server.line().asked.borrow().clone();
    assert_eq!(asked, ["code", "code-ask", "code-ask", "login-give-up"]);
    let done = desk.enter_by_code(Provider::GitHub, |_| (), || false).await;
    assert_eq!(done, Done::NotDone(Why::Expired));
}

#[test]
fn a_provider_that_answers_nonsense_is_told_as_one_that_did_not_answer() {
    for word in ["providerNoAnswer", "providerStrange"] {
        let refused = ServerError::Refused(word.to_owned());
        assert_eq!(not_done(refused), Done::NotDone(Why::ProviderNoAnswer));
    }
}

#[test]
fn only_the_page_of_the_provider_is_shown() {
    let shown = |code: &str, page: &str| Code {
        code: code.to_owned(),
        page: page.to_owned(),
        life: 900,
        wait: 5,
    };
    let (github, google) = (
        "https://github.com/login/device",
        "https://www.google.com/device",
    );
    assert!(shown("AB-CD", github).is_of(Provider::GitHub));
    assert!(shown("AB-CD", google).is_of(Provider::Google));
    for (code, page) in [
        ("AB-CD", google),
        ("AB-CD", "https://github.com.example/login/device"),
        ("AB-CD", "http://github.com/login/device"),
        ("AB CD\u{1b}[2J", github),
        ("", github),
    ] {
        assert!(!shown(code, page).is_of(Provider::GitHub), "{code} {page}");
    }
}

#[tokio::test]
async fn a_code_with_a_page_that_is_not_the_providers_is_never_shown() {
    let desk = desk(Box::new(|action, _| match action {
        "code" => {
            let page = "https://ours.example/device";
            Some(Ok(
                json!({"code": "AB-CD", "page": page, "life": 900, "wait": 5}),
            ))
        }
        "login-give-up" => Some(Ok(json!({}))),
        _ => unreachable!("{action}"),
    }));
    let shows = |code| unreachable!("{code:?}");
    let done = desk.enter_by_code(Provider::GitHub, shows, || false).await;
    assert_eq!(done, Done::NotDone(Why::Failed));
}

#[tokio::test]
async fn the_bridges_follow_what_the_person_does_with_the_account() {
    let folder = Folder::new();
    std::fs::create_dir_all(&folder.0).unwrap();
    let here = MachineId::new([1; 32]);
    let keys = crate::desk::Desk::new(here, Role::Controls, Peers::default());
    let hands = Box::new(CoreHands::here(folder.0.join("data"), false));
    let host = Host::new(keys, hands, Box::new(|_| ()));
    let inside = Inside::at(&folder.0, here, Box::new(|| 9), host, Bridges::default());
    let mut desk = desk(Box::new(|action, _| match action {
        "login-finish" => Some(Ok(
            json!({"state": "entered", "profile": {}, "account": "one"}),
        )),
        "delete" => Some(Ok(json!({"state": "deleted"}))),
        _ => Some(Ok(json!({}))),
    }));
    desk.inside = Some(Arc::clone(&inside));
    let mut told = vec![inside.standing()];
    assert_eq!(desk.leave().await, Done::LeftAccount);
    told.push(inside.standing());
    assert_eq!(
        both(&desk, false, || false).await,
        Done::Entered { name: None }
    );
    told.push(inside.standing());
    desk.server.line().port.set(0);
    assert_eq!(both(&desk, true, || false).await, Done::AccountDeleted);
    told.push(inside.standing());
    let wanted = [Standing::Fine, Standing::Cut, Standing::Fine, Standing::Cut];
    assert_eq!(told, wanted);
    desk.server.line().port.set(0);
    desk.server = lost_login().server;
    assert_eq!(both(&desk, false, || false).await, Done::Unknown);
    assert_eq!(
        inside.standing(),
        Standing::Fine,
        "the server says it entered"
    );
}

fn lost_login() -> Desk<Fake> {
    desk(Box::new(|action, _| match action {
        "account" => {
            let mut seen: Value = serde_json::from_str(SEEN).unwrap();
            seen["account"] = json!("one");
            Some(Ok(seen))
        }
        _ => None,
    }))
}

#[test]
fn the_account_is_as_the_contract_says() {
    use crate::client::tests::{newer, reads, writes};
    let system = System::Linux;
    let proof = || Proof {
        pass: "08".repeat(32),
        secret: "07".repeat(32),
    };
    let finish = |system| Finish {
        proof: proof(),
        system,
    };
    writes("login-finish", &finish(Some(system)));
    writes("delete", &finish(None));
    let provider = Provider::GitHub;
    writes("code", &Asking { provider });
    writes("code-ask", &Entering { system });
    writes("was-not-me", &Numbered { number: 2 });
    reads::<Code>("code");
    for action in ["login-finish", "code-ask", "delete", "code-delete"] {
        reads::<Ended>(action);
    }
    reads::<Seen>("account");
    let [seen] = newer::<Seen>("account").try_into().unwrap();
    let says: Vec<System> = seen.machines.iter().map(|it| it.says_it_is).collect();
    assert_eq!(says, [System::Mac, System::Unknown, System::Unknown]);
    for action in ["login-give-up", "leave", "delete-cancel", "was-not-me"] {
        reads::<Nothing>(action);
    }
}
