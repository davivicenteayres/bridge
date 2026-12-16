use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Computer {
    Mac,
    Windows,
}

impl Computer {
    pub const fn current() -> Self {
        if cfg!(windows) {
            Self::Windows
        } else {
            Self::Mac
        }
    }

    pub const fn other(self) -> Self {
        match self {
            Self::Mac => Self::Windows,
            Self::Windows => Self::Mac,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Mac => "Mac",
            Self::Windows => "Windows",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Computer;

    #[test]
    fn the_current_computer_is_the_one_the_code_was_built_for() {
        let expected = if cfg!(windows) {
            Computer::Windows
        } else {
            Computer::Mac
        };
        assert_eq!(Computer::current(), expected);
    }

    #[test]
    fn the_other_computer_is_never_this_one() {
        for computer in [Computer::Mac, Computer::Windows] {
            assert_ne!(computer.other(), computer);
            assert_eq!(computer.other().other(), computer);
        }
    }

    #[test]
    fn the_screen_gets_the_computer_in_lowercase() {
        assert_eq!(serde_json::to_string(&Computer::Mac).unwrap(), "\"mac\"");
        assert_eq!(
            serde_json::to_string(&Computer::Windows).unwrap(),
            "\"windows\""
        );
        assert_eq!(
            serde_json::from_str::<Computer>("\"windows\"").unwrap(),
            Computer::Windows
        );
    }

    #[test]
    fn the_name_is_what_the_person_reads() {
        assert_eq!(Computer::Mac.name(), "Mac");
        assert_eq!(Computer::Windows.name(), "Windows");
    }
}
