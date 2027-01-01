pub mod erase_ask {
    use crate::language::{self, Language};

    #[must_use]
    pub fn title() -> &'static str {
        match language::now() {
            Language::Pt => "Apagar os dados da Bridge neste computador",
            Language::En => "Erase Bridge's data on this computer",
        }
    }
    #[must_use]
    pub fn about() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Para vender, dar ou começar de novo. O que é seu fica: os agentes, as conversas e o código."
            }
            Language::En => {
                "For selling it, giving it away or starting over. What's yours stays: agents, conversations and code."
            }
        }
    }
    #[must_use]
    pub fn button() -> &'static str {
        match language::now() {
            Language::Pt => "Apagar…",
            Language::En => "Erase…",
        }
    }
    #[must_use]
    pub fn question() -> &'static str {
        match language::now() {
            Language::Pt => "Apagar os dados da Bridge neste computador?",
            Language::En => "Erase Bridge's data on this computer?",
        }
    }
    #[must_use]
    pub fn goes_title() -> &'static str {
        match language::now() {
            Language::Pt => "O que sai",
            Language::En => "What goes",
        }
    }
    #[must_use]
    pub fn goes_links() -> &'static str {
        match language::now() {
            Language::Pt => "As ligações com os seus outros computadores. Este sai da sua conta.",
            Language::En => {
                "The links with your other computers. This one is signed out of your account."
            }
        }
    }
    #[must_use]
    pub fn goes_settings() -> &'static str {
        match language::now() {
            Language::Pt => "As chaves, os presets, os ajustes, o histórico e o log.",
            Language::En => "Keys, presets, settings, history and the log.",
        }
    }
    #[must_use]
    pub fn goes_opens() -> &'static str {
        match language::now() {
            Language::Pt => "Abrir a Bridge com o computador.",
            Language::En => "Opening Bridge when the computer starts.",
        }
    }
    #[must_use]
    pub fn stays_title() -> &'static str {
        match language::now() {
            Language::Pt => "O que fica",
            Language::En => "What stays",
        }
    }
    #[must_use]
    pub fn stays_agents() -> &'static str {
        match language::now() {
            Language::Pt => "Os agentes abertos, as conversas e o código.",
            Language::En => "Running agents, conversations and code.",
        }
    }
    #[must_use]
    pub fn stays_program() -> &'static str {
        match language::now() {
            Language::Pt => "O programa. Ele fecha no fim.",
            Language::En => "The app. It closes at the end.",
        }
    }
    #[must_use]
    pub fn warning() -> &'static str {
        match language::now() {
            Language::Pt => "Não dá para desfazer.",
            Language::En => "This can't be undone.",
        }
    }
    #[must_use]
    pub fn confirm() -> &'static str {
        match language::now() {
            Language::Pt => "Apagar",
            Language::En => "Erase",
        }
    }
    #[must_use]
    pub fn busy() -> &'static str {
        match language::now() {
            Language::Pt => "Apagando…",
            Language::En => "Erasing…",
        }
    }
}

pub mod erase_told {
    use crate::language::{self, Language};

    #[must_use]
    pub fn not_opened() -> &'static str {
        match language::now() {
            Language::Pt => "Não consegui abrir o programa que apaga os dados. Nada foi apagado.",
            Language::En => {
                "Bridge couldn't open the program that erases the data. Nothing was erased."
            }
        }
    }
    #[must_use]
    pub fn not_sure() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Não sei se os dados foram todos apagados. Feche a Bridge, abra de novo e confira."
            }
            Language::En => {
                "Bridge can't tell whether all the data was erased. Quit Bridge, open it again and check."
            }
        }
    }
    #[must_use]
    pub fn still_opens() -> &'static str {
        match language::now() {
            Language::Pt => {
                "O Mac ainda abre a Bridge sozinho. Tire-a em Ajustes do Sistema, Geral, Itens de Início."
            }
            Language::En => {
                "Your Mac still opens Bridge by itself. Remove it in System Settings, General, Login Items."
            }
        }
    }
    #[must_use]
    pub fn closes() -> &'static str {
        match language::now() {
            Language::Pt => "A Bridge fecha agora.",
            Language::En => "Bridge closes now.",
        }
    }
}

pub mod erase_done {
    use crate::language::{self, Language};

    #[must_use]
    pub fn had_none() -> &'static str {
        match language::now() {
            Language::Pt => "A Bridge não tinha dados neste computador.",
            Language::En => "Bridge had no data on this computer.",
        }
    }
    #[must_use]
    pub fn erased() -> &'static str {
        match language::now() {
            Language::Pt => "Os dados da Bridge foram apagados deste computador.",
            Language::En => "Bridge's data was erased from this computer.",
        }
    }
    #[must_use]
    pub fn still_in_the_account() -> &'static str {
        match language::now() {
            Language::Pt => {
                "O servidor não respondeu: este computador ainda aparece na conta. Tire-o dela em outro computador seu."
            }
            Language::En => {
                "The server didn't answer: this computer still shows in your account. Remove it from another computer of yours."
            }
        }
    }
    #[must_use]
    pub fn others_show_it() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Nos seus outros computadores ele ainda aparece, sem ligação, até você escolher Esquecer."
            }
            Language::En => {
                "Your other computers still show it, not linked, until you choose Forget."
            }
        }
    }
    #[must_use]
    pub fn key_left() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Uma chave deste computador não saiu. A Bridge tenta de novo quando for aberta."
            }
            Language::En => {
                "One of this computer's keys wasn't deleted. Bridge tries again the next time it opens."
            }
        }
    }
    #[must_use]
    pub fn log_left(place: &str) -> String {
        match language::now() {
            Language::Pt => format!("O log ficou em {place}."),
            Language::En => format!("The log is still in {place}."),
        }
    }
}

pub mod erase_not {
    use crate::language::{self, Language};

    #[must_use]
    pub fn nothing() -> &'static str {
        match language::now() {
            Language::Pt => "Nada foi apagado.",
            Language::En => "Nothing was erased.",
        }
    }
    #[must_use]
    pub fn administrator() -> &'static str {
        match language::now() {
            Language::Pt => "A Bridge não apaga os dados como administrador. Nada foi apagado.",
            Language::En => "Bridge doesn't erase its data as administrator. Nothing was erased.",
        }
    }
    #[must_use]
    pub fn shortcut(place: &str) -> String {
        match language::now() {
            Language::Pt => format!(
                "A pasta de dados da Bridge é um atalho para {place}, e eu não apago o que está em outro lugar."
            ),
            Language::En => format!(
                "Bridge's data folder is a shortcut to {place}, and Bridge doesn't erase what's somewhere else."
            ),
        }
    }
    #[must_use]
    pub fn open_terminal() -> &'static str {
        match language::now() {
            Language::Pt => {
                "A Bridge ainda está aberta em outro terminal. Feche-a e tente de novo."
            }
            Language::En => "Bridge is still open in another terminal. Close it and try again.",
        }
    }
    #[must_use]
    pub fn open_here() -> &'static str {
        match language::now() {
            Language::Pt => {
                "A Bridge ainda está aberta neste computador, ou outro programa usa os arquivos dela. Feche-os e tente de novo."
            }
            Language::En => {
                "Bridge is still open on this computer, or another program is using its files. Close them and try again."
            }
        }
    }
    #[must_use]
    pub fn updating() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Uma atualização da Bridge ficou pela metade. Rode antes: bridge-host install"
            }
            Language::En => "A Bridge update was left unfinished. First run: bridge-host install",
        }
    }
    #[must_use]
    pub fn disk() -> &'static str {
        match language::now() {
            Language::Pt => "O disco não deixou mexer nos dados da Bridge. Tente de novo.",
            Language::En => "The disk didn't let Bridge change its data. Try again.",
        }
    }
    #[must_use]
    pub fn halfway() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Comecei a apagar os dados da Bridge e não acabei. Tente de novo, ou abra a Bridge: ela acaba sozinha."
            }
            Language::En => {
                "Bridge started erasing its data and didn't finish. Try again, or open Bridge: it finishes by itself."
            }
        }
    }
    #[must_use]
    pub fn moving_terminal() -> &'static str {
        match language::now() {
            Language::Pt => "Espere acabar, ou recomece antes: bridge-host start-over",
            Language::En => "Wait for it to finish, or start over first: bridge-host start-over",
        }
    }
    #[must_use]
    pub fn moving_here() -> &'static str {
        match language::now() {
            Language::Pt => "Espere acabar, ou resolva no cartão do agente, na aba Ponte.",
            Language::En => {
                "Wait for it to finish, or sort it out on the agent's card, in the Computers tab."
            }
        }
    }
    #[must_use]
    pub fn unread_terminal() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Não consigo ler o registro de uma mudança de agente. Ponha-o de lado antes: bridge-host install --set-aside"
            }
            Language::En => {
                "Bridge can't read the record of an agent's move. Set it aside first: bridge-host install --set-aside"
            }
        }
    }
    #[must_use]
    pub fn unread_here() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Não consigo ler o registro de uma mudança de agente. Ponha-o de lado na aba Ponte e tente de novo."
            }
            Language::En => {
                "Bridge can't read the record of an agent's move. Set it aside in the Computers tab and try again."
            }
        }
    }
    #[must_use]
    pub fn from_windows(place: &str) -> String {
        match language::now() {
            Language::Pt => format!(
                "Há agentes que vieram do Windows e não voltaram. Devolva-os, ou tire os arquivos deles daqui: {place}"
            ),
            Language::En => format!(
                "Some agents came from Windows and haven't gone back. Send them back, or move their files out of here: {place}"
            ),
        }
    }
    #[must_use]
    pub fn parked(place: &str) -> String {
        match language::now() {
            Language::Pt => format!(
                "Há agentes parados à espera de voltar. Traga-os de volta, ou tire a lista deles daqui: {place}"
            ),
            Language::En => format!(
                "Some agents are paused, waiting to come back. Bring them back, or move their list out of here: {place}"
            ),
        }
    }
    #[must_use]
    pub fn work(place: &str) -> String {
        match language::now() {
            Language::Pt => format!(
                "Há trabalho seu guardado aqui. Mude a pasta de lugar, ou apague-a, e tente de novo: {place}"
            ),
            Language::En => format!(
                "Some of your work is kept here. Move the folder somewhere else, or delete it, and try again: {place}"
            ),
        }
    }
}

pub mod erase_leaves {
    use crate::language::{self, Language};

    #[must_use]
    pub fn kept() -> &'static str {
        match language::now() {
            Language::Pt => "Os dados da Bridge ficaram neste computador.",
            Language::En => "Bridge's data is still on this computer.",
        }
    }
    #[must_use]
    pub fn administrator() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Os dados da Bridge ficaram neste computador: ela não os apaga como administrador."
            }
            Language::En => {
                "Bridge's data is still on this computer: Bridge doesn't erase it as administrator."
            }
        }
    }
    #[must_use]
    pub fn shortcut() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Os dados da Bridge ficaram neste computador, porque a pasta deles é um atalho para outro lugar:"
            }
            Language::En => {
                "Bridge's data is still on this computer, because its folder is a shortcut to somewhere else:"
            }
        }
    }
    #[must_use]
    pub fn open() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Os dados da Bridge ficaram neste computador, porque a Bridge ou outro programa ainda usa os arquivos dela."
            }
            Language::En => {
                "Bridge's data is still on this computer, because Bridge or another program is using its files."
            }
        }
    }
    #[must_use]
    pub fn updating() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Os dados da Bridge ficaram neste computador, porque uma atualização ficou pela metade."
            }
            Language::En => {
                "Bridge's data is still on this computer, because an update was left unfinished."
            }
        }
    }
    #[must_use]
    pub fn disk() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Os dados da Bridge ficaram neste computador, porque o disco não deixou mexer neles."
            }
            Language::En => {
                "Bridge's data is still on this computer, because the disk didn't let Bridge change it."
            }
        }
    }
    #[must_use]
    pub fn work_in_one() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Os dados da Bridge ficaram neste computador, porque há trabalho seu guardado aqui:"
            }
            Language::En => {
                "Bridge's data is still on this computer, because some of your work is kept here:"
            }
        }
    }
    #[must_use]
    pub fn work_in_many() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Os dados da Bridge ficaram neste computador, porque há trabalho seu guardado nestas pastas:"
            }
            Language::En => {
                "Bridge's data is still on this computer, because some of your work is kept in these folders:"
            }
        }
    }
    #[must_use]
    pub fn halfway() -> &'static str {
        match language::now() {
            Language::Pt => "Comecei a apagar os dados da Bridge e não acabei.",
            Language::En => "Bridge started erasing its data and didn't finish.",
        }
    }
    #[must_use]
    pub fn unread() -> &'static str {
        match language::now() {
            Language::Pt => "Não consigo ler o registro de uma mudança de agente.",
            Language::En => "Bridge can't read the record of an agent's move.",
        }
    }
    #[must_use]
    pub fn from_windows() -> &'static str {
        match language::now() {
            Language::Pt => "Há agentes que vieram do Windows e não voltaram.",
            Language::En => "Some agents came from Windows and haven't gone back.",
        }
    }
    #[must_use]
    pub fn parked() -> &'static str {
        match language::now() {
            Language::Pt => "Há agentes parados à espera de voltar.",
            Language::En => "Some agents are paused, waiting to come back.",
        }
    }
    #[must_use]
    pub fn work() -> &'static str {
        match language::now() {
            Language::Pt => "Há trabalho seu guardado aqui:",
            Language::En => "Some of your work is kept here:",
        }
    }
    #[must_use]
    pub fn later() -> &'static str {
        match language::now() {
            Language::Pt => {
                "O programa sai agora. Para apagar os dados depois, instale a Bridge de novo e abra os Ajustes."
            }
            Language::En => {
                "The app is removed now. To erase the data later, install Bridge again and open Settings."
            }
        }
    }
    #[must_use]
    pub fn later_moves_one() -> &'static str {
        match language::now() {
            Language::Pt => {
                "O programa sai agora. Para apagar os dados depois, mude essa pasta de lugar, instale a Bridge de novo e abra os Ajustes."
            }
            Language::En => {
                "The app is removed now. To erase the data later, move that folder somewhere else, install Bridge again and open Settings."
            }
        }
    }
    #[must_use]
    pub fn later_moves_many() -> &'static str {
        match language::now() {
            Language::Pt => {
                "O programa sai agora. Para apagar os dados depois, mude essas pastas de lugar, instale a Bridge de novo e abra os Ajustes."
            }
            Language::En => {
                "The app is removed now. To erase the data later, move those folders somewhere else, install Bridge again and open Settings."
            }
        }
    }
    #[must_use]
    pub fn later_solves() -> &'static str {
        match language::now() {
            Language::Pt => {
                "O programa sai agora. Para apagar os dados depois, instale a Bridge de novo, resolva isto e abra os Ajustes."
            }
            Language::En => {
                "The app is removed now. To erase the data later, install Bridge again, sort this out and open Settings."
            }
        }
    }
    #[must_use]
    pub fn finishes() -> &'static str {
        match language::now() {
            Language::Pt => {
                "O programa sai agora. Para acabar, instale a Bridge de novo e abra-a: ela acaba sozinha."
            }
            Language::En => {
                "The app is removed now. To finish, install Bridge again and open it: it finishes by itself."
            }
        }
    }
}

pub mod erase_terminal {
    use crate::language::{self, Language};

    #[must_use]
    pub fn goes() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Sai deste computador: as pontes, as chaves, a conta, os ajustes e o serviço da Bridge."
            }
            Language::En => {
                "What goes from this computer: links, keys, the account, settings and the Bridge service."
            }
        }
    }
    #[must_use]
    pub fn stays() -> &'static str {
        match language::now() {
            Language::Pt => "Fica: os agentes, as conversas, o código e este programa.",
            Language::En => "What stays: agents, conversations, code and this program.",
        }
    }
    #[must_use]
    pub fn type_yes() -> &'static str {
        match language::now() {
            Language::Pt => "Para apagar, escreva sim:",
            Language::En => "To erase, type yes:",
        }
    }
}
