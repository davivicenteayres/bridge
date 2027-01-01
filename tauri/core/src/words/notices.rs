pub mod waits {
    use crate::language::{Language, now};

    #[must_use]
    pub fn title() -> &'static str {
        match now() {
            Language::Pt => "Um computador espera a sua autorização",
            Language::En => "A computer is waiting for your approval",
        }
    }
    #[must_use]
    pub fn body() -> &'static str {
        match now() {
            Language::Pt => "Abra a Bridge para responder. O pedido acaba em poucos minutos.",
            Language::En => "Open Bridge to answer. The request ends in a few minutes.",
        }
    }
}

pub mod tray {
    use crate::language::{Language, now};

    #[must_use]
    pub fn waiting() -> &'static str {
        match now() {
            Language::Pt => "Bridge: um computador espera a sua autorização",
            Language::En => "Bridge: a computer is waiting for your approval",
        }
    }
    #[must_use]
    pub fn open_waiting() -> &'static str {
        match now() {
            Language::Pt => "Abrir a Bridge (um computador espera a sua autorização)",
            Language::En => "Open Bridge (a computer is waiting for your approval)",
        }
    }
}
