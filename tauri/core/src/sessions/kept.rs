use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::Value;

use super::fresh::FIRST_NEED;
use crate::presets::{PresetTools, READ_HOOK};

const ALONE: [&str; 2] = ["--dangerously-skip-permissions", "--strict-mcp-config"];
const LONGEST_WORD: usize = 80;

#[derive(Deserialize)]
struct Job {
    #[serde(rename = "respawnFlags")]
    flags: Option<Vec<String>>,
    #[serde(flatten)]
    rest: serde_json::Map<String, Value>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Left {
    Going,
    Asking,
    New,
    Unsure,
}

#[derive(Deserialize)]
pub(super) struct LastMoment {
    state: Option<String>,
    tempo: Option<String>,
    needs: Option<String>,
    detail: Option<String>,
}

impl LastMoment {
    pub(super) fn read(home: &Path, short_id: &str) -> Option<Self> {
        let text = std::fs::read(state_of(home, short_id)).ok()?;
        serde_json::from_slice(&text).ok()
    }

    pub(super) fn left(&self) -> Left {
        let needs = self.needs.as_deref().map(str::trim).unwrap_or_default();
        match self.tempo.as_deref() {
            _ if needs == FIRST_NEED => Left::New,
            Some("blocked") => Left::Asking,
            _ if !needs.is_empty() => Left::Asking,
            Some("active" | "idle") if self.state.as_deref() == Some("working") => Left::Going,
            _ => Left::Unsure,
        }
    }

    pub(super) fn was_marked_after(&self, before: &Self) -> bool {
        let is_marked = self.state.as_deref() == Some("failed");
        is_marked && self.detail.is_some() && self.detail == before.detail
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub(super) struct Touched {
    #[serde(rename = "updatedAt")]
    at: String,
    state: String,
}

impl Touched {
    pub(super) fn fell_since(&self, before: Option<&Self>) -> bool {
        let is_coming = matches!(self.state.as_str(), "starting" | "running");
        !is_coming && before.is_some_and(|before| before.at != self.at)
    }
}

pub(super) fn touched(home: &Path, short_id: &str) -> Option<Touched> {
    let text = std::fs::read(state_of(home, short_id)).ok()?;
    serde_json::from_slice(&text).ok()
}

pub(super) fn read(
    home: &Path,
    short_id: &str,
    cwd: &str,
    instructions: &[String],
) -> Option<Vec<String>> {
    let text = std::fs::read(state_of(home, short_id)).ok()?;
    let job: Job = serde_json::from_slice(&text).ok()?;
    if in_claude_worktree(cwd) || has_worktree(&job) {
        return None;
    }
    known(&job.flags?, instructions)
}

pub(super) fn works_in_a_worktree(home: Option<&Path>, short_id: &str, cwd: &str) -> bool {
    if in_claude_worktree(cwd) {
        return true;
    }
    let Some(home) = home else { return false };
    match std::fs::read(state_of(home, short_id)) {
        Ok(text) => serde_json::from_slice::<Job>(&text).map_or(true, |job| has_worktree(&job)),
        Err(error) => error.kind() != std::io::ErrorKind::NotFound,
    }
}

fn state_of(home: &Path, short_id: &str) -> PathBuf {
    let jobs = home.join(".claude").join("jobs");
    jobs.join(short_id).join("state.json")
}

fn has_worktree(job: &Job) -> bool {
    let mut rest = job.rest.iter();
    rest.any(|(key, value)| key.to_lowercase().contains("worktree") && !value.is_null())
}

fn in_claude_worktree(cwd: &str) -> bool {
    cwd.replace('\\', "/").contains("/.claude/worktrees/")
}

fn known(flags: &[String], instructions: &[String]) -> Option<Vec<String>> {
    let mut kept = Vec::new();
    let mut words = flags.iter();
    while let Some(flag) = words.next() {
        if ALONE.contains(&flag.as_str()) {
            kept.push(flag.clone());
            continue;
        }
        let value = words.next()?;
        let is_known = match flag.as_str() {
            "--name" => continue,
            "--model" | "--effort" | "--permission-mode" => is_word(value),
            "--tools" => *value == PresetTools::LEAN_LIST.join(","),
            "--mcp-config" => is_bridge_mcp(value),
            "--settings" => is_bridge_settings(value),
            "--append-system-prompt" => instructions.iter().any(|known| known.trim() == value),
            _ => false,
        };
        if !is_known {
            return None;
        }
        kept.extend([flag.clone(), value.clone()]);
    }
    Some(kept)
}

fn is_bridge_mcp(value: &str) -> bool {
    value.replace('\\', "/").ends_with("/.claude/ccd-mcp.json") && !value.contains(['{', '"', '\n'])
}

fn is_word(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= LONGEST_WORD
        && !value.starts_with('-')
        && value
            .chars()
            .all(|letter| letter.is_ascii_alphanumeric() || "._-[]:/@".contains(letter))
}

fn is_bridge_settings(text: &str) -> bool {
    let Ok(Value::Object(settings)) = serde_json::from_str::<Value>(text) else {
        return false;
    };
    settings.iter().all(|(key, value)| match key.as_str() {
        "autoCompactWindow" => value.is_u64(),
        "modelSettings" => value.as_object().is_some_and(|models| {
            models.iter().all(|(model, inside)| {
                is_word(model)
                    && inside.as_object().is_some_and(|inside| {
                        inside
                            .iter()
                            .all(|(key, value)| key == "autoCompactWindow" && value.is_u64())
                    })
            })
        }),
        "hooks" => serde_json::from_str::<Value>(READ_HOOK).is_ok_and(|hook| hook == *value),
        _ => false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const MCP: &str = r"C:\Users\dev\.claude\ccd-mcp.json";

    fn words(flags: &[&str]) -> Vec<String> {
        flags.iter().map(|flag| (*flag).to_owned()).collect()
    }

    fn kept(flags: &[&str]) -> Option<Vec<String>> {
        known(&words(flags), &["Fala curto.".to_owned()])
    }

    #[test]
    fn what_the_bridge_opens_with_comes_back_whole_and_without_the_name() {
        let lean = PresetTools::LEAN_LIST.join(",");
        let settings = r#"{"autoCompactWindow":200000,"modelSettings":{"haiku":{"autoCompactWindow":200000}}}"#;
        let flags = [
            "--name",
            "b1",
            "--tools",
            &lean,
            "--mcp-config",
            MCP,
            "--strict-mcp-config",
            "--settings",
            settings,
            "--effort",
            "low",
            "--append-system-prompt",
            "Fala curto.",
            "--dangerously-skip-permissions",
            "--model",
            "claude-opus-5-6[1m]",
        ];
        assert_eq!(kept(&flags), Some(words(&flags[2..])));
        assert_eq!(kept(&["--name", "b1"]), Some(Vec::new()));
    }

    #[test]
    fn an_option_outside_the_list_keeps_the_agent_where_it_is() {
        for flags in [
            &["--add-dir", "/x"][..],
            &["--worktree", "x"],
            &["--mcp-config", r#"{"token":"x"}"#],
            &["--append-system-prompt", "kiwi join mc2-x"],
            &["--settings", r#"{"env":{"TOKEN":"x"}}"#],
            &["--settings", r#"{"hooks":{}}"#],
            &["--model", "opus; x"],
            &["--model"],
        ] {
            assert_eq!(kept(flags), None, "{flags:?}");
        }
    }

    #[test]
    fn whoever_works_in_a_worktree_of_the_claude_has_nothing_to_leave_with() {
        assert!(in_claude_worktree(r"C:\code\app\.claude\worktrees\b1"));
        assert!(in_claude_worktree(
            "/Users/dev/app/.claude/worktrees/b1/src"
        ));
        assert!(!in_claude_worktree("/Users/dev/app-b1"));
    }

    #[test]
    fn a_state_the_claude_no_longer_writes_like_this_is_never_read_as_no_options() {
        let home = std::env::temp_dir().join(format!("bridge-kept-{}", std::process::id()));
        let job = home.join(".claude").join("jobs").join("4c86d518");
        let read = || super::read(&home, "4c86d518", "/Users/dev/app", &[]);
        assert_eq!(read(), None);
        std::fs::create_dir_all(&job).unwrap();
        for text in [
            "",
            "{",
            "[]",
            "{}",
            r#"{"respawnFlags":null}"#,
            r#"{"respawnFlags":"--model haiku"}"#,
            r#"{"respawnFlags":[1]}"#,
            r#"{"respawnFlags":[],"worktreePath":"/x"}"#,
        ] {
            std::fs::write(job.join("state.json"), text).unwrap();
            assert_eq!(read(), None, "{text}");
        }
        std::fs::write(job.join("state.json"), r#"{"respawnFlags":[]}"#).unwrap();
        assert_eq!(read(), Some(Vec::new()));
        std::fs::remove_dir_all(home).unwrap();
    }
}
