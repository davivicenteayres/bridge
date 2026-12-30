use serde::{Deserialize, Serialize};

use crate::client::System;

pub const LONGEST_NAME: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Called {
    pub name: Option<String>,
    pub system: System,
}

impl Called {
    pub fn here() -> Self {
        Self {
            name: name_here().as_deref().and_then(clean),
            system: System::here(),
        }
    }

    #[must_use]
    pub fn as_told(self) -> Self {
        Self {
            name: self.name.as_deref().and_then(clean),
            ..self
        }
    }
}

pub fn clean(name: &str) -> Option<String> {
    let is_kept = |it: &char| it.is_whitespace() || !is_hidden(*it);
    let kept: String = name.chars().filter(is_kept).collect();
    let words: Vec<&str> = kept.split_whitespace().collect();
    let short: String = words.join(" ").chars().take(LONGEST_NAME).collect();
    let short = short.trim_end();
    (!short.is_empty()).then(|| short.to_owned())
}

const fn is_hidden(letter: char) -> bool {
    letter.is_control()
        || matches!(
            letter,
            '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}'
                | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e007f}'
        )
}

#[cfg(unix)]
fn name_here() -> Option<String> {
    let name = rustix::system::uname();
    let name = name.nodename().to_str().ok()?;
    Some(name.strip_suffix(".local").unwrap_or(name).to_owned())
}

#[cfg(windows)]
fn name_here() -> Option<String> {
    std::env::var("COMPUTERNAME").ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_loses_what_hides_or_turns_it_and_its_excess() {
        assert_eq!(clean("  Mac\nda\tsala ").as_deref(), Some("Mac da sala"));
        assert_eq!(
            clean("Torre\u{202e}2\u{200b}\u{e0041}").as_deref(),
            Some("Torre2")
        );
        assert_eq!(clean("José  do  Zé").as_deref(), Some("José do Zé"));
        assert_eq!(
            clean(&"é".repeat(90)).unwrap().chars().count(),
            LONGEST_NAME
        );
        assert_eq!(clean("\u{202e}\n "), None);
        assert!(Called::here().name.is_some());
    }
}
