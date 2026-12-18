use super::*;

const BLUE: AccentTones = AccentTones {
    on_light: Rgb {
        red: 0x00,
        green: 0x5f,
        blue: 0xb8,
    },
    on_dark: Rgb {
        red: 0x60,
        green: 0xcd,
        blue: 0xff,
    },
};

#[test]
fn a_tone_is_six_lowercase_hex_digits_after_the_hash() {
    assert_eq!(BLUE.on_light.hex(), "#005fb8");
    assert_eq!(
        Rgb {
            red: 255,
            green: 10,
            blue: 0
        }
        .hex(),
        "#ff0a00"
    );
}

#[test]
fn the_screen_gets_one_tone_for_each_theme() -> Result<(), serde_json::Error> {
    assert_eq!(
        serde_json::to_string(&AccentView::from(BLUE))?,
        r##"{"onLight":"#005fb8","onDark":"#60cdff"}"##
    );
    Ok(())
}

#[test]
fn the_log_says_what_was_read_or_why_not() {
    assert_eq!(
        read_line(&Ok(BLUE)),
        "Cor de destaque do Windows: #005fb8 no claro e #60cdff no escuro."
    );
    assert_eq!(
        read_line(&Err("Classe não registrada".to_owned())),
        "Cor de destaque do Windows: não deu pra ler (Classe não registrada); a tela fica com o azul de fábrica do Windows."
    );
}
