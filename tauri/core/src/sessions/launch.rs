use super::{Kind, Session, SessionError, SessionList, SessionStart};
use crate::computer::Computer;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewSession {
    pub folder: String,
    pub name: String,
    pub invite: String,
    pub options: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    NoFolder,
    NoInvite,
    ListUnread(String),
    NameTaken(String),
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoFolder => f.write_str("Escolha a pasta do projeto."),
            Self::NoInvite => {
                f.write_str("Cole o convite do canal: ele é a primeira coisa que a sessão lê.")
            }
            Self::ListUnread(why) => write!(
                f,
                "Não consegui conferir as sessões que já rodam nesse computador, então não abri nada: {why}"
            ),
            Self::NameTaken(name) => write!(
                f,
                "Já existe uma sessão rodando com o nome {name} nesse computador. Escolha outro nome."
            ),
        }
    }
}

impl std::error::Error for Refusal {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PersonStep {
    TrustFolder,
    AcceptBypass,
}

pub fn suggest_name(shortcut: &str, folder: &str, taken: &[String]) -> String {
    let last = folder
        .split(['/', '\\'])
        .rfind(|part| !part.is_empty())
        .unwrap_or_default();
    let base = clean(&format!("{shortcut}-{last}"));
    let used: Vec<String> = taken.iter().map(|name| name.to_lowercase()).collect();
    if !used.contains(&base.to_lowercase()) {
        return base;
    }
    let mut number = 2;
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
        "sessao".to_owned()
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

pub fn request(new: &NewSession, list: &SessionList) -> Result<SessionStart, Refusal> {
    let folder = new.folder.trim_matches([' ', '\t']);
    let invite = new.invite.trim();
    let name = new.name.trim_matches([' ', '\t']);
    if folder.is_empty() {
        return Err(Refusal::NoFolder);
    }
    if invite.is_empty() {
        return Err(Refusal::NoInvite);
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
        prompt: invite.to_owned(),
        options: new.options.clone(),
    })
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
        "O Claude Code não guarda confiança pra pasta pessoal do {}, então não abre sessão em segundo plano nela. Escolha a pasta de um projeto.",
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
