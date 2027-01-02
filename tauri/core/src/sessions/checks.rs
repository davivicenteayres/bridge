use std::collections::BTreeSet;
use std::sync::{Mutex, PoisonError};

use serde::Deserialize;
use serde_json::Value;

use super::fresh;
use super::{Kind, Session, StartedSession, State, Status, Up};
use crate::computer::Computer;
use crate::log::{self, Area, Level};
use crate::words::opening::session_errors;

static TOLD: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

pub const MAX_PROMPT: usize = 4000;
pub const MAX_OPTION: usize = 4000;
pub const FORBIDDEN_OPTIONS: [&str; 11] = [
    "--bg",
    "--background",
    "-p",
    "--print",
    "--resume",
    "-r",
    "--continue",
    "-c",
    "--fork-session",
    "--name",
    "-n",
];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawSession {
    id: Option<String>,
    session_id: Option<String>,
    name: Option<String>,
    cwd: String,
    kind: String,
    state: Option<String>,
    pid: Option<i64>,
    status: Option<String>,
    waiting_for: Option<String>,
    started_at: Option<f64>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Lenient {
    Good(Box<RawSession>),
    Broken(Value),
}

pub(super) fn left_out(entry: &Value) -> String {
    let missing: Vec<&str> = ["cwd", "kind"]
        .into_iter()
        .filter(|field| !entry[*field].is_string())
        .collect();
    if missing.is_empty() {
        "a lista do Claude Code traz um agente que não sei ler, e ele fica de fora".to_owned()
    } else {
        format!(
            "a lista do Claude Code traz um agente sem {}, e ele fica de fora",
            missing.join(" nem ")
        )
    }
}

fn tell_once(line: &str) {
    let mut told = TOLD.lock().unwrap_or_else(PoisonError::into_inner);
    if told.insert(line.to_owned()) {
        log::write(Level::Error, Area::Sessoes, line);
    }
}

pub fn parse_list(output: &str) -> Option<Vec<Session>> {
    let start = output
        .split('\n')
        .scan(0, |offset, line| {
            let at = *offset;
            *offset += line.len() + 1;
            Some((at, line))
        })
        .find(|(_, line)| line.trim_start_matches([' ', '\t']).starts_with('['))
        .map(|(at, _)| at)?;
    let entries: Vec<Lenient> = serde_json::from_str(output.get(start..)?).ok()?;
    Some(
        entries
            .into_iter()
            .filter_map(|entry| match entry {
                Lenient::Good(raw) => Some(raw),
                Lenient::Broken(entry) => {
                    tell_once(&left_out(&entry));
                    None
                }
            })
            .map(|raw| Session {
                short_id: raw.id,
                session_id: raw.session_id,
                name: raw.name,
                cwd: raw.cwd,
                kind: Kind::from(raw.kind.as_str()),
                state: raw.state.as_deref().map(State::from),
                pid: raw.pid,
                status: raw.status.as_deref().map(Status::from),
                waiting_for: raw.waiting_for,
                started_at_ms: raw.started_at,
            })
            .collect(),
    )
}

pub fn parse_started(output: &str) -> Option<StartedSession> {
    let mut started: Option<StartedSession> = None;
    let mut notes: Vec<String> = Vec::new();
    for line in output.lines() {
        let text = line.trim();
        if text
            .get(..5)
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case("note:"))
        {
            notes.push(text.get(5..).unwrap_or_default().trim().to_owned());
            continue;
        }
        let parts: Vec<&str> = text
            .split('·')
            .map(|part| fresh::without_the_need(part.trim()))
            .collect();
        if started.is_some() {
            continue;
        }
        if let [first, id, rest @ ..] = parts.as_slice()
            && *first == "backgrounded"
            && is_valid_short_id(id)
        {
            let name = rest.first().filter(|name| !name.is_empty());
            started = Some(StartedSession {
                short_id: (*id).to_owned(),
                session_id: None,
                name: name.map(|name| (*name).to_owned()),
                note: None,
                copy: false,
                without_reading: None,
                seen: Up::Running,
            });
        }
    }
    if !notes.is_empty()
        && let Some(started) = started.as_mut()
    {
        started.note = Some(notes.join(" "));
    }
    started
}

pub fn first_line(text: &str) -> Option<&str> {
    text.lines().map(str::trim).find(|line| !line.is_empty())
}

pub fn name_problem(name: &str) -> Option<String> {
    (!is_valid_short_id(name)).then(|| session_errors::invalid_name().to_owned())
}

pub fn kept_name_problem(name: &str) -> Option<String> {
    let bad = name.trim().is_empty()
        || name.chars().count() > 200
        || name.starts_with('-')
        || has_control(name, &[]);
    bad.then(|| session_errors::invalid_kept_name().to_owned())
}

pub fn folder_problem(computer: Computer, folder: &str) -> Option<String> {
    let bad = Some(session_errors::invalid_folder(folder));
    if folder.is_empty() || folder.chars().count() > 1024 || has_control(folder, &[]) {
        return bad;
    }
    let fine = match computer {
        Computer::Mac => folder.starts_with('/') && !folder.split('/').any(|part| part == ".."),
        Computer::Windows => {
            let mut characters = folder.chars();
            let drive = characters.next().is_some_and(|c| c.is_ascii_alphabetic());
            let colon = characters.next() == Some(':');
            let slash = matches!(characters.next(), Some('\\' | '/'));
            drive
                && colon
                && slash
                && !folder.contains('"')
                && !folder.split(['\\', '/']).any(|part| part == "..")
        }
    };
    if fine { None } else { bad }
}

pub fn prompt_problem(prompt: &str) -> Option<String> {
    if prompt.trim().is_empty() {
        return Some(session_errors::empty_prompt().to_owned());
    }
    if prompt.chars().count() > MAX_PROMPT {
        return Some(session_errors::long_prompt(&MAX_PROMPT.to_string()));
    }
    if prompt.starts_with('-') {
        return Some(session_errors::dash_prompt().to_owned());
    }
    if has_control(prompt, &['\n', '\t']) {
        return Some(session_errors::control_prompt().to_owned());
    }
    None
}

pub fn options_problem(options: &[String]) -> Option<String> {
    for option in options {
        let forbidden = FORBIDDEN_OPTIONS.iter().any(|word| {
            option == word
                || option
                    .strip_prefix(word)
                    .is_some_and(|rest| rest.starts_with('='))
        });
        if forbidden {
            return Some(session_errors::own_option(option));
        }
        if option.chars().count() > MAX_OPTION || has_control(option, &['\n', '\t']) {
            return Some(session_errors::bad_option().to_owned());
        }
    }
    None
}

pub fn has_control(text: &str, allowed: &[char]) -> bool {
    text.chars()
        .any(|character| character.is_control() && !allowed.contains(&character))
}

pub fn is_valid_short_id(id: &str) -> bool {
    id.chars()
        .next()
        .is_some_and(|first| first.is_ascii_alphanumeric())
        && id.chars().count() <= 64
        && id
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || "._-".contains(character))
}

pub fn is_valid_session_id(id: &str) -> bool {
    !id.is_empty()
        && id.chars().count() <= 64
        && !id.starts_with('-')
        && id
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '-')
}
