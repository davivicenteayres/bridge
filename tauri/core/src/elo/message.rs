use serde::{Deserialize, Serialize};

pub const MAX_MESSAGE: usize = 4000;

pub(super) const REFUSED_IN_MESSAGE: &[(u32, u32)] = &[
    (0x0000, 0x0008),
    (0x000B, 0x001F),
    (0x007F, 0x009F),
    (0x00AD, 0x00AD),
    (0x034F, 0x034F),
    (0x0600, 0x0605),
    (0x061C, 0x061C),
    (0x06DD, 0x06DD),
    (0x070F, 0x070F),
    (0x0890, 0x0891),
    (0x08E2, 0x08E2),
    (0x115F, 0x1160),
    (0x17B4, 0x17B5),
    (0x180B, 0x180F),
    (0x200B, 0x200C),
    (0x200E, 0x200F),
    (0x2028, 0x202E),
    (0x2060, 0x206F),
    (0x2800, 0x2800),
    (0x3164, 0x3164),
    (0xFE00, 0xFE0D),
    (0xFEFF, 0xFEFF),
    (0xFFA0, 0xFFA0),
    (0xFFF0, 0xFFFB),
    (0x110BD, 0x110BD),
    (0x110CD, 0x110CD),
    (0x13430, 0x1343F),
    (0x1BCA0, 0x1BCA3),
    (0x1D173, 0x1D17A),
    (0xE0000, 0xE0FFF),
];

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Message(String);

impl Message {
    pub fn new(text: impl Into<String>) -> Self {
        Self(text.into())
    }

    pub fn text(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for Message {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "‹{} caracteres›", self.0.chars().count())
    }
}

pub fn message_problem(message: &str) -> Option<String> {
    let refused = |c: &char| {
        let code = u32::from(*c);
        REFUSED_IN_MESSAGE
            .iter()
            .any(|(low, high)| (*low..=*high).contains(&code))
    };
    if let Some(bad) = message.chars().find(refused) {
        return Some(format!(
            "A mensagem inicial tem um caractere que não aparece na tela (U+{:04X}). Tire e tente de novo.",
            u32::from(bad)
        ));
    }
    let Some(first) = message.chars().find(|c| !c.is_whitespace()) else {
        return Some("A mensagem inicial está em branco.".to_owned());
    };
    if message.chars().count() > MAX_MESSAGE {
        return Some(format!(
            "A mensagem inicial passou de {MAX_MESSAGE} caracteres."
        ));
    }
    matches!(first, '-' | '/' | '!').then(|| {
        "A mensagem inicial não pode começar com -, / nem !: o Claude Code pode ler como comando."
            .to_owned()
    })
}

#[cfg(test)]
mod tests {
    use super::{Message, REFUSED_IN_MESSAGE, message_problem};

    #[derive(serde::Deserialize)]
    struct Case {
        message: String,
        ok: bool,
    }

    #[test]
    fn the_shared_messages_pass_or_are_refused_like_on_the_mac() {
        let cases: Vec<Case> = serde_json::from_str(include_str!("message-cases.json")).unwrap();
        assert!(cases.len() > 40);
        for case in cases {
            assert_eq!(
                message_problem(&case.message).is_none(),
                case.ok,
                "{:?}",
                case.message.chars().take(12).collect::<String>()
            );
        }
    }

    #[test]
    fn the_refused_characters_are_the_shared_list() {
        let shared: Vec<(String, String)> =
            serde_json::from_str(include_str!("message-refused.json")).unwrap();
        let shared: Vec<(u32, u32)> = shared
            .iter()
            .map(|(low, high)| {
                (
                    u32::from_str_radix(low, 16).unwrap(),
                    u32::from_str_radix(high, 16).unwrap(),
                )
            })
            .collect();
        assert_eq!(REFUSED_IN_MESSAGE, shared);
    }

    #[test]
    fn a_debug_print_shows_only_the_size() {
        assert_eq!(format!("{:?}", Message::new("olá")), "‹3 caracteres›");
    }
}
