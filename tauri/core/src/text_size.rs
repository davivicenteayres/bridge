use serde::{Deserialize, Deserializer, Serialize};

pub const BUNDLED: &str = include_str!("../../../Resources/text-sizes.json");

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TextSize {
    Pequeno,
    #[default]
    Padrao,
    Grande,
    Maior,
    Maximo,
}

impl TextSize {
    pub const ALL: [Self; 5] = [
        Self::Pequeno,
        Self::Padrao,
        Self::Grande,
        Self::Maior,
        Self::Maximo,
    ];

    pub fn from_word(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|size| size.word() == word)
    }

    pub const fn word(self) -> &'static str {
        match self {
            Self::Pequeno => "pequeno",
            Self::Padrao => "padrao",
            Self::Grande => "grande",
            Self::Maior => "maior",
            Self::Maximo => "maximo",
        }
    }

    pub const fn scale(self) -> f64 {
        match self {
            Self::Pequeno => 0.91,
            Self::Padrao => 1.0,
            Self::Grande => 1.14,
            Self::Maior => 1.27,
            Self::Maximo => 1.45,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Motion {
    #[default]
    Completo,
    Reduzido,
}

impl Motion {
    pub fn from_word(word: &str) -> Option<Self> {
        match word {
            "completo" => Some(Self::Completo),
            "reduzido" => Some(Self::Reduzido),
            _ => None,
        }
    }

    pub const fn reduced(self) -> bool {
        matches!(self, Self::Reduzido)
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Word {
    Text(String),
    Other(serde::de::IgnoredAny),
}

pub fn lenient_text_size<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<TextSize>, D::Error> {
    Ok(match Word::deserialize(deserializer)? {
        Word::Text(word) => TextSize::from_word(&word),
        Word::Other(_) => None,
    })
}

pub fn lenient_motion<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Motion>, D::Error> {
    Ok(match Word::deserialize(deserializer)? {
        Word::Text(word) => Motion::from_word(&word),
        Word::Other(_) => None,
    })
}

#[cfg(test)]
mod tests;
