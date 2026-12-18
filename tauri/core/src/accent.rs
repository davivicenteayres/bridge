use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
}

impl Rgb {
    pub fn hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.red, self.green, self.blue)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccentTones {
    pub on_light: Rgb,
    pub on_dark: Rgb,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccentView {
    pub on_light: String,
    pub on_dark: String,
}

impl From<AccentTones> for AccentView {
    fn from(tones: AccentTones) -> Self {
        Self {
            on_light: tones.on_light.hex(),
            on_dark: tones.on_dark.hex(),
        }
    }
}

pub fn read_line(read: &Result<AccentTones, String>) -> String {
    match read {
        Ok(tones) => format!(
            "Cor de destaque do Windows: {} no claro e {} no escuro.",
            tones.on_light.hex(),
            tones.on_dark.hex()
        ),
        Err(why) => format!(
            "Cor de destaque do Windows: não deu pra ler ({why}); a tela fica com o azul de fábrica do Windows."
        ),
    }
}

#[cfg(test)]
mod tests;
