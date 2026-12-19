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
