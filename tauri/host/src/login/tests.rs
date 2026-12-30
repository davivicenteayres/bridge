use std::cell::RefCell;

use serde_json::{Value, json};

use super::*;
use crate::client::{Call, Said};
use crate::peers::MachineId;

const NAME: &str = "https://ours.example";

struct Fake {
    page: String,
    asked: RefCell<Vec<Value>>,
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
        let body = serde_json::from_slice(&signed.body).unwrap();
        self.asked.borrow_mut().push(body);
        let body = json!({"page": self.page}).to_string().into_bytes();
        Some(Said {
            is_good: true,
            body,
        })
    }
}

fn server(page: &str) -> Server<Fake, impl Fn(&str) -> Vec<u8> + use<>> {
    let line = Fake {
        page: page.to_owned(),
        asked: RefCell::default(),
    };
    let ours = MachineId::new([1; 32]);
    Server::new(line, NAME.to_owned(), ours, |_: &str| vec![0; 64])
}

fn good_page() -> String {
    format!("{NAME}/go/{}", "ab".repeat(32))
}

async fn says(port: u16, request: &str) -> String {
    let mut line = TcpStream::connect((Ipv4Addr::LOCALHOST, port))
        .await
        .unwrap();
    line.write_all(request.as_bytes()).await.unwrap();
    let mut answer = String::new();
    line.read_to_string(&mut answer).await.unwrap();
    answer
}

fn get(place: &str, host: &str) -> String {
    format!("GET {place} HTTP/1.1\r\nHost: {host}\r\nCookie: a=b\r\n\r\n")
}

#[tokio::test]
async fn only_the_right_return_ends_the_login() {
    let server = server(&good_page());
    let opened = RefCell::new(Vec::new());
    let right = "cd".repeat(32);
    let ends = async |proof: Proof| {
        if proof.pass == right {
            return Ok(proof.secret);
        }
        Err(ServerError::Refused("unknownLogin".to_owned()))
    };
    let opens = |page: &str| opened.borrow_mut().push(page.to_owned());
    let login = through_the_browser(&server, Provider::Google, opens, ends);
    let person = async {
        while opened.borrow().is_empty() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        let port = server.line().asked.borrow()[0]["port"].as_u64().unwrap();
        let port = u16::try_from(port).unwrap();
        let _idle = TcpStream::connect((Ipv4Addr::LOCALHOST, port))
            .await
            .unwrap();
        let here = format!("127.0.0.1:{port}");
        let place = format!("/entered?pass={right}");
        for (place, host) in [
            (place.as_str(), "evil.example"),
            ("/entered?pass=short", &here),
            ("/entered?failed=<script>", &here),
            ("/favicon.ico", &here),
        ] {
            assert!(
                says(port, &get(place, host))
                    .await
                    .starts_with("HTTP/1.1 404")
            );
        }
        let another = format!("/entered?pass={}", "ef".repeat(32));
        says(port, &get(&another, &here)).await;
        let answer = says(port, &get(&place, &here)).await;
        assert!(answer.ends_with(CAME_BACK));
        port
    };
    let (secret, port) = timeout(Duration::from_secs(4), async {
        tokio::join!(login, person)
    })
    .await
    .unwrap();
    let secret = secret.unwrap();
    let asked = server.line().asked.borrow()[0].clone();
    let mut bytes = [0; 32];
    for (at, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&secret[at * 2..at * 2 + 2], 16).unwrap();
    }
    assert_eq!(asked["secretHash"], hex(digest(&SHA256, &bytes).as_ref()));
    assert_eq!(asked["provider"], "google");
    assert_eq!(*opened.borrow(), [good_page()]);
    let closed = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).await;
    assert!(closed.is_err(), "the port closes with the login");
}

#[tokio::test]
async fn what_went_wrong_at_the_provider_ends_it() {
    let server = server(&good_page());
    let (told, port) = tokio::sync::oneshot::channel();
    let told = RefCell::new(Some(told));
    let opens = |_: &str| {
        let port = server.line().asked.borrow()[0]["port"].as_u64().unwrap();
        told.take()
            .unwrap()
            .send(u16::try_from(port).unwrap())
            .unwrap();
    };
    let ends = async |_: Proof| Ok(());
    let login = through_the_browser(&server, Provider::GitHub, opens, ends);
    let person = async {
        let port = port.await.unwrap();
        says(
            port,
            &get("/entered?failed=saidNo", &format!("127.0.0.1:{port}")),
        )
        .await;
    };
    let (ended, ()) = tokio::join!(login, person);
    assert_eq!(ended, Err(LoginError::Failed("saidNo".to_owned())));
}

#[tokio::test]
async fn a_page_that_is_not_ours_never_opens() {
    let ticket = "ab".repeat(32);
    for page in [
        format!("https://evil.example/go/{ticket}"),
        format!("{NAME}.evil.example/go/{ticket}"),
        format!("{NAME}@evil.example/go/{ticket}"),
        format!("{NAME}/go/{ticket}?x"),
        "file:///etc/passwd".to_owned(),
    ] {
        let opens = |_: &str| unreachable!("it opened");
        let server = server(&page);
        let ends = async |_: Proof| Ok(());
        let ended = through_the_browser(&server, Provider::GitHub, opens, ends).await;
        assert_eq!(ended, Err(LoginError::StrangePage), "{page}");
    }
}

#[tokio::test]
async fn one_that_comes_back_at_the_last_moment_still_ends_well() {
    let server = server(&good_page());
    let port = || {
        let port = server.line().asked.borrow()[0]["port"].as_u64().unwrap();
        u16::try_from(port).unwrap()
    };
    let (opened, is_open) = tokio::sync::oneshot::channel();
    let opened = RefCell::new(Some(opened));
    let opens = |_: &str| opened.take().unwrap().send(()).unwrap();
    let ends = async |_: Proof| {
        tokio::time::sleep(Duration::from_secs(2)).await;
        Ok(())
    };
    let lasts = Duration::from_secs(1);
    let login = within(lasts, &server, Provider::GitHub, opens, ends);
    let person = async {
        is_open.await.unwrap();
        let place = format!("/entered?pass={}", "cd".repeat(32));
        says(port(), &get(&place, &format!("127.0.0.1:{}", port()))).await;
    };
    let (ended, ()) = tokio::join!(login, person);
    assert_eq!(ended, Ok(()));
    let nobody = async |_: Proof| Ok(());
    let ended = within(lasts, &server, Provider::GitHub, |_: &str| (), nobody).await;
    assert_eq!(ended, Err(LoginError::Expired));
}
