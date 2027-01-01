use std::fs;
use std::os::unix::fs::PermissionsExt;

use bridge_core::{CommandResult, Computer, FakeRunner};
use tokio::time::timeout;

use super::*;
use crate::door::Door;
use crate::door::tests::{Fake as People, READY};
use crate::roster::tests::Folder;
use crate::terminal::tests::Paper;

struct Machine(Option<&'static str>, Option<&'static str>);

impl System for Machine {
    fn run(&self, program: &str, _: &[&str]) -> Option<String> {
        let said = if program == "loginctl" {
            self.0
        } else {
            self.1
        };
        said.map(str::to_owned)
    }
}

fn claude(is_found: bool) -> ClaudeHost {
    ClaudeHost::new(Computer::Mac, is_found.then(|| "/bin/claude".to_owned()))
}

async fn seen(is_found: bool, exit_code: i32, folder: &Folder) -> (Ready, usize) {
    let runner = FakeRunner::new(move |_| CommandResult {
        stdout: r#"{"email":"someone@example.com"}"#.to_owned(),
        ..CommandResult::failure(exit_code, "")
    });
    let ready = look(&claude(is_found), &runner, &folder.0).await;
    for call in runner.calls() {
        assert!(
            call.arguments
                .ends_with(&["auth".to_owned(), "status".to_owned()])
        );
    }
    (ready, runner.calls().len())
}

#[tokio::test]
async fn only_the_exit_code_says_whether_claude_is_in_its_account() {
    let folder = Folder::new();
    for (code, account) in [
        (0, Known::Yes),
        (1, Known::No),
        (126, Known::NotSeen),
        (127, Known::NotSeen),
    ] {
        let (ready, _) = seen(true, code, &folder).await;
        assert_eq!((ready.claude, ready.account), (Known::Yes, account));
    }
    let (ready, asked) = seen(false, 0, &folder).await;
    assert_eq!((ready.claude, ready.account), (Known::No, Known::NotSeen));
    assert_eq!(asked, 0);
}

#[tokio::test]
async fn what_it_cannot_read_is_never_said_to_be_done() {
    let folder = Folder::new();
    fs::create_dir_all(&folder.0).unwrap();
    let (ready, _) = seen(true, 0, &folder).await;
    assert_eq!((ready.presets, ready.answers), (Known::No, Known::No));
    for file in ["presets.json", "settings.json"] {
        fs::write(folder.0.join(file), "{").unwrap();
    }
    let (ready, _) = seen(true, 0, &folder).await;
    let not_seen = (Known::NotSeen, Known::NotSeen);
    assert_eq!((ready.presets, ready.answers), not_seen);
}

async fn shown(machine: Machine, is_open: bool, is_joined: bool) -> (bool, String) {
    shown_with(machine, is_open, is_joined, None, false).await
}

async fn shown_with(
    machine: Machine,
    is_open: bool,
    is_joined: bool,
    refused: Option<&str>,
    is_halfway: bool,
) -> (bool, String) {
    let folder = Folder::new();
    fs::create_dir_all(&folder.0).unwrap();
    fs::set_permissions(&folder.0, fs::Permissions::from_mode(0o700)).unwrap();
    let services = folder.0.join("services");
    let installs = Machine(Some("yes"), Some("enabled"));
    service::install(&installs, &services, Path::new("/bin/bridge-host")).unwrap();
    let (place, paper) = (folder.0.join("door"), Paper::that_types(&[]));
    let around = Around {
        system: &machine,
        services: Some(&services),
        user: 1000,
        is_joined,
        is_halfway,
        never_opens: &|| refused.map(str::to_owned),
    };
    let door = is_open.then(|| Door::open(&place).unwrap());
    let people = People::default();
    let serves = async {
        match &door {
            Some(door) => door.keep(&people).await,
            None => std::future::pending().await,
        }
    };
    let both = async {
        tokio::select! {
            () = serves => unreachable!(),
            is_ready = status(&place, around, &paper) => is_ready,
        }
    };
    let is_ready = timeout(Duration::from_secs(20), both).await.unwrap();
    let said = paper.said.borrow().join("\n");
    (is_ready, said)
}

#[tokio::test]
async fn each_line_is_done_or_says_how_and_the_service_is_the_one_that_answers() {
    let (is_ready, said) = shown(Machine(Some("no"), Some("enabled")), true, true).await;
    assert!(!is_ready);
    let marks: String = said
        .lines()
        .skip(1)
        .filter_map(|line| line.trim().chars().next())
        .collect();
    assert_eq!(marks, "✓✓✗✓✗✓?", "{said}");
    assert_eq!((READY.account, READY.answers), (Known::No, Known::NotSeen));
    assert!(said.contains("sudo loginctl enable-linger"));
    assert!(said.contains("? Não consegui ver se a Bridge responde aos avisos"));
}

#[tokio::test(start_paused = true)]
async fn a_bridge_that_is_closed_leaves_its_lines_not_seen() {
    let (is_ready, said) = shown(Machine(None, None), false, true).await;
    assert!(!is_ready && said.contains("✗ A Bridge não está aberta. Rode: bridge-host install"));
    assert!(!said.contains('✓'), "{said}");
    assert_eq!(said.matches("? Não consegui ver").count(), 6, "{said}");
    let (_, said) = shown(Machine(Some("yes"), None), false, false).await;
    assert_eq!(said, linux_status::not_joined());
}

#[tokio::test(start_paused = true)]
async fn a_list_that_is_refused_gives_its_reason_and_never_sends_to_install() {
    let machine = || Machine(Some("yes"), Some("enabled"));
    let (is_ready, said) = shown_with(machine(), false, true, Some("a razão"), false).await;
    assert_eq!((is_ready, said.as_str()), (false, "a razão"));
    let (_, said) = shown_with(machine(), false, false, Some("a razão"), false).await;
    assert_eq!(said, linux_status::not_joined());
}

#[tokio::test]
async fn a_bridge_that_answers_is_never_asked_why_it_does_not_open() {
    let machine = Machine(Some("yes"), Some("enabled"));
    let (_, said) = shown_with(machine, true, true, Some("a razão"), false).await;
    assert!(said.contains("✓ A Bridge está aberta") && !said.contains("a razão"));
}

#[tokio::test]
async fn an_install_cut_halfway_is_told_with_the_way_to_end_it() {
    for is_open in [false, true] {
        let machine = Machine(Some("yes"), Some("enabled"));
        let (is_ready, said) = shown_with(machine, is_open, true, None, true).await;
        assert!(!is_ready);
        assert_eq!(said.trim_end(), linux_status::halfway());
    }
}
