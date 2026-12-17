use tokio::io::{AsyncWriteExt, BufReader, DuplexStream, ReadHalf, WriteHalf, duplex, split};

use super::lines::read_line;
use super::*;

const MAC_HELLO: &str = r#"{"elo":1,"type":"hello","side":"mac","bridge":"0.2.0","actions":["mac.status","session.stop"]}"#;
const SESSION: &str = "5af853de-38d0-483b-94c0-0f58eb87dc79";

type Link = tokio::task::JoinHandle<EloError>;

struct FakeMac {
    reader: BufReader<ReadHalf<DuplexStream>>,
    writer: WriteHalf<DuplexStream>,
}

impl FakeMac {
    async fn say(&mut self, line: &str) {
        self.writer
            .write_all(format!("{line}\n").as_bytes())
            .await
            .unwrap();
    }

    async fn hear(&mut self) -> String {
        read_line(&mut self.reader).await.unwrap()
    }
}

fn wire() -> (
    FakeMac,
    BufReader<ReadHalf<DuplexStream>>,
    WriteHalf<DuplexStream>,
) {
    let (windows, mac) = duplex(256 * 1024);
    let (wr, ww) = split(windows);
    let (mr, mw) = split(mac);
    (
        FakeMac {
            reader: BufReader::new(mr),
            writer: mw,
        },
        BufReader::new(wr),
        ww,
    )
}

async fn linked() -> (FakeMac, EloClient, Link) {
    let (mut mac, reader, writer) = wire();
    mac.say(MAC_HELLO).await;
    let (client, connection) = connect(reader, writer, "0.1.0").await.unwrap();
    assert_eq!(
        mac.hear().await,
        r#"{"elo":1,"type":"hello","side":"windows","bridge":"0.1.0"}"#
    );
    (mac, client, tokio::spawn(connection.serve()))
}

async fn connected() -> (FakeMac, EloClient) {
    let (mac, client, _link) = linked().await;
    (mac, client)
}

fn stop() -> Command {
    Command::SessionStop(Session {
        session: SESSION.to_owned(),
    })
}

#[tokio::test]
async fn the_windows_answers_the_mac_hello_and_keeps_what_it_serves() {
    let (_mac, client) = connected().await;
    assert_eq!(client.mac().bridge, "0.2.0");
    assert_eq!(client.mac().actions, ["mac.status", "session.stop"]);
}

#[tokio::test]
async fn another_version_is_refused_before_anything_is_sent() {
    let (mut mac, reader, writer) = wire();
    mac.say(r#"{"elo":2,"type":"hello","side":"mac","bridge":"9","actions":[]}"#)
        .await;
    assert_eq!(
        connect(reader, writer, "0.1.0").await.err(),
        Some(EloError::OtherVersion)
    );
}

#[tokio::test]
async fn a_bye_instead_of_a_hello_says_why() {
    let (mut mac, reader, writer) = wire();
    mac.say(r#"{"elo":1,"type":"bye","reason":"version"}"#)
        .await;
    assert_eq!(
        connect(reader, writer, "0.1.0").await.err(),
        Some(EloError::Bye("version".to_owned()))
    );
}

#[tokio::test]
async fn a_read_goes_out_with_empty_args_and_comes_back_typed() {
    #[derive(serde::Deserialize, Debug, PartialEq)]
    #[serde(rename_all = "camelCase")]
    struct Status {
        bridge: String,
        memory_total_bytes: u64,
    }
    let (mut mac, client) = connected().await;
    let mac_side = async {
        assert_eq!(
            mac.hear().await,
            r#"{"elo":1,"type":"request","id":"w-1","action":"mac.status","args":{}}"#
        );
        mac.say(r#"{"elo":1,"type":"response","id":"w-1","ok":true,"result":{"bridge":"0.2.0","memoryTotalBytes":16}}"#).await;
    };
    let (status, ()) = tokio::join!(
        client.ask::<Status>(&Command::MacStatus(NoArgs {})),
        mac_side
    );
    assert_eq!(
        status,
        Ok(Status {
            bridge: "0.2.0".to_owned(),
            memory_total_bytes: 16
        })
    );
}

#[tokio::test]
async fn a_refusal_comes_back_with_the_code_and_the_message_for_the_screen() {
    let (mut mac, client) = connected().await;
    let mac_side = async {
        mac.hear().await;
        mac.say(r#"{"elo":1,"type":"response","id":"w-1","ok":false,"error":{"code":"not_allowed","message":"Falta a aprovação."}}"#)
            .await;
    };
    let command = stop();
    let (answer, ()) = tokio::join!(client.ask_raw(&command, None, |_| {}), mac_side);
    assert_eq!(
        answer.err(),
        Some(EloError::Refused(Failure {
            code: "not_allowed".to_owned(),
            message: "Falta a aprovação.".to_owned()
        }))
    );
}

#[tokio::test]
async fn the_challenge_the_hello_and_the_approved_request_line_up() {
    let (mut mac, client) = connected().await;
    let nonce = "q83vEjRWeJCrze8SNFZ4kKvN7xI0VniQq83vEjRWeJA";
    let mac_side = async {
        assert_eq!(
            mac.hear().await,
            format!(
                r#"{{"elo":1,"type":"request","id":"w-1","action":"elo.challenge","args":{{"action":"session.stop","args":{{"session":"{SESSION}"}}}}}}"#
            )
        );
        mac.say(&format!(
            r#"{{"elo":1,"type":"response","id":"w-1","ok":true,"result":{{"nonce":"{nonce}","summary":["Parar a sessão b1"],"signed":["mac.name:b1"]}}}}"#
        ))
        .await;
        assert_eq!(
            mac.hear().await,
            format!(
                r#"{{"elo":1,"type":"request","id":"w-2","action":"session.stop","args":{{"session":"{SESSION}"}},"approval":{{"key":"windows-hello","nonce":"{nonce}","signature":"AQID"}}}}"#
            )
        );
        mac.say(
            r#"{"elo":1,"type":"event","id":"w-2","event":{"step":"parando","done":1,"of":2}}"#,
        )
        .await;
        mac.say(r#"{"elo":1,"type":"response","id":"w-2","ok":true,"result":{}}"#)
            .await;
    };
    let windows_side = async {
        let challenge = client.challenge(&stop()).await.unwrap();
        assert_eq!(challenge.summary, ["Parar a sessão b1"]);
        assert_eq!(
            text_to_sign(&stop(), &challenge).unwrap(),
            format!(
                "kiwibridge-elo-action-v1\naction:session.stop\nsession:{SESSION}\nmac.name:b1\nnonce:{nonce}\n"
            )
        );
        let mut steps = Vec::new();
        let done = client
            .approved(
                &stop(),
                "windows-hello",
                &challenge.nonce,
                &[1, 2, 3],
                |p| steps.push(p),
            )
            .await;
        assert_eq!(done.map(|r| r.get().to_owned()), Ok("{}".to_owned()));
        assert_eq!(
            steps,
            [Progress {
                step: "parando".to_owned(),
                done: 1,
                of: 2
            }]
        );
    };
    tokio::join!(mac_side, windows_side);
}

#[tokio::test]
async fn pairing_sends_the_key_and_gives_the_code_the_mac_shows() {
    let (mut mac, client) = connected().await;
    let spki = vec![7u8; 294];
    let pair_nonce = "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8";
    let mac_side = async {
        let line = mac.hear().await;
        assert!(line.starts_with(r#"{"elo":1,"type":"request","id":"w-1","action":"elo.pair","args":{"key":"windows-hello","publicKey":"BwcH"#), "{line}");
        mac.say(&format!(r#"{{"elo":1,"type":"response","id":"w-1","ok":true,"result":{{"pairNonce":"{pair_nonce}"}}}}"#)).await;
    };
    let (code, ()) = tokio::join!(client.pair("windows-hello", &spki), mac_side);
    assert_eq!(code, Ok(pair_code(&spki, pair_nonce).unwrap()));
}

#[tokio::test]
async fn text_that_is_not_ascii_goes_escaped_and_stays_the_same_json() {
    let (mut mac, client) = connected().await;
    let start = Command::SessionStart(Start {
        preset: "builder".to_owned(),
        folder: r"C:\Users\dev\código".to_owned(),
        name: None,
        join: Join {
            code: "kc-a".to_owned(),
            nick: "b1".to_owned(),
            invite: "x".to_owned(),
        },
    });
    let mac_side = async {
        let line = mac.hear().await;
        assert!(line.is_ascii(), "{line}");
        assert!(line.contains(r"c\u00f3digo"), "{line}");
        mac.say(r#"{"elo":1,"type":"response","id":"w-1","ok":true,"result":{"nonce":"n","summary":[],"signed":[]}}"#).await;
    };
    let (challenge, ()) = tokio::join!(client.challenge(&start), mac_side);
    assert_eq!(challenge.map(|c| c.signed), Ok(Vec::new()));
}

#[tokio::test]
async fn a_challenge_without_the_mac_lines_is_not_signed() {
    let (mut mac, client) = connected().await;
    let mac_side = async {
        mac.hear().await;
        mac.say(r#"{"elo":1,"type":"response","id":"w-1","ok":true,"result":{"nonce":"n","summary":["Parar"]}}"#).await;
    };
    let command = stop();
    let (challenge, ()) = tokio::join!(client.challenge(&command), mac_side);
    assert_eq!(challenge.err(), Some(EloError::BadResult));
}

#[tokio::test]
async fn answers_to_other_ids_are_skipped_and_a_bye_ends_the_wait() {
    let (mut mac, client) = connected().await;
    let mac_side = async {
        mac.hear().await;
        mac.say(r#"{"elo":1,"type":"event","id":"w-9","event":{"step":"outro","done":0,"of":1}}"#)
            .await;
        mac.say(r#"{"elo":1,"type":"bye","reason":"bad_messages"}"#)
            .await;
    };
    let mut steps = Vec::new();
    let command = stop();
    let (answer, ()) = tokio::join!(client.ask_raw(&command, None, |p| steps.push(p)), mac_side);
    assert_eq!(answer.err(), Some(EloError::Bye("bad_messages".to_owned())));
    assert!(steps.is_empty());
}

#[tokio::test]
async fn a_line_too_long_from_the_mac_ends_the_connection() {
    let (mut mac, client) = connected().await;
    let mac_side = async {
        mac.hear().await;
        mac.say(&"x".repeat(MAX_LINE + 1)).await;
    };
    let command = stop();
    let (answer, ()) = tokio::join!(client.ask_raw(&command, None, |_| {}), mac_side);
    assert_eq!(answer.err(), Some(EloError::TooLong));
}

#[tokio::test]
async fn an_idle_link_notices_the_mac_going_away() {
    let (mac, _client, link) = linked().await;
    drop(mac);
    assert_eq!(link.await.unwrap(), EloError::Closed);
}

#[tokio::test]
async fn an_idle_link_ends_on_a_bye_with_the_reason() {
    let (mut mac, _client, link) = linked().await;
    mac.say(r#"{"elo":1,"type":"bye","reason":"settings_off"}"#)
        .await;
    assert_eq!(
        link.await.unwrap(),
        EloError::Bye("settings_off".to_owned())
    );
}

#[tokio::test]
async fn after_the_link_ends_a_request_says_closed_instead_of_waiting() {
    let (mac, client, link) = linked().await;
    drop(mac);
    assert_eq!(link.await.unwrap(), EloError::Closed);
    assert_eq!(
        client.ask_raw(&stop(), None, |_| {}).await.err(),
        Some(EloError::Closed)
    );
}

#[tokio::test]
async fn two_screens_asking_at_once_go_one_after_the_other() {
    let (mut mac, client, _link) = linked().await;
    let other = client.clone();
    let mac_side = async {
        for n in 1..=2 {
            let line = mac.hear().await;
            assert!(line.contains(&format!(r#""id":"w-{n}""#)), "{line}");
            mac.say(&format!(
                r#"{{"elo":1,"type":"response","id":"w-{n}","ok":true,"result":{{"n":{n}}}}}"#
            ))
            .await;
        }
    };
    let command = stop();
    let (a, b, ()) = tokio::join!(
        client.ask_raw(&command, None, |_| {}),
        other.ask_raw(&command, None, |_| {}),
        mac_side
    );
    let mut got = [a.unwrap().get().to_owned(), b.unwrap().get().to_owned()];
    got.sort();
    assert_eq!(got, [r#"{"n":1}"#, r#"{"n":2}"#]);
}
