pub mod language_card {
    use crate::language::{self, Language};

    #[must_use]
    pub fn title() -> &'static str {
        match language::now() {
            Language::Pt => "Língua",
            Language::En => "Language",
        }
    }
    #[must_use]
    pub fn system() -> &'static str {
        match language::now() {
            Language::Pt => "Sistema",
            Language::En => "System",
        }
    }
    #[must_use]
    pub fn portuguese() -> &'static str {
        match language::now() {
            Language::Pt => "Português",
            Language::En => "Português",
        }
    }
    #[must_use]
    pub fn english() -> &'static str {
        match language::now() {
            Language::Pt => "English",
            Language::En => "English",
        }
    }
    #[must_use]
    pub fn not_saved() -> &'static str {
        match language::now() {
            Language::Pt => "Não consegui guardar a língua.",
            Language::En => "Bridge couldn't save the language.",
        }
    }
}

pub mod opens {
    use crate::language::{self, Language};

    #[must_use]
    pub fn no_answer() -> &'static str {
        match language::now() {
            Language::Pt => {
                "A Bridge que já está aberta não respondeu, por isso esta não abriu. Espere um pouco e abra de novo. Se continuar assim, reinicie o Windows."
            }
            Language::En => {
                "The Bridge that is already open didn't answer, so this one didn't open. Wait a moment and open it again. If it keeps happening, restart Windows."
            }
        }
    }
    #[must_use]
    pub fn still_closing() -> &'static str {
        match language::now() {
            Language::Pt => {
                "A Bridge que você fechou ainda não terminou de sair, por isso esta não abriu. Espere um pouco e abra de novo. Se continuar assim, reinicie o Windows."
            }
            Language::En => {
                "The Bridge you closed hasn't finished quitting, so this one didn't open. Wait a moment and open it again. If it keeps happening, restart Windows."
            }
        }
    }
    #[must_use]
    pub fn no_screen() -> &'static str {
        match language::now() {
            Language::Pt => {
                "A Bridge não conseguiu abrir a tela. Use o Sair do ícone da Bridge na bandeja e abra a Bridge de novo."
            }
            Language::En => {
                "Bridge couldn't open its screen. Use Quit on the Bridge icon in the tray, then open Bridge again."
            }
        }
    }
}

pub mod here_now {
    use crate::language::{self, Language};

    #[must_use]
    pub fn you_are_on(computer: &str) -> String {
        match language::now() {
            Language::Pt => format!("Você está no {computer}."),
            Language::En => format!("You're on {computer}."),
        }
    }
    #[must_use]
    pub fn unknown() -> &'static str {
        match language::now() {
            Language::Pt => {
                "A Bridge não conseguiu saber em que computador está. Feche e abra de novo."
            }
            Language::En => {
                "Bridge couldn't tell which computer it's on. Close it and open it again."
            }
        }
    }
    #[must_use]
    pub fn version(version: &str) -> String {
        match language::now() {
            Language::Pt => format!("Versão {version}"),
            Language::En => format!("Version {version}"),
        }
    }
    #[must_use]
    pub fn version_of(day: &str, version: &str) -> String {
        match language::now() {
            Language::Pt => format!("Versão de {day} ({version})"),
            Language::En => format!("Version from {day} ({version})"),
        }
    }
}

pub mod in_sight {
    use crate::language::{self, Language};

    #[must_use]
    pub fn cut() -> &'static str {
        match language::now() {
            Language::Pt => "Os seus outros computadores não veem este. Confira a conta no Perfil.",
            Language::En => {
                "Your other computers can't see this one. Check your account in Profile."
            }
        }
    }
    #[must_use]
    pub fn no_one() -> &'static str {
        match language::now() {
            Language::Pt => "Nenhum dos seus outros computadores está vendo este agora.",
            Language::En => "None of your other computers can see this one right now.",
        }
    }
    #[must_use]
    pub fn by_one(name: &str) -> String {
        match language::now() {
            Language::Pt => format!("À vista de “{name}”"),
            Language::En => format!("Visible to “{name}”"),
        }
    }
    #[must_use]
    pub fn by_several(seeing: &str) -> String {
        match language::now() {
            Language::Pt => format!("À vista de {seeing} computadores"),
            Language::En => format!("Visible to {seeing} computers"),
        }
    }
}

pub mod mac_ready {
    use crate::language::{self, Language};

    #[must_use]
    pub fn on_battery() -> &'static str {
        match language::now() {
            Language::Pt => "O Mac está na bateria. Ligue na tomada pra trazer agentes.",
            Language::En => "Your Mac is on battery. Plug it in to move agents here.",
        }
    }
    #[must_use]
    pub fn lid_sleeps() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Sem monitor externo, fechar a tampa faz o Mac dormir, e os agentes param até abrir de novo."
            }
            Language::En => {
                "Without an external display, closing the lid puts your Mac to sleep, and the agents stop until you open it again."
            }
        }
    }
}

pub mod doing_elsewhere {
    use crate::language::{self, Language};

    #[must_use]
    pub fn waits() -> &'static str {
        match language::now() {
            Language::Pt => "Um pedido no Windows espera a sua resposta.",
            Language::En => "A request on Windows is waiting for your answer.",
        }
    }
    #[must_use]
    pub fn going() -> &'static str {
        match language::now() {
            Language::Pt => "Um pedido no Windows ainda está em andamento.",
            Language::En => "A request on Windows is still running.",
        }
    }
    #[must_use]
    pub fn over() -> &'static str {
        match language::now() {
            Language::Pt => "Um pedido no Windows terminou. Veja o resultado.",
            Language::En => "A request on Windows has finished. See the result.",
        }
    }
    #[must_use]
    pub fn draft() -> &'static str {
        match language::now() {
            Language::Pt => "Você começou uma mensagem para um agente do Windows.",
            Language::En => "You started a message to an agent on Windows.",
        }
    }
}

pub mod key_registered {
    use crate::language::{self, Language};

    #[must_use]
    pub fn reason(code: &str) -> String {
        match language::now() {
            Language::Pt => format!("registrar a chave do Windows Hello com o código {code}"),
            Language::En => format!("register the Windows Hello key with the code {code}"),
        }
    }
    #[must_use]
    pub fn not_confirmed() -> &'static str {
        match language::now() {
            Language::Pt => "O Mac não confirmou que é você. A chave não foi registrada.",
            Language::En => "The Mac didn't confirm it's you. The key wasn't registered.",
        }
    }
    #[must_use]
    pub fn canceled() -> &'static str {
        match language::now() {
            Language::Pt => "A confirmação foi cancelada. A chave não foi registrada.",
            Language::En => "The confirmation was canceled. The key wasn't registered.",
        }
    }
    #[must_use]
    pub fn no_lock() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Este Mac não tem senha nem Touch ID para confirmar que é você. A chave não foi registrada."
            }
            Language::En => {
                "This Mac has no password and no Touch ID to confirm it's you. The key wasn't registered."
            }
        }
    }
    #[must_use]
    pub fn added(key: &str) -> String {
        match language::now() {
            Language::Pt => format!("Chave \"{key}\" registrada."),
            Language::En => format!("Key “{key}” registered."),
        }
    }
    #[must_use]
    pub fn expired() -> &'static str {
        match language::now() {
            Language::Pt => "O pedido venceu. Peça o registro de novo na Bridge do Windows.",
            Language::En => "The request expired. Ask to register again in Bridge on Windows.",
        }
    }
    #[must_use]
    pub fn not_removed(why: &str) -> String {
        match language::now() {
            Language::Pt => format!("Não consegui tirar a chave ({why})."),
            Language::En => format!("Bridge couldn't remove the key ({why})."),
        }
    }
}

pub mod windows_files {
    use crate::language::{self, Language};

    #[must_use]
    pub fn invalid_path(path: &str) -> String {
        match language::now() {
            Language::Pt => format!("Caminho inválido pro Windows: {path}"),
            Language::En => format!("Not a valid path on Windows: {path}"),
        }
    }
    #[must_use]
    pub fn no_answer() -> &'static str {
        match language::now() {
            Language::Pt => "O Windows não respondeu.",
            Language::En => "Windows didn't answer.",
        }
    }
    #[must_use]
    pub fn too_long() -> &'static str {
        match language::now() {
            Language::Pt => "O Windows demorou demais.",
            Language::En => "Windows took too long.",
        }
    }
    #[must_use]
    pub fn exists(path: &str) -> String {
        match language::now() {
            Language::Pt => format!("Já existe: {path}"),
            Language::En => format!("Already exists: {path}"),
        }
    }
    #[must_use]
    pub fn missing(path: &str) -> String {
        match language::now() {
            Language::Pt => format!("Não achei: {path}"),
            Language::En => format!("Not found: {path}"),
        }
    }
    #[must_use]
    pub fn changed(path: &str) -> String {
        match language::now() {
            Language::Pt => format!("{path} chegou diferente do que saiu (o hash não confere)."),
            Language::En => {
                format!("{path} arrived different from what was sent (the hash doesn't match).")
            }
        }
    }
    #[must_use]
    pub fn unknown_answer() -> &'static str {
        match language::now() {
            Language::Pt => "O Windows respondeu num formato que não conheço.",
            Language::En => "Windows answered in a format Bridge doesn't know.",
        }
    }
    #[must_use]
    pub fn invalid_mac_path(path: &str) -> String {
        match language::now() {
            Language::Pt => format!("Caminho do Mac inválido: {path}"),
            Language::En => format!("Not a valid path on your Mac: {path}"),
        }
    }
    #[must_use]
    pub fn not_created(path: &str, why: &str) -> String {
        match language::now() {
            Language::Pt => format!("Não consegui criar {path} no Mac: {why}"),
            Language::En => format!("Bridge couldn't create {path} on your Mac: {why}"),
        }
    }
    #[must_use]
    pub fn not_written(path: &str, why: &str) -> String {
        match language::now() {
            Language::Pt => format!("Não consegui gravar {path} no Mac: {why}"),
            Language::En => format!("Bridge couldn't save {path} on your Mac: {why}"),
        }
    }
    #[must_use]
    pub fn not_erased(path: &str) -> String {
        match language::now() {
            Language::Pt => format!("Não consegui apagar {path} no Windows."),
            Language::En => format!("Bridge couldn't delete {path} on Windows."),
        }
    }
    #[must_use]
    pub fn exited(code: &str) -> String {
        match language::now() {
            Language::Pt => format!("O Windows saiu com erro {code}"),
            Language::En => format!("Windows exited with error {code}"),
        }
    }
    #[must_use]
    pub fn home_closed() -> &'static str {
        match language::now() {
            Language::Pt => "A Bridge não usa o acesso de casa ao Windows.",
            Language::En => "Bridge isn't using the SSH link to Windows.",
        }
    }
}
