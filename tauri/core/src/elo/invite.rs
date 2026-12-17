use super::command::Join;
use crate::game_mode::is_token;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InviteProblem {
    NoJoin,
    BadCode,
    NoNick,
    BadNick,
    NoInvite,
    BadInvite,
}

impl InviteProblem {
    pub fn words(self) -> &'static str {
        match self {
            Self::NoJoin => "Cole o convite inteiro do canal, o que tem `kiwi join`.",
            Self::BadCode => "O código do canal no convite não está certo.",
            Self::NoNick => "Dê um apelido pra sessão no canal.",
            Self::BadNick => "O apelido usa só letras minúsculas, números e hífen, até 32.",
            Self::NoInvite => "Esse convite não tem o `--invite`.",
            Self::BadInvite => "O `--invite` do convite não está certo.",
        }
    }
}

pub fn is_nick(text: &str) -> bool {
    (1..=32).contains(&text.len())
        && text
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

pub fn is_invite(text: &str) -> bool {
    (1..=4096).contains(&text.len())
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn unquoted(word: &str) -> &str {
    word.trim_matches(|c| c == '\'' || c == '"')
}

fn value_of<'a>(words: &[&'a str], flag: &str) -> Option<&'a str> {
    let joined = format!("{flag}=");
    words.iter().enumerate().find_map(|(at, word)| {
        if *word == flag {
            words.get(at + 1).copied()
        } else {
            word.strip_prefix(joined.as_str()).map(unquoted)
        }
    })
}

pub fn join_from_pasted(text: &str, nick: Option<&str>) -> Result<Join, InviteProblem> {
    let words: Vec<&str> = text.split_whitespace().map(unquoted).collect();
    let at = words
        .windows(2)
        .position(|pair| pair[0].ends_with("kiwi") && pair[1] == "join")
        .ok_or(InviteProblem::NoJoin)?;
    let rest = &words[at + 2..];
    let code = rest.first().copied().ok_or(InviteProblem::BadCode)?;
    if !is_token(code) {
        return Err(InviteProblem::BadCode);
    }
    let nick = nick
        .map(str::trim)
        .filter(|typed| !typed.is_empty())
        .or_else(|| value_of(rest, "--nick"))
        .ok_or(InviteProblem::NoNick)?;
    if !is_nick(nick) {
        return Err(InviteProblem::BadNick);
    }
    let invite = value_of(rest, "--invite").ok_or(InviteProblem::NoInvite)?;
    if !is_invite(invite) {
        return Err(InviteProblem::BadInvite);
    }
    Ok(Join {
        code: code.to_owned(),
        nick: nick.to_owned(),
        invite: invite.to_owned(),
    })
}
