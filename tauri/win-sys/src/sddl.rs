pub fn is_sid(text: &str) -> bool {
    let Some(rest) = text.strip_prefix("S-1-") else {
        return false;
    };
    text.len() <= 184
        && !rest.is_empty()
        && rest.split('-').all(|part| {
            !part.is_empty() && part.len() <= 10 && part.bytes().all(|b| b.is_ascii_digit())
        })
}

pub fn owner_only_sddl(sid: &str) -> Option<String> {
    is_sid(sid).then(|| format!("O:{sid}D:P(A;;GA;;;{sid})"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_user_sid_is_accepted() {
        assert!(is_sid("S-1-5-21-1004336348-1177238915-682003330-1001"));
    }

    #[test]
    fn anything_that_could_change_the_descriptor_is_refused() {
        for text in [
            "",
            "S-1-",
            "S-1-5-",
            "BA",
            "S-1-5-21)(A;;GA;;;WD",
            "S-1-5-21-x",
            "s-1-5-21",
            "S-1-5--21",
            "S-1-5-21 ",
        ] {
            assert!(!is_sid(text), "{text}");
        }
        assert!(!is_sid(&format!("S-1-{}", "1-".repeat(100))));
    }

    #[test]
    fn the_descriptor_gives_the_pipe_to_the_user_alone() {
        assert_eq!(
            owner_only_sddl("S-1-5-21-1-2-3-1001").as_deref(),
            Some("O:S-1-5-21-1-2-3-1001D:P(A;;GA;;;S-1-5-21-1-2-3-1001)")
        );
        assert_eq!(owner_only_sddl("WD"), None);
    }
}
