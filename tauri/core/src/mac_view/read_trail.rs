use crate::elo::EloError;
use crate::log::Level;

use super::Missed;

pub const NO_ELO: &str = "sem conexão com o Mac (o elo não está ligado)";
pub const READ_BACK: &str = "a leitura do Mac voltou a dar certo";

#[derive(Debug, Default)]
pub struct ReadTrail {
    failing: Option<String>,
}

impl ReadTrail {
    pub fn failed(&mut self, why: String) -> Option<String> {
        if self.failing.as_deref() == Some(why.as_str()) {
            return None;
        }
        let line = format!("a leitura do Mac falhou: {why}");
        self.failing = Some(why);
        Some(line)
    }

    pub fn worked(&mut self) -> Option<String> {
        self.failing.take().map(|_| READ_BACK.to_owned())
    }
}

pub fn level_of(why: &str) -> Level {
    if why == NO_ELO {
        Level::Info
    } else {
        Level::Error
    }
}

pub fn why_missed(missed: &Missed) -> String {
    format!("{}: {}", missed.action, cause(&missed.error))
}

fn plain_code(code: &str) -> Option<&str> {
    (!code.is_empty()
        && code.len() <= 40
        && code
            .chars()
            .all(|letter| letter.is_ascii_alphanumeric() || matches!(letter, '.' | '_' | '-')))
    .then_some(code)
}

fn cause(error: &EloError) -> String {
    match error {
        EloError::TimedOut => "o Mac não respondeu a tempo (TimedOut)".to_owned(),
        EloError::Silent => "o Mac parou de dar sinal de vida (Silent)".to_owned(),
        EloError::Closed => "a conexão fechou (Closed)".to_owned(),
        EloError::Replaced => "um relé novo do Mac tomou o lugar (Replaced)".to_owned(),
        EloError::Bye(_) => "o Mac encerrou o elo (Bye)".to_owned(),
        EloError::Io(kind) => format!("erro de rede {kind:?} (Io)"),
        EloError::Refused(failure) => plain_code(&failure.code).map_or_else(
            || "o Mac recusou (Refused)".to_owned(),
            |code| format!("o Mac recusou, código {code} (Refused)"),
        ),
        EloError::TooLong => "resposta maior que o limite (TooLong)".to_owned(),
        EloError::BadLine => "resposta que não é texto (BadLine)".to_owned(),
        EloError::OtherVersion => "outra versão do elo (OtherVersion)".to_owned(),
        EloError::BadResult => "resposta num formato desconhecido (BadResult)".to_owned(),
        EloError::NotSignable => "pedido que não dá pra assinar (NotSignable)".to_owned(),
    }
}
