use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use super::{Kind, Session, SessionError, SessionList, SessionStart, Sessions, checks};
use crate::computer::Computer;
use crate::elo::message_problem;
use crate::models::ModelList;
use crate::presets::{MCP_CONFIG_PATH, Preset, PresetTools};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewSession {
    pub folder: String,
    pub name: String,
    pub message: String,
    pub options: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    NoFolder,
    BadMessage(String),
    ListUnread(String),
    NameTaken(String),
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoFolder => f.write_str("Escolha uma pasta."),
            Self::BadMessage(why) => f.write_str(why),
            Self::ListUnread(why) => write!(
                f,
                "Não consegui conferir os agentes que já rodam nesse computador, então não abri nada: {why}"
            ),
            Self::NameTaken(name) => write!(
                f,
                "Já existe um agente rodando com o nome {name} nesse computador. Escolha outro nome."
            ),
        }
    }
}

impl std::error::Error for Refusal {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PersonStep {
    TrustFolder,
    AcceptBypass,
}

pub fn suggest_name(shortcut: &str, taken: &[String]) -> String {
    let base = clean(shortcut);
    let used: Vec<String> = taken.iter().map(|name| name.to_lowercase()).collect();
    let mut number = 1;
    while used.contains(&format!("{base}-{number}").to_lowercase()) {
        number += 1;
    }
    format!("{base}-{number}")
}

fn clean(text: &str) -> String {
    let kept: String = text
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || "._-".contains(character) {
                character
            } else {
                '-'
            }
        })
        .collect();
    let short: String = kept
        .trim_start_matches(|character: char| !character.is_ascii_alphanumeric())
        .chars()
        .take(48)
        .collect();
    if short.is_empty() {
        "agente".to_owned()
    } else {
        short
    }
}

pub fn live_names(sessions: &[Session]) -> Vec<String> {
    sessions
        .iter()
        .filter(|session| session.kind == Kind::Background && session.is_alive())
        .filter_map(|session| session.name.clone())
        .collect()
}

pub fn used_names(sessions: &[Session]) -> Vec<String> {
    sessions
        .iter()
        .filter(|session| {
            session.kind == Kind::Background && (session.is_alive() || session.is_asleep())
        })
        .filter_map(|session| session.name.clone())
        .collect()
}

pub fn request(new: &NewSession, list: &SessionList) -> Result<SessionStart, Refusal> {
    let folder = new.folder.trim_matches([' ', '\t']);
    let name = new.name.trim_matches([' ', '\t']);
    if folder.is_empty() {
        return Err(Refusal::NoFolder);
    }
    let blank = new.message.trim().is_empty();
    if !blank && let Some(problem) = message_problem(&new.message) {
        return Err(Refusal::BadMessage(problem));
    }
    if let Some(problem) = &list.problem {
        return Err(Refusal::ListUnread(problem.clone()));
    }
    let taken = live_names(&list.sessions)
        .iter()
        .any(|live| live.to_lowercase() == name.to_lowercase());
    if taken {
        return Err(Refusal::NameTaken(name.to_owned()));
    }
    Ok(SessionStart {
        name: name.to_owned(),
        folder: folder.to_owned(),
        prompt: (!blank).then(|| new.message.clone()),
        options: new.options.clone(),
    })
}

pub fn options(preset: &Preset, mcp_config: Option<&str>, models: &ModelList) -> Vec<String> {
    match mcp_config {
        Some(path) => preset.claude_args(models, path, &[]),
        None if preset.tools == PresetTools::Lean => preset
            .claude_args(models, MCP_CONFIG_PATH, &[])
            .into_iter()
            .filter(|word| word != "--mcp-config" && word != MCP_CONFIG_PATH)
            .collect(),
        None => preset.claude_args(models, MCP_CONFIG_PATH, &[]),
    }
}

const POWERSHELL_SINGLE_QUOTES: [char; 5] = ['\'', '\u{2018}', '\u{2019}', '\u{201A}', '\u{201B}'];

pub fn powershell_command(step: PersonStep, folder: &str) -> Option<String> {
    let folder = folder.trim_matches([' ', '\t']);
    if checks::folder_problem(Computer::Windows, folder).is_some() {
        return None;
    }
    let mut quoted = String::from("'");
    for character in folder.chars() {
        quoted.push(character);
        if POWERSHELL_SINGLE_QUOTES.contains(&character) {
            quoted.push(character);
        }
    }
    quoted.push('\'');
    let claude: Vec<&str> = std::iter::once("claude")
        .chain(step.claude_arguments().iter().copied())
        .collect();
    Some(format!(
        "Set-Location -LiteralPath {quoted}; {}",
        claude.join(" ")
    ))
}

pub fn person_step(error: &SessionError) -> Option<PersonStep> {
    if needs_bypass_accept(error) {
        return Some(PersonStep::AcceptBypass);
    }
    needs_trust(error).then_some(PersonStep::TrustFolder)
}

fn failure_says(error: &SessionError, words: &str) -> bool {
    matches!(error, SessionError::Failed(why) if why.to_lowercase().contains(&words.to_lowercase()))
}

pub fn needs_trust(error: &SessionError) -> bool {
    !is_home_folder(error) && failure_says(error, "not trusted")
}

pub fn is_home_folder(error: &SessionError) -> bool {
    failure_says(error, "home directory")
}

pub fn needs_bypass_accept(error: &SessionError) -> bool {
    failure_says(error, "disclaimer")
        && (failure_says(error, "bypassPermissions") || failure_says(error, "skip-permissions"))
}

pub fn home_folder_text(computer: Computer) -> String {
    format!(
        "O Claude Code não guarda confiança pra pasta pessoal do {}, então não abre agente em segundo plano nela. Escolha a pasta de um projeto.",
        computer.name()
    )
}

pub fn explain(error: &SessionError, computer: Computer) -> String {
    if is_home_folder(error) {
        home_folder_text(computer)
    } else {
        error.to_string()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenRequest {
    pub preset_id: String,
    pub standard: bool,
    pub folder: String,
    pub name: String,
    pub message: String,
    pub accepting: Vec<PersonStep>,
}

pub struct OpenAsk<'a> {
    pub preset: &'a Preset,
    pub models: &'a ModelList,
    pub mcp_config: Option<&'a str>,
    pub folder: &'a str,
    pub name: &'a str,
    pub message: &'a str,
    pub accepts: HashSet<PersonStep>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "outcome", rename_all = "camelCase")]
pub enum OpenOutcome {
    Started {
        name: String,
        note: Option<String>,
        #[serde(skip)]
        short_id: String,
    },
    NeedsPerson {
        step: PersonStep,
        tried: bool,
        command: Option<String>,
    },
    Refused {
        why: String,
        #[serde(skip)]
        may_have_opened: bool,
    },
}

impl OpenOutcome {
    pub const fn refused(why: String) -> Self {
        Self::Refused {
            why,
            may_have_opened: false,
        }
    }
}

pub async fn suggested_name(sessions: &Sessions, shortcut: &str) -> String {
    suggest_name(shortcut, &used_names(&sessions.list().await.sessions))
}

pub async fn open(sessions: &Sessions, ask: OpenAsk<'_>) -> OpenOutcome {
    if let Some(why) = ask.models.problem(&ask.preset.model) {
        return OpenOutcome::refused(why);
    }
    let listed = sessions.list().await;
    let folder = ask.folder.trim_matches([' ', '\t']);
    let typed = ask.name.trim_matches([' ', '\t']);
    let name = if typed.is_empty() {
        suggest_name(&ask.preset.shortcut, &used_names(&listed.sessions))
    } else {
        typed.to_owned()
    };
    let new = NewSession {
        folder: folder.to_owned(),
        name,
        message: ask.message.trim().to_owned(),
        options: options(ask.preset, ask.mcp_config, ask.models),
    };
    let start = match request(&new, &listed) {
        Ok(start) => start,
        Err(refusal) => {
            return OpenOutcome::refused(refusal.to_string());
        }
    };
    let computer = sessions.computer();
    let tried = ask.accepts.clone();
    match sessions.accepting(ask.accepts).start(&start).await {
        Ok(started) => OpenOutcome::Started {
            name: started.name.unwrap_or_else(|| started.short_id.clone()),
            short_id: started.short_id,
            note: started.without_reading,
        },
        Err(error) => match person_step(&error) {
            Some(step) => OpenOutcome::NeedsPerson {
                step,
                tried: tried.contains(&step),
                command: (computer == Computer::Windows)
                    .then(|| powershell_command(step, &start.folder))
                    .flatten(),
            },
            None => OpenOutcome::Refused {
                why: explain(&error, computer),
                may_have_opened: matches!(error, SessionError::MayHaveOpened(_)),
            },
        },
    }
}
