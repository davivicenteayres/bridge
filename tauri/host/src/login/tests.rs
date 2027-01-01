use std::cell::RefCell;

use serde_json::{Value, json};

use super::page::after_login;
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
    Server::new(line, NAME.to_owned(), ours, |_| vec![0; 64])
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
    let ends = |proof: Proof| {
        let is_right = proof.pass == right;
        let refused = ServerError::Refused("unknownLogin".to_owned());
        async move { is_right.then_some(proof.secret).ok_or(refused) }
    };
    let opens = |page| opened.borrow_mut().push(page);
    let login = through_the_browser(&server, Provider::Google, after_login(), opens, ends);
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
        let answer = says(port, &get(&another, &here)).await;
        assert!(answer.ends_with(&page(after_login().not_done)), "{answer}");
        let answer = says(port, &get(&place, &here)).await;
        assert!(answer.ends_with(&page(after_login().done)), "{answer}");
        assert!(answer.contains("default-src 'none'") && !answer.contains(&right));
    };
    let (secret, ()) = timeout(Duration::from_secs(4), async {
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
}

#[tokio::test]
async fn the_port_closes_with_the_login() {
    let mut still_open = Vec::new();
    for _ in 0..5 {
        let server = server(&good_page());
        let (told, port) = tokio::sync::oneshot::channel();
        let told = RefCell::new(Some(told));
        let opens = |_| {
            let port = server.line().asked.borrow()[0]["port"].as_u64().unwrap();
            told.take()
                .unwrap()
                .send(u16::try_from(port).unwrap())
                .unwrap();
        };
        let ends = |_| async { Ok(()) };
        let login = through_the_browser(&server, Provider::GitHub, after_login(), opens, ends);
        let person = async {
            let port = port.await.unwrap();
            let place = format!("/entered?pass={}", "cd".repeat(32));
            says(port, &get(&place, &format!("127.0.0.1:{port}"))).await;
            port
        };
        let (ended, port) = tokio::join!(login, person);
        assert_eq!(ended, Ok(()));
        if TcpStream::connect((Ipv4Addr::LOCALHOST, port))
            .await
            .is_err()
        {
            return;
        }
        still_open.push(port);
    }
    panic!("the port closes with the login: {still_open:?}");
}

#[tokio::test]
async fn what_went_wrong_at_the_provider_ends_it() {
    let server = server(&good_page());
    let (told, port) = tokio::sync::oneshot::channel();
    let told = RefCell::new(Some(told));
    let opens = |_| {
        let port = server.line().asked.borrow()[0]["port"].as_u64().unwrap();
        told.take()
            .unwrap()
            .send(u16::try_from(port).unwrap())
            .unwrap();
    };
    let ends = |_| async { Ok(()) };
    let login = through_the_browser(&server, Provider::GitHub, after_login(), opens, ends);
    let person = async {
        let port = port.await.unwrap();
        let place = get("/entered?failed=saidNo", &format!("127.0.0.1:{port}"));
        let answer = says(port, &place).await;
        assert!(answer.ends_with(&page(after_login().not_done)), "{answer}");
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
        let opens = |_| unreachable!("it opened");
        let server = server(&page);
        let ends = |_| async { Ok(()) };
        let ended =
            through_the_browser(&server, Provider::GitHub, after_login(), opens, ends).await;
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
    let opens = |_| opened.take().unwrap().send(()).unwrap();
    let ends = |_| async {
        tokio::time::sleep(Duration::from_secs(2)).await;
        Ok(())
    };
    let lasts = Duration::from_secs(1);
    let login = within(lasts, &server, Provider::GitHub, after_login(), opens, ends);
    let person = async {
        is_open.await.unwrap();
        let place = format!("/entered?pass={}", "cd".repeat(32));
        says(port(), &get(&place, &format!("127.0.0.1:{}", port()))).await;
    };
    let (ended, ()) = tokio::join!(login, person);
    assert_eq!(ended, Ok(()));
    let nobody = |_| async { Ok(()) };
    let ended = within(
        lasts,
        &server,
        Provider::GitHub,
        after_login(),
        |_| (),
        nobody,
    )
    .await;
    assert_eq!(ended, Err(LoginError::Expired));
}

#[test]
fn the_last_page_brings_nothing_from_outside() {
    for words in [after_login(), page::after_deleting()] {
        for said in [words.done, words.not_done, words.unsure] {
            let page = page(said);
            assert!(said.iter().all(|it| page.contains(it)) && !page.contains("{title}"));
            assert!(
                !page.contains("http")
                    && !page.contains("<script")
                    && !page.contains("src=")
                    && !page.contains("style=")
            );
        }
    }
}

#[tokio::test]
async fn a_slow_server_does_not_leave_the_browser_waiting() {
    let server = server(&good_page());
    let port = || {
        let port = server.line().asked.borrow()[0]["port"].as_u64().unwrap();
        u16::try_from(port).unwrap()
    };
    let (opened, is_open) = tokio::sync::oneshot::channel();
    let opened = RefCell::new(Some(opened));
    let opens = |_| opened.take().unwrap().send(()).unwrap();
    let (shown, is_shown) = tokio::sync::oneshot::channel();
    let is_shown = RefCell::new(Some(is_shown));
    let ends = |_| {
        let is_shown = is_shown.take().unwrap();
        async {
            is_shown.await.unwrap();
            Ok(())
        }
    };
    let login = through_the_browser(&server, Provider::GitHub, after_login(), opens, ends);
    let person = async {
        is_open.await.unwrap();
        let place = format!("/entered?pass={}", "cd".repeat(32));
        let answer = says(port(), &get(&place, &format!("127.0.0.1:{}", port()))).await;
        assert!(answer.ends_with(&page(after_login().unsure)), "{answer}");
        shown.send(()).unwrap();
    };
    let (ended, ()) = tokio::join!(login, person);
    assert_eq!(ended, Ok(()), "and the login still ends well");
}

#[test]
fn the_way_back_is_as_the_contract_says() {
    use crate::client::tests::{contract, reads, writes};
    let ask = Ask {
        provider: Provider::GitHub,
        secret_hash: hex(digest(&SHA256, &[7; 32]).as_ref()),
        port: 5000,
    };
    writes("login", &ask);
    reads::<Page>("login");
    let contract = contract();
    let came = |query: &str| {
        let request = format!("GET /entered?{query} HTTP/1.1\r\nHost: 127.0.0.1:5000\r\n\r\n");
        match came_with(&request, 5000) {
            Some(Came::Pass(pass)) => json!({"query": query, "pass": pass}),
            Some(Came::Failed(why)) => json!({"query": query, "failed": why}),
            None => json!({"query": query}),
        }
    };
    for wanted in contract["returns"].as_array().unwrap() {
        assert_eq!(came(wanted["query"].as_str().unwrap()), *wanted);
    }
    for refusal in contract["refusals"].as_array().unwrap() {
        let why = refusal["why"].as_str().unwrap();
        assert_eq!(came(&format!("failed={why}"))["failed"], why);
    }
}
