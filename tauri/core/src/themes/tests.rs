use super::*;

const BUNDLED_IDS: [&str; 44] = [
    "channels-oled",
    "channels-dark",
    "channels-light",
    "abyssal-trench",
    "alpine-milk",
    "basalt-shore",
    "buttercream-diner",
    "cathode-amber",
    "charcoal-atelier",
    "cinder-peak",
    "coastal-linen",
    "cobalt-foundry",
    "ember-hollow",
    "glacier-mint",
    "heliotrope-haze",
    "ink-meridian",
    "ivory-gallery",
    "juniper-smoke",
    "lavender-postcard",
    "merino-dark",
    "merino-light",
    "midnight-tundra",
    "misty-forest",
    "moss-cathedral",
    "neon-arcade",
    "newsprint-fog",
    "nocturne-rose",
    "orchard-breeze",
    "oxblood-library",
    "peach-veranda",
    "petrol-lagoon",
    "phosphor-archive",
    "polar-aurora",
    "porcelain-morning",
    "roasted-umber",
    "saffron-nightfall",
    "silver-point-dark",
    "silver-point-light",
    "sonoran-dusk",
    "static-noir",
    "sunlit-parchment",
    "terracotta-noon",
    "velvet-dusk",
    "whitby-bay",
];

fn one_theme(change: impl FnOnce(&mut serde_json::Value)) -> String {
    let mut book: serde_json::Value = serde_json::from_str(BUNDLED).unwrap_or_default();
    if let Some(themes) = book.get_mut("themes").and_then(|t| t.as_array_mut()) {
        themes.truncate(1);
    }
    change(&mut book);
    book.to_string()
}

fn first(book: &mut serde_json::Value) -> &mut serde_json::Value {
    &mut book["themes"][0]
}

#[test]
fn the_bundled_file_reads_whole_with_the_same_ids_the_swift_and_the_page_read() {
    let read = ThemeBook::read(BUNDLED);
    assert!(read.is_ok(), "{read:?}");
    let book = ThemeBook::bundled();
    assert_eq!(book.tokens.len(), 33);
    assert_eq!(book.ids(), BUNDLED_IDS);
    assert!(book.left.is_empty());
}

#[test]
fn a_theme_carries_its_side_its_colors_and_what_follows_from_them() {
    let book = ThemeBook::bundled();
    let light = book.theme("channels-light");
    assert_eq!(light.map(|t| t.name.as_str()), Some("Channels Light"));
    assert_eq!(light.map(|t| t.appearance), Some(ThemeSide::Light));
    assert_eq!(
        light
            .and_then(|t| t.derived.get("live-text"))
            .map(String::as_str),
        Some("#1f9352")
    );
    assert_eq!(
        light
            .and_then(|t| t.derived.get("on-accent"))
            .map(String::as_str),
        Some("#ffffff")
    );
    assert_eq!(
        book.theme("channels-dark").map(|t| t.appearance),
        Some(ThemeSide::Dark)
    );
}

#[test]
fn only_a_plain_known_id_names_a_theme_and_the_rest_is_the_bridge_look() {
    let book = ThemeBook::bundled();
    assert!(book.theme(BRIDGE_THEME).is_none());
    assert!(book.theme("gone-theme").is_none());
    assert!(book.theme("Channels-Dark").is_none());
    assert!(book.theme("../channels-dark").is_none());
    assert!(book.theme("").is_none());
    assert!(is_theme_id(&"a".repeat(THEME_ID_MAX)));
    assert!(!is_theme_id(&"a".repeat(THEME_ID_MAX + 1)));
    assert!(!is_theme_id("dark;color:red"));
    assert!(!is_theme_id("tema-é"));
}

#[test]
fn a_color_is_six_hex_digits_or_rgb_with_an_alpha() {
    for good in [
        "#18181b",
        "rgb(255 255 255 / 0.06)",
        "rgb(0 0 0 / 1)",
        "rgb(0 0 0 / .5)",
    ] {
        assert!(is_color(good), "{good}");
    }
    for bad in [
        "#18181B",
        "#18181",
        "rgb(256 0 0 / 0.1)",
        "rgb(0 0 / 0.1)",
        "rgb(0 0 0 / 0.12345)",
        "rgb(0 0 0 / 2)",
        "red",
        "#000000;background:url(x)",
        "rgb(0 0 0 / 0.1)}",
        "rgb(0  0 0 / 0.1)",
    ] {
        assert!(!is_color(bad), "{bad}");
    }
}

#[test]
fn a_file_out_of_shape_is_refused_with_the_reason() {
    let cases: Vec<(String, &str)> = vec![
        (
            one_theme(|b| first(b)["extra"] = serde_json::json!(1)),
            "unknown field",
        ),
        (
            one_theme(|b| first(b)["id"] = serde_json::json!(BRIDGE_THEME)),
            "id fora da forma",
        ),
        (
            one_theme(|b| first(b)["id"] = serde_json::json!("Dark")),
            "id fora da forma",
        ),
        (
            one_theme(|b| first(b)["appearance"] = serde_json::json!("dim")),
            "unknown variant",
        ),
        (
            one_theme(|b| {
                if let Some(colors) = first(b)["colors"].as_object_mut() {
                    colors.remove("bg");
                }
            }),
            "não são os tokens",
        ),
        (
            one_theme(|b| first(b)["colors"]["line"] = serde_json::json!("red")),
            "line não é uma cor",
        ),
        (
            one_theme(|b| first(b)["colors"]["ink"] = serde_json::json!("rgb(0 0 0 / 1)")),
            "ink tem de ser #rrggbb",
        ),
        (
            one_theme(|b| {
                if let Some(derived) = first(b)["derived"].as_object_mut() {
                    derived.remove("on-accent");
                }
            }),
            "quatro cores",
        ),
        (
            one_theme(|b| first(b)["derived"]["live-text"] = serde_json::json!("#FFF")),
            "derived não é",
        ),
        (
            one_theme(|b| {
                let theme = first(b).clone();
                if let Some(themes) = b["themes"].as_array_mut() {
                    themes.push(theme);
                }
            }),
            "se repete",
        ),
        (
            one_theme(|b| b["tokens"] = serde_json::json!(["bg"])),
            "falta o token",
        ),
        (
            one_theme(|b| {
                if let Some(tokens) = b["tokens"].as_array_mut() {
                    tokens.push(serde_json::json!("x;y"));
                }
            }),
            "sai da forma",
        ),
    ];
    for (text, reason) in cases {
        let read = ThemeBook::read(&text);
        assert!(
            read.as_ref().is_err_and(|why| why.contains(reason)),
            "{reason}: {read:?}"
        );
    }
    assert!(ThemeBook::read(&one_theme(|_| {})).is_ok());
}

#[test]
fn a_theme_counts_only_on_its_own_side() {
    let book = ThemeBook::bundled();
    assert!(
        book.on_side(Some("channels-dark"), ThemeSide::Dark)
            .is_some()
    );
    assert!(
        book.on_side(Some("channels-dark"), ThemeSide::Light)
            .is_none()
    );
    assert!(
        book.on_side(Some("alpine-milk"), ThemeSide::Light)
            .is_some()
    );
    assert!(book.on_side(None, ThemeSide::Light).is_none());
}

#[test]
fn the_first_paint_carries_each_side_as_css_variables_and_nothing_for_the_bridge_look()
-> Result<(), String> {
    let book = ThemeBook::bundled();
    let sides = PaintedSides::chosen(&book, Some("channels-dark"), Some(BRIDGE_THEME));
    assert!(sides.light.is_none());
    let dark = sides.dark.as_ref().ok_or("sem o escuro")?;
    assert_eq!(dark.id, "channels-dark");
    assert_eq!(dark.colors.len(), 33 + 4);
    assert_eq!(
        dark.colors.get("--theme-bg").map(String::as_str),
        Some("#111113")
    );
    assert_eq!(
        dark.colors.get("--theme-on-accent").map(String::as_str),
        Some("#000000")
    );
    let script = sides.first_paint_script()?;
    assert!(!script.contains(THEMES_SLOT));
    assert!(script.contains(r##""--theme-bg":"#111113""##));
    assert!(script.contains(r#""light":null"#));
    let none = PaintedSides::chosen(&book, Some("alpine-milk"), Some("gone-theme"));
    assert_eq!(
        none,
        PaintedSides {
            dark: None,
            light: None,
            text: TextSize::Padrao,
            motion: Motion::Completo,
        }
    );
    assert!(
        none.first_paint_script()?
            .contains(r#"{"dark":null,"light":null,"scale":1.0,"motion":"completo"}"#)
    );
    Ok(())
}

#[test]
fn the_first_paint_carries_the_text_scale_and_the_motion_and_nothing_saved_means_the_default()
-> Result<(), String> {
    let book = ThemeBook::bundled();
    let chosen = PaintedSides::chosen(&book, None, None)
        .with_text(Some(TextSize::Maximo), Some(Motion::Reduzido));
    assert_eq!(chosen.text, TextSize::Maximo);
    assert!(
        chosen
            .first_paint_script()?
            .contains(r#""scale":1.45,"motion":"reduzido""#)
    );
    for size in TextSize::ALL {
        let script = PaintedSides::chosen(&book, None, None)
            .with_text(Some(size), None)
            .first_paint_script()?;
        assert!(script.contains(&format!(r#""scale":{:?}"#, size.scale())));
    }
    let unsaved = PaintedSides::chosen(&book, None, None).with_text(None, None);
    assert_eq!(unsaved, PaintedSides::chosen(&book, None, None));
    Ok(())
}

#[test]
fn the_first_text_line_names_only_a_known_size_and_motion() {
    assert_eq!(
        first_text_line(1.45, Some("reduzido")),
        "Texto na primeira pintura: maximo, movimento reduzido."
    );
    assert_eq!(
        first_text_line(1.0, None),
        "Texto na primeira pintura: padrao, o movimento do sistema."
    );
    assert_eq!(
        first_text_line(0.91, Some("completo")),
        "Texto na primeira pintura: pequeno, movimento completo."
    );
    for (scale, motion) in [(1.3, Some("reduzido")), (f64::NAN, None), (-1.0, None)] {
        assert!(first_text_line(scale, motion).contains("um tamanho que esta Bridge não conhece"));
    }
    assert_eq!(
        first_text_line(1.27, Some("C:\\Users\\x")),
        "Texto na primeira pintura: maior, um movimento que esta Bridge não conhece."
    );
}

#[test]
fn the_first_paint_line_names_only_a_known_theme() {
    let book = ThemeBook::bundled();
    assert_eq!(
        first_paint_line(&book, Some("channels-dark")),
        "Tema na primeira pintura: channels-dark."
    );
    assert_eq!(
        first_paint_line(&book, None),
        "Tema na primeira pintura: nenhum (o visual da Bridge)."
    );
    for odd in ["gone-theme", "C:\\Users\\x", "a;b"] {
        assert_eq!(
            first_paint_line(&book, Some(odd)),
            "Tema na primeira pintura: um tema que esta Bridge não conhece."
        );
    }
}

#[test]
fn the_appearance_view_shows_only_themes_that_count_and_the_mode_defaults_to_the_system() {
    let book = ThemeBook::bundled();
    let settings = crate::Settings {
        dark_theme: Some("alpine-milk".to_owned()),
        light_theme: Some("sunlit-parchment".to_owned()),
        ..crate::Settings::default()
    };
    assert_eq!(
        AppearanceView::of(&book, &settings),
        AppearanceView {
            mode: AppearanceMode::Sistema,
            dark: None,
            light: Some("sunlit-parchment".to_owned()),
            size: TextSize::Padrao,
            motion: Motion::Completo,
        }
    );
    let larger = crate::Settings {
        text_size: Some(TextSize::Maximo),
        motion: Some(Motion::Reduzido),
        ..crate::Settings::default()
    };
    let view = AppearanceView::of(&book, &larger);
    assert_eq!(
        (view.size, view.motion),
        (TextSize::Maximo, Motion::Reduzido)
    );
    assert_eq!(
        serde_json::to_value(&view).ok(),
        Some(serde_json::json!({
            "mode": "sistema",
            "dark": null,
            "light": null,
            "size": "maximo",
            "motion": "reduzido"
        }))
    );
}

#[test]
fn a_theme_is_chosen_only_on_its_side_and_bridge_clears_it() {
    let book = ThemeBook::bundled();
    assert_eq!(
        theme_choice(&book, ThemeSide::Dark, "nocturne-rose"),
        Ok(Some("nocturne-rose".to_owned()))
    );
    assert_eq!(theme_choice(&book, ThemeSide::Dark, BRIDGE_THEME), Ok(None));
    assert!(theme_choice(&book, ThemeSide::Dark, "sunlit-parchment").is_err());
    assert!(theme_choice(&book, ThemeSide::Light, "../x").is_err());
}
