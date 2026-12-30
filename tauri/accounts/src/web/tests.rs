use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

use aws_lc_rs::signature::{Ed25519KeyPair, KeyPair};
use reqwest::redirect::Policy;

use super::*;
use crate::book::AccountKey;
use crate::providers::Providers;
use crate::providers::tests::{Fake, GOOD, bare, proof, providers, without_google};
use crate::request::signed_text;
use crate::usage::Caps;

const LINUX: &str = r#"{"system":"linux"}"#;
const ENTERED: &str = r#"{"state":"entered","profile":{"name":null,"photo":null},"account":""#;

fn word(body: &str) -> &str {
    let word = body
        .strip_prefix(ENTERED)
        .and_then(|it| it.strip_suffix("\"}"));
    word.filter(|it| it.len() == 64)
        .unwrap_or_else(|| panic!("{body}"))
}
const OURS: &str = "https://ours.example";

struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        drop(std::fs::remove_dir_all(&self.0));
    }
}

struct Open {
    fake: Arc<Fake>,
    door: String,
    client: reqwest::Client,
    ahead: Arc<AtomicU64>,
    folder: Folder,
}

struct Computer(Ed25519KeyPair);

impl Computer {
    fn new(seed: u8) -> Self {
        Self(Ed25519KeyPair::from_seed_unchecked(&[seed; 32]).unwrap())
    }

    fn id(&self) -> String {
        HEXLOWER.encode(self.0.public_key().as_ref())
    }
}

struct Got {
    status: u16,
    body: String,
    location: String,
    cookie: String,
}

async fn open() -> Open {
    open_to(true).await
}

async fn open_to(is_open: bool) -> Open {
    open_with(is_open, |providers| providers).await
}

async fn open_with(is_open: bool, how: fn(Providers) -> Providers) -> Open {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let number = NEXT.fetch_add(1, Ordering::Relaxed);
    let name = format!("kb-accounts-web-{}-{number}", std::process::id());
    let folder = Folder(std::env::temp_dir().join(name));
    let (fake, providers) = providers().await;
    let providers = how(providers);
    let key = AccountKey::new(&[42; 32]);
    let caps = Caps {
        account: 100,
        month: 1000,
    };
    let mut book = Book::open(&folder.0, key).unwrap().with_caps(caps);
    if is_open {
        let account = book.id_of(&bare(Provider::Google, "42"));
        book.put_on_the_list(account);
    }
    let (ahead, start) = (Arc::new(AtomicU64::new(0)), Instant::now());
    let hand = Arc::clone(&ahead);
    let clock = move || start + Duration::from_secs(hand.load(Ordering::Relaxed));
    let server = Server::new(OURS, [43; 32], providers, book, Box::new(clock)).unwrap();
    let door = Server::door(0).await.unwrap();
    assert!(door.local_addr().unwrap().ip().is_loopback());
    let address = format!("http://{}", door.local_addr().unwrap());
    tokio::spawn(server.serve(door));
    let client = reqwest::Client::builder().redirect(Policy::none());
    Open {
        fake,
        door: address,
        client: client.build().unwrap(),
        ahead,
        folder,
    }
}

impl Open {
    fn wait(&self, seconds: u64) {
        self.ahead.fetch_add(seconds, Ordering::Relaxed);
    }

    async fn get(&self, path: &str, cookie: &str) -> Got {
        let request = self.client.get(format!("{}{path}", self.door));
        got(request.header("cookie", cookie)).await
    }

    async fn nonce(&self) -> String {
        self.get("/v1/nonce", "").await.body
    }

    async fn send(&self, by: &Computer, nonce: &str, action: &str, body: &str) -> Got {
        let from = by.0.public_key().as_ref().try_into().unwrap();
        let bytes = HEXLOWER.decode(nonce.as_bytes()).unwrap();
        let text = signed_text(OURS, &from, action, body.as_bytes(), &bytes);
        let signature = HEXLOWER.encode(by.0.sign(text.as_bytes()).as_ref());
        self.send_signed(by, nonce, &signature, action, body).await
    }

    async fn send_signed(
        &self,
        by: &Computer,
        nonce: &str,
        signature: &str,
        action: &str,
        body: &str,
    ) -> Got {
        let request = self.client.post(format!("{}/v1/{action}", self.door));
        let request = request
            .header(FROM, by.id())
            .header(NONCE, nonce)
            .header(SIGNATURE, signature)
            .header(ADDRESS, "192.0.2.1");
        got(request.body(body.to_owned())).await
    }

    async fn ask(&self, by: &Computer, action: &str, body: &str) -> Got {
        self.send(by, &self.nonce().await, action, body).await
    }

    async fn go(&self, by: &Computer, provider: &str) -> (String, String) {
        let hash = HEXLOWER.encode(&login::hash(&[7; 32]));
        let ask = format!(r#"{{"provider":"{provider}","secretHash":"{hash}","port":5000}}"#);
        let page = self.ask(by, "login", &ask).await.body;
        let ticket = page.split("/go/").nth(1).unwrap().trim_end_matches("\"}");
        let went = self.get(&format!("/go/{ticket}"), "").await;
        assert_eq!(went.status, 303);
        let again = self.get(&format!("/go/{ticket}"), "").await;
        assert_eq!(again.status, 400, "a ticket is good once");
        let page = reqwest::Url::parse(&went.location).unwrap();
        let state = page.query_pairs().find(|(name, _)| name == "state");
        let cookie = went.cookie.split(';').next().unwrap().to_owned();
        assert!(went.cookie.contains("; Path=/; "));
        assert!(went.cookie.ends_with("Secure; HttpOnly; SameSite=Lax"));
        (state.unwrap().1.into_owned(), cookie)
    }

    async fn pass(&self, by: &Computer) -> String {
        let (state, cookie) = self.go(by, "google").await;
        self.fake.says("/google/token", 200, &proof(&good()));
        self.fake.says("/google/revoke", 200, "");
        let back = format!("/back/google?state={state}&code=c0de");
        let home = self.get(&back, &cookie).await.location;
        let pass = home.strip_prefix("http://127.0.0.1:5000/entered?pass=");
        pass.unwrap().to_owned()
    }

    async fn delete(&self, by: &Computer) -> Got {
        let ask = finish(&self.pass(by).await).replace(r#","system":"mac""#, "");
        self.ask(by, "delete", &ask).await
    }

    async fn enter(&self, by: &Computer) {
        let pass = self.pass(by).await;
        let finish = finish(&pass);
        let entered = self.ask(by, "login-finish", &finish).await;
        word(&entered.body);
        let again = self.ask(by, "login-finish", &finish).await;
        assert_eq!(again.status, 409, "a pass is good once");
    }
}

async fn got(request: reqwest::RequestBuilder) -> Got {
    let answer = request.send().await.unwrap();
    let header = |name| {
        let value = answer.headers().get(name);
        value.map_or("", |it| it.to_str().unwrap()).to_owned()
    };
    Got {
        status: answer.status().as_u16(),
        location: header("location"),
        cookie: header("set-cookie"),
        body: answer.text().await.unwrap(),
    }
}

fn good() -> String {
    GOOD.replace("1001", "99999999999")
}

fn finish(pass: &str) -> String {
    let secret = HEXLOWER.encode(&[7; 32]);
    format!(r#"{{"pass":"{pass}","secret":"{secret}","system":"mac"}}"#)
}

#[tokio::test]
async fn the_button_enters_the_account_and_leaving_leaves() {
    let (open, mac) = (open().await, Computer::new(1));
    let before = open.ask(&mac, "account", "{}").await;
    assert_eq!(before.body, r#"{"error":"notInAnAccount"}"#);
    open.enter(&mac).await;
    let seen = open.ask(&mac, "account", "{}").await.body;
    assert!(seen.contains(&mac.id()) && seen.contains(r#""enteredByCode":false"#));
    assert_eq!(open.ask(&mac, "leave", "{}").await.status, 200);
    for action in ["account", "addresses"] {
        let after = open.ask(&mac, action, "{}").await;
        assert_eq!(
            (after.status, after.body.as_str()),
            (409, r#"{"error":"leftTheAccount"}"#)
        );
    }
}

#[tokio::test]
async fn only_the_browser_that_left_comes_back() {
    let (open, mac) = (open().await, Computer::new(1));
    for wrong in ["", "__Host-kb-login=00", "other=1"] {
        let (state, _) = open.go(&mac, "google").await;
        open.fake.seen();
        let back = format!("/back/google?state={state}&code=c0de");
        let came = open.get(&back, wrong).await;
        assert_eq!((came.status, came.location.as_str()), (400, ""));
        assert!(open.fake.seen().is_empty(), "nobody asked the provider");
    }
}

#[tokio::test]
async fn a_no_at_the_provider_goes_home_with_the_reason() {
    let (open, mac) = (open().await, Computer::new(1));
    for (error, reason) in [
        ("access_denied", "saidNo"),
        ("invalid_grant", "expired"),
        ("org_internal", "notAllowed"),
        ("%0d%0aset-cookie", "providerStrange"),
    ] {
        let (state, cookie) = open.go(&mac, "google").await;
        let back = format!("/back/google?state={state}&error={error}");
        let home = open.get(&back, &format!("a=1; {cookie}")).await;
        assert_eq!(
            home.location,
            format!("http://127.0.0.1:5000/entered?failed={reason}")
        );
        assert!(home.cookie.contains("Max-Age=0"));
    }
}

#[tokio::test]
async fn another_computer_cannot_use_the_pass() {
    let (open, mac, thief) = (open().await, Computer::new(1), Computer::new(2));
    let (state, cookie) = open.go(&mac, "google").await;
    open.fake.says("/google/token", 200, &proof(&good()));
    let back = format!("/back/google?state={state}&code=c0de");
    let home = open.get(&back, &cookie).await.location;
    let pass = home.split("pass=").nth(1).unwrap();
    let stolen = open.ask(&thief, "login-finish", &finish(pass)).await;
    assert_eq!(stolen.status, 409);
    assert_eq!(open.ask(&thief, "account", "{}").await.status, 409);
}

#[tokio::test]
async fn without_google_only_github_opens_and_the_other_says_so() {
    let (open, one) = (open_with(true, without_google).await, Computer::new(3));
    let hash = HEXLOWER.encode(&login::hash(&[7; 32]));
    let ask = |with| format!(r#"{{"provider":"{with}","secretHash":"{hash}","port":5000}}"#);
    for (action, body) in [
        ("login", ask("google")),
        ("code", r#"{"provider":"google"}"#.to_owned()),
    ] {
        let said = open.ask(&one, action, &body).await;
        assert_eq!(said.status, 409, "{action}");
        assert!(said.body.contains("providerClosed"), "{}", said.body);
    }
    assert_eq!(open.ask(&one, "login", &ask("github")).await.status, 200);
}

#[tokio::test]
async fn a_code_enters_and_only_receives() {
    let (open, linux) = (open().await, Computer::new(3));
    let device = r#"{"device_code":"d","user_code":"AB-CD","verification_url":"https://g.example","expires_in":900,"interval":5}"#;
    open.fake.says("/google/device", 200, device);
    open.fake
        .says("/google/token", 428, r#"{"error":"authorization_pending"}"#);
    let shown = open.ask(&linux, "code", r#"{"provider":"google"}"#).await;
    let wanted = r#"{"code":"AB-CD","page":"https://g.example","life":900,"wait":5}"#;
    assert_eq!(shown.body, wanted);
    assert_eq!(open.ask(&linux, "code-ask", LINUX).await.status, 429);
    open.wait(5);
    let waiting = open.ask(&linux, "code-ask", LINUX).await;
    assert_eq!(waiting.body, r#"{"state":"notYet"}"#);
    open.fake
        .says("/google/token", 200, r#"{"access_token":"t0k"}"#);
    open.fake.says("/google/user", 200, r#"{"sub":"42"}"#);
    open.wait(5);
    let entered = open.ask(&linux, "code-ask", LINUX).await;
    word(&entered.body);
    let mac = Computer::new(1);
    open.enter(&mac).await;
    let seen = open.ask(&mac, "account", "{}").await.body;
    assert!(seen.contains(r#""saysItIs":"linux","isYou":false"#));
    assert!(seen.contains(r#""enteredByCode":true"#));
}

#[tokio::test]
async fn a_request_is_good_once_for_its_action_body_and_time() {
    let (open, mac, other) = (open().await, Computer::new(1), Computer::new(2));
    open.enter(&mac).await;
    let nonce = open.nonce().await;
    let id: Identity = mac.0.public_key().as_ref().try_into().unwrap();
    let bytes = HEXLOWER.decode(nonce.as_bytes()).unwrap();
    let text = signed_text(OURS, &id, "account", b"{}", &bytes);
    let signature = HEXLOWER.encode(mac.0.sign(text.as_bytes()).as_ref());
    let send = |by, action, body| open.send_signed(by, &nonce, &signature, action, body);
    assert_eq!(send(&mac, "leave", "{}").await.status, 401);
    assert_eq!(send(&mac, "account", "{ }").await.status, 401);
    assert_eq!(send(&other, "account", "{}").await.status, 401);
    assert_eq!(send(&mac, "account", "{}").await.status, 200);
    let again = send(&mac, "account", "{}").await;
    assert_eq!(again.body, r#"{"error":"usedNonce"}"#);
    let old = open.nonce().await;
    open.wait(60);
    let late = open.send(&mac, &old, "account", "{}").await;
    assert_eq!(late.body, r#"{"error":"oldNonce"}"#);
}

#[tokio::test]
async fn two_computers_say_their_bridge_and_forget_it() {
    let (open, mac, windows) = (open().await, Computer::new(1), Computer::new(2));
    open.enter(&mac).await;
    open.enter(&windows).await;
    let other = |it: &Computer| format!(r#"{{"machine":"{}"}}"#, it.id());
    for (by, with) in [(&mac, &windows), (&windows, &mac)] {
        assert_eq!(open.ask(by, "say-bridge", &other(with)).await.status, 200);
    }
    assert_eq!(open.ask(&mac, "forget", &other(&windows)).await.status, 200);
    let seen = open.ask(&mac, "account", "{}").await.body;
    assert_eq!(seen.matches(r#""isForgotten":true"#).count(), 1);
    let refused = open.ask(&mac, "say-bridge", &other(&windows)).await;
    assert_eq!(refused.body, r#"{"error":"forgotten"}"#);
}

#[tokio::test]
async fn what_is_not_a_request_of_ours_gets_nothing() {
    let (open, mac) = (open().await, Computer::new(1));
    assert_eq!(open.ask(&mac, "nothing", "{}").await.status, 404);
    assert_eq!(open.ask(&mac, "account", r#"{"a":1}"#).await.status, 400);
    let long = " ".repeat(LONGEST_BODY + 1);
    assert_eq!(open.ask(&mac, "account", &long).await.status, 413);
    let bare = open.client.post(format!("{}/v1/account", open.door));
    assert_eq!(got(bare).await.status, 400, "no address, no answer");
    let bare = open.client.post(format!("{}/v1/account", open.door));
    assert_eq!(got(bare.header(ADDRESS, "192.0.2.1")).await.status, 401);
}

#[test]
fn the_address_is_the_one_our_own_door_wrote() {
    let mut headers = HeaderMap::new();
    headers.append(ADDRESS, "198.51.100.1".parse().unwrap());
    headers.append(ADDRESS, "203.0.113.5, 192.0.2.7".parse().unwrap());
    assert_eq!(address(&headers).unwrap().to_string(), "192.0.2.7");
    headers.append(ADDRESS, "unknown".parse().unwrap());
    assert!(address(&headers).is_err());
}

fn other(computer: &Computer) -> String {
    format!(r#"{{"machine":"{}"}}"#, computer.id())
}

#[tokio::test]
async fn the_account_shows_an_identity_only_to_those_that_met() {
    let (open, mac, thief) = (open().await, Computer::new(1), Computer::new(2));
    open.enter(&mac).await;
    open.enter(&thief).await;
    let said = open.ask(&thief, "say-bridge", &other(&mac)).await;
    assert_eq!(said.status, 200);
    let seen = open.ask(&thief, "account", "{}").await.body;
    assert!(!seen.contains(&mac.id()) && seen.contains(&thief.id()));
    let taken = open.ask(&mac, "was-not-me", r#"{"number":9}"#).await;
    assert_eq!(taken.body, r#"{"error":"notThere"}"#);
    let taken = open.ask(&mac, "was-not-me", r#"{"number":2}"#).await;
    assert_eq!(taken.status, 200);
    assert_eq!(open.ask(&thief, "account", "{}").await.status, 409);
}

#[tokio::test]
async fn a_forgotten_one_sees_itself_and_who_forgot_it() {
    let (open, mac, stolen, third) = (
        open().await,
        Computer::new(1),
        Computer::new(2),
        Computer::new(3),
    );
    for computer in [&mac, &stolen, &third] {
        open.enter(computer).await;
    }
    for (by, with) in [
        (&mac, &stolen),
        (&stolen, &mac),
        (&mac, &third),
        (&third, &mac),
    ] {
        open.ask(by, "say-bridge", &other(with)).await;
    }
    open.ask(&mac, "undo-bridge", &other(&third)).await;
    let seen = open.ask(&mac, "account", "{}").await.body;
    assert!(seen.contains(&third.id()), "they had a bridge before");
    assert_eq!(open.ask(&mac, "forget", &other(&stolen)).await.status, 200);
    let seen = open.ask(&stolen, "account", "{}").await.body;
    assert_eq!(seen.matches(r#""number""#).count(), 2);
    assert!(seen.contains(&mac.id()) && !seen.contains(r#""number":3"#));
}

#[tokio::test]
async fn a_browser_that_goes_away_midway_still_revokes_the_token() {
    let (open, mac) = (open().await, Computer::new(1));
    let (state, cookie) = open.go(&mac, "google").await;
    open.fake.seen();
    open.fake.says("/google/token", 200, &proof(&good()));
    open.fake.slow.store(300, Ordering::Relaxed);
    let back = format!("{}/back/google?state={state}&code=c0de", open.door);
    let request = open.client.get(back).header("cookie", cookie);
    let gone = request.timeout(Duration::from_millis(100)).send().await;
    assert!(gone.unwrap_err().is_timeout());
    revoked(&open).await;
}

#[tokio::test]
async fn a_computer_that_goes_away_midway_still_revokes_the_token() {
    let (open, linux) = (open().await, Computer::new(3));
    let device = r#"{"device_code":"d","user_code":"AB-CD","verification_url":"https://g.example","expires_in":900,"interval":5}"#;
    open.fake.says("/google/device", 200, device);
    open.ask(&linux, "code", r#"{"provider":"google"}"#).await;
    open.wait(5);
    open.fake.seen();
    let token = r#"{"access_token":"t0k"}"#;
    open.fake.says("/google/token", 200, token);
    open.fake.slow.store(300, Ordering::Relaxed);
    let asking = open.ask(&linux, "code-ask", LINUX);
    let gone = tokio::time::timeout(Duration::from_millis(150), asking).await;
    assert!(gone.is_err());
    revoked(&open).await;
}

async fn revoked(open: &Open) {
    let mut seen = Vec::new();
    for _ in 0..100 {
        seen.extend(open.fake.seen());
        if seen.iter().any(|line| line.contains("/google/revoke")) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(seen, ["a token that was never revoked"]);
}

#[tokio::test]
async fn a_return_from_another_provider_asks_nobody() {
    let (open, mac) = (open().await, Computer::new(1));
    for wrong in ["github", "other"] {
        let (state, cookie) = open.go(&mac, "google").await;
        open.fake.seen();
        let back = format!("/back/{wrong}?state={state}&code=c0de");
        let came = open.get(&back, &cookie).await;
        assert_eq!((came.status, came.location.as_str()), (400, ""));
        assert!(open.fake.seen().is_empty());
    }
}

#[tokio::test]
async fn a_letter_passes_only_between_two_with_a_bridge() {
    let (open, mac, windows) = (open().await, Computer::new(1), Computer::new(2));
    open.enter(&mac).await;
    open.enter(&windows).await;
    let put = format!(r#"{{"machine":"{}","letter":"c2VhbGVk"}}"#, windows.id());
    let refused = open.ask(&mac, "address-put", &put).await;
    assert_eq!(refused.body, r#"{"error":"noBridge"}"#);
    for (by, with) in [(&mac, &windows), (&windows, &mac)] {
        open.ask(by, "say-bridge", &other(with)).await;
    }
    let key = open.ask(&mac, "address-key", r#"{"key":"a2V5"}"#).await;
    assert_eq!(key.status, 200);
    assert_eq!(open.ask(&mac, "address-put", &put).await.status, 200);
    let got = open.ask(&windows, "addresses", "{}").await.body;
    let id = mac.id();
    let seen = open.ask(&mac, "account", "{}").await.body;
    let seen: serde_json::Value = serde_json::from_str(&seen).unwrap();
    let account = seen["account"].as_str().unwrap();
    assert_eq!(account.len(), 64);
    let wanted = format!(
        r#"{{"account":"{account}","hasYourKey":false,"hasNotices":false,"with":[{{"machine":"{id}","key":"a2V5","letter":"c2VhbGVk","hasYours":false}}]}}"#
    );
    assert_eq!(got, wanted);
}

#[tokio::test]
async fn two_computers_meet_through_the_server() {
    let (open, mac, windows, third) = (
        open().await,
        Computer::new(1),
        Computer::new(2),
        Computer::new(3),
    );
    for computer in [&mac, &windows, &third] {
        open.enter(computer).await;
    }
    let role = r#"{"role":"controls"}"#;
    let waiting = open.ask(&mac, "join", role).await;
    assert_eq!(waiting.body, r#"{"state":"waiting"}"#);
    let met = open.ask(&windows, "join", role).await.body;
    assert!(met.contains(r#""side":"b","with":{"number":1,"#));
    assert!(
        !met.contains(&mac.id()),
        "the identity comes in the opening"
    );
    let busy = open.ask(&third, "join", role).await.body;
    assert!(busy.starts_with(r#"{"state":"twoOthers","others":[{"number":1,"#));
    let message = BASE64.encode(br#"{"commitment":"AAAA"}"#);
    let send = format!(r#"{{"turn":0,"message":"{message}"}}"#);
    assert_eq!(open.ask(&mac, "join-send", &send).await.status, 200);
    let next = open.ask(&windows, "join-next", r#"{"seen":0}"#).await.body;
    assert!(next.contains(&message));
    assert_eq!(open.ask(&mac, "join-give-up", "{}").await.status, 200);
    let cut = open.ask(&windows, "join-next", r#"{"seen":0}"#).await;
    assert_eq!(cut.body, r#"{"error":"joinNotOpen"}"#);
}

#[tokio::test]
async fn deleting_asks_for_a_new_login_and_waits_unless_it_is_the_owner() {
    let (open, mac, windows) = (open().await, Computer::new(1), Computer::new(2));
    open.enter(&mac).await;
    open.enter(&windows).await;
    let bare = open.ask(&windows, "delete", "{}").await;
    assert_eq!(bare.status, 400, "no login, no deletion");
    let later = open.delete(&windows).await.body;
    assert!(later.starts_with(r#"{"state":"deletedLater","at":"#));
    let seen = open.ask(&mac, "account", "{}").await.body;
    assert!(
        seen.contains(r#""deletion":{"at":"#) && seen.contains(r#""askedBy":2}"#),
        "the owner sees it coming, and from whom"
    );
    assert_eq!(open.ask(&mac, "delete-cancel", "{}").await.status, 200);
    let seen = open.ask(&mac, "account", "{}").await.body;
    assert!(seen.contains(r#""deletion":null"#));
    let now = open.delete(&mac).await;
    assert_eq!(now.body, r#"{"state":"deleted"}"#);
    for computer in [&mac, &windows] {
        for action in ["account", "addresses"] {
            let after = open.ask(computer, action, "{}").await;
            assert_eq!(
                (after.status, after.body.as_str()),
                (409, r#"{"error":"accountEnded"}"#)
            );
        }
    }
}

#[tokio::test]
async fn a_notice_waits_for_the_one_that_was_forgotten() {
    let (open, mac, stolen) = (open().await, Computer::new(1), Computer::new(2));
    open.enter(&mac).await;
    open.enter(&stolen).await;
    let notice = format!(r#"{{"machine":"{}","notice":"Ynll"}}"#, stolen.id());
    let early = open.ask(&mac, "notice", &notice).await;
    assert_eq!(early.status, 409, "it was not forgotten");
    for (by, with) in [(&mac, &stolen), (&stolen, &mac)] {
        open.ask(by, "say-bridge", &other(with)).await;
    }
    open.ask(&mac, "forget", &other(&stolen)).await;
    assert_eq!(open.ask(&mac, "notice", &notice).await.status, 200);
    let seen = open.ask(&mac, "account", "{}").await.body;
    assert!(seen.contains(r#""notDelivered":[2]"#));
    let got = open.ask(&stolen, "notices", "{}").await.body;
    let id = mac.id();
    let wanted = format!(r#"{{"notices":[{{"machine":"{id}","notice":"Ynll"}}]}}"#);
    assert_eq!(got, wanted);
    let flag = async || open.ask(&stolen, "addresses", "{}").await.body;
    assert!(flag().await.contains(r#""hasNotices":true"#));
    let read = |text: &str| format!(r#"{{"machine":"{id}","notice":"{text}"}}"#);
    open.ask(&stolen, "notices-read", &read("Ynl5")).await;
    assert!(
        flag().await.contains(r#""hasNotices":true"#),
        "another one was read, not this"
    );
    open.ask(&stolen, "notices-read", &read("Ynll")).await;
    assert!(flag().await.contains(r#""hasNotices":false"#));
    let seen = open.ask(&mac, "account", "{}").await.body;
    assert!(seen.contains(r#""notDelivered":[]"#));
    let again = open.ask(&stolen, "notices", "{}").await.body;
    assert_eq!(again, wanted, "it is kept after being read");
}

#[tokio::test]
async fn the_name_is_given_once_and_kept_nowhere() {
    let (open, mac) = (open().await, Computer::new(1));
    let photo = "https://lh3.googleusercontent.com/a";
    let named = format!(r#""sub":"42","name":"Some One","picture":"{photo}""#);
    let (state, cookie) = open.go(&mac, "google").await;
    let claims = good().replace(r#""sub":"42""#, &named);
    open.fake.says("/google/token", 200, &proof(&claims));
    let back = format!("/back/google?state={state}&code=c0de");
    let home = open.get(&back, &cookie).await.location;
    assert!(!home.contains("Some"), "nor in the address of the browser");
    let pass = home.split("pass=").nth(1).unwrap();
    let entered = open.ask(&mac, "login-finish", &finish(pass)).await.body;
    let profile = format!(r#""profile":{{"name":"Some One","photo":"{photo}"}}"#);
    assert!(entered.contains(&profile));
    let seen = open.ask(&mac, "account", "{}").await.body;
    assert!(!seen.contains("Some One"));
    for file in std::fs::read_dir(&open.folder.0).unwrap() {
        let path = file.unwrap().path();
        if path.ends_with("lock") {
            continue;
        }
        let bytes = std::fs::read(path).unwrap();
        let text = String::from_utf8_lossy(&bytes).into_owned();
        assert!(!text.contains("Some One") && !text.contains("googleusercontent"));
    }
}

#[tokio::test]
async fn the_account_says_what_each_one_may_do() {
    let (open, mac, linux) = (open().await, Computer::new(1), Computer::new(2));
    let may = async |who: &Computer| {
        let seen = open.ask(who, "account", "{}").await.body;
        let seen: serde_json::Value = serde_json::from_str(&seen).unwrap();
        let machines = seen["machines"].as_array().unwrap().iter();
        let linked: Vec<_> = machines.map(|it| it["isLinkedToYou"] == true).collect();
        (
            seen["deletesNow"] == true,
            seen["mayCancel"] == true,
            linked,
        )
    };
    open.enter(&mac).await;
    assert_eq!(may(&mac).await, (true, true, vec![true]));
    open.enter(&linux).await;
    assert_eq!(may(&mac).await, (true, true, vec![true, false]));
    assert_eq!(may(&linux).await, (false, false, vec![false, true]));
    for (by, with) in [(&mac, &linux), (&linux, &mac)] {
        open.ask(by, "say-bridge", &other(with)).await;
    }
    assert_eq!(may(&linux).await, (true, true, vec![true, true]));
}

#[tokio::test]
async fn one_forgotten_may_still_leave_its_word_to_who_forgot_it() {
    let (open, mac, other_one) = (open().await, Computer::new(1), Computer::new(2));
    open.enter(&mac).await;
    open.enter(&other_one).await;
    for (by, with) in [(&mac, &other_one), (&other_one, &mac)] {
        open.ask(by, "say-bridge", &other(with)).await;
    }
    let leaves = |to: &Computer| format!(r#"{{"machine":"{}","notice":"Ynll"}}"#, to.id());
    let early = open.ask(&mac, "notice", &leaves(&other_one)).await;
    assert_eq!(early.status, 409, "nobody forgot anybody");
    open.ask(&other_one, "forget", &other(&mac)).await;
    let left = open.ask(&mac, "notice", &leaves(&other_one)).await;
    assert_eq!(left.status, 200);
    let got = open.ask(&other_one, "notices", "{}").await.body;
    assert!(got.contains(&mac.id()) && got.contains("Ynll"));
}

#[tokio::test]
async fn our_relay_hears_only_who_has_a_bridge() {
    let (open, mac, windows, alone) = (
        open().await,
        Computer::new(1),
        Computer::new(2),
        Computer::new(3),
    );
    for computer in [&mac, &windows, &alone] {
        open.enter(computer).await;
    }
    let other = |it: &Computer| format!(r#"{{"machine":"{}"}}"#, it.id());
    let all = [&mac, &windows, &alone, &Computer::new(4)].map(|it| format!(r#""{}""#, it.id()));
    let body = format!(r#"{{"machines":[{}]}}"#, all.join(","));
    let asks = |key: [u8; 32]| {
        let request = open.client.post(format!("{}/relay-may", open.door));
        request
            .header(RELAY, HEXLOWER.encode(&key))
            .body(body.clone())
    };
    open.ask(&mac, "say-bridge", &other(&windows)).await;
    assert_eq!(got(asks([43; 32])).await.body, r#"{"may":[]}"#);
    open.ask(&windows, "say-bridge", &other(&mac)).await;
    let may = got(asks([43; 32])).await.body;
    assert_eq!(may, format!(r#"{{"may":[{},{}]}}"#, all[0], all[1]));
    assert_eq!(got(asks([42; 32])).await.status, 404);
    let from_outside = asks([43; 32]).header(ADDRESS, "192.0.2.1");
    assert_eq!(got(from_outside).await.status, 404);
    open.ask(&mac, "forget", &other(&windows)).await;
    assert_eq!(got(asks([43; 32])).await.body, r#"{"may":[]}"#);
}

#[tokio::test]
async fn what_an_account_passes_is_summed_and_over_its_month_it_is_told() {
    let (open, mac, windows) = (open().await, Computer::new(1), Computer::new(2));
    for computer in [&mac, &windows] {
        open.enter(computer).await;
    }
    let says = |batch: &str, (one, other): (u64, u64), key: [u8; 32]| {
        let passed = format!(r#""{}":{one},"{}":{other}"#, mac.id(), windows.id());
        let body = format!(r#"{{"batch":"{batch}","passed":{{{passed}}}}}"#);
        let request = open.client.post(format!("{}/relay-passed", open.door));
        request.header(RELAY, HEXLOWER.encode(&key)).body(body)
    };
    let (first, second) = ("a".repeat(32), "b".repeat(32));
    for _ in 0..3 {
        let told = got(says(&first, (50, 49), [43; 32])).await.body;
        assert_eq!(told, r#"{"slow":[]}"#, "said again, it counts once");
    }
    assert_eq!(open.allows("status").await, r#"{"percent":9,"slow":0}"#);
    let seen = open.ask(&mac, "account", "{}").await.body;
    assert!(!seen.contains("slowUntil"));
    let told = got(says(&second, (0, 1), [43; 32])).await.body;
    assert!(told.contains(&mac.id()) && told.contains(&windows.id()));
    assert_eq!(open.allows("status").await, r#"{"percent":10,"slow":1}"#);
    let seen = open.ask(&mac, "account", "{}").await.body;
    assert!(seen.contains(r#""slowUntil":"#));
    assert_eq!(got(says(&second, (0, 1), [42; 32])).await.status, 404);
    assert_eq!(got(says("short", (0, 1), [43; 32])).await.status, 400);
    let outside = says(&second, (0, 1), [43; 32]).header(ADDRESS, "192.0.2.1");
    assert_eq!(got(outside).await.status, 404);
}

const NOBODY: &str = r#"{"state":"nobody"}"#;
const NOT_YET: &str = r#"{"error":"notOpenYet"}"#;

impl Open {
    fn inside(&self, action: &str, key: [u8; 32]) -> reqwest::RequestBuilder {
        let request = self.client.post(format!("{}/{action}", self.door));
        request.header(ADMIN, HEXLOWER.encode(&key))
    }

    async fn allows(&self, action: &str) -> String {
        let admin = AccountKey::new(&[42; 32]).admin();
        let request = self.inside(action, admin);
        got(request.body(r#"{"at":null}"#)).await.body
    }

    async fn undoes(&self) -> String {
        let seen: serde_json::Value =
            serde_json::from_str(&self.allows("allow-undo").await).unwrap();
        assert_eq!(seen["state"], "entered");
        let admin = AccountKey::new(&[42; 32]).admin();
        let agreed = format!(r#"{{"at":{}}}"#, seen["at"]);
        got(self.inside("allow-undo", admin).body(agreed))
            .await
            .body
    }

    async fn enters(&self, by: &Computer, number: &str) -> Got {
        let device = r#"{"device_code":"d","user_code":"AB-CD","verification_url":"https://g.example","expires_in":900,"interval":5}"#;
        self.fake.says("/google/device", 200, device);
        self.fake
            .says("/google/token", 200, r#"{"access_token":"t0k"}"#);
        let person = format!(r#"{{"sub":"{number}"}}"#);
        self.fake.says("/google/user", 200, &person);
        let shown = self.ask(by, "code", r#"{"provider":"google"}"#).await;
        assert_eq!(shown.status, 200);
        self.wait(5);
        self.ask(by, "code-ask", LINUX).await
    }
}

#[tokio::test]
async fn nobody_new_enters_until_one_is_let_in_and_then_it_closes() {
    let (open, one, other) = (open_to(false).await, Computer::new(1), Computer::new(2));
    assert_eq!(open.enters(&one, "42").await.body, NOT_YET);
    assert_eq!(open.allows("allow-next").await, "{}");
    word(&open.enters(&one, "42").await.body);
    assert_eq!(open.enters(&other, "43").await.body, NOT_YET);
    word(&open.enters(&other, "42").await.body);
    open.allows("allow-next").await;
    open.wait(10 * 60);
    assert_eq!(open.enters(&Computer::new(3), "44").await.body, NOT_YET);
}

#[tokio::test]
async fn who_came_first_is_undone_and_its_account_is_deleted() {
    let (open, thief, person) = (open_to(false).await, Computer::new(1), Computer::new(2));
    assert_eq!(open.allows("allow-undo").await, NOBODY);
    open.allows("allow-next").await;
    word(&open.enters(&thief, "66").await.body);
    assert_eq!(open.enters(&person, "42").await.body, NOT_YET);
    assert_eq!(open.undoes().await, r#"{"state":"undone"}"#);
    assert_eq!(open.ask(&thief, "account", "{}").await.status, 409);
    assert_eq!(open.enters(&thief, "66").await.body, NOT_YET);
    assert_eq!(open.allows("allow-undo").await, NOBODY);
    open.allows("allow-next").await;
    word(&open.enters(&person, "42").await.body);
}

#[tokio::test]
async fn only_who_runs_the_server_changes_the_list() {
    let (open, one) = (open_to(false).await, Computer::new(1));
    let admin = AccountKey::new(&[42; 32]).admin();
    for action in ["status", "allow-next", "allow-undo"] {
        for key in [[43; 32], [42; 32]] {
            assert_eq!(got(open.inside(action, key)).await.status, 404);
        }
        let outside = open.inside(action, admin).header(ADDRESS, "192.0.2.1");
        assert_eq!(got(outside).await.status, 404);
    }
    assert_eq!(open.enters(&one, "42").await.body, NOT_YET);
}
