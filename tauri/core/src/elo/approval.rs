use super::command::Command;

pub const HEADER: &str = "kiwibridge-elo-action-v1";

const FORMAT: &[(u32, u32)] = &[
    (0x00AD, 0x00AD),
    (0x0600, 0x0605),
    (0x061C, 0x061C),
    (0x06DD, 0x06DD),
    (0x070F, 0x070F),
    (0x0890, 0x0891),
    (0x08E2, 0x08E2),
    (0x180E, 0x180E),
    (0x200B, 0x200F),
    (0x202A, 0x202E),
    (0x2060, 0x2064),
    (0x2066, 0x206F),
    (0xFEFF, 0xFEFF),
    (0xFFF9, 0xFFFB),
    (0x110BD, 0x110BD),
    (0x110CD, 0x110CD),
    (0x13430, 0x1343F),
    (0x1BCA0, 0x1BCA3),
    (0x1D173, 0x1D17A),
    (0xE0001, 0xE0001),
    (0xE0020, 0xE007F),
];

fn is_format(c: char) -> bool {
    let code = u32::from(c);
    FORMAT
        .iter()
        .any(|(low, high)| (*low..=*high).contains(&code))
}

fn is_clean(text: &str) -> bool {
    !text.chars().any(|c| c.is_control() || is_format(c))
}

pub fn signed_text(command: &Command, mac_lines: &[String], nonce: &str) -> Option<String> {
    let mut text = format!("{HEADER}\naction:{}\n", command.action());
    let args = command.signed_args();
    for (name, value) in &args {
        if !is_clean(name) || !is_clean(value) {
            return None;
        }
        text.push_str(&format!("{name}:{value}\n"));
    }
    for line in mac_lines {
        let (name, _) = line.split_once(':')?;
        let reserved =
            name == "action" || name == "nonce" || args.iter().any(|(arg, _)| arg == name);
        if !is_clean(line) || reserved {
            return None;
        }
        text.push_str(line);
        text.push('\n');
    }
    if !is_clean(nonce) {
        return None;
    }
    text.push_str(&format!("nonce:{nonce}\n"));
    Some(text)
}

#[cfg(test)]
mod tests {
    use super::super::command::{Join, NoArgs, Park, Request, Session, Sessions, Start};

    use super::*;

    const SESSION: &str = "5af853de-38d0-483b-94c0-0f58eb87dc79";
    const NONCE: &str = "q83vEjRWeJCrze8SNFZ4kKvN7xI0VniQq83vEjRWeJA";

    fn stop() -> Command {
        Command::SessionStop(Session {
            session: SESSION.to_owned(),
        })
    }

    #[test]
    fn a_stop_is_the_action_the_session_and_the_nonce() {
        assert_eq!(
            signed_text(&stop(), &[], NONCE).unwrap(),
            format!(
                "kiwibridge-elo-action-v1\naction:session.stop\nsession:{SESSION}\nnonce:{NONCE}\n"
            )
        );
    }

    #[test]
    fn park_and_resume_have_no_arg_lines() {
        assert_eq!(
            signed_text(&Command::MacPark(Park { now: None }), &[], NONCE).unwrap(),
            format!("kiwibridge-elo-action-v1\naction:mac.park\nnonce:{NONCE}\n")
        );
        assert_eq!(
            signed_text(&Command::MacResume(NoArgs {}), &[], NONCE).unwrap(),
            format!("kiwibridge-elo-action-v1\naction:mac.resume\nnonce:{NONCE}\n")
        );
    }

    #[test]
    fn park_now_signs_the_same_text_as_the_mac_from_the_shared_vector() {
        let now = Command::MacPark(Park { now: Some(true) });
        assert_eq!(
            signed_text(&now, &[], NONCE).unwrap(),
            include_str!("signed-park-now.txt")
        );
        assert_eq!(
            serde_json::to_string(&now).unwrap(),
            r#"{"action":"mac.park","args":{"now":true}}"#
        );
        assert_eq!(
            serde_json::to_string(&Command::MacPark(Park { now: None })).unwrap(),
            r#"{"action":"mac.park","args":{}}"#
        );
    }

    #[test]
    fn a_start_sorts_its_args_by_the_bytes_of_the_name_and_signs_only_the_hash_of_the_invite() {
        let mut start = Start {
            preset: "builder".to_owned(),
            project: "work/side-project".to_owned(),
            name: Some("b1-side-project".to_owned()),
            join: Some(Join {
                code: "kc-abc-def".to_owned(),
                nick: "b1".to_owned(),
                invite: "eyJyb29tIjoieCJ9".to_owned(),
            }),
        };
        let text = signed_text(&Command::SessionStart(start.clone()), &[], NONCE).unwrap();
        assert_eq!(text, include_str!("signed-start.txt"));
        assert!(!text.contains("eyJyb29tIjoieCJ9"));
        start.name = None;
        assert!(
            !signed_text(&Command::SessionStart(start), &[], NONCE)
                .unwrap()
                .contains("name:")
        );
    }

    #[test]
    fn a_start_without_a_channel_signs_that_there_is_none() {
        let start = Start {
            preset: "builder".to_owned(),
            project: "work/side-project".to_owned(),
            name: Some("b1-side-project".to_owned()),
            join: None,
        };
        let command = Command::SessionStart(start);
        assert_eq!(
            signed_text(&command, &[], NONCE).unwrap(),
            include_str!("signed-start-no-channel.txt")
        );
        assert_eq!(
            serde_json::to_string(&command).unwrap(),
            r#"{"action":"session.start","args":{"preset":"builder","project":"work/side-project","name":"b1-side-project"}}"#
        );
        assert!(signed_text(&command, &["join:other".to_owned()], NONCE).is_none());
    }

    #[test]
    fn a_batch_signs_its_sessions_in_order_on_one_line_like_the_shared_vector() {
        let batch = |ids: &[&str]| {
            Command::CrossingToWindowsBatch(Sessions {
                sessions: ids.iter().map(|id| (*id).to_owned()).collect(),
            })
        };
        let first = "5af853de-38d0-483b-94c0-0f58eb87dc79";
        let second = "0c9e7f52-1b2a-4c3d-9e8f-7a6b5c4d3e2f";
        let text = signed_text(&batch(&[first, second]), &[], NONCE).unwrap();
        assert_eq!(text, include_str!("signed-batch.txt"));
        assert_ne!(
            signed_text(&batch(&[second, first]), &[], NONCE).unwrap(),
            text
        );
        assert!(signed_text(&batch(&[first]), &["sessions:x".to_owned()], NONCE).is_none());
    }

    fn sha256_hex_of(text: &str) -> String {
        super::super::command::sha256_hex(text)
    }

    #[test]
    fn the_hash_is_sha256_in_lowercase_hex() {
        assert_eq!(
            sha256_hex_of("abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn a_build_adds_the_mac_lines_after_the_args_as_they_came() {
        let commit = "a".repeat(40);
        let lines = vec![
            "repo:dev/side-project".to_owned(),
            format!("commit:{commit}"),
            "command:swift-test".to_owned(),
        ];
        assert_eq!(
            signed_text(
                &Command::BuildApprove(Request {
                    request: "req-1".to_owned()
                }),
                &lines,
                NONCE
            )
            .unwrap(),
            format!(
                "kiwibridge-elo-action-v1\naction:build.approve\nrequest:req-1\nrepo:dev/side-project\ncommit:{commit}\ncommand:swift-test\nnonce:{NONCE}\n"
            )
        );
    }

    #[test]
    fn a_line_break_or_other_control_makes_no_text() {
        assert!(signed_text(&stop(), &["commit:a\nb".to_owned()], NONCE).is_none());
        assert!(signed_text(&stop(), &["commit:a\u{0}b".to_owned()], NONCE).is_none());
        assert!(signed_text(&stop(), &["no-colon".to_owned()], NONCE).is_none());
        assert!(
            signed_text(
                &Command::SessionStop(Session {
                    session: "a\nb".to_owned()
                }),
                &[],
                NONCE
            )
            .is_none()
        );
        assert!(signed_text(&stop(), &[], "a\nnonce:b").is_none());
    }

    #[test]
    fn format_characters_are_refused_like_the_mac_does() {
        for hidden in [
            '\u{00AD}',
            '\u{200B}',
            '\u{202E}',
            '\u{2066}',
            '\u{FEFF}',
            '\u{E0041}',
        ] {
            let line = format!("repo:dev/side{hidden}project");
            assert!(
                signed_text(&stop(), &[line], NONCE).is_none(),
                "{:X}",
                u32::from(hidden)
            );
        }
        assert!(signed_text(&stop(), &["repo:dev/side-project-ção".to_owned()], NONCE).is_some());
    }

    #[test]
    fn a_mac_line_named_like_the_action_the_nonce_or_an_arg_is_never_signed() {
        for line in [
            "action:mac.status".to_owned(),
            format!("nonce:{NONCE}"),
            "session:0f0f0f0f-1111-4222-8333-444455556666".to_owned(),
        ] {
            assert_eq!(
                signed_text(&stop(), std::slice::from_ref(&line), NONCE),
                None,
                "{line}"
            );
        }
        let park = Command::MacPark(Park { now: None });
        assert_eq!(
            signed_text(&park, &["session:x".to_owned()], NONCE)
                .map(|text| text.contains("session:x")),
            Some(true)
        );
        assert!(signed_text(&stop(), &["mac.name:side-project-b1".to_owned()], NONCE).is_some());
    }

    #[test]
    fn a_start_without_a_name_still_signs_the_mac_name_line() {
        let start = Start {
            preset: "builder".to_owned(),
            project: "work/side-project".to_owned(),
            name: None,
            join: Some(Join {
                code: "kc-abc-def".to_owned(),
                nick: "b1".to_owned(),
                invite: "eyJyb29tIjoieCJ9".to_owned(),
            }),
        };
        let text = signed_text(
            &Command::SessionStart(start),
            &["mac.name:side-project-b1".to_owned()],
            NONCE,
        )
        .expect("the Mac's own name line is signed");
        assert!(text.ends_with(&format!(
            "preset:builder\nproject:work/side-project\nmac.name:side-project-b1\nnonce:{NONCE}\n"
        )));
    }
}
