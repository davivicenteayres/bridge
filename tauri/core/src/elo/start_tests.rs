use super::moves::{MacMove, MoveOutcome, UNKNOWN_ANSWER};
use super::start::{
    BAD_NAME, EXPIRED, NO_START, NOT_OFFERED, OPENED, REFUSED, StartAsked, answer_of, plan_start,
};
use crate::mac_view::{Link, MacPreset, MacSettings, MacView, ProjectFolder};

const PASTED: &str = "kiwi join kc-abc-def --nick b1 --invite eyJyb29tIjoieCJ9";

fn view() -> MacView {
    MacView {
        stuck: Vec::new(),
        link: Link::Live,
        seen: Some("agora".to_owned()),
        problem: None,
        no_answer: false,
        status: None,
        background: Vec::new(),
        in_terminal: Vec::new(),
        agents: Vec::new(),
        card: Vec::new(),
        settings: Some(MacSettings {
            live_crossing: true,
            stay_here: None,
            project_folders: vec![ProjectFolder {
                project: "work/side-project".to_owned(),
                folder: "side-project".to_owned(),
            }],
            windows_hello: None,
        }),
        builds: None,
        starts: vec![MacPreset {
            id: "builder".to_owned(),
            name: "Builder".to_owned(),
            shortcut: "b".to_owned(),
            model: "claude-opus-5-5".to_owned(),
            effort: "high".to_owned(),
            channels_role: Some("builder".to_owned()),
            open_from_outside: true,
        }],
    }
}

fn asked() -> StartAsked {
    StartAsked {
        preset: "builder".to_owned(),
        project: "work/side-project".to_owned(),
        name: None,
        nick: None,
        pasted: PASTED.to_owned(),
    }
}

#[test]
fn an_offered_preset_and_project_become_the_start_with_the_pasted_join() {
    let planned = plan_start(&view(), &asked()).expect("the start is planned");
    assert_eq!(planned.preset_name, "Builder");
    let MacMove::Start(start) = &planned.kind else {
        panic!("a start move");
    };
    assert_eq!(start.preset, "builder");
    assert_eq!(start.project, "work/side-project");
    assert_eq!(start.name, None);
    let join = start.join.as_ref().expect("the pasted join");
    assert_eq!(join.code, "kc-abc-def");
    assert_eq!(join.nick, "b1");
    assert_eq!(
        planned.kind.what(Some(&planned.preset_name)),
        "Abrir uma sessão Builder em work/side-project no Mac"
    );
    assert!(planned.kind.offered(&["session.start".to_owned()]));
    assert!(!planned.kind.offered(&["session.stop".to_owned()]));
}

#[test]
fn an_empty_invite_starts_without_a_channel_and_a_broken_one_is_still_refused() {
    for nick in [None, Some("b1".to_owned())] {
        let empty = StartAsked {
            nick,
            pasted: " \n ".to_owned(),
            ..asked()
        };
        let MacMove::Start(start) = plan_start(&view(), &empty).expect("planned").kind else {
            panic!("a start move");
        };
        assert_eq!(start.join, None);
    }
    let broken = StartAsked {
        pasted: "oi".to_owned(),
        ..asked()
    };
    assert!(plan_start(&view(), &broken).is_err());
}

#[test]
fn a_typed_name_goes_trimmed_and_an_empty_one_stays_automatic() {
    let named = StartAsked {
        name: Some("  b1-side-project ".to_owned()),
        ..asked()
    };
    let MacMove::Start(start) = plan_start(&view(), &named).expect("planned").kind else {
        panic!("a start move");
    };
    assert_eq!(start.name.as_deref(), Some("b1-side-project"));
    let blank = StartAsked {
        name: Some("   ".to_owned()),
        ..asked()
    };
    let MacMove::Start(start) = plan_start(&view(), &blank).expect("planned").kind else {
        panic!("a start move");
    };
    assert_eq!(start.name, None);
}

#[test]
fn only_what_the_mac_offered_is_asked() {
    let cases = [
        StartAsked {
            preset: "lead".to_owned(),
            ..asked()
        },
        StartAsked {
            project: "/Users/dev/code/side-project".to_owned(),
            ..asked()
        },
        StartAsked {
            project: "side-project".to_owned(),
            ..asked()
        },
    ];
    for case in cases {
        assert_eq!(
            plan_start(&view(), &case).err().as_deref(),
            Some(NOT_OFFERED)
        );
    }
    let closed = MacView {
        starts: Vec::new(),
        ..view()
    };
    assert_eq!(
        plan_start(&closed, &asked()).err().as_deref(),
        Some(NOT_OFFERED)
    );
    let unread = MacView {
        settings: None,
        ..view()
    };
    assert_eq!(
        plan_start(&unread, &asked()).err().as_deref(),
        Some(NOT_OFFERED)
    );
}

#[test]
fn a_bad_name_or_invite_is_said_in_words_without_the_invite() {
    for name in ["-rf", ".hidden", "a b", "a/b", &"a".repeat(65)] {
        let case = StartAsked {
            name: Some(name.to_owned()),
            ..asked()
        };
        assert_eq!(
            plan_start(&view(), &case).err().as_deref(),
            Some(BAD_NAME),
            "{name}"
        );
    }
    let broken = StartAsked {
        pasted: "kiwi join kc-abc-def --nick b1 --invite e$(x)".to_owned(),
        ..asked()
    };
    let why = plan_start(&view(), &broken).err().expect("refused");
    assert!(!why.contains("e$(x)"));
    assert!(why.contains("--invite"));
}

#[test]
fn the_outcome_becomes_the_sheet_answer() {
    let done = answer_of(MoveOutcome::Done(
        r#"{"shortID":"abcd1234","name":"b-side-project-2","note":"A sessão abriu."}"#.to_owned(),
    ));
    assert!(done.opened);
    assert_eq!(done.note, "A sessão abriu.");
    let named = answer_of(MoveOutcome::Done(r#"{"name":"b1-x"}"#.to_owned()));
    assert_eq!(named.note, "A sessão b1-x abriu no Mac.");
    assert_eq!(answer_of(MoveOutcome::Done("{}".to_owned())).note, OPENED);
    for (outcome, words) in [
        (MoveOutcome::NotOffered, NO_START),
        (MoveOutcome::Refused, REFUSED),
        (MoveOutcome::Expired, EXPIRED),
        (MoveOutcome::Failed("O elo caiu.".to_owned()), "O elo caiu."),
        (MoveOutcome::NotTried, UNKNOWN_ANSWER),
        (MoveOutcome::Unread, UNKNOWN_ANSWER),
    ] {
        let answer = answer_of(outcome);
        assert!(!answer.opened);
        assert_eq!(answer.note, words);
    }
}

#[test]
fn a_debug_print_of_the_start_never_shows_the_invite() {
    let planned = plan_start(&view(), &asked()).expect("the start is planned");
    let printed = format!("{:?}", planned.kind);
    assert!(!printed.contains("eyJyb29tIjoieCJ9"));
    assert!(printed.contains("‹16 caracteres›"));
    assert!(printed.contains("kc-abc-def"));
    assert_eq!(
        planned.kind.what(None),
        "Abrir uma sessão em work/side-project no Mac"
    );
}
