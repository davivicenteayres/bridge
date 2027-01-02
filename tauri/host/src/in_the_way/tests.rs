use std::collections::BTreeMap;

use super::*;
use crate::crossing::ledger::{Code, CrossingId, Ledger, Stood, Stopped};
use crate::roster::tests::Folder;

const MAC: MachineId = MachineId::new([7; 32]);
const AGENT: &str = "7d86d518-b982-4015-a022-6f47f914e5a1";

fn paused(folder: &str, count: usize) -> Vec<Crossing> {
    let place = Folder::new();
    std::fs::create_dir(&place.0).unwrap();
    let ledger = Ledger::at(&place.0.join("crossings"), 100).unwrap();
    let ids: Vec<_> = (0..count)
        .map(|it| CrossingId::new(&format!("{it:032x}")).unwrap())
        .collect();
    for (at, id) in ids.iter().enumerate() {
        let stopped = Stopped {
            process: None,
            code: Code::AllSent,
            stood: Some(Stood {
                folder: folder.to_owned(),
                name: Some("docs".to_owned()),
                options: None,
            }),
        };
        let agent = format!("{}{at:02}", &AGENT[..34]);
        ledger.paused(id, MAC, &agent, stopped, 100).unwrap();
    }
    ledger.all_readable().unwrap()
}

fn said(folder: &str, count: usize, phase: Phase, is_one_unread: bool) -> Vec<String> {
    let left = paused(folder, count).into_iter();
    let way = InTheWay {
        is_one_going: false,
        left: left.map(|it| Crossing { phase, ..it }).collect(),
        is_one_unread,
    };
    let names = BTreeMap::from([(MAC, "Mac da Ana".to_owned())]);
    asks(&way, &names).unwrap().lines
}

#[test]
fn the_question_names_the_agent_the_computer_and_how_to_open_it_here() {
    let lines = said("/home/ana/loja", 1, Phase::Sent, false);
    assert_eq!(lines[0], "O agente docs está mudando para: Mac da Ana.");
    assert!(lines[1].contains("fica parado neste computador"));
    let opens = format!(
        "na pasta /home/ana/loja: claude --resume {}00",
        &AGENT[..34]
    );
    assert!(lines[1].ends_with(&opens), "{}", lines[1]);
    let lines = said("/home/ana/loja", 1, Phase::Paused, false);
    assert!(lines[1].contains("quando a Bridge abrir outra vez, com bridge-host join"));
    assert!(lines[1].ends_with(&opens) && !lines[1].contains("no outro"));
}

#[test]
fn one_the_other_was_not_told_of_is_not_said_to_stay_here() {
    for (phase, one, says) in [
        (Phase::Dead, "não chegou", linux_moves::stopped_there()),
        (
            Phase::Waking,
            "está chegando de",
            linux_moves::stopped_there(),
        ),
        (Phase::Arrived, "chegou a este", linux_moves::in_both()),
        (Phase::Back, "voltou para este", linux_moves::in_both()),
    ] {
        let lines = said("/loja", 1, phase, false);
        assert!(
            lines[0].starts_with(&format!("O agente docs {one}")),
            "{lines:?}"
        );
        assert!(lines[0].ends_with(": Mac da Ana."), "{lines:?}");
        assert_eq!(lines[1], format!("{says} {}", linux_moves::tells_it()));
    }
}

#[test]
fn a_folder_with_hidden_letters_is_not_shown_and_a_long_list_says_how_many() {
    for folder in ["/home/\u{1b}[2Jana".to_owned(), "/x".repeat(400)] {
        let lines = said(&folder, 1, Phase::Sent, false);
        assert!(lines[1].contains("na pasta do projeto: claude --resume"));
    }
    let lines = said("/loja", 15, Phase::Sent, true);
    assert_eq!(lines.len(), 2 * MOST_TOLD + 2);
    assert!(lines[2 * MOST_TOLD].contains("mais 3 agentes"));
    assert_eq!(lines.last().unwrap(), linux_moves::not_sure());
}

#[test]
fn with_nobody_halfway_or_one_still_going_there_is_no_question() {
    let way = InTheWay::default();
    assert_eq!(asks(&way, &BTreeMap::new()), None);
    let way = InTheWay {
        is_one_going: true,
        left: paused("/loja", 1),
        is_one_unread: true,
    };
    assert_eq!(asks(&way, &BTreeMap::new()), None);
}
