#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ButtonPlace {
    pub from_right: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spot {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

pub const MAXIMIZE_BUTTON: ButtonPlace = ButtonPlace {
    from_right: 46,
    width: 46,
    height: 32,
};

const BASE_DPI: u32 = 96;

fn scaled(value: u32, dpi: u32) -> i32 {
    let dpi = if dpi == 0 { BASE_DPI } else { dpi };
    let device =
        (u64::from(value) * u64::from(dpi) + u64::from(BASE_DPI / 2)) / u64::from(BASE_DPI);
    i32::try_from(device).unwrap_or(i32::MAX)
}

pub fn place_button(client_width: i32, dpi: u32, place: ButtonPlace) -> Spot {
    Spot {
        x: client_width.saturating_sub(scaled(place.from_right + place.width, dpi)),
        y: 0,
        width: scaled(place.width, dpi).max(1),
        height: scaled(place.height, dpi).max(1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STYLE: &str = include_str!("../../src/style.css");
    const BUTTONS: &str = include_str!("../../src/shell/WindowButtons.tsx");
    const SIZING: [&str; 7] = [
        "width",
        "height",
        "margin",
        "padding",
        "gap",
        "flex",
        "border-width",
    ];

    fn without_comments(css: &str) -> String {
        let mut kept = String::new();
        let mut rest = css;
        while let Some(start) = rest.find("/*") {
            kept.push_str(&rest[..start]);
            rest = rest[start..]
                .find("*/")
                .map_or("", |end| &rest[start + end + 2..]);
        }
        kept.push_str(rest);
        kept
    }

    fn rules(css: &str) -> Vec<(String, Vec<(String, String)>)> {
        without_comments(css)
            .split('}')
            .filter_map(|chunk| chunk.split_once('{'))
            .map(|(selector, body)| {
                let declared = body
                    .split(';')
                    .filter_map(|line| line.split_once(':'))
                    .map(|(name, value)| (name.trim().to_owned(), value.trim().to_owned()))
                    .collect();
                (selector.trim().to_owned(), declared)
            })
            .collect()
    }

    fn declared<'a>(rule: &'a [(String, String)], name: &str) -> Option<&'a str> {
        rule.iter()
            .find(|(each, _)| each == name)
            .map(|(_, value)| value.as_str())
    }

    #[test]
    fn the_transparent_window_has_the_size_and_place_the_page_gives_the_maximize_button() {
        let all = rules(STYLE);
        let button = all
            .iter()
            .find(|(selector, _)| selector == ".window-buttons button")
            .map(|(_, rule)| rule.as_slice())
            .unwrap_or_default();
        assert_eq!(
            declared(button, "width"),
            Some(format!("{}px", MAXIMIZE_BUTTON.width).as_str())
        );
        assert_eq!(
            declared(button, "height"),
            Some(format!("{}px", MAXIMIZE_BUTTON.height).as_str())
        );
        let strip = all
            .iter()
            .find(|(selector, _)| selector == ".window-buttons")
            .map(|(_, rule)| rule.as_slice())
            .unwrap_or_default();
        assert_eq!(declared(strip, "top"), Some("0"));
        assert_eq!(declared(strip, "right"), Some("0"));
        for (selector, rule) in &all {
            if !selector.contains(".window-buttons") || selector.ends_with("svg") {
                continue;
            }
            for (name, value) in rule {
                let sizes = SIZING.iter().any(|size| name.contains(size));
                let base = selector == ".window-buttons button";
                let allowed = base && (name == "width" || name == "height" || value == "0");
                assert!(
                    !sizes || allowed,
                    "{selector} muda o tamanho ou o espaço dos botões da janela ({name}: {value}), \
                     e a janela dos snap layouts não acompanha"
                );
            }
        }
        let after_maximize = BUTTONS
            .split_once("aria-label={sizeName}")
            .map_or("", |(_, rest)| rest);
        let to_the_right = after_maximize
            .split_once("</div>")
            .map_or("", |(inside, _)| inside)
            .matches("<button")
            .count();
        assert_eq!(to_the_right, 1);
        assert_eq!(
            MAXIMIZE_BUTTON.from_right,
            MAXIMIZE_BUTTON.width * u32::try_from(to_the_right).unwrap_or(u32::MAX)
        );
    }

    #[test]
    fn the_maximize_button_is_the_middle_one_of_three_46_by_32_at_the_top_right() {
        assert_eq!(
            place_button(1200, 96, MAXIMIZE_BUTTON),
            Spot {
                x: 1108,
                y: 0,
                width: 46,
                height: 32
            }
        );
    }

    #[test]
    fn the_button_grows_with_the_screen_scale_like_the_page_does() {
        assert_eq!(
            place_button(1800, 144, MAXIMIZE_BUTTON),
            Spot {
                x: 1662,
                y: 0,
                width: 69,
                height: 48
            }
        );
        assert_eq!(
            place_button(1500, 120, MAXIMIZE_BUTTON),
            Spot {
                x: 1385,
                y: 0,
                width: 58,
                height: 40
            }
        );
        assert_eq!(place_button(1200, 0, MAXIMIZE_BUTTON).width, 46);
    }

    #[test]
    fn a_window_narrower_than_the_buttons_never_puts_the_button_at_a_huge_number() {
        let spot = place_button(40, 96, MAXIMIZE_BUTTON);
        assert_eq!(spot.x, -52);
        assert_eq!(place_button(i32::MIN, 96, MAXIMIZE_BUTTON).x, i32::MIN);
    }
}
