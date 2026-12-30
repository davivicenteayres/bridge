use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use axum::Router;
use axum::extract::State;
use axum::http::{HeaderMap, Method, StatusCode, Uri};

use super::*;
use crate::codes::{Codes, Refused};
use crate::login::{Logins, Wish};
use crate::request::Site as From;

const NOW: u64 = 1_000;

#[derive(Default)]
pub struct Fake {
    answers: Mutex<BTreeMap<&'static str, (u16, String)>>,
    seen: Mutex<Vec<String>>,
    pub slow: AtomicU64,
}

impl Fake {
    pub fn says(&self, path: &'static str, status: u16, body: &str) {
        let answer = (status, body.to_owned());
        self.answers.lock().unwrap().insert(path, answer);
    }

    pub fn seen(&self) -> Vec<String> {
        std::mem::take(&mut self.seen.lock().unwrap())
    }
}

async fn heard(
    State(fake): State<Arc<Fake>>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: String,
) -> (StatusCode, String) {
    let who = headers.get("authorization").map(|it| it.to_str().unwrap());
    let line = format!("{method} {uri} {} {body}", who.unwrap_or("-"));
    fake.seen.lock().unwrap().push(line);
    let slow = Duration::from_millis(fake.slow.load(Ordering::Relaxed));
    tokio::time::sleep(slow).await;
    let is_code = uri.path() == "/google/device" || body.contains("device_code=");
    let ours = if is_code {
        "google-code-app"
    } else {
        "google-app"
    };
    if body.contains("client_id=google") && !body.contains(&format!("client_id={ours}&")) {
        let refused = r#"{"error":"invalid_client"}"#.to_owned();
        return (StatusCode::UNAUTHORIZED, refused);
    }
    let answers = fake.answers.lock().unwrap();
    let (status, body) = answers.get(uri.path()).cloned().unwrap_or_default();
    let status = StatusCode::from_u16(status).unwrap_or(StatusCode::NOT_FOUND);
    (status, body)
}

pub fn without_google(providers: Providers) -> Providers {
    Providers {
        has_google: false,
        ..providers
    }
}

pub async fn providers() -> (Arc<Fake>, Providers) {
    let fake = Arc::new(Fake::default());
    let door = tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0));
    let door = door.await.unwrap();
    let origin = format!("http://{}", door.local_addr().unwrap());
    let router = Router::new().fallback(heard).with_state(Arc::clone(&fake));
    tokio::spawn(async move { axum::serve(door, router).await });
    let site = |name: &str| Site {
        app: App {
            id: format!("{name}-app"),
            secret: format!("{name}-secret"),
        },
        code_app: (name == "google").then(|| App {
            id: "google-code-app".to_owned(),
            secret: "google-code-secret".to_owned(),
        }),
        authorize: format!("https://{name}.example/authorize"),
        token: format!("{origin}/{name}/token"),
        device: format!("{origin}/{name}/device"),
        revoke: format!("{origin}/{name}/revoke"),
    };
    let users = ["github", "google"].map(|name| format!("{origin}/{name}/user"));
    let (github, google) = (site("github"), site("google"));
    let ours = Providers::at("https://ours.example", github, google, users, false);
    (fake, ours.unwrap())
}

fn away(provider: Provider) -> (Logins, Leaving) {
    let mut logins = Logins::default();
    let wish = Wish {
        from: [1; 32],
        provider,
        secret_hash: [2; 32],
        port: 5000,
        site: From::of(IpAddr::V4(Ipv4Addr::LOCALHOST)),
    };
    let ticket = logins.ask(wish, Instant::now()).unwrap();
    let leaving = logins.leave(&ticket, Instant::now()).unwrap();
    (logins, leaving)
}

fn back(provider: Provider) -> Returned {
    let (mut logins, leaving) = away(provider);
    let returned = logins.come_back(&leaving.state, Some(&leaving.cookie), Instant::now());
    returned.unwrap()
}

pub fn proof(claims: &str) -> String {
    let middle = BASE64URL_NOPAD.encode(claims.as_bytes());
    format!(r#"{{"access_token":"t0k","id_token":"h.{middle}.s"}}"#)
}

pub const GOOD: &str =
    r#"{"iss":"https://accounts.google.com","aud":"google-app","exp":1001,"sub":"42"}"#;

pub fn bare(provider: Provider, number: &str) -> Account {
    Account {
        provider,
        number: number.to_owned(),
        profile: Profile::default(),
    }
}

#[tokio::test]
async fn the_page_asks_for_nothing_but_who_it_is() {
    let (_fake, providers) = providers().await;
    for provider in [Provider::GitHub, Provider::Google] {
        let (_, leaving) = away(provider);
        let page = Url::parse(&providers.page(&leaving).unwrap()).unwrap();
        let query: BTreeMap<_, _> = page.query_pairs().into_owned().collect();
        let scope = (provider == Provider::Google).then_some("openid profile");
        assert_eq!(query.get("scope").map(String::as_str), scope);
        let hashed = BASE64URL_NOPAD.encode(&hash(verifier(&leaving.verifier).as_bytes()));
        assert_eq!(query["code_challenge"], hashed);
        assert_eq!(query["state"], HEXLOWER.encode(&leaving.state));
        assert!(query["redirect_uri"].starts_with("https://ours.example/back/"));
        assert!(!page.as_str().contains(&verifier(&leaving.verifier)));
        assert!(!page.as_str().contains("secret"));
    }
}

#[tokio::test]
async fn github_gives_the_number_and_the_token_is_revoked() {
    let (fake, providers) = providers().await;
    fake.says("/github/token", 200, r#"{"access_token":"t0k"}"#);
    fake.says("/github/user", 200, r#"{"id":42,"login":"someone"}"#);
    fake.says("/github/revoke", 204, "");
    let returned = back(Provider::GitHub);
    let number = providers.account(&returned, "c0de", NOW).await;
    assert_eq!(number.map(|it| it.number), Ok("42".to_owned()));
    let seen = fake.seen();
    assert!(seen[0].contains(&format!("code_verifier={}", verifier(&returned.verifier))));
    assert_eq!(seen[1], "GET /github/user Bearer t0k ");
    assert!(seen[2].starts_with("DELETE /github/revoke Basic "));
    assert!(seen[2].ends_with(r#"{"access_token":"t0k"}"#));
    assert_eq!(providers.not_revoked(), 0);
}

#[tokio::test]
async fn a_number_that_was_not_read_still_revokes_the_token() {
    let (fake, providers) = providers().await;
    fake.says("/github/token", 200, r#"{"access_token":"t0k"}"#);
    fake.says("/github/user", 503, "");
    let number = providers
        .account(&back(Provider::GitHub), "c0de", NOW)
        .await;
    assert_eq!(number, Err(Failed::NoAnswer));
    assert!(fake.seen()[2].starts_with("DELETE /github/revoke"));
    assert_eq!(providers.not_revoked(), 1, "the revoking failed too");
}

#[tokio::test]
async fn google_gives_the_number_only_in_a_proof_for_us() {
    let (fake, providers) = providers().await;
    fake.says("/google/revoke", 200, "");
    fake.says("/google/token", 200, &proof(GOOD));
    let number = providers
        .account(&back(Provider::Google), "c0de", NOW)
        .await;
    assert_eq!(number.map(|it| it.number), Ok("42".to_owned()));
    assert_eq!(fake.seen()[1], "POST /google/revoke - token=t0k");
    for (right, wrong) in [
        ("https://accounts.google.com", "https://other.example"),
        ("google-app", "another-app"),
        ("1001", "1000"),
        ("\"42\"", "\"\""),
        ("\"42\"", "\"4 2\""),
    ] {
        fake.says("/google/token", 200, &proof(&GOOD.replace(right, wrong)));
        let number = providers
            .account(&back(Provider::Google), "c0de", NOW)
            .await;
        assert_eq!(number, Err(Failed::Strange), "{wrong}");
        assert_eq!(fake.seen().len(), 2, "revoked all the same");
    }
}

#[tokio::test]
async fn a_code_refused_by_the_provider_gives_no_number() {
    let (fake, providers) = providers().await;
    let refused = r#"{"error":"bad_verification_code"}"#;
    fake.says("/github/token", 200, refused);
    let number = providers
        .account(&back(Provider::GitHub), "c0de", NOW)
        .await;
    assert_eq!(number, Err(Failed::Expired));
    assert_eq!(fake.seen().len(), 1);
}

#[tokio::test]
async fn a_code_is_shown_and_asked_about_until_there_is_an_answer() {
    let (fake, providers) = providers().await;
    let device = r#"{"device_code":"d","user_code":"AB-CD","verification_url":"https://g.example","expires_in":900,"interval":5}"#;
    fake.says("/google/device", 200, device);
    let (opened, shown) = providers.open_code(Provider::Google).await.unwrap();
    assert_eq!(
        (shown.code.as_str(), shown.page.as_str()),
        ("AB-CD", "https://g.example")
    );
    for (error, polled) in [
        ("authorization_pending", Polled::NotYet),
        ("slow_down", Polled::SlowDown),
        ("expired_token", Polled::Expired),
        ("invalid_grant", Polled::Expired),
        ("access_denied", Polled::SaidNo),
    ] {
        let answer = format!(r#"{{"error":"{error}"}}"#);
        fake.says("/google/token", 428, &answer);
        assert_eq!(providers.poll(&opened, NOW).await, Ok(polled));
    }
    for (error, failed) in [
        ("admin_policy_enforced", Failed::NotAllowed),
        ("org_internal", Failed::NotAllowed),
        ("invalid_client", Failed::Strange),
    ] {
        let answer = format!(r#"{{"error":"{error}"}}"#);
        fake.says("/google/token", 400, &answer);
        assert_eq!(providers.poll(&opened, NOW).await, Err(failed));
    }
    fake.says("/google/token", 200, &proof(GOOD));
    let browser_s = providers.poll(&opened, NOW).await;
    assert_eq!(browser_s, Err(Failed::Strange), "a proof for the other app");
    let ours = GOOD.replace("google-app", "google-code-app");
    fake.says("/google/token", 200, &proof(&ours));
    let number = || Ok(Polled::Number(bare(Provider::Google, "42")));
    assert_eq!(providers.poll(&opened, NOW).await, number());
    fake.seen();
    fake.says("/google/token", 200, r#"{"access_token":"t0k"}"#);
    fake.says("/google/user", 200, r#"{"sub":"42","name":"Some One"}"#);
    assert_eq!(
        providers.poll(&opened, NOW).await,
        number(),
        "with no proof"
    );
    let seen = fake.seen();
    assert_eq!(seen[1], "GET /google/user Bearer t0k ");
    assert_eq!(seen[2], "POST /google/revoke - token=t0k");
}

#[tokio::test]
async fn too_many_codes_for_the_provider_is_said_as_such() {
    let (fake, providers) = providers().await;
    let full = r#"{"error_code":"rate_limit_exceeded"}"#;
    fake.says("/google/device", 403, full);
    let opened = providers.open_code(Provider::Google).await;
    assert_eq!(opened.err(), Some(Failed::Busy));
}

#[tokio::test]
async fn a_strange_provider_puts_nothing_on_the_terminal() {
    let (fake, providers) = providers().await;
    let device = |code: &str, page: &str| {
        format!(
            r#"{{"device_code":"d","user_code":"{code}","verification_uri":"{page}","expires_in":900}}"#
        )
    };
    for (code, page) in [
        ("AB\\u001b[2J", "https://g.example"),
        ("AB", "http://g.example"),
        ("AB", "https://g.example\\nrun this"),
        ("", "https://g.example"),
    ] {
        fake.says("/github/device", 200, &device(code, page));
        let opened = providers.open_code(Provider::GitHub).await;
        assert_eq!(opened.err(), Some(Failed::Strange));
    }
    fake.says("/github/device", 200, &" ".repeat(LONGEST_ANSWER + 1));
    let opened = providers.open_code(Provider::GitHub).await;
    assert_eq!(opened.err(), Some(Failed::Strange));
}

#[tokio::test]
async fn the_real_one_speaks_only_https() {
    let app = || App {
        id: "app".to_owned(),
        secret: "secret".to_owned(),
    };
    let real = Providers::new("https://ours.example", app(), Some([app(), app()])).unwrap();
    for site in [&real.github, &real.google] {
        for place in [&site.authorize, &site.token, &site.device, &site.revoke] {
            assert!(place.starts_with("https://"), "{place}");
        }
    }
    let plain = real.client.get("http://127.0.0.1:9").send().await;
    assert!(plain.unwrap_err().is_builder());
}

#[tokio::test]
async fn a_token_of_someone_who_gave_up_is_revoked_and_enters_nowhere() {
    let (fake, providers) = providers().await;
    fake.says("/google/revoke", 200, "");
    fake.says("/google/token", 200, r#"{"access_token":"t0k"}"#);
    fake.says("/google/user", 200, r#"{"sub":"42"}"#);
    let (mut codes, now) = (Codes::default(), Instant::now());
    let site = From::of(IpAddr::V4(Ipv4Addr::LOCALHOST));
    let place = codes.open([1; 32], site, now).unwrap();
    let opened = Opened {
        provider: Provider::Google,
        device_code: "d".to_owned(),
        life: Duration::from_mins(15),
        wait: Duration::from_secs(5),
    };
    codes.keep([1; 32], place, opened, now).unwrap();
    let later = now + Duration::from_secs(5);
    let (place, opened) = codes.ask([1; 32], later).unwrap();
    codes.give_up([1; 32]);
    let polled = providers.poll(&opened, NOW).await;
    assert_eq!(polled, Ok(Polled::Number(bare(Provider::Google, "42"))));
    assert_eq!(codes.finish([1; 32], place, later), Err(Refused::Unknown));
    assert_eq!(fake.seen()[2], "POST /google/revoke - token=t0k");
}

#[tokio::test]
async fn the_name_and_the_photo_come_only_from_where_they_should() {
    let (fake, providers) = providers().await;
    fake.says("/github/token", 200, r#"{"access_token":"t0k"}"#);
    let photo = "https://avatars.githubusercontent.com/u/42?v=4";
    for (name, photo, wanted_name, is_good) in [
        ("\"Some One\"", photo, "Some One", true),
        ("null", photo, "someone", true),
        ("\"  \"", photo, "someone", true),
        (
            "\"\\u061ca\\u00ad\\u202eb\\n\\u001b[2J\"",
            photo,
            "ab[2J",
            true,
        ),
        (
            "null",
            "http://avatars.githubusercontent.com/u/42",
            "someone",
            false,
        ),
        (
            "null",
            "https://avatars.githubusercontent.com.evil.example/",
            "someone",
            false,
        ),
        (
            "null",
            "https://avatars.githubusercontent.com@evil.example/",
            "someone",
            false,
        ),
        (
            "null",
            "https://avatars.githubusercontent.com:8443/",
            "someone",
            false,
        ),
        ("null", "file:///etc/passwd", "someone", false),
        ("7", photo, "someone", true),
        ("{\"a\":[]}", photo, "someone", true),
    ] {
        let user = format!(
            r#"{{"id":42,"login":"someone","name":{name},"avatar_url":"{photo}","email":"a@b.example"}}"#
        );
        fake.says("/github/user", 200, &user);
        let account = providers
            .account(&back(Provider::GitHub), "c0de", NOW)
            .await;
        let profile = account.unwrap().profile;
        assert_eq!(profile.name.as_deref(), Some(wanted_name));
        assert_eq!(
            profile.photo.as_deref(),
            is_good.then_some(photo),
            "{photo}"
        );
    }
    let long = "é".repeat(LONGEST_NAME + 50);
    assert_eq!(clean_name(&long).unwrap().chars().count(), LONGEST_NAME);
}
