pub mod past_pauses {
    use crate::language::{self, Language};

    #[must_use]
    pub fn title() -> &'static str {
        match language::now() {
            Language::Pt => "Histórico",
            Language::En => "History",
        }
    }
    #[must_use]
    pub fn about() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Cada vez que o Windows foi liberado, quem estava rodando e quem voltou"
            }
            Language::En => {
                "Each time everything on Windows was paused, which agents were running and which came back"
            }
        }
    }
    #[must_use]
    pub fn reading() -> &'static str {
        match language::now() {
            Language::Pt => "Lendo o histórico…",
            Language::En => "Reading the history…",
        }
    }
    #[must_use]
    pub fn none() -> &'static str {
        match language::now() {
            Language::Pt => "O Windows ainda não foi liberado nenhuma vez",
            Language::En => "Windows hasn't been paused yet",
        }
    }
    #[must_use]
    pub fn shows_here() -> &'static str {
        match language::now() {
            Language::Pt => "Aparece aqui cada vez que ele for liberado.",
            Language::En => "Each pause shows here.",
        }
    }
    #[must_use]
    pub fn shows_here_by_bridge() -> &'static str {
        match language::now() {
            Language::Pt => "Aparece aqui cada vez que ele for liberado pela Bridge.",
            Language::En => "Each pause made from Bridge shows here.",
        }
    }
    #[must_use]
    pub fn none_ran() -> &'static str {
        match language::now() {
            Language::Pt => "Nenhum agente rodava",
            Language::En => "No agents were running",
        }
    }
    #[must_use]
    pub fn still_open(since: &str) -> String {
        match language::now() {
            Language::Pt => format!("Desde {since} · o Windows ainda está livre"),
            Language::En => format!("Since {since} · Windows is still paused"),
        }
    }
    #[must_use]
    pub fn never_resumed(since: &str) -> String {
        match language::now() {
            Language::Pt => format!("{since} · terminou sem retomar"),
            Language::En => format!("{since} · ended without resuming"),
        }
    }
    #[must_use]
    pub fn waiting(count: usize) -> String {
        if count == 1 {
            match language::now() {
                Language::Pt => format!("{count} agente esperando"),
                Language::En => format!("{count} agent waiting"),
            }
        } else {
            match language::now() {
                Language::Pt => format!("{count} agentes esperando"),
                Language::En => format!("{count} agents waiting"),
            }
        }
    }
    #[must_use]
    pub fn came_back(back: &str, all: &str) -> String {
        match language::now() {
            Language::Pt => format!("{back} de {all} voltaram"),
            Language::En => format!("{back} of {all} came back"),
        }
    }
    #[must_use]
    pub fn returned() -> &'static str {
        match language::now() {
            Language::Pt => "voltou",
            Language::En => "came back",
        }
    }
    #[must_use]
    pub fn not_seen() -> &'static str {
        match language::now() {
            Language::Pt => "sem sinal",
            Language::En => "not seen",
        }
    }
    #[must_use]
    pub fn pending() -> &'static str {
        match language::now() {
            Language::Pt => "esperando",
            Language::En => "waiting",
        }
    }
    #[must_use]
    pub fn not_closed(why: &str) -> String {
        match language::now() {
            Language::Pt => format!("Não consegui fechar as entradas abertas do histórico: {why}"),
            Language::En => format!("Bridge couldn't close the open entries in the history: {why}"),
        }
    }
}

pub mod times {
    use crate::language::{self, Language};

    #[must_use]
    pub fn just_now() -> &'static str {
        match language::now() {
            Language::Pt => "agora",
            Language::En => "now",
        }
    }
    #[must_use]
    pub fn under_minute() -> &'static str {
        match language::now() {
            Language::Pt => "menos de 1 min",
            Language::En => "less than 1 min",
        }
    }
    #[must_use]
    pub fn today(time: &str) -> String {
        match language::now() {
            Language::Pt => format!("hoje {time}"),
            Language::En => format!("today {time}"),
        }
    }
    #[must_use]
    pub fn ago(time: &str) -> String {
        match language::now() {
            Language::Pt => format!("há {time}"),
            Language::En => format!("{time} ago"),
        }
    }
    #[must_use]
    pub fn yesterday(time: &str) -> String {
        match language::now() {
            Language::Pt => format!("ontem {time}"),
            Language::En => format!("yesterday {time}"),
        }
    }
}

pub mod past_pauses_file {
    use crate::language::{self, Language};

    #[must_use]
    pub fn not_written(why: &str) -> String {
        match language::now() {
            Language::Pt => format!("Não consegui gravar o histórico: {why}"),
            Language::En => format!("Bridge couldn't save the history: {why}"),
        }
    }
    #[must_use]
    pub fn no_folder() -> &'static str {
        match language::now() {
            Language::Pt => "o caminho do histórico não tem pasta",
            Language::En => "the path of the history has no folder",
        }
    }
}
