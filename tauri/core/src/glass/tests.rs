use std::io;

use super::*;

const WIN11: WindowsLooks = WindowsLooks {
    build: Some(26_100),
    transparency: Some(true),
};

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
}

#[test]
fn who_never_chose_gets_acrylic_and_a_saved_choice_stays() {
    assert_eq!(Glass::DEFAULT, Glass::Acrylic);
    assert_eq!(WIN11.effect(None), Some(Glass::Acrylic));
    assert_eq!(WIN11.effect(Some(Glass::Mica)), Some(Glass::Mica));
    assert_eq!(WIN11.effect(Some(Glass::Nenhum)), None);
}

#[test]
fn without_acrylic_in_windows_the_default_falls_back_like_a_chosen_acrylic() {
    let old = WindowsLooks {
        build: Some(16_299),
        transparency: Some(true),
    };
    let off = WindowsLooks {
        build: Some(26_100),
        transparency: Some(false),
    };
    for looks in [old, off, WindowsLooks::default()] {
        assert_eq!(looks.effect(None), looks.effect(Some(Glass::Acrylic)));
        assert_eq!(looks.effect(None), None);
    }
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
    let never = choices(WIN11, None);
    assert!(never[1].chosen && !never[0].chosen && !never[2].chosen);
}

#[test]
fn the_registry_gives_the_build_and_the_transparency() {
    let looks = WindowsLooks::from_registry(Ok(Some("26100".to_owned())), Ok(Some(0)));
    assert_eq!(
        looks,
        WindowsLooks {
            build: Some(26_100),
            transparency: Some(false)
        }
    );
    assert_eq!(
        WindowsLooks::from_registry(Ok(Some(" 19045 ".to_owned())), Ok(Some(1))).build,
        Some(19_045)
    );
}

#[test]
fn a_missing_transparency_value_is_on_and_an_unreadable_one_is_unknown() {
    let missing = WindowsLooks::from_registry(Ok(Some("26100".to_owned())), Ok(None));
    assert_eq!(missing.transparency, Some(true));
    let broken = WindowsLooks::from_registry(
        Ok(Some("26100".to_owned())),
        Err(io::Error::from(io::ErrorKind::PermissionDenied)),
    );
    assert_eq!(broken.transparency, None);
    assert_eq!(broken.effect(Some(Glass::Mica)), Some(Glass::Mica));
}

#[test]
fn a_build_that_is_missing_or_not_a_number_is_unknown() {
    for build in [
        Ok(None),
        Ok(Some("vinte e seis mil".to_owned())),
        Err(io::Error::from(io::ErrorKind::NotFound)),
    ] {
        let looks = WindowsLooks::from_registry(build, Ok(Some(1)));
        assert_eq!(looks.build, None);
        assert_eq!(looks.effect(Some(Glass::Acrylic)), None);
    }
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
    assert!(!glass_view(WIN11, None, Some(Glass::Acrylic)).next_opening);
    assert!(glass_view(WIN11, None, None).next_opening);
}

#[test]
fn the_view_goes_to_the_screen_in_camel_case() -> Result<(), serde_json::Error> {
    let text = serde_json::to_string(&glass_view(WIN11, Some(Glass::Acrylic), None))?;
    assert!(text.contains(r#""inUse":"nenhum""#), "{text}");
    assert!(text.contains(r#""nextOpening":true"#), "{text}");
    assert!(text.contains(r#""whyNot":null"#), "{text}");
    Ok(())
}
