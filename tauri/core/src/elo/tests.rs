use tokio::io::{AsyncWriteExt, BufReader, DuplexStream, ReadHalf, WriteHalf, duplex, split};

use super::lines::read_line;
use super::*;
use crate::language::Language;

const MAC_HELLO: &str = r#"{"elo":1,"type":"hello","side":"mac","bridge":"0.2.0","actions":["mac.status","session.stop"]}"#;
const SESSION: &str = "5af853de-38d0-483b-94c0-0f58eb87dc79";

type Link = tokio::task::JoinHandle<EloError>;

pub(super) struct FakeMac {
    reader: BufReader<ReadHalf<DuplexStream>>,
    writer: WriteHalf<DuplexStream>,
}

impl FakeMac {
    pub(super) async fn say(&mut self, line: &str) {
        self.writer
            .write_all(format!("{line}\n").as_bytes())
            .await
            .unwrap();
    }

    pub(super) async fn hear(&mut self) -> String {
        read_line(&mut self.reader).await.unwrap()
    }
}

pub(super) fn wire() -> (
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
    let Ok((client, connection)) = connect(reader, writer, "0.1.0").await else {
        panic!("the hello failed");
    };
    assert_eq!(
        mac.hear().await,
        r#"{"elo":1,"type":"hello","side":"windows","bridge":"0.1.0"}"#
    );
    (
        mac,
        client,
        tokio::spawn(async move { connection.serve().await.0 }),
    )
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
        connect(reader, writer, "0.1.0").await.err().map(|e| e.0),
        Some(EloError::OtherVersion)
    );
}

#[tokio::test]
async fn a_bye_instead_of_a_hello_says_why() {
    let (mut mac, reader, writer) = wire();
    mac.say(r#"{"elo":1,"type":"bye","reason":"version"}"#)
        .await;
    assert_eq!(
        connect(reader, writer, "0.1.0").await.err().map(|e| e.0),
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
            r#"{{"elo":1,"type":"response","id":"w-1","ok":true,"result":{{"nonce":"{nonce}","summary":["Parar o agente b1"],"signed":["mac.name:b1"]}}}}"#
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
        assert_eq!(challenge.summary, ["Parar o agente b1"]);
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
                of: 2,
                agent: None,
                agents: None,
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
        project: Some("work/código".to_owned()),
        name: None,
        message: Some(Message::new("olá")),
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

#[tokio::test]
async fn a_mac_that_never_answers_times_out_and_the_link_goes_on() {
    let (mut mac, client, _link) = linked().await;
    let client = client.quiet_after(std::time::Duration::from_millis(50));
    let command = stop();
    let first = async {
        let answer = client.ask_raw(&command, None, |_| {}).await;
        assert_eq!(answer.err(), Some(EloError::TimedOut));
        client.ask_raw(&command, None, |_| {}).await
    };
    let mac_side = async {
        assert!(mac.hear().await.contains(r#""id":"w-1""#));
        let second = mac.hear().await;
        assert!(second.contains(r#""id":"w-2""#), "{second}");
        mac.say(r#"{"elo":1,"type":"response","id":"w-1","ok":true,"result":{"late":true}}"#)
            .await;
        mac.say(r#"{"elo":1,"type":"response","id":"w-2","ok":true,"result":{}}"#)
            .await;
    };
    let (second, ()) = tokio::join!(first, mac_side);
    assert_eq!(second.map(|r| r.get().to_owned()), Ok("{}".to_owned()));
}

#[tokio::test]
async fn progress_from_the_mac_keeps_a_long_request_alive() {
    let (mut mac, client, _link) = linked().await;
    let client = client.quiet_after(std::time::Duration::from_millis(80));
    let mac_side = async {
        mac.hear().await;
        for done in 1..=3 {
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            mac.say(&format!(r#"{{"elo":1,"type":"event","id":"w-1","event":{{"step":"movendo","done":{done},"of":3}}}}"#))
                .await;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        mac.say(r#"{"elo":1,"type":"response","id":"w-1","ok":true,"result":{}}"#)
            .await;
    };
    let mut steps = 0;
    let command = stop();
    let (answer, ()) = tokio::join!(client.ask_raw(&command, None, |_| steps += 1), mac_side);
    assert!(answer.is_ok(), "{answer:?}");
    assert_eq!(steps, 3);
}

#[tokio::test]
async fn a_late_answer_to_a_request_that_gave_up_never_reaches_the_next_one() {
    let (mut mac, client, _link) = linked().await;
    let client = client.quiet_after(std::time::Duration::from_millis(50));
    let command = stop();
    let windows_side = async {
        assert_eq!(
            client.ask_raw(&command, None, |_| {}).await.err(),
            Some(EloError::TimedOut)
        );
        let mut steps = Vec::new();
        let second = client.ask_raw(&command, None, |p| steps.push(p.step)).await;
        (second, steps)
    };
    let mac_side = async {
        mac.hear().await;
        mac.hear().await;
        mac.say(
            r#"{"elo":1,"type":"event","id":"w-1","event":{"step":"atrasado","done":1,"of":1}}"#,
        )
        .await;
        mac.say(r#"{"elo":1,"type":"response","id":"w-1","ok":false,"error":{"code":"x","message":"atrasado"}}"#)
            .await;
        mac.say(r#"{"elo":1,"type":"response","id":"w-2","ok":true,"result":{"mine":2}}"#)
            .await;
    };
    let ((second, steps), ()) = tokio::join!(windows_side, mac_side);
    assert_eq!(
        second.map(|r| r.get().to_owned()),
        Ok(r#"{"mine":2}"#.to_owned())
    );
    assert!(steps.is_empty());
}

#[tokio::test]
async fn an_answer_without_an_id_ends_the_link_because_the_mac_did_not_understand() {
    let (mut mac, client, link) = linked().await;
    let mac_side = async {
        mac.hear().await;
        mac.say(r#"{"elo":1,"type":"response","id":null,"ok":false,"error":{"code":"bad_message","message":"Linha que o Mac não entendeu."}}"#)
            .await;
    };
    let command = stop();
    let (answer, ()) = tokio::join!(client.ask_raw(&command, None, |_| {}), mac_side);
    let refused = EloError::Refused(Failure {
        code: "bad_message".to_owned(),
        message: "Linha que o Mac não entendeu.".to_owned(),
    });
    assert_eq!(answer.err(), Some(refused.clone()));
    assert_eq!(link.await.unwrap(), refused);
}

async fn hears_and_agrees(mac: &mut FakeMac) -> (String, String) {
    let heard: serde_json::Value = serde_json::from_str(&mac.hear().await).unwrap();
    let id = heard["id"].as_str().unwrap();
    mac.say(&format!(
        r#"{{"elo":1,"type":"response","id":"{id}","ok":true,"result":{{}}}}"#
    ))
    .await;
    (
        heard["action"].as_str().unwrap().to_owned(),
        heard["args"].to_string(),
    )
}

#[tokio::test]
async fn the_mac_hears_the_language_once_and_only_when_it_knows_how() {
    let said = |action: &str, args: &str| (action.to_owned(), args.to_owned());
    for knows in [true, false] {
        let (mut mac, reader, writer) = wire();
        let extra = if knows { r#","elo.language""# } else { "" };
        mac.say(&format!(
            r#"{{"elo":1,"type":"hello","side":"mac","bridge":"0.2.0","actions":["mac.status"{extra}]}}"#
        ))
        .await;
        let Ok((client, connection)) = connect(reader, writer, "0.1.0").await else {
            panic!("the hello failed");
        };
        tokio::spawn(async move { connection.serve().await.0 });
        mac.hear().await;
        let asking = tokio::spawn(async move {
            let status = Command::MacStatus(NoArgs {});
            for speaks in [Language::Pt, Language::En, Language::En, Language::Pt] {
                let answer = client.ask_speaking(speaks, &status, None, |_| {}).await;
                assert!(answer.is_ok());
            }
        });
        let status = said("mac.status", "{}");
        let expected = if knows {
            vec![
                status.clone(),
                said("elo.language", r#"{"language":"en"}"#),
                status.clone(),
                status.clone(),
                said("elo.language", r#"{"language":"pt"}"#),
                status,
            ]
        } else {
            vec![status; 4]
        };
        for wanted in expected {
            assert_eq!(hears_and_agrees(&mut mac).await, wanted);
        }
        asking.await.unwrap();
    }
}
