pub mod used_lines {
    use crate::language::{self, Language};

    #[must_use]
    pub fn used_ago(when: &str) -> String {
        match language::now() {
            Language::Pt => format!("Usou este computador {when}"),
            Language::En => format!("Used this computer {when}"),
        }
    }
    #[must_use]
    pub fn tried_ago(when: &str) -> String {
        match language::now() {
            Language::Pt => format!("Tentou usar este computador {when}"),
            Language::En => format!("Tried to use this computer {when}"),
        }
    }
    #[must_use]
    pub fn see() -> &'static str {
        match language::now() {
            Language::Pt => "Ver o que fez",
            Language::En => "See what it did",
        }
    }
    #[must_use]
    pub fn no_longer() -> &'static str {
        match language::now() {
            Language::Pt => "Não está mais na sua lista de computadores.",
            Language::En => "It's no longer in your list of computers.",
        }
    }
    #[must_use]
    pub fn did_here(name: &str) -> String {
        match language::now() {
            Language::Pt => format!("O que {name} fez neste computador"),
            Language::En => format!("What {name} did on this computer"),
        }
    }
    #[must_use]
    pub fn a_computer() -> &'static str {
        match language::now() {
            Language::Pt => "um computador",
            Language::En => "a computer",
        }
    }
    #[must_use]
    pub fn nobody() -> &'static str {
        match language::now() {
            Language::Pt => "Nenhum outro computador usou este nos últimos 90 dias.",
            Language::En => "No other computer used this one in the last 90 days.",
        }
    }
    #[must_use]
    pub fn stays_here() -> &'static str {
        match language::now() {
            Language::Pt => "Esta lista fica só neste computador, por 90 dias.",
            Language::En => "This list stays only on this computer, for 90 days.",
        }
    }
    #[must_use]
    pub fn times(count: usize) -> String {
        if count == 1 {
            match language::now() {
                Language::Pt => format!("{count} vez"),
                Language::En => format!("{count} time"),
            }
        } else {
            match language::now() {
                Language::Pt => format!("{count} vezes"),
                Language::En => format!("{count} times"),
            }
        }
    }
    #[must_use]
    pub fn direct() -> &'static str {
        match language::now() {
            Language::Pt => "direto",
            Language::En => "directly",
        }
    }
    #[must_use]
    pub fn internet() -> &'static str {
        match language::now() {
            Language::Pt => "pela internet",
            Language::En => "over the internet",
        }
    }
}

pub mod used_what {
    use crate::language::{self, Language};

    #[must_use]
    pub fn opened() -> &'static str {
        match language::now() {
            Language::Pt => "Abriu um agente",
            Language::En => "Started an agent",
        }
    }
    #[must_use]
    pub fn stopped() -> &'static str {
        match language::now() {
            Language::Pt => "Parou um agente",
            Language::En => "Stopped an agent",
        }
    }
    #[must_use]
    pub fn wrote() -> &'static str {
        match language::now() {
            Language::Pt => "Enviou uma mensagem",
            Language::En => "Sent a message",
        }
    }
    #[must_use]
    pub fn took() -> &'static str {
        match language::now() {
            Language::Pt => "Levou um agente daqui",
            Language::En => "Moved an agent from here",
        }
    }
    #[must_use]
    pub fn brought() -> &'static str {
        match language::now() {
            Language::Pt => "Trouxe um agente para cá",
            Language::En => "Moved an agent here",
        }
    }
    #[must_use]
    pub fn saw_code() -> &'static str {
        match language::now() {
            Language::Pt => "Viu o código de uma pasta",
            Language::En => "Looked at the code in a folder",
        }
    }
}

pub mod used_went {
    use crate::language::{self, Language};

    #[must_use]
    pub fn done() -> &'static str {
        match language::now() {
            Language::Pt => "feito",
            Language::En => "done",
        }
    }
    #[must_use]
    pub fn not_done() -> &'static str {
        match language::now() {
            Language::Pt => "não deu certo",
            Language::En => "didn't work",
        }
    }
    #[must_use]
    pub fn refused() -> &'static str {
        match language::now() {
            Language::Pt => "recusado",
            Language::En => "refused",
        }
    }
    #[must_use]
    pub fn unknown() -> &'static str {
        match language::now() {
            Language::Pt => "a Bridge fechou antes de saber como acabou",
            Language::En => "Bridge closed before it knew how this ended",
        }
    }
}

pub mod used_holes {
    use crate::language::{self, Language};

    #[must_use]
    pub fn cut() -> &'static str {
        match language::now() {
            Language::Pt => "Falta o mais antigo: foram pedidos demais para guardar todos.",
            Language::En => "The oldest requests are missing: there were too many to keep.",
        }
    }
    #[must_use]
    pub fn lost(when: &str) -> String {
        match language::now() {
            Language::Pt => {
                format!("Pode faltar algum pedido: a Bridge não conseguiu gravar {when}.")
            }
            Language::En => {
                format!("Some requests may be missing: Bridge couldn't save them {when}.")
            }
        }
    }
    #[must_use]
    pub fn unread(when: &str) -> String {
        match language::now() {
            Language::Pt => format!(
                "Falta o que havia antes: a Bridge não conseguiu ler a lista {when}, e começou outra."
            ),
            Language::En => format!(
                "What came before is missing: Bridge couldn't read the list {when} and started a new one."
            ),
        }
    }
}

pub mod used_notice {
    use crate::language::{self, Language};

    #[must_use]
    pub fn title(name: &str) -> String {
        match language::now() {
            Language::Pt => format!("{name} usou este computador"),
            Language::En => format!("{name} used this computer"),
        }
    }
    #[must_use]
    pub fn someone() -> &'static str {
        match language::now() {
            Language::Pt => "Outro computador usou este",
            Language::En => "Another computer used this one",
        }
    }
    #[must_use]
    pub fn body() -> &'static str {
        match language::now() {
            Language::Pt => "Se não foi você, abra a Bridge e esqueça esse computador.",
            Language::En => "If this wasn't you, open Bridge and forget that computer.",
        }
    }
}
