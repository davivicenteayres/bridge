pub mod to_terminal {
    use crate::language::{self, Language};

    #[must_use]
    pub fn gone() -> &'static str {
        match language::now() {
            Language::Pt => "Esse agente fechou.",
            Language::En => "That agent has closed.",
        }
    }
    #[must_use]
    pub fn brought(name: &str) -> String {
        match language::now() {
            Language::Pt => format!("Trouxe o terminal de {name}."),
            Language::En => format!("The terminal of {name} is in front."),
        }
    }
}

pub mod to_terminal_on_mac {
    use crate::language::{self, Language};

    #[must_use]
    pub fn cannot_pick_tab(app: &str) -> String {
        match language::now() {
            Language::Pt => format!("Trouxe o {app} pra frente. Nele eu não sei escolher a aba."),
            Language::En => format!("{app} is in front. Bridge can't choose the tab in it."),
        }
    }
    #[must_use]
    pub fn no_permission(app: &str) -> String {
        match language::now() {
            Language::Pt => format!(
                "Trouxe o {app} pra frente. Pra ir na aba, a Bridge precisa da permissão de Automação (Ajustes do Sistema › Privacidade e Segurança › Automação)."
            ),
            Language::En => format!(
                "{app} is in front. To go to the tab, Bridge needs the Automation permission (System Settings › Privacy & Security › Automation)."
            ),
        }
    }
    #[must_use]
    pub fn tab_not_found(app: &str) -> String {
        match language::now() {
            Language::Pt => format!("Trouxe o {app} pra frente, mas não achei a aba desse agente."),
            Language::En => {
                format!("{app} is in front, but Bridge couldn't find this agent's tab.")
            }
        }
    }
    #[must_use]
    pub fn session_not_shown(app: &str) -> String {
        match language::now() {
            Language::Pt => format!(
                "Trouxe o {app} pra frente, mas ele não aceitou mudar de aba. Pra isso, ligue o Remote Control nos ajustes do app do {app}."
            ),
            Language::En => format!(
                "{app} is in front, but it didn't accept changing tabs. For that, turn on Remote Control in the {app} app's settings."
            ),
        }
    }
    #[must_use]
    pub fn no_app() -> &'static str {
        match language::now() {
            Language::Pt => "Não achei a janela de terminal desse agente.",
            Language::En => "Bridge couldn't find this agent's terminal window.",
        }
    }
    #[must_use]
    pub fn invalid() -> &'static str {
        match language::now() {
            Language::Pt => "Esse agente não tem um processo que a Bridge reconheça.",
            Language::En => "This agent has no process that Bridge recognizes.",
        }
    }
    #[must_use]
    pub fn not_a_session() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Esse agente não tem um id que a Bridge reconheça, então não dá pra abrir."
            }
            Language::En => "This agent has no ID that Bridge recognizes, so it can't be opened.",
        }
    }
    #[must_use]
    pub fn not_written(why: &str) -> String {
        match language::now() {
            Language::Pt => format!("Não consegui gravar o arquivo que abre o terminal: {why}"),
            Language::En => format!("Bridge couldn't save the file that opens the terminal: {why}"),
        }
    }
    #[must_use]
    pub fn allow() -> &'static str {
        match language::now() {
            Language::Pt => "Pra levar você até a aba do terminal onde um agente roda.",
            Language::En => "To take you to the terminal tab where an agent is running.",
        }
    }
}

pub mod to_terminal_on_windows {
    use crate::language::{self, Language};

    #[must_use]
    pub fn opens_only_on_windows() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Abrir no terminal pela Bridge é só no Windows. No Mac, copie o comando."
            }
            Language::En => {
                "Opening in the terminal from Bridge is only on Windows. On your Mac, copy the command."
            }
        }
    }
    #[must_use]
    pub fn goes_only_on_windows() -> &'static str {
        match language::now() {
            Language::Pt => "Ir pro terminal por aqui é só no Windows.",
            Language::En => "Going to the terminal from here is only on Windows.",
        }
    }
    #[must_use]
    pub fn no_claude() -> &'static str {
        match language::now() {
            Language::Pt => "Não achei o Claude Code neste computador.",
            Language::En => "Claude Code isn't on this computer.",
        }
    }
    #[must_use]
    pub fn already_open() -> &'static str {
        match language::now() {
            Language::Pt => {
                "O terminal desse agente já está aberto, mas não achei a janela dele. Se acabou de abrir, espere um instante."
            }
            Language::En => {
                "This agent's terminal is already open, but Bridge couldn't find its window. If it has just opened, wait a moment."
            }
        }
    }
    #[must_use]
    pub fn not_opened(why: &str) -> String {
        match language::now() {
            Language::Pt => format!("Não consegui abrir o terminal: {why}"),
            Language::En => format!("Bridge couldn't open the terminal: {why}"),
        }
    }
    #[must_use]
    pub fn opened(name: &str) -> String {
        match language::now() {
            Language::Pt => format!("Abri o agente {name} no terminal do Windows."),
            Language::En => format!("Agent {name} is open in the terminal on Windows."),
        }
    }
    #[must_use]
    pub fn not_found() -> &'static str {
        match language::now() {
            Language::Pt => "Não achei a janela do terminal desse agente.",
            Language::En => "Bridge couldn't find this agent's terminal window.",
        }
    }
    #[must_use]
    pub fn not_in_front() -> &'static str {
        match language::now() {
            Language::Pt => {
                "O Windows não deixou o terminal vir pra frente: ele está piscando na barra de tarefas."
            }
            Language::En => {
                "Windows didn't let the terminal come to the front: it is flashing in the taskbar."
            }
        }
    }
}
