use crate::command::CommandResult;
use crate::computer::Computer;
use crate::log::{self, Area, Level};
use crate::presets::READ_HOOK;

use super::{Lifetime, Sessions};

type Version = (u64, u64, u64);

const OLDEST: Version = (2, 1, 295);

fn hook() -> String {
    format!(",\"hooks\":{READ_HOOK}")
}

fn asks(arguments: &[String]) -> bool {
    arguments
        .windows(2)
        .any(|pair| pair[0] == "--settings" && pair[1].contains(&hook()))
}

fn without(arguments: &[String]) -> Vec<String> {
    let mut kept = arguments.to_vec();
    for at in 1..kept.len() {
        if kept[at - 1] == "--settings" {
            kept[at] = kept[at].replace(&hook(), "");
        }
    }
    kept
}

fn version_in(output: &str) -> Option<Version> {
    let mut parts = output.split_whitespace().next()?.split('.');
    let mut next = || parts.next()?.parse().ok();
    let version = (next()?, next()?, next()?);
    parts.next().is_none().then_some(version)
}

fn problem(version: Option<Version>, computer: Computer) -> Option<String> {
    let name = computer.name();
    let Some(version) = version else {
        return Some(format!(
            "Não deu pra saber a versão do Claude Code do {name}, então ele abriu sem poder consultar arquivos fora da pasta."
        ));
    };
    let says = |(major, minor, patch): Version| format!("{major}.{minor}.{patch}");
    (version < OLDEST).then(|| {
        format!(
            "Ele abriu sem poder consultar arquivos fora da pasta: isso pede o Claude Code {} ou mais novo, e o do {name} é o {}.",
            says(OLDEST),
            says(version)
        )
    })
}

impl Sessions {
    /// The hook of "Pode consultar arquivos fora da pasta" only goes to a Claude Code that knows
    /// its `if`: one that ignored that field would open every file of the computer.
    pub(super) async fn reading_checked(
        &self,
        arguments: &[String],
    ) -> (Vec<String>, Option<String>) {
        if !asks(arguments) {
            return (arguments.to_vec(), None);
        }
        let result: CommandResult = self
            .claude(
                &["--version"],
                None,
                self.config.list_timeout,
                Lifetime::WithBridge,
            )
            .await;
        let version = result
            .succeeded()
            .then(|| version_in(&result.stdout))
            .flatten();
        let Some(why) = problem(version, self.computer()) else {
            return (arguments.to_vec(), None);
        };
        log::write(Level::Error, Area::Sessoes, &why);
        (without(arguments), Some(why))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::claude::ClaudeHost;
    use crate::fake::FakeRunner;
    use crate::models::ModelList;
    use crate::presets::Preset;
    use crate::sessions::{SessionResume, SessionStart, StartedSession, options};

    const ID: &str = "7c5dcf5d-38d0-483b-94c0-0f58eb87dc79";
    const FOLDER: &str = "C:\\Users\\dev\\code\\a";

    fn reader(reads: bool) -> Vec<String> {
        let mut preset = Preset::blank("docs", "Docs");
        preset.read_outside = reads;
        options(&preset, None, &ModelList::in_code())
    }

    fn sessions(version: CommandResult) -> (Sessions, Arc<FakeRunner>) {
        let runner = Arc::new(FakeRunner::new(move |call| {
            let has = |word: &str| call.arguments.iter().any(|argument| argument == word);
            if has("--version") {
                version.clone()
            } else if has("--resume") {
                CommandResult::success("backgrounded · 7c5dcf5d · b1\n")
            } else if has("--bg") {
                CommandResult::success("backgrounded · 9f8e7d6c · b1\n")
            } else {
                CommandResult::success("[]")
            }
        }));
        let host = ClaudeHost::new(Computer::Windows, Some("C:\\bin\\claude.exe".to_owned()))
            .with_folder_check(|_| true);
        (Sessions::new(host, runner.clone()), runner)
    }

    fn opened(runner: &FakeRunner) -> Vec<String> {
        let calls = runner.calls();
        let call = calls
            .iter()
            .find(|call| call.arguments.iter().any(|argument| argument == "--bg"));
        call.unwrap().arguments.clone()
    }

    fn asked_the_version(runner: &FakeRunner) -> bool {
        runner
            .calls()
            .iter()
            .any(|call| call.arguments == ["--version"])
    }

    async fn start(sessions: &Sessions, reads: bool) -> StartedSession {
        let request = SessionStart {
            name: "b1".to_owned(),
            folder: FOLDER.to_owned(),
            prompt: None,
            options: reader(reads),
        };
        sessions.start(&request).await.unwrap()
    }

    #[tokio::test]
    async fn a_claude_code_that_knows_the_hook_gets_it() {
        for says in ["2.1.295 (Claude Code)", "2.1.358 (Claude Code)\n", "3.0.0"] {
            let (sessions, runner) = sessions(CommandResult::success(says));
            assert_eq!(start(&sessions, true).await.without_reading, None, "{says}");
            assert!(asks(&opened(&runner)), "{says}");
        }
    }

    #[tokio::test]
    async fn an_old_or_unknown_one_opens_without_it_and_says_why() {
        for (answer, why) in [
            (
                CommandResult::success("2.1.294 (Claude Code)"),
                "e o do Windows é o 2.1.294",
            ),
            (
                CommandResult::success("1.9.999"),
                "e o do Windows é o 1.9.999",
            ),
            (
                CommandResult::success("Claude Code"),
                "Não deu pra saber a versão",
            ),
            (CommandResult::success(""), "Não deu pra saber a versão"),
            (
                CommandResult::failure(1, "2.1.358"),
                "Não deu pra saber a versão",
            ),
        ] {
            let (sessions, runner) = sessions(answer);
            let said = start(&sessions, true).await.without_reading.unwrap();
            assert!(said.contains(why), "{said}");
            let mut want = vec!["--bg".to_owned(), "--name".to_owned(), "b1".to_owned()];
            want.extend(reader(false));
            assert_eq!(opened(&runner), want);
        }
    }

    #[tokio::test]
    async fn a_resumed_agent_passes_the_same_check() {
        for (says, keeps) in [("2.1.358", true), ("2.1.200", false)] {
            let (sessions, runner) = sessions(CommandResult::success(says));
            let request = SessionResume {
                session_id: ID.to_owned(),
                folder: Some(FOLDER.to_owned()),
                message: "oi".to_owned(),
                options: reader(true),
                name: None,
            };
            sessions.resume(&request).await.ok();
            assert_eq!(asks(&opened(&runner)), keeps, "{says}");
        }
    }

    #[tokio::test]
    async fn with_the_option_off_nobody_asks_the_version() {
        let (sessions, runner) = sessions(CommandResult::success("2.1.200"));
        assert_eq!(start(&sessions, false).await.without_reading, None);
        assert!(!asked_the_version(&runner));
    }

    #[test]
    fn only_a_whole_version_counts() {
        assert_eq!(version_in("2.1.358 (Claude Code)"), Some((2, 1, 358)));
        for odd in ["", "2.1", "2.1.3.4", "v2.1.358", "2.1.x", "2..358"] {
            assert_eq!(version_in(odd), None, "{odd}");
        }
    }
}
