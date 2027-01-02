pub mod demo_names {
    use crate::language::{self, Language};

    #[must_use]
    pub fn server() -> &'static str {
        match language::now() {
            Language::Pt => "Servidor",
            Language::En => "Server",
        }
    }
    #[must_use]
    pub fn cloud() -> &'static str {
        match language::now() {
            Language::Pt => "Nuvem",
            Language::En => "Cloud",
        }
    }
    #[must_use]
    pub fn meeting_room() -> &'static str {
        match language::now() {
            Language::Pt => "Computador da sala de reuniões",
            Language::En => "Meeting room computer",
        }
    }
    #[must_use]
    pub fn shop() -> &'static str {
        match language::now() {
            Language::Pt => "Loja",
            Language::En => "Shop",
        }
    }
    #[must_use]
    pub fn tower() -> &'static str {
        match language::now() {
            Language::Pt => "Torre",
            Language::En => "Tower",
        }
    }
    #[must_use]
    pub fn work_mac() -> &'static str {
        match language::now() {
            Language::Pt => "Mac do trabalho",
            Language::En => "Work Mac",
        }
    }
    #[must_use]
    pub fn living_room_mac() -> &'static str {
        match language::now() {
            Language::Pt => "Mac da sala",
            Language::En => "Living room Mac",
        }
    }
    #[must_use]
    pub fn bike_shop() -> &'static str {
        match language::now() {
            Language::Pt => "loja-de-bicicletas-painel-novo-b",
            Language::En => "bike-shop-new-dashboard-b",
        }
    }
}

pub mod demo_says {
    use crate::language::{self, Language};

    #[must_use]
    pub fn not_now() -> &'static str {
        match language::now() {
            Language::Pt => "Não responde agora",
            Language::En => "Not responding now",
        }
    }
    #[must_use]
    pub fn high(model: &str) -> String {
        match language::now() {
            Language::Pt => format!("{model} · esforço alto"),
            Language::En => format!("{model} · high effort"),
        }
    }
    #[must_use]
    pub fn medium(model: &str) -> String {
        match language::now() {
            Language::Pt => format!("{model} · esforço médio"),
            Language::En => format!("{model} · medium effort"),
        }
    }
    #[must_use]
    pub fn low(model: &str) -> String {
        match language::now() {
            Language::Pt => format!("{model} · esforço baixo"),
            Language::En => format!("{model} · low effort"),
        }
    }
    #[must_use]
    pub fn check_the_test() -> &'static str {
        match language::now() {
            Language::Pt => "Confere o teste e me diz se passou.",
            Language::En => "Check the test and tell me if it passed.",
        }
    }
    #[must_use]
    pub fn dirty_repo() -> &'static str {
        match language::now() {
            Language::Pt => {
                "o repo no Mac tem mudanças sem commit em ~/code/side-project; o código que vem do Windows precisa de um checkout limpo"
            }
            Language::En => {
                "the repo on your Mac has uncommitted changes in ~/code/side-project; the code coming from Windows needs a clean checkout"
            }
        }
    }
    #[must_use]
    pub fn still_working() -> &'static str {
        match language::now() {
            Language::Pt => "ainda trabalhando: side-project-b1",
            Language::En => "still working: side-project-b1",
        }
    }
    #[must_use]
    pub fn nobody_stopped() -> &'static str {
        match language::now() {
            Language::Pt => "Ninguém foi parado",
            Language::En => "No one was paused",
        }
    }
    #[must_use]
    pub fn back() -> &'static str {
        match language::now() {
            Language::Pt => "O Windows voltou ao trabalho: agentes retomados",
            Language::En => "Windows is back to work: agents resumed",
        }
    }
    #[must_use]
    pub fn free() -> &'static str {
        match language::now() {
            Language::Pt => "O Windows está livre · 26,6 GB livres de 31,8 GB",
            Language::En => "Everything on Windows is paused · 26.6 GB free of 31.8 GB",
        }
    }
    #[must_use]
    pub fn never_leaves() -> &'static str {
        match language::now() {
            Language::Pt => "nunca sai daqui",
            Language::En => "it never leaves this computer",
        }
    }
    #[must_use]
    pub fn dirty_on_windows() -> &'static str {
        match language::now() {
            Language::Pt => "A pasta docs no Windows tem mudanças sem commit.",
            Language::En => "The docs folder on Windows has uncommitted changes.",
        }
    }
    #[must_use]
    pub fn checking() -> &'static str {
        match language::now() {
            Language::Pt => "conferindo",
            Language::En => "checking",
        }
    }
    #[must_use]
    pub fn moving() -> &'static str {
        match language::now() {
            Language::Pt => "mudando",
            Language::En => "moving",
        }
    }
    #[must_use]
    pub fn ready() -> &'static str {
        match language::now() {
            Language::Pt => "pronto",
            Language::En => "done",
        }
    }
}

pub mod demo_asks {
    use crate::language::{self, Language};

    #[must_use]
    pub fn to_windows() -> &'static str {
        match language::now() {
            Language::Pt => "O agente sai do Mac e abre no Windows.",
            Language::En => "The agent moves from your Mac to Windows.",
        }
    }
    #[must_use]
    pub fn several_to_windows() -> &'static str {
        match language::now() {
            Language::Pt => "Os agentes saem do Mac e abrem no Windows.",
            Language::En => "The agents move from your Mac to Windows.",
        }
    }
    #[must_use]
    pub fn to_mac() -> &'static str {
        match language::now() {
            Language::Pt => "O agente sai do Windows e abre no Mac.",
            Language::En => "The agent moves from Windows to your Mac.",
        }
    }
    #[must_use]
    pub fn stops() -> &'static str {
        match language::now() {
            Language::Pt => "O agente para no Mac.",
            Language::En => "The agent stops on your Mac.",
        }
    }
    #[must_use]
    pub fn message() -> &'static str {
        match language::now() {
            Language::Pt => "O agente do Mac recebe a mensagem.",
            Language::En => "The agent on your Mac gets the message.",
        }
    }
    #[must_use]
    pub fn park_now() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Os agentes do Mac param já, sem esperar um ponto seguro, e ficam guardados pra religar."
            }
            Language::En => {
                "The agents on your Mac are paused right away, without waiting for a safe point, and kept to resume."
            }
        }
    }
    #[must_use]
    pub fn park() -> &'static str {
        match language::now() {
            Language::Pt => "Os agentes do Mac param e ficam guardados pra religar.",
            Language::En => "The agents on your Mac are paused and kept to resume.",
        }
    }
    #[must_use]
    pub fn start() -> &'static str {
        match language::now() {
            Language::Pt => "Um agente novo abre em segundo plano no Mac.",
            Language::En => "A new agent starts in the background on your Mac.",
        }
    }
    #[must_use]
    pub fn resume() -> &'static str {
        match language::now() {
            Language::Pt => "Os agentes guardados voltam a rodar no Mac.",
            Language::En => "The paused agents resume on your Mac.",
        }
    }
    #[must_use]
    pub fn nothing_changes() -> &'static str {
        match language::now() {
            Language::Pt => "Demonstração: nada muda no Mac.",
            Language::En => "Demo: nothing changes on your Mac.",
        }
    }
}

pub mod demo_cards {
    use crate::language::{self, Language};

    #[must_use]
    pub fn parks(names: &str) -> String {
        match language::now() {
            Language::Pt => format!("Estaciona 2 agentes: {names}."),
            Language::En => format!("Pauses 2 agents: {names}."),
        }
    }
    #[must_use]
    pub fn stays_free() -> &'static str {
        match language::now() {
            Language::Pt => "O Mac fica livre até você religar.",
            Language::En => "Everything on your Mac stays paused until you resume.",
        }
    }
    #[must_use]
    pub fn to_agent(name: &str) -> String {
        match language::now() {
            Language::Pt => format!("Enviar uma mensagem ao agente {name} no Mac"),
            Language::En => format!("Send a message to agent {name} on your Mac"),
        }
    }
    #[must_use]
    pub fn folder(folder: &str) -> String {
        match language::now() {
            Language::Pt => format!("Pasta: {folder}"),
            Language::En => format!("Folder: {folder}"),
        }
    }
    #[must_use]
    pub fn skips(name: &str) -> String {
        match language::now() {
            Language::Pt => format!("Preset: {name} (age sem pedir confirmação)"),
            Language::En => format!("Preset: {name} (works without asking for confirmation)"),
        }
    }
    #[must_use]
    pub fn size(total: &str) -> String {
        match language::now() {
            Language::Pt => format!("Mensagem de {total} caracteres"),
            Language::En => format!("Message of {total} characters"),
        }
    }
    #[must_use]
    pub fn named(name: &str) -> String {
        match language::now() {
            Language::Pt => format!("Nome: {name}"),
            Language::En => format!("Name: {name}"),
        }
    }
    #[must_use]
    pub fn first_message(total: &str) -> String {
        match language::now() {
            Language::Pt => format!("Com mensagem inicial, de {total} caracteres"),
            Language::En => format!("With a first message of {total} characters"),
        }
    }
    #[must_use]
    pub fn review() -> &'static str {
        match language::now() {
            Language::Pt => "Oi! Revisa o projeto e me diz o que falta.",
            Language::En => "Hi! Review the project and tell me what's missing.",
        }
    }
    #[must_use]
    pub fn review_step(step: &str) -> String {
        match language::now() {
            Language::Pt => format!("{step}. Confere a parte {step} e anota o que achar."),
            Language::En => format!("{step}. Check part {step} and write down what you find."),
        }
    }
    #[must_use]
    pub fn message_end() -> &'static str {
        match language::now() {
            Language::Pt => "Fim da mensagem.",
            Language::En => "End of the message.",
        }
    }
    #[must_use]
    pub fn last_step() -> &'static str {
        match language::now() {
            Language::Pt => "Retomando no Mac",
            Language::En => "Resuming on your Mac",
        }
    }
}
