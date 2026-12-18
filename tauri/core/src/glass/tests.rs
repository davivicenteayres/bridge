use std::sync::Arc;

use super::*;
use crate::command::CommandResult;
use crate::fake::FakeRunner;

const WIN11: WindowsLooks = WindowsLooks {
    build: Some(26_100),
    transparency: Some(true),
};

const BUILD_OUT: &str = "\r\nHKEY_LOCAL_MACHINE\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\r\n    CurrentBuildNumber    REG_SZ    26100\r\n\r\n";
const TRANSPARENCY_OUT: &str = "\r\nHKEY_CURRENT_USER\\Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize\r\n    EnableTransparency    REG_DWORD    0x0\r\n\r\n";

#[test]
fn only_the_three_words_are_a_glass() {
    assert_eq!(Glass::from_word("mica"), Some(Glass::Mica));
    assert_eq!(Glass::from_word("acrylic"), Some(Glass::Acrylic));
    assert_eq!(Glass::from_word("nenhum"), Some(Glass::Nenhum));
    assert_eq!(Glass::from_word("Mica"), None);
    assert_eq!(Glass::from_word("blur"), None);
}

#[test]
fn windows_11_with_transparency_has_both_effects() {
    assert_eq!(WIN11.effect(Some(Glass::Mica)), Some(Glass::Mica));
    assert_eq!(WIN11.effect(Some(Glass::Acrylic)), Some(Glass::Acrylic));
    assert_eq!(WIN11.effect(Some(Glass::Nenhum)), None);
    assert_eq!(WIN11.effect(None), None);
}

#[test]
fn windows_10_has_acrylic_but_not_mica() {
    let ten = WindowsLooks {
        build: Some(19_045),
        transparency: Some(true),
    };
    assert_eq!(ten.effect(Some(Glass::Mica)), None);
    assert_eq!(
        ten.why_not(Glass::Mica).as_deref(),
        Some("O Mica só existe no Windows 11.")
    );
    assert_eq!(ten.effect(Some(Glass::Acrylic)), Some(Glass::Acrylic));
}

#[test]
fn transparency_off_in_windows_turns_every_effect_off() {
    let off = WindowsLooks {
        build: Some(26_100),
        transparency: Some(false),
    };
    assert_eq!(off.effect(Some(Glass::Mica)), None);
    assert_eq!(off.effect(Some(Glass::Acrylic)), None);
    assert!(
        off.why_not(Glass::Acrylic)
            .is_some_and(|why| why.contains("transparência"))
    );
    assert_eq!(off.why_not(Glass::Nenhum), None);
}

#[test]
fn an_unknown_windows_gets_no_effect() {
    let unknown = WindowsLooks::default();
    assert_eq!(unknown.effect(Some(Glass::Mica)), None);
    assert_eq!(unknown.effect(Some(Glass::Acrylic)), None);
}

#[test]
fn the_choices_are_the_three_with_the_chosen_one_and_the_reason() {
    let ten = WindowsLooks {
        build: Some(19_045),
        transparency: Some(true),
    };
    let shown = choices(ten, Some(Glass::Acrylic));
    let words: Vec<(Glass, bool, bool)> = shown
        .iter()
        .map(|choice| (choice.glass, choice.chosen, choice.why_not.is_some()))
        .collect();
    assert_eq!(
        words,
        [
            (Glass::Mica, false, true),
            (Glass::Acrylic, true, false),
            (Glass::Nenhum, false, false)
        ]
    );
    assert!(choices(WIN11, None)[2].chosen);
}

#[test]
fn the_build_and_the_transparency_come_from_reg_query() {
    assert_eq!(parse_build(BUILD_OUT), Some(26_100));
    assert_eq!(parse_transparency(TRANSPARENCY_OUT), Some(false));
    assert_eq!(
        parse_transparency("    EnableTransparency    REG_DWORD    0x1"),
        Some(true)
    );
    assert_eq!(parse_build("nada aqui"), None);
}

#[test]
fn the_queries_only_read_and_die_with_the_bridge() {
    for request in [
        build_request(None),
        transparency_request(Some(r"D:\Windows\")),
    ] {
        assert!(request.executable.ends_with(r"\System32\reg.exe"));
        assert_eq!(request.arguments[0], "query");
        assert!(request.dies_with_bridge);
    }
}

#[tokio::test]
async fn the_looks_of_windows_come_from_two_reads() {
    let runner = Arc::new(FakeRunner::new(|call| {
        if call
            .arguments
            .iter()
            .any(|word| word == "CurrentBuildNumber")
        {
            CommandResult::success(BUILD_OUT)
        } else {
            CommandResult::failure(
                1,
                "ERROR: The system was unable to find the specified registry key or value.",
            )
        }
    }));
    let looks = windows_looks(runner.as_ref(), None).await;
    assert_eq!(
        looks,
        WindowsLooks {
            build: Some(26_100),
            transparency: Some(true)
        }
    );
    assert_eq!(runner.calls().len(), 2);
}

#[test]
fn a_change_waits_for_the_next_opening() {
    let now = glass_view(WIN11, Some(Glass::Mica), Some(Glass::Mica));
    assert_eq!(now.in_use, Glass::Mica);
    assert!(!now.next_opening);
    let changed = glass_view(WIN11, Some(Glass::Acrylic), Some(Glass::Mica));
    assert!(changed.next_opening);
    let off = WindowsLooks {
        build: Some(26_100),
        transparency: Some(false),
    };
    assert!(!glass_view(off, Some(Glass::Mica), None).next_opening);
    assert!(!glass_view(WIN11, None, None).next_opening);
}

#[test]
fn the_view_goes_to_the_screen_in_camel_case() -> Result<(), serde_json::Error> {
    let text = serde_json::to_string(&glass_view(WIN11, Some(Glass::Acrylic), None))?;
    assert!(text.contains(r#""inUse":"nenhum""#), "{text}");
    assert!(text.contains(r#""nextOpening":true"#), "{text}");
    assert!(text.contains(r#""whyNot":null"#), "{text}");
    Ok(())
}
