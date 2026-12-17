use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AgentRole {
    Lead,
    Builder,
    Reviewer,
    BugHunter,
    Explorer,
    Releaser,
}

impl AgentRole {
    pub const ALL: [Self; 6] = [
        Self::Lead,
        Self::Builder,
        Self::Reviewer,
        Self::BugHunter,
        Self::Explorer,
        Self::Releaser,
    ];

    pub const fn key(self) -> &'static str {
        match self {
            Self::Lead => "lead",
            Self::Builder => "builder",
            Self::Reviewer => "reviewer",
            Self::BugHunter => "bug-hunter",
            Self::Explorer => "explorer",
            Self::Releaser => "releaser",
        }
    }

    pub const fn preset_name(self) -> &'static str {
        match self {
            Self::Lead => "Lead",
            Self::Builder => "Builder",
            Self::Reviewer => "Reviewer",
            Self::BugHunter => "Bug hunter",
            Self::Explorer => "Explorer",
            Self::Releaser => "Releaser",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|role| role.key() == key)
    }

    pub fn from_word(word: &str) -> Option<Self> {
        let word = word.to_lowercase();
        if word == "lead" {
            return Some(Self::Lead);
        }
        if word.chars().count() > 1
            && let Some(role) = Self::persona(&word)
        {
            return Some(role);
        }
        let digits = word.chars().rev().take_while(char::is_ascii_digit).count();
        if digits == 0 || digits >= word.chars().count() {
            return None;
        }
        let split = word.len() - digits;
        let number: u32 = word[split..].parse().ok()?;
        if !(1..=20).contains(&number) {
            return None;
        }
        Self::persona(&word[..split])
    }

    pub fn of(args: &str, tab: Option<&str>) -> Option<Self> {
        let mut skip = false;
        for word in args.split_whitespace() {
            if skip {
                skip = false;
                continue;
            }
            let bare = word.trim_start_matches('-').to_lowercase();
            if matches!(bare.as_str(), "n" | "name" | "nome") {
                skip = true;
                continue;
            }
            if let Some(role) = Self::from_word(&bare) {
                return Some(role);
            }
        }
        tab.and_then(Self::from_word)
    }

    fn persona(word: &str) -> Option<Self> {
        match word {
            "builder" | "construtor" | "b" => Some(Self::Builder),
            "reviewer" | "revisor" | "revs" | "rev" | "reavy" | "r" => Some(Self::Reviewer),
            "bug" | "buggy" | "bughunter" | "bug-hunter" | "bug_hunter" | "hunter" | "h" => {
                Some(Self::BugHunter)
            }
            "explorer" | "explorador" | "exp" | "e" => Some(Self::Explorer),
            "releaser" | "rel" | "rele" | "release" | "lançador" | "lancador" => {
                Some(Self::Releaser)
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_that_name_a_role() {
        use AgentRole::{BugHunter, Builder, Explorer, Lead, Releaser, Reviewer};
        let cases = [
            ("lead", Lead),
            ("builder", Builder),
            ("construtor", Builder),
            ("b1", Builder),
            ("builder3", Builder),
            ("rev", Reviewer),
            ("revs2", Reviewer),
            ("reavy", Reviewer),
            ("r3", Reviewer),
            ("bug", BugHunter),
            ("hunter", BugHunter),
            ("h1", BugHunter),
            ("bug-hunter", BugHunter),
            ("exp", Explorer),
            ("explorador", Explorer),
            ("e4", Explorer),
            ("exp20", Explorer),
            ("rel", Releaser),
            ("release", Releaser),
            ("rel1", Releaser),
            ("B1", Builder),
        ];
        for (word, role) in cases {
            assert_eq!(AgentRole::from_word(word), Some(role), "{word}");
        }
    }

    #[test]
    fn words_that_do_not() {
        for word in [
            "b",
            "r",
            "e",
            "h",
            "b0",
            "b21",
            "lead1",
            "opus",
            "high",
            "dudu",
            "",
            "12",
            "lançador1x",
        ] {
            assert_eq!(AgentRole::from_word(word), None, "{word}");
        }
    }

    #[test]
    fn the_words_after_ccd_win_over_the_tab() {
        assert_eq!(
            AgentRole::of("rev --model opus", Some("rev")),
            Some(AgentRole::Reviewer)
        );
        assert_eq!(
            AgentRole::of("builder -n dudu", Some("dudu")),
            Some(AgentRole::Builder)
        );
        assert_eq!(
            AgentRole::of("haiku -n b1", Some("b1")),
            Some(AgentRole::Builder)
        );
        assert_eq!(
            AgentRole::of("-n rev", Some("rev")),
            Some(AgentRole::Reviewer)
        );
        assert_eq!(AgentRole::of("sonnet high", None), None);
        assert_eq!(AgentRole::of("", Some("lead")), Some(AgentRole::Lead));
    }

    #[test]
    fn the_keys_are_the_ones_of_the_characters_file() {
        let keys: Vec<&str> = AgentRole::ALL.iter().map(|role| role.key()).collect();
        assert_eq!(
            keys,
            [
                "lead",
                "builder",
                "reviewer",
                "bug-hunter",
                "explorer",
                "releaser"
            ]
        );
        for role in AgentRole::ALL {
            assert_eq!(AgentRole::from_key(role.key()), Some(role));
            assert_eq!(
                serde_json::to_string(&role).unwrap(),
                format!("\"{}\"", role.key())
            );
        }
        assert_eq!(AgentRole::from_key("scribe"), None);
    }

    #[test]
    fn a_word_with_an_accent_and_a_number_does_not_split_a_letter() {
        assert_eq!(AgentRole::from_word("lançador2"), Some(AgentRole::Releaser));
    }
}
