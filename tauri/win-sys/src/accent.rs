use windows::UI::Color;
use windows::UI::ViewManagement::{UIColorType, UISettings};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccentRead {
    pub on_light: [u8; 3],
    pub on_dark: [u8; 3],
}

const fn rgb(color: Color) -> [u8; 3] {
    [color.R, color.G, color.B]
}

pub fn accent_tones() -> windows::core::Result<AccentRead> {
    let settings = UISettings::new()?;
    Ok(AccentRead {
        on_light: rgb(settings.GetColorValue(UIColorType::AccentDark1)?),
        on_dark: rgb(settings.GetColorValue(UIColorType::AccentLight2)?),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_accent_comes_from_windows_with_a_darker_tone_for_the_light_theme()
    -> windows::core::Result<()> {
        let read = accent_tones()?;
        let light = |tone: [u8; 3]| tone.iter().map(|part| u32::from(*part)).sum::<u32>();
        assert!(light(read.on_light) < light(read.on_dark), "{read:?}");
        Ok(())
    }
}
