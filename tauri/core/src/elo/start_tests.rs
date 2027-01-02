use super::message::Message;
use super::moves::{MacMove, MoveOutcome, unknown_answer};
use super::say::plan_message;
use super::start::{
    StartAsked, answer_of, bad_name, expired, no_start, not_offered, opened, plan_start, refused,
};
use crate::agents::{AgentLine, Shown};
use crate::mac_view::{Link, MacPreset, MacSettings, MacView, ProjectFolder};
use crate::words::agents::message_to_mac;

const MESSAGE: &str = "  Confere o teste\n";

fn view() -> MacView {
    MacView {
        stuck: Vec::new(),
        computer: None,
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
            default_folder: Some("Bridge".to_owned()),
            windows_hello: None,
        }),
        starts: vec![MacPreset {
            id: "builder".to_owned(),
            name: "Builder".to_owned(),
            shortcut: "b".to_owned(),
            model: "claude-opus-5-5".to_owned(),
            effort: "high".to_owned(),
            role: Some("builder".to_owned()),
            open_from_outside: true,
        }],
    }
}

fn asked() -> StartAsked {
    StartAsked {
        preset: "builder".to_owned(),
        project: Some("work/side-project".to_owned()),
        name: None,
        message: Some(MESSAGE.to_owned()),
    }
}

#[test]
fn an_offered_preset_and_project_become_the_start_with_the_exact_message() {
    let planned = plan_start(&view(), &asked()).expect("the start is planned");
    assert_eq!(planned.preset_name, "Builder");
    let MacMove::Start(start) = &planned.kind else {
        panic!("a start move");
    };
    assert_eq!(start.preset, "builder");
    assert_eq!(start.project.as_deref(), Some("work/side-project"));
    assert_eq!(start.name, None);
    assert_eq!(start.message, Some(Message::new(MESSAGE)));
    assert_eq!(
        planned.kind.what(Some(&planned.preset_name)),
        "Abrir um agente Builder em work/side-project no Mac"
    );
    assert!(planned.kind.offered(&["session.start".to_owned()]));
    assert!(!planned.kind.offered(&["session.stop".to_owned()]));
}

#[test]
fn a_blank_message_starts_without_one() {
    for message in [None, Some(" \n ".to_owned())] {
        let empty = StartAsked { message, ..asked() };
        let MacMove::Start(start) = plan_start(&view(), &empty).expect("planned").kind else {
            panic!("a start move");
        };
        assert_eq!(start.message, None);
    }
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
fn without_a_project_the_agent_opens_in_the_standard_folder_when_the_mac_has_one() {
    let standard = StartAsked {
        project: None,
        ..asked()
    };
    let planned = plan_start(&view(), &standard).expect("the start is planned");
    assert_eq!(
        planned.kind.what(Some(&planned.preset_name)),
        "Abrir um agente Builder na pasta padrão do Mac"
    );
    let mut old = view();
    if let Some(settings) = old.settings.as_mut() {
        settings.default_folder = None;
    }
    assert_eq!(
        plan_start(&old, &standard).err().as_deref(),
        Some(not_offered())
    );
}

#[test]
fn only_what_the_mac_offered_is_asked() {
    let cases = [
        StartAsked {
            preset: "lead".to_owned(),
            ..asked()
        },
        StartAsked {
            project: Some("/Users/dev/code/side-project".to_owned()),
            ..asked()
        },
        StartAsked {
            project: Some("side-project".to_owned()),
            ..asked()
        },
    ];
    for case in cases {
        assert_eq!(
            plan_start(&view(), &case).err().as_deref(),
            Some(not_offered())
        );
    }
    let closed = MacView {
        starts: Vec::new(),
        ..view()
    };
    assert_eq!(
        plan_start(&closed, &asked()).err().as_deref(),
        Some(not_offered())
    );
    let unread = MacView {
        settings: None,
        ..view()
    };
    assert_eq!(
        plan_start(&unread, &asked()).err().as_deref(),
        Some(not_offered())
    );
}

#[test]
fn a_bad_name_or_message_is_said_in_words_without_the_message() {
    for name in ["-rf", ".hidden", "a b", "a/b", &"a".repeat(65)] {
        let case = StartAsked {
            name: Some(name.to_owned()),
            ..asked()
        };
        assert_eq!(
            plan_start(&view(), &case).err().as_deref(),
            Some(bad_name()),
            "{name}"
        );
    }
    let broken = StartAsked {
        message: Some("/rename segredo".to_owned()),
        ..asked()
    };
    let why = plan_start(&view(), &broken).err().expect("refused");
    assert!(!why.contains("segredo"));
    assert!(why.contains("não pode começar"));
}

#[test]
fn the_outcome_becomes_the_sheet_answer() {
    let done = answer_of(MoveOutcome::Done(
        r#"{"shortID":"abcd1234","name":"b-side-project-2","note":"O agente abriu."}"#.to_owned(),
    ));
    assert!(done.opened);
    assert_eq!(done.note, "O agente abriu.");
    let named = answer_of(MoveOutcome::Done(r#"{"name":"b1-x"}"#.to_owned()));
    assert_eq!(named.note, "O agente b1-x abriu no Mac.");
    assert_eq!(answer_of(MoveOutcome::Done("{}".to_owned())).note, opened());
    for (outcome, words) in [
        (MoveOutcome::NotOffered, no_start()),
        (MoveOutcome::Refused, refused()),
        (MoveOutcome::Expired, expired()),
        (MoveOutcome::Failed("O elo caiu.".to_owned()), "O elo caiu."),
        (MoveOutcome::NotTried, unknown_answer()),
        (MoveOutcome::Unread, unknown_answer()),
    ] {
        let answer = answer_of(outcome);
        assert!(!answer.opened);
        assert_eq!(answer.note, words);
    }
}

#[test]
fn a_debug_print_of_the_start_never_shows_the_message() {
    let planned = plan_start(&view(), &asked()).expect("the start is planned");
    let printed = format!("{:?}", planned.kind);
    assert!(!printed.contains("Confere"));
    assert!(printed.contains("‹18 caracteres›"));
    assert_eq!(
        planned.kind.what(None),
        "Abrir um agente em work/side-project no Mac"
    );
}

#[test]
fn a_message_is_planned_only_for_a_background_agent_the_mac_shows() {
    let there = "5af853de-38d0-483b-94c0-0f58eb87dc79".to_owned();
    let mut view = view();
    view.background.push(AgentLine {
        id: there.clone(),
        label: "b1".to_owned(),
        folder: String::new(),
        folder_name: "side-project".to_owned(),
        short_id: None,
        session_id: Some(there.clone()),
        shown: Shown::Working,
        in_terminal: false,
        can_resume: false,
        end_action: None,
        attach_command: None,
        resume_command: None,
        opens_terminal: false,
        goes_to_terminal: false,
        parked: None,
        running_since_ms: None,
        is_alive: false,
        role: None,
    });
    let planned = plan_message(&view, &there, "Confere o teste").unwrap();
    assert!(planned.offered(&["session.message".to_owned()]));
    assert_eq!(
        planned.what(Some("b1")),
        "Enviar uma mensagem pra b1 no Mac"
    );
    assert_eq!(
        plan_message(&view, "5af853de-38d0-483b-94c0-0f58eb87dc00", "oi"),
        Err(message_to_mac::not_there().to_owned())
    );
    for refused in ["/clear", "!ls", "-p", " \n"] {
        assert!(plan_message(&view, &there, refused).is_err());
    }
}
