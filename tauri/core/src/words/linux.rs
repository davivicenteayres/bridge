pub mod linux_account {
    use crate::language::{self, Language};

    #[must_use]
    pub fn entered() -> &'static str {
        match language::now() {
            Language::Pt => "Este computador entrou na conta.",
            Language::En => "This computer is signed in.",
        }
    }
    #[must_use]
    pub fn entered_as(name: &str) -> String {
        match language::now() {
            Language::Pt => format!("Este computador entrou na conta de {name}."),
            Language::En => format!("This computer is signed in to {name}'s account."),
        }
    }
    #[must_use]
    pub fn joined() -> &'static str {
        match language::now() {
            Language::Pt => "Os dois computadores estão juntos.",
            Language::En => "The two computers are linked.",
        }
    }
    #[must_use]
    pub fn enters_first() -> &'static str {
        match language::now() {
            Language::Pt => "Primeiro, este computador entra na sua conta.",
            Language::En => "First, this computer signs in to your account.",
        }
    }
    #[must_use]
    pub fn only_github() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Entrar com o GitHub, a única entrada que o servidor tem. Se nos outros computadores você entrou com o Google, esta é outra conta."
            }
            Language::En => {
                "Signing in with GitHub, the only sign-in the server has. If you signed in with Google on your other computers, this is a different account."
            }
        }
    }
    #[must_use]
    pub fn untold() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Não consegui saber que entradas o servidor tem. Vou pelo GitHub; para entrar com o Google: bridge-host login google"
            }
            Language::En => {
                "Bridge couldn't find out which sign-ins the server has, so it's using GitHub. To sign in with Google: bridge-host login google"
            }
        }
    }
    #[must_use]
    pub fn which() -> &'static str {
        match language::now() {
            Language::Pt => "Entrar com: 1 GitHub, 2 Google.",
            Language::En => "Sign in with: 1 GitHub, 2 Google.",
        }
    }
    #[must_use]
    pub fn one_or_two() -> &'static str {
        match language::now() {
            Language::Pt => "Digite 1 ou 2.",
            Language::En => "Type 1 or 2.",
        }
    }
    #[must_use]
    pub fn yes_or_no(question: &str) -> String {
        match language::now() {
            Language::Pt => format!("{question} (s/n)"),
            Language::En => format!("{question} (y/n)"),
        }
    }
    #[must_use]
    pub fn talking() -> &'static str {
        match language::now() {
            Language::Pt => "Falando com o servidor…",
            Language::En => "Contacting the server…",
        }
    }
    #[must_use]
    pub fn open_page(page: &str, code: &str) -> String {
        match language::now() {
            Language::Pt => {
                format!("Abra {page} em qualquer aparelho e digite este código: {code}")
            }
            Language::En => format!("Open {page} on any device and type this code: {code}"),
        }
    }
    #[must_use]
    pub fn lasts(count: usize) -> String {
        if count == 1 {
            match language::now() {
                Language::Pt => {
                    "Vale 1 minuto. Nunca digite um código que outra pessoa mandou.".to_owned()
                }
                Language::En => {
                    "It lasts 1 minute. Never type a code someone else sent you.".to_owned()
                }
            }
        } else {
            match language::now() {
                Language::Pt => {
                    format!("Vale {count} minutos. Nunca digite um código que outra pessoa mandou.")
                }
                Language::En => {
                    format!("It lasts {count} minutes. Never type a code someone else sent you.")
                }
            }
        }
    }
    #[must_use]
    pub fn waits_for_other() -> &'static str {
        match language::now() {
            Language::Pt => "À espera do outro computador, até 5 minutos.",
            Language::En => "Waiting for the other computer, for up to 5 minutes.",
        }
    }
    #[must_use]
    pub fn on_the_other() -> &'static str {
        match language::now() {
            Language::Pt => "Nele, abra a Bridge, na aba Ponte, e escolha \"Juntar computador\".",
            Language::En => {
                "On it, open Bridge, go to the Computers tab and choose \"Add computer\"."
            }
        }
    }
    #[must_use]
    pub fn a_mac() -> &'static str {
        match language::now() {
            Language::Pt => "um Mac",
            Language::En => "a Mac",
        }
    }
    #[must_use]
    pub fn a_windows() -> &'static str {
        match language::now() {
            Language::Pt => "um Windows",
            Language::En => "a Windows computer",
        }
    }
    #[must_use]
    pub fn a_linux() -> &'static str {
        match language::now() {
            Language::Pt => "um Linux",
            Language::En => "a Linux computer",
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
    pub fn met(system: &str) -> String {
        match language::now() {
            Language::Pt => format!("Encontrei {system} da sua conta."),
            Language::En => format!("Found {system} in your account."),
        }
    }
    #[must_use]
    pub fn type_there(number: &str) -> String {
        match language::now() {
            Language::Pt => format!("Digite no outro computador este número: {number}"),
            Language::En => format!("Type this number on the other computer: {number}"),
        }
    }
    #[must_use]
    pub fn type_only_yours() -> &'static str {
        match language::now() {
            Language::Pt => "Digite aqui só um número que você está vendo num computador seu.",
            Language::En => "Only type a number here that you can see on a computer of yours.",
        }
    }
    #[must_use]
    pub fn waits_for_their_yes() -> &'static str {
        match language::now() {
            Language::Pt => "À espera do sim no outro computador.",
            Language::En => "Waiting for approval on the other computer.",
        }
    }
    #[must_use]
    pub fn waits_for_a_vouch() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Este Servidor já tem outro computador ligado. Agora abra a Bridge nesse e digite lá o número que o computador novo mostra."
            }
            Language::En => {
                "This server already has another computer linked. Now open Bridge on that one and type the number the new computer shows."
            }
        }
    }
    #[must_use]
    pub fn their_number() -> &'static str {
        match language::now() {
            Language::Pt => "O número que o outro mostra:",
            Language::En => "The number the other computer shows:",
        }
    }
    #[must_use]
    pub fn six_digits() -> &'static str {
        match language::now() {
            Language::Pt => "São 6 algarismos.",
            Language::En => "It has 6 digits.",
        }
    }
    #[must_use]
    pub fn gave_up() -> &'static str {
        match language::now() {
            Language::Pt => "Desistiu. Nada mudou.",
            Language::En => "Canceled. Nothing changed.",
        }
    }
    #[must_use]
    pub fn cut_halfway() -> &'static str {
        match language::now() {
            Language::Pt => {
                "A ligação caiu a meio e não sei se ficou feito. Veja na Bridge do outro computador."
            }
            Language::En => {
                "The connection dropped halfway, and it may or may not be done. Check Bridge on the other computer."
            }
        }
    }
    #[must_use]
    pub fn free_sudo() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Atenção: aqui o seu usuário usa o sudo sem senha. Um agente aberto aqui pode mudar tudo neste computador."
            }
            Language::En => {
                "Note: your user can run sudo without a password here. An agent started on this computer can change everything on it."
            }
        }
    }
}

pub mod linux_not {
    use crate::language::{self, Language};

    #[must_use]
    pub fn no_server() -> &'static str {
        match language::now() {
            Language::Pt => "Esta versão do bridge-host ainda não tem login.",
            Language::En => "This version of bridge-host doesn't have sign-in yet.",
        }
    }
    #[must_use]
    pub fn no_answer() -> &'static str {
        match language::now() {
            Language::Pt => {
                "O servidor da Bridge não respondeu. Veja a internet e tente outra vez."
            }
            Language::En => {
                "The Bridge server didn't answer. Check your internet connection and try again."
            }
        }
    }
    #[must_use]
    pub fn provider_no_answer() -> &'static str {
        match language::now() {
            Language::Pt => "O GitHub ou o Google não respondeu. Tente daqui a pouco.",
            Language::En => "GitHub or Google didn't answer. Try again in a moment.",
        }
    }
    #[must_use]
    pub fn provider_closed() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Esta entrada ainda não está disponível. Use a outra: bridge-host login"
            }
            Language::En => {
                "This sign-in isn't available yet. Use the other one: bridge-host login"
            }
        }
    }
    #[must_use]
    pub fn expired() -> &'static str {
        match language::now() {
            Language::Pt => "O tempo acabou. Nada mudou; comece de novo.",
            Language::En => "Time ran out. Nothing changed; start over.",
        }
    }
    #[must_use]
    pub fn said_no() -> &'static str {
        match language::now() {
            Language::Pt => "O login foi recusado na página. Nada mudou.",
            Language::En => "Sign-in was declined on the page. Nothing changed.",
        }
    }
    #[must_use]
    pub fn busy() -> &'static str {
        match language::now() {
            Language::Pt => "Há outro pedido a andar. Tente daqui a pouco.",
            Language::En => "Another request is in progress. Try again in a moment.",
        }
    }
    #[must_use]
    pub fn another_account() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Este computador já está noutra conta. Para trocar, corra bridge-host start-over e junte de novo."
            }
            Language::En => {
                "This computer is already in another account. To switch, run bridge-host start-over and link it again."
            }
        }
    }
    #[must_use]
    pub fn not_open_yet() -> &'static str {
        match language::now() {
            Language::Pt => "A Bridge ainda não está aberta a novas contas.",
            Language::En => "Bridge isn't open to new accounts yet.",
        }
    }
    #[must_use]
    pub fn not_in_an_account() -> &'static str {
        match language::now() {
            Language::Pt => "Este computador ainda não está na conta: bridge-host login",
            Language::En => "This computer isn't signed in yet: bridge-host login",
        }
    }
    #[must_use]
    pub fn two_others() -> &'static str {
        match language::now() {
            Language::Pt => "Há mais de um computador à espera. Deixe só o que quer juntar.",
            Language::En => {
                "More than one computer is waiting. Leave only the one you want to link."
            }
        }
    }
    #[must_use]
    pub fn only_receives() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Os dois computadores só recebem. Junte este com um Mac ou um Windows com a Bridge."
            }
            Language::En => {
                "Both computers only receive. Link this one with a Mac or a Windows computer that has Bridge."
            }
        }
    }
    #[must_use]
    pub fn wrong_number() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Os números não são iguais. Nada foi ligado. Se foi engano, comece de novo nos dois."
            }
            Language::En => {
                "The numbers don't match. Nothing was linked. If it was a typo, start over on both."
            }
        }
    }
    #[must_use]
    pub fn wrong_number_there() -> &'static str {
        match language::now() {
            Language::Pt => {
                "O número digitado no outro computador não confere. Nada foi ligado. Comece de novo nos dois."
            }
            Language::En => {
                "The number typed on the other computer doesn't match. Nothing was linked. Start over on both."
            }
        }
    }
    #[must_use]
    pub fn not_vouched() -> &'static str {
        match language::now() {
            Language::Pt => "Disseram que não no computador que já estava ligado. Nada foi ligado.",
            Language::En => "The computer that was already linked said no. Nothing was linked.",
        }
    }
    #[must_use]
    pub fn other_stopped() -> &'static str {
        match language::now() {
            Language::Pt => "O outro computador parou. Nada foi ligado.",
            Language::En => "The other computer stopped. Nothing was linked.",
        }
    }
    #[must_use]
    pub fn not_accepted() -> &'static str {
        match language::now() {
            Language::Pt => "O outro computador não aceitou. Nada foi ligado.",
            Language::En => "The other computer didn't accept. Nothing was linked.",
        }
    }
    #[must_use]
    pub fn incomplete() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Este aceitou, mas não sei se o outro terminou. Veja nele e, se for preciso, junte os dois de novo."
            }
            Language::En => {
                "This one accepted, but the other may not have finished. Check it and, if needed, link the two again."
            }
        }
    }
    #[must_use]
    pub fn forgotten() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Este computador foi esquecido na sua conta. Para voltar, corra bridge-host start-over e junte de novo."
            }
            Language::En => {
                "This computer was forgotten in your account. To come back, run bridge-host start-over and link it again."
            }
        }
    }
    #[must_use]
    pub fn moving() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Há um agente mudando de computador. Espere ele chegar e tente de novo."
            }
            Language::En => {
                "An agent is moving between computers. Wait for it to arrive and try again."
            }
        }
    }
    #[must_use]
    pub fn too_many() -> &'static str {
        match language::now() {
            Language::Pt => "Foram tentativas ou computadores demais. Tente mais tarde.",
            Language::En => "Too many tries or too many computers. Try again later.",
        }
    }
    #[must_use]
    pub fn other() -> &'static str {
        match language::now() {
            Language::Pt => "Não deu certo, e nada mudou. Tente outra vez.",
            Language::En => "It didn't work, and nothing changed. Try again.",
        }
    }
    #[must_use]
    pub fn nobody_there() -> &'static str {
        match language::now() {
            Language::Pt => "O bridge-host fechou. Tente outra vez.",
            Language::En => "bridge-host closed. Try again.",
        }
    }
    #[must_use]
    pub fn not_us() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Quem responde aqui não é o seu usuário. Nada foi feito, e nada foi digitado para ele."
            }
            Language::En => {
                "Whoever answers here isn't your user. Nothing was done, and nothing was typed to them."
            }
        }
    }
    #[must_use]
    pub fn door_busy() -> &'static str {
        match language::now() {
            Language::Pt => "Já há outro terminal juntando ou entrando neste computador.",
            Language::En => "Another terminal is already linking or signing in on this computer.",
        }
    }
    #[must_use]
    pub fn other_version() -> &'static str {
        match language::now() {
            Language::Pt => {
                "O serviço aberto é de outra versão. Abra-o outra vez: systemctl --user restart bridge-host"
            }
            Language::En => {
                "The service that's open is another version. Open it again: systemctl --user restart bridge-host"
            }
        }
    }
    #[must_use]
    pub fn no_session() -> &'static str {
        match language::now() {
            Language::Pt => {
                "não há uma pasta temporária deste usuário (XDG_RUNTIME_DIR). Entre por SSH ou pela tela com o próprio usuário, sem su nem sudo."
            }
            Language::En => {
                "this user has no temporary folder (XDG_RUNTIME_DIR). Log in over SSH or on the screen as the user itself, without su or sudo."
            }
        }
    }
    #[must_use]
    pub fn session_of_others() -> &'static str {
        match language::now() {
            Language::Pt => {
                "a pasta temporária (XDG_RUNTIME_DIR) não é só deste usuário, e por isso não a uso."
            }
            Language::En => {
                "the temporary folder (XDG_RUNTIME_DIR) isn't only this user's, so Bridge won't use it."
            }
        }
    }
}

pub mod linux_start_over {
    use crate::language::{self, Language};

    #[must_use]
    pub fn warns() -> &'static str {
        match language::now() {
            Language::Pt => {
                "As pontes deste computador caem, e ele sai da conta. Os agentes abertos continuam."
            }
            Language::En => {
                "This computer's links are removed, and it signs out. Running agents keep going."
            }
        }
    }
    #[must_use]
    pub fn type_yes() -> &'static str {
        match language::now() {
            Language::Pt => "Para recomeçar, escreva sim:",
            Language::En => "To start over, type yes:",
        }
    }
    #[must_use]
    pub fn nothing_changed() -> &'static str {
        match language::now() {
            Language::Pt => "Nada mudou.",
            Language::En => "Nothing changed.",
        }
    }
    #[must_use]
    pub fn anyway() -> &'static str {
        match language::now() {
            Language::Pt => "Recomeçar mesmo assim?",
            Language::En => "Start over anyway?",
        }
    }
    #[must_use]
    pub fn nobody_to_ask() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Nada mudou. Para recomeçar sem perguntas: bridge-host start-over --anyway"
            }
            Language::En => {
                "Nothing changed. To start over without questions: bridge-host start-over --anyway"
            }
        }
    }
    #[must_use]
    pub fn keeps_changing() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Nada mudou: os agentes continuam mudando de computador. Tente daqui a pouco."
            }
            Language::En => {
                "Nothing changed: agents are still moving between computers. Try again in a moment."
            }
        }
    }
    #[must_use]
    pub fn cut_halfway() -> &'static str {
        match language::now() {
            Language::Pt => {
                "O bridge-host fechou a meio e não sei se recomeçou. Corra outra vez: bridge-host start-over"
            }
            Language::En => {
                "bridge-host closed halfway and may not have started over. Run it again: bridge-host start-over"
            }
        }
    }
    #[must_use]
    pub fn done() -> &'static str {
        match language::now() {
            Language::Pt => "Este computador recomeçou, e as pontes dele caíram.",
            Language::En => "This computer started over, and its links are gone.",
        }
    }
    #[must_use]
    pub fn still_in_the_account() -> &'static str {
        match language::now() {
            Language::Pt => "O servidor não respondeu, por isso o antigo ainda aparece na conta.",
            Language::En => "The server didn't answer, so the old one still shows in the account.",
        }
    }
    #[must_use]
    pub fn forget_it() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Nos seus outros computadores ele ainda aparece, sem ligação. Escolha Esquecer nele, em cada um, antes de juntar de novo."
            }
            Language::En => {
                "It still shows on your other computers, not linked. Choose Forget on it, on each one, before linking again."
            }
        }
    }
    #[must_use]
    pub fn join_again() -> &'static str {
        match language::now() {
            Language::Pt => "Para juntar este de novo: bridge-host join",
            Language::En => "To link this one again: bridge-host join",
        }
    }
    #[must_use]
    pub fn old_still_open() -> &'static str {
        match language::now() {
            Language::Pt => "O programa antigo ainda não fechou. Espere um minuto antes de juntar.",
            Language::En => "The old program hasn't closed yet. Wait a minute before linking.",
        }
    }
}

pub mod linux_moves {
    use crate::language::{self, Language};

    #[must_use]
    pub fn some_agent() -> &'static str {
        match language::now() {
            Language::Pt => "Um agente",
            Language::En => "An agent",
        }
    }
    #[must_use]
    pub fn agent(name: &str) -> String {
        match language::now() {
            Language::Pt => format!("O agente {name}"),
            Language::En => format!("Agent {name}"),
        }
    }
    #[must_use]
    pub fn another() -> &'static str {
        match language::now() {
            Language::Pt => "outro computador",
            Language::En => "another computer",
        }
    }
    #[must_use]
    pub fn never_arrived(agent: &str, there: &str) -> String {
        match language::now() {
            Language::Pt => format!("{agent} não chegou a este computador. Falta avisar: {there}."),
            Language::En => {
                format!("{agent} didn't reach this computer. Still to be told: {there}.")
            }
        }
    }
    #[must_use]
    pub fn arrived(agent: &str, there: &str) -> String {
        match language::now() {
            Language::Pt => format!("{agent} chegou a este computador. Falta avisar: {there}."),
            Language::En => format!("{agent} reached this computer. Still to be told: {there}."),
        }
    }
    #[must_use]
    pub fn came_back(agent: &str, there: &str) -> String {
        match language::now() {
            Language::Pt => format!("{agent} voltou para este computador. Falta avisar: {there}."),
            Language::En => {
                format!("{agent} came back to this computer. Still to be told: {there}.")
            }
        }
    }
    #[must_use]
    pub fn leaving(agent: &str, there: &str) -> String {
        match language::now() {
            Language::Pt => format!("{agent} está mudando para: {there}."),
            Language::En => format!("{agent} is moving to: {there}."),
        }
    }
    #[must_use]
    pub fn arriving(agent: &str, there: &str) -> String {
        match language::now() {
            Language::Pt => format!("{agent} está chegando de: {there}."),
            Language::En => format!("{agent} is arriving from: {there}."),
        }
    }
    #[must_use]
    pub fn more(count: usize) -> String {
        if count == 1 {
            match language::now() {
                Language::Pt => "E mais um agente, na mesma situação.".to_owned(),
                Language::En => "And one more agent in the same situation.".to_owned(),
            }
        } else {
            match language::now() {
                Language::Pt => format!("E mais {count} agentes, na mesma situação."),
                Language::En => format!("And {count} more agents in the same situation."),
            }
        }
    }
    #[must_use]
    pub fn not_sure() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Não consegui confirmar que não há um agente mudando de computador. Se houver, ele pode ficar parado neste computador."
            }
            Language::En => {
                "Bridge couldn't confirm that no agent is moving between computers. If one is, it may stay stopped on this computer."
            }
        }
    }
    #[must_use]
    pub fn not_left() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Ele ainda não saiu. Se recomeçar agora e ele estiver parado, só volta a abrir quando a Bridge abrir outra vez, com bridge-host join."
            }
            Language::En => {
                "It hasn't left yet. If you start over now and it's stopped, it only resumes when Bridge opens again, with bridge-host join."
            }
        }
    }
    #[must_use]
    pub fn stays() -> &'static str {
        match language::now() {
            Language::Pt => "Se recomeçar agora, ele fica parado neste computador.",
            Language::En => "If you start over now, it stays stopped on this computer.",
        }
    }
    #[must_use]
    pub fn in_both() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Se recomeçar agora, o outro computador fica sem saber, e ele pode acabar aberto nos dois."
            }
            Language::En => {
                "If you start over now, the other computer won't know, and it may end up running on both."
            }
        }
    }
    #[must_use]
    pub fn stopped_there() -> &'static str {
        match language::now() {
            Language::Pt => "Se recomeçar agora, ele pode ficar parado no outro computador.",
            Language::En => "If you start over now, it may stay stopped on the other computer.",
        }
    }
    #[must_use]
    pub fn tells_it() -> &'static str {
        match language::now() {
            Language::Pt => "Para avisar, ligue o outro e espere um pouco antes de recomeçar.",
            Language::En => {
                "To let it know, turn the other one on and wait a little before starting over."
            }
        }
    }
    #[must_use]
    pub fn unless_joins() -> &'static str {
        match language::now() {
            Language::Pt => "Se não vai juntar de novo",
            Language::En => "If you won't link it again",
        }
    }
    #[must_use]
    pub fn unless_open() -> &'static str {
        match language::now() {
            Language::Pt => "Se não estiver aberto no outro",
            Language::En => "If it isn't running on the other one",
        }
    }
    #[must_use]
    pub fn in_the_project() -> &'static str {
        match language::now() {
            Language::Pt => "na pasta do projeto",
            Language::En => "in the project's folder",
        }
    }
    #[must_use]
    pub fn in_folder(folder: &str) -> String {
        match language::now() {
            Language::Pt => format!("na pasta {folder}"),
            Language::En => format!("in the folder {folder}"),
        }
    }
    #[must_use]
    pub fn resume_here(says: &str, unless: &str, place: &str, agent: &str) -> String {
        match language::now() {
            Language::Pt => {
                format!("{says} {unless}, abra-o aqui, {place}: claude --resume {agent}")
            }
            Language::En => {
                format!("{says} {unless}, resume it here, {place}: claude --resume {agent}")
            }
        }
    }
}

pub mod linux_allow {
    use crate::language::{self, Language};

    #[must_use]
    pub fn may_they() -> &'static str {
        match language::now() {
            Language::Pt => "Os seus outros computadores podem abrir agentes aqui?",
            Language::En => "Can your other computers start agents here?",
        }
    }
    #[must_use]
    pub fn may_they_all(presets: &str) -> String {
        match language::now() {
            Language::Pt => format!(
                "Os seus outros computadores podem abrir agentes aqui? Eles agem sem pedir confirmação: {presets}."
            ),
            Language::En => format!(
                "Can your other computers start agents here? They work without asking for confirmation: {presets}."
            ),
        }
    }
    #[must_use]
    pub fn these_too() -> &'static str {
        match language::now() {
            Language::Pt => "Estes também? Eles agem sem pedir confirmação.",
            Language::En => "These too? They work without asking for confirmation.",
        }
    }
    #[must_use]
    pub fn act_alone(presets: &str) -> String {
        match language::now() {
            Language::Pt => format!("Agem sem pedir confirmação: {presets}."),
            Language::En => format!("They work without asking for confirmation: {presets}."),
        }
    }
    #[must_use]
    pub fn nothing_changed() -> &'static str {
        match language::now() {
            Language::Pt => "Nada mudou. Para decidir depois: bridge-host allow",
            Language::En => "Nothing changed. To decide later: bridge-host allow",
        }
    }
    #[must_use]
    pub fn later() -> &'static str {
        match language::now() {
            Language::Pt => "Certo. Para mudar depois, rode bridge-host allow.",
            Language::En => "Done. To change it later, run bridge-host allow.",
        }
    }
    #[must_use]
    pub fn none() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Nenhum outro computador abre agentes aqui. Para mudar isso: bridge-host allow"
            }
            Language::En => {
                "No other computer can start agents here. To change that: bridge-host allow"
            }
        }
    }
    #[must_use]
    pub fn unread() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Não consegui ler os presets deste computador, e por isso não mudei nada."
            }
            Language::En => "Bridge couldn't read this computer's presets, so nothing was changed.",
        }
    }
    #[must_use]
    pub fn unwritten(command: &str) -> String {
        match language::now() {
            Language::Pt => format!(
                "Não consegui guardar a escolha toda, e alguns presets podem continuar abertos. Corra outra vez: bridge-host {command}"
            ),
            Language::En => format!(
                "Bridge couldn't save the whole choice, and some presets may still be allowed. Run it again: bridge-host {command}"
            ),
        }
    }
    #[must_use]
    pub fn allowed(presets: &str) -> String {
        match language::now() {
            Language::Pt => {
                format!("Os seus outros computadores já podem abrir agentes aqui, com: {presets}.")
            }
            Language::En => {
                format!("Your other computers can now start agents here, with: {presets}.")
            }
        }
    }
    #[must_use]
    pub fn to_stop() -> &'static str {
        match language::now() {
            Language::Pt => "Para tirar: bridge-host allow --off",
            Language::En => "To turn it off: bridge-host allow --off",
        }
    }
    #[must_use]
    pub fn bypass() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Preset que age sem pedir confirmação: na primeira vez em cada computador, ele mostra o aviso do modo sem confirmação. Aceitar vale para todos os agentes que agem sem pedir confirmação neste computador: eles rodam comandos e mexem em arquivos sem perguntar. O próprio aviso diz que esse modo é pra um ambiente isolado."
            }
            Language::En => {
                "Preset that works without asking for confirmation: the first time on each computer, it shows the warning for the mode without confirmation. Accepting covers every agent that works without asking on this computer: they run commands and change files without asking. The warning itself says this mode is for an isolated environment."
            }
        }
    }
    #[must_use]
    pub fn choice() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Com o sim, a Bridge aceita os dois sozinha, e só na pasta padrão e nas Pastas dos projetos."
            }
            Language::En => {
                "With yes, Bridge accepts both by itself, and only in the default folder and the Project folders."
            }
        }
    }
    #[must_use]
    pub fn no_more() -> &'static str {
        match language::now() {
            Language::Pt => {
                "A Bridge deixa de responder por você. O que o Claude Code já aceitou continua aceito."
            }
            Language::En => {
                "Bridge no longer answers for you. What Claude Code already accepted stays accepted."
            }
        }
    }
    #[must_use]
    pub fn still_answers() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Não consegui tirar o sim aos avisos do Claude Code: a Bridge ainda responde por você. Corra outra vez: bridge-host allow --off"
            }
            Language::En => {
                "Bridge couldn't undo the yes to Claude Code's warnings, so it still answers for you. Run it again: bridge-host allow --off"
            }
        }
    }
    #[must_use]
    pub fn not_kept() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Não consegui guardar a resposta sobre os avisos. Corra outra vez: bridge-host allow"
            }
            Language::En => {
                "Bridge couldn't save the answer about the warnings. Run it again: bridge-host allow"
            }
        }
    }
    #[must_use]
    pub fn answer_once(command: &str) -> String {
        match language::now() {
            Language::Pt => format!(
                "Então, antes de abrir um agente numa pasta, rode isto nela uma vez e responda: {command}"
            ),
            Language::En => format!(
                "Then, before starting an agent in a folder, run this in it once and answer: {command}"
            ),
        }
    }
}

pub mod linux_folders {
    use crate::language::{self, Language};

    #[must_use]
    pub fn kept(name: &str, folder: &str) -> String {
        match language::now() {
            Language::Pt => format!("{name} fica em {folder}."),
            Language::En => format!("{name} is in {folder}."),
        }
    }
    #[must_use]
    pub fn found_by_name() -> &'static str {
        match language::now() {
            Language::Pt => "É por este nome que os outros computadores acham o projeto.",
            Language::En => "Your other computers find the project by this name.",
        }
    }
    #[must_use]
    pub fn standard(folder: &str) -> String {
        match language::now() {
            Language::Pt => format!("Sem projeto escolhido, um agente abre em {folder}."),
            Language::En => format!("With no project chosen, an agent starts in {folder}."),
        }
    }
    #[must_use]
    pub fn like_this() -> &'static str {
        match language::now() {
            Language::Pt => "Assim: bridge-host folder add CAMINHO NOME",
            Language::En => "Like this: bridge-host folder add PATH NAME",
        }
    }
    #[must_use]
    pub fn bad(folder: &str) -> String {
        match language::now() {
            Language::Pt => format!("Pasta inválida: {folder}"),
            Language::En => format!("Invalid folder: {folder}"),
        }
    }
    #[must_use]
    pub fn unknown(name: &str) -> String {
        match language::now() {
            Language::Pt => format!("Não há um projeto chamado {name} na lista."),
            Language::En => format!("There is no project called {name} in the list."),
        }
    }
    #[must_use]
    pub fn forgotten(name: &str) -> String {
        match language::now() {
            Language::Pt => {
                format!("{name} saiu da lista. A pasta e os arquivos continuam no computador.")
            }
            Language::En => format!(
                "{name} is off the list. The folder and its files are still on the computer."
            ),
        }
    }
    #[must_use]
    pub fn standard_is(folder: &str) -> String {
        match language::now() {
            Language::Pt => format!("Pasta padrão: {folder}"),
            Language::En => format!("Default folder: {folder}"),
        }
    }
    #[must_use]
    pub fn no_project() -> &'static str {
        match language::now() {
            Language::Pt => "Nenhum projeto. Para juntar um: bridge-host folder add CAMINHO",
            Language::En => "No projects. To add one: bridge-host folder add PATH",
        }
    }
}

pub mod linux_status {
    use crate::language::{self, Language};

    #[must_use]
    pub fn not_joined() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Este computador ainda não está junto de nenhum outro. Rode: bridge-host join"
            }
            Language::En => "This computer isn't linked to any other yet. Run: bridge-host join",
        }
    }
    #[must_use]
    pub fn halfway() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Uma instalação ficou pela metade. Para a terminar, rode outra vez, no programa que baixou: bridge-host install"
            }
            Language::En => {
                "An installation stopped halfway. To finish it, run this again with the program you downloaded: bridge-host install"
            }
        }
    }
    #[must_use]
    pub fn title() -> &'static str {
        match language::now() {
            Language::Pt => "O que falta para os seus outros computadores abrirem um agente aqui:",
            Language::En => "What your other computers need to start an agent here:",
        }
    }
    #[must_use]
    pub fn not_seen(what: &str) -> String {
        match language::now() {
            Language::Pt => format!("Não consegui ver {what}."),
            Language::En => format!("Bridge couldn't check {what}."),
        }
    }
    #[must_use]
    pub fn open() -> &'static str {
        match language::now() {
            Language::Pt => "A Bridge está aberta neste computador.",
            Language::En => "Bridge is open on this computer.",
        }
    }
    #[must_use]
    pub fn not_open() -> &'static str {
        match language::now() {
            Language::Pt => "A Bridge não está aberta. Rode: bridge-host install",
            Language::En => "Bridge isn't open. Run: bridge-host install",
        }
    }
    #[must_use]
    pub fn if_open() -> &'static str {
        match language::now() {
            Language::Pt => "se a Bridge está aberta",
            Language::En => "whether Bridge is open",
        }
    }
    #[must_use]
    pub fn starts() -> &'static str {
        match language::now() {
            Language::Pt => "Ela abre sozinha com este computador.",
            Language::En => "It opens by itself with this computer.",
        }
    }
    #[must_use]
    pub fn does_not_start() -> &'static str {
        match language::now() {
            Language::Pt => "Ela só fica aberta com o terminal. Rode: bridge-host install",
            Language::En => "It's only open while the terminal is. Run: bridge-host install",
        }
    }
    #[must_use]
    pub fn if_starts() -> &'static str {
        match language::now() {
            Language::Pt => "se ela abre sozinha",
            Language::En => "whether it opens by itself",
        }
    }
    #[must_use]
    pub fn lingers() -> &'static str {
        match language::now() {
            Language::Pt => "Ela continua aberta quando você sai, e volta depois de reiniciar.",
            Language::En => "It stays open when you log out, and comes back after a restart.",
        }
    }
    #[must_use]
    pub fn does_not_linger() -> &'static str {
        match language::now() {
            Language::Pt => {
                "O sistema fecha-a quando você sai. Rode: sudo loginctl enable-linger \"$USER\""
            }
            Language::En => {
                "The system closes it when you log out. Run: sudo loginctl enable-linger \"$USER\""
            }
        }
    }
    #[must_use]
    pub fn if_lingers() -> &'static str {
        match language::now() {
            Language::Pt => "se ela continua aberta quando você sai",
            Language::En => "whether it stays open when you log out",
        }
    }
    #[must_use]
    pub fn claude() -> &'static str {
        match language::now() {
            Language::Pt => "Achei o Claude.",
            Language::En => "Claude Code was found.",
        }
    }
    #[must_use]
    pub fn no_claude() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Não achei o Claude. Depois de o instalar, rode: bridge-host find-claude"
            }
            Language::En => {
                "Claude Code wasn't found. After installing it, run: bridge-host find-claude"
            }
        }
    }
    #[must_use]
    pub fn if_claude() -> &'static str {
        match language::now() {
            Language::Pt => "se o Claude está instalado",
            Language::En => "whether Claude Code is installed",
        }
    }
    #[must_use]
    pub fn account() -> &'static str {
        match language::now() {
            Language::Pt => "O Claude está na conta dele.",
            Language::En => "Claude Code is signed in.",
        }
    }
    #[must_use]
    pub fn no_account() -> &'static str {
        match language::now() {
            Language::Pt => {
                "O Claude ainda não entrou na conta dele. Rode claude uma vez e entre na sua conta."
            }
            Language::En => {
                "Claude Code isn't signed in yet. Run claude once and sign in to your account."
            }
        }
    }
    #[must_use]
    pub fn if_account() -> &'static str {
        match language::now() {
            Language::Pt => "se o Claude está na conta dele. Rode claude uma vez e veja",
            Language::En => "whether Claude Code is signed in. Run claude once to see",
        }
    }
    #[must_use]
    pub fn presets() -> &'static str {
        match language::now() {
            Language::Pt => "Os seus outros computadores podem abrir agentes aqui.",
            Language::En => "Your other computers can start agents here.",
        }
    }
    #[must_use]
    pub fn no_presets() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Nenhum preset abre a partir de outro computador. Rode: bridge-host allow"
            }
            Language::En => {
                "No preset can be started from another computer. Run: bridge-host allow"
            }
        }
    }
    #[must_use]
    pub fn if_presets() -> &'static str {
        match language::now() {
            Language::Pt => "que presets podem abrir a partir de outro computador",
            Language::En => "which presets can be started from another computer",
        }
    }
    #[must_use]
    pub fn answers() -> &'static str {
        match language::now() {
            Language::Pt => "A Bridge responde aos avisos do Claude Code por você.",
            Language::En => "Bridge answers Claude Code's warnings for you.",
        }
    }
    #[must_use]
    pub fn no_answers() -> &'static str {
        match language::now() {
            Language::Pt => {
                "A Bridge não responde aos avisos do Claude Code por você: responda em cada pasta, ou rode bridge-host allow"
            }
            Language::En => {
                "Bridge doesn't answer Claude Code's warnings for you: answer in each folder, or run bridge-host allow"
            }
        }
    }
    #[must_use]
    pub fn if_answers() -> &'static str {
        match language::now() {
            Language::Pt => "se a Bridge responde aos avisos do Claude Code por você",
            Language::En => "whether Bridge answers Claude Code's warnings for you",
        }
    }
    #[must_use]
    pub fn found_claude(place: &str) -> String {
        match language::now() {
            Language::Pt => format!("Achei o Claude em {place}."),
            Language::En => format!("Claude Code was found at {place}."),
        }
    }
    #[must_use]
    pub fn others_may_change(place: &str) -> String {
        match language::now() {
            Language::Pt => format!(
                "Achei o Claude em {place}, mas outros usuários deste computador podem alterá-lo, e por isso não o uso."
            ),
            Language::En => format!(
                "Claude Code was found at {place}, but other users of this computer can change it, so Bridge won't use it."
            ),
        }
    }
    #[must_use]
    pub fn nowhere_joining() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Não achei o Claude neste computador. A ponte fica feita, mas os agentes só aparecem com ele. Depois de o instalar, corra bridge-host find-claude."
            }
            Language::En => {
                "Claude Code wasn't found on this computer. The link is still made, but agents only show up with it. After installing it, run bridge-host find-claude."
            }
        }
    }
    #[must_use]
    pub fn nowhere() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Não achei o Claude neste computador. Depois de o instalar, corra outra vez: bridge-host find-claude"
            }
            Language::En => {
                "Claude Code wasn't found on this computer. After installing it, run this again: bridge-host find-claude"
            }
        }
    }
    #[must_use]
    pub fn place_not_kept() -> &'static str {
        match language::now() {
            Language::Pt => "achei o Claude, mas não consegui guardar o caminho dele.",
            Language::En => "Claude Code was found, but Bridge couldn't save its path.",
        }
    }
}

pub mod linux_install {
    use crate::language::{self, Language};

    #[must_use]
    pub fn asks() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Deixar a Bridge sempre aberta neste computador, como serviço do seu usuário? Sem isso, este computador só responde com este terminal aberto."
            }
            Language::En => {
                "Keep Bridge always open on this computer, as a service of your user? Without it, this computer only answers while this terminal is open."
            }
        }
    }
    #[must_use]
    pub fn may_need_sudo() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Para continuar depois de sair do SSH, este sistema pode pedir administrador. Se pedir, digo o comando."
            }
            Language::En => {
                "To keep running after you leave SSH, this system may ask for an administrator. If it does, the command will be shown here."
            }
        }
    }
    #[must_use]
    pub fn no_server() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Esta versão foi feita sem o endereço do servidor da Bridge, e por isso não se instala. Nada mudou."
            }
            Language::En => {
                "This version was built without the Bridge server's address, so it can't be installed. Nothing changed."
            }
        }
    }
    #[must_use]
    pub fn needs_sudo() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Falta uma coisa: quando você sair, o sistema fecha a Bridge. Para ela continuar: sudo loginctl enable-linger \"$USER\""
            }
            Language::En => {
                "One thing is missing: when you log out, the system closes Bridge. To keep it open: sudo loginctl enable-linger \"$USER\""
            }
        }
    }
    #[must_use]
    pub fn while_open() -> &'static str {
        match language::now() {
            Language::Pt => "Este computador responde enquanto este terminal estiver aberto.",
            Language::En => "This computer answers while this terminal is open.",
        }
    }
    #[must_use]
    pub fn stays() -> &'static str {
        match language::now() {
            Language::Pt => "A Bridge fica aberta neste computador.",
            Language::En => "Bridge stays open on this computer.",
        }
    }
    #[must_use]
    pub fn place(program: &str) -> String {
        match language::now() {
            Language::Pt => format!("O programa ficou em {program}: pode apagar o que baixou."),
            Language::En => {
                format!("The program is now at {program}: you can delete the one you downloaded.")
            }
        }
    }
    #[must_use]
    pub fn not_by_name(program: &str) -> String {
        match language::now() {
            Language::Pt => format!(
                "Neste terminal, escreva o caminho inteiro: {program}. O nome sozinho, bridge-host, costuma funcionar depois de sair da sua conta no sistema e entrar de novo."
            ),
            Language::En => format!(
                "In this terminal, type the whole path: {program}. The name alone, bridge-host, usually works after you log out of this system and back in."
            ),
        }
    }
    #[must_use]
    pub fn to_remove() -> &'static str {
        match language::now() {
            Language::Pt => "Para a tirar: bridge-host uninstall",
            Language::En => "To remove it: bridge-host uninstall",
        }
    }
    #[must_use]
    pub fn already() -> &'static str {
        match language::now() {
            Language::Pt => "Esta versão já está instalada e aberta.",
            Language::En => "This version is already installed and open.",
        }
    }
    #[must_use]
    pub fn went_back() -> &'static str {
        match language::now() {
            Language::Pt => {
                "A versão nova não abriu, e por isso voltou a anterior, que está aberta."
            }
            Language::En => {
                "The new version didn't open, so the previous one is back, and it's open."
            }
        }
    }
    #[must_use]
    pub fn busy() -> &'static str {
        match language::now() {
            Language::Pt => "Já há outra instalação rodando neste computador.",
            Language::En => "Another installation is already running on this computer.",
        }
    }
    #[must_use]
    pub fn does_not_read() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Esta versão não lê o que está guardado neste computador. A versão nova não entrou."
            }
            Language::En => {
                "This version can't read what's saved on this computer. The new version wasn't installed."
            }
        }
    }
    #[must_use]
    pub fn torn() -> &'static str {
        match language::now() {
            Language::Pt => {
                "O registro de uma mudança de agente está estragado, e sem o ler não atualizo. A versão nova não entrou."
            }
            Language::En => {
                "The record of an agent's move is damaged, and Bridge can't update without reading it. The new version wasn't installed."
            }
        }
    }
    #[must_use]
    pub fn older() -> &'static str {
        match language::now() {
            Language::Pt => "Já está instalada uma versão mais nova. Esta não entrou.",
            Language::En => "A newer version is already installed. This one wasn't installed.",
        }
    }
    #[must_use]
    pub fn crossing() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Um agente está mudando de computador, ou não deu para confirmar que não está. Espere que acabe e tente outra vez. A versão nova não entrou."
            }
            Language::En => {
                "An agent is moving between computers, or Bridge couldn't confirm that none is. Wait for it to finish and try again. The new version wasn't installed."
            }
        }
    }
    #[must_use]
    pub fn program_not_ours() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Já existe um bridge-host em ~/.local/bin que não fui eu que instalei. Não lhe toquei."
            }
            Language::En => {
                "There is already a bridge-host in ~/.local/bin that Bridge didn't install. It was left as it is."
            }
        }
    }
    #[must_use]
    pub fn unknown() -> &'static str {
        match language::now() {
            Language::Pt => "O programa instalado não é nenhum dos que eu conheço. Não lhe toquei.",
            Language::En => "Bridge doesn't recognize the installed program. It was left as it is.",
        }
    }
    #[must_use]
    pub fn not_written() -> &'static str {
        match language::now() {
            Language::Pt => "O disco não deixou gravar. Veja se há espaço e tente outra vez.",
            Language::En => {
                "The disk couldn't be written to. Check that there is space and try again."
            }
        }
    }
    #[must_use]
    pub fn did_not_open() -> &'static str {
        match language::now() {
            Language::Pt => "A Bridge não abriu. Veja: journalctl --user -u bridge-host",
            Language::En => "Bridge didn't open. See: journalctl --user -u bridge-host",
        }
    }
    #[must_use]
    pub fn no_way_back() -> &'static str {
        match language::now() {
            Language::Pt => {
                "A versão nova não abriu, e já não dá para voltar à anterior. Veja: journalctl --user -u bridge-host"
            }
            Language::En => {
                "The new version didn't open, and going back to the previous one is no longer possible. See: journalctl --user -u bridge-host"
            }
        }
    }
    #[must_use]
    pub fn no_folder() -> &'static str {
        match language::now() {
            Language::Pt => "Não achei a pasta dos serviços deste usuário. Nada mudou.",
            Language::En => "This user's services folder wasn't found. Nothing changed.",
        }
    }
    #[must_use]
    pub fn odd_path() -> &'static str {
        match language::now() {
            Language::Pt => {
                "O programa está numa pasta com um nome que o systemd leria mal. Mude-o de pasta e tente outra vez."
            }
            Language::En => {
                "The program is in a folder whose name systemd would misread. Put it in another folder and try again."
            }
        }
    }
    #[must_use]
    pub fn service_not_ours() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Já existe um bridge-host.service que não fui eu que escrevi. Não lhe toquei."
            }
            Language::En => {
                "There is already a bridge-host.service that Bridge didn't write. It was left as it is."
            }
        }
    }
    #[must_use]
    pub fn service_not_written() -> &'static str {
        match language::now() {
            Language::Pt => "Não consegui escrever ou apagar o arquivo do serviço.",
            Language::En => "Bridge couldn't write or delete the service file.",
        }
    }
    #[must_use]
    pub fn system_refused() -> &'static str {
        match language::now() {
            Language::Pt => "O systemd não aceitou. Veja: systemctl --user status bridge-host",
            Language::En => "systemd didn't accept it. See: systemctl --user status bridge-host",
        }
    }
    #[must_use]
    pub fn torn_asks() -> &'static str {
        match language::now() {
            Language::Pt => {
                "O registro de uma mudança de agente está estragado, e sem o ler não atualizo. Posso pô-lo de lado e continuar: fica guardado no disco, mas a Bridge deixa de acompanhar essa mudança."
            }
            Language::En => {
                "The record of an agent's move is damaged, and Bridge can't update without reading it. It can be set aside to continue: it stays on the disk, but Bridge stops following that move."
            }
        }
    }
    #[must_use]
    pub fn sets_aside() -> &'static str {
        match language::now() {
            Language::Pt => "Pôr de lado e atualizar?",
            Language::En => "Set it aside and update?",
        }
    }
    #[must_use]
    pub fn nobody_to_set_aside() -> &'static str {
        match language::now() {
            Language::Pt => {
                "A versão nova não entrou. Para o pôr de lado sem esta pergunta: bridge-host install --set-aside"
            }
            Language::En => {
                "The new version wasn't installed. To set it aside without this question: bridge-host install --set-aside"
            }
        }
    }
}

pub mod linux_uninstall {
    use crate::language::{self, Language};

    #[must_use]
    pub fn not_sure() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Não consegui confirmar que não há um agente mudando de computador. Se houver, ele pode ficar parado até a Bridge ser instalada outra vez."
            }
            Language::En => {
                "Bridge couldn't confirm that no agent is moving between computers. If one is, it may stay stopped until Bridge is installed again."
            }
        }
    }
    #[must_use]
    pub fn may_stay_stopped() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Se tirar a Bridge agora, ele pode ficar parado até ela ser instalada outra vez."
            }
            Language::En => {
                "If you remove Bridge now, it may stay stopped until Bridge is installed again."
            }
        }
    }
    #[must_use]
    pub fn leaves() -> &'static str {
        match language::now() {
            Language::Pt => "Tirar a Bridge mesmo assim?",
            Language::En => "Remove Bridge anyway?",
        }
    }
    #[must_use]
    pub fn nobody_to_ask() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Nada mudou. Para a tirar sem esta pergunta: bridge-host uninstall --anyway"
            }
            Language::En => {
                "Nothing changed. To remove it without this question: bridge-host uninstall --anyway"
            }
        }
    }
    #[must_use]
    pub fn done() -> &'static str {
        match language::now() {
            Language::Pt => {
                "A Bridge saiu, e este computador já não responde. As pontes ficam guardadas, e os agentes abertos continuam."
            }
            Language::En => {
                "Bridge was removed, and this computer no longer answers. The links are kept, and running agents keep going."
            }
        }
    }
    #[must_use]
    pub fn nothing() -> &'static str {
        match language::now() {
            Language::Pt => "Não havia nada para tirar.",
            Language::En => "There was nothing to remove.",
        }
    }
}

pub mod linux_program {
    use crate::language::{self, Language};

    #[must_use]
    pub fn unknown_argument() -> &'static str {
        match language::now() {
            Language::Pt => "argumento desconhecido.",
            Language::En => "unknown argument.",
        }
    }
    #[must_use]
    pub fn privileged() -> &'static str {
        match language::now() {
            Language::Pt => "não abro como administrador nem como root. Tente sem sudo.",
            Language::En => "Bridge doesn't run as administrator or root. Try without sudo.",
        }
    }
    #[must_use]
    pub fn no_login() -> &'static str {
        match language::now() {
            Language::Pt => "esta versão ainda não tem login.",
            Language::En => "this version doesn't have sign-in yet.",
        }
    }
    #[must_use]
    pub fn did_not_start() -> &'static str {
        match language::now() {
            Language::Pt => "não começou.",
            Language::En => "it didn't start.",
        }
    }
    #[must_use]
    pub fn by_the_bridge() -> &'static str {
        match language::now() {
            Language::Pt => "neste computador, isso faz-se na Bridge.",
            Language::En => "on this computer, that's done in the Bridge app.",
        }
    }
    #[must_use]
    pub fn no_data_folder() -> &'static str {
        match language::now() {
            Language::Pt => "não achei a pasta de dados deste usuário.",
            Language::En => "this user's data folder wasn't found.",
        }
    }
    #[must_use]
    pub fn never_opens(why: &str) -> String {
        match language::now() {
            Language::Pt => format!("A Bridge não abre neste computador: {why}."),
            Language::En => format!("Bridge can't open on this computer: {why}."),
        }
    }
    #[must_use]
    pub fn identity_unread(why: &str) -> String {
        match language::now() {
            Language::Pt => format!("não li a identidade deste computador ({why})"),
            Language::En => format!("this computer's identity couldn't be read ({why})"),
        }
    }
    #[must_use]
    pub fn list_tampered() -> &'static str {
        match language::now() {
            Language::Pt => {
                "a lista de computadores não confere: ninguém entra até ela ser refeita"
            }
            Language::En => {
                "the list of computers doesn't check out: nobody gets in until it's made again"
            }
        }
    }
    #[must_use]
    pub fn list_newer() -> &'static str {
        match language::now() {
            Language::Pt => {
                "a lista de computadores é de uma versão mais nova do bridge-host: atualize-o; ninguém entra até lá, e a lista fica como estava"
            }
            Language::En => {
                "the list of computers is from a newer version of bridge-host, so update it; nobody gets in until then, and the list stays as it was"
            }
        }
    }
    #[must_use]
    pub fn list_not_asked() -> &'static str {
        match language::now() {
            Language::Pt => {
                "não consegui perguntar pelas chaves deste computador: a lista ficou como estava"
            }
            Language::En => {
                "Bridge couldn't ask for this computer's keys: the list stays as it was"
            }
        }
    }
    #[must_use]
    pub fn list_open() -> &'static str {
        match language::now() {
            Language::Pt => "outro bridge-host já tem a lista aberta",
            Language::En => "another bridge-host already has the list open",
        }
    }
    #[must_use]
    pub fn list_unread() -> &'static str {
        match language::now() {
            Language::Pt => "não consegui ler a lista de computadores",
            Language::En => "the list of computers couldn't be read",
        }
    }
    #[must_use]
    pub fn no_bridge() -> &'static str {
        match language::now() {
            Language::Pt => "sem ponte, nada a abrir.",
            Language::En => "no link, so there is nothing to open.",
        }
    }
    #[must_use]
    pub fn link_not_kept() -> &'static str {
        match language::now() {
            Language::Pt => "não consegui guardar a ligação com a Bridge só pra mim.",
            Language::En => "the connection to the Bridge app couldn't be kept private.",
        }
    }
    #[must_use]
    pub fn still_privileged() -> &'static str {
        match language::now() {
            Language::Pt => "não abro como administrador nem como root.",
            Language::En => "Bridge doesn't run as administrator or root.",
        }
    }
    #[must_use]
    pub fn not_updated_yet(why: &str) -> String {
        match language::now() {
            Language::Pt => format!("a atualização ainda não está feita: {why}."),
            Language::En => format!("the update isn't done yet: {why}."),
        }
    }
    #[must_use]
    pub fn install_again(why: &str) -> String {
        match language::now() {
            Language::Pt => format!("{why}. Rode bridge-host install outra vez"),
            Language::En => format!("{why}. Run bridge-host install again"),
        }
    }
    #[must_use]
    pub fn move_torn() -> &'static str {
        match language::now() {
            Language::Pt => "o registro de uma mudança está estragado",
            Language::En => "the record of a move is damaged",
        }
    }
    #[must_use]
    pub fn already_open() -> &'static str {
        match language::now() {
            Language::Pt => "já há um bridge-host aberto",
            Language::En => "a bridge-host is already open",
        }
    }
    #[must_use]
    pub fn network_closed() -> &'static str {
        match language::now() {
            Language::Pt => "a rede não abriu",
            Language::En => "the network didn't open",
        }
    }
    #[must_use]
    pub fn disk_refused() -> &'static str {
        match language::now() {
            Language::Pt => "o disco não deixou gravar",
            Language::En => "the disk couldn't be written to",
        }
    }
    #[must_use]
    pub fn no_data_folder_here() -> &'static str {
        match language::now() {
            Language::Pt => "não achei a pasta de dados deste usuário",
            Language::En => "this user's data folder wasn't found",
        }
    }
    #[must_use]
    pub fn did_not_start_because(why: &str) -> String {
        match language::now() {
            Language::Pt => format!("não começou: {why}"),
            Language::En => format!("it didn't start: {why}"),
        }
    }
    #[must_use]
    pub fn not_understood() -> &'static str {
        match language::now() {
            Language::Pt => "não entendi a Bridge, e fechei.",
            Language::En => "bridge-host didn't understand the Bridge app, and closed.",
        }
    }
    #[must_use]
    pub fn starts_again() -> &'static str {
        match language::now() {
            Language::Pt => "começo do zero ao abrir de novo.",
            Language::En => "it starts from scratch when it opens again.",
        }
    }
    #[must_use]
    pub fn no_door() -> &'static str {
        match language::now() {
            Language::Pt => "sem porta para o terminal: login e join não chegam aqui.",
            Language::En => "no way in for the terminal: login and join can't reach this program.",
        }
    }
    #[must_use]
    pub fn starting_over() -> &'static str {
        match language::now() {
            Language::Pt => "este computador ainda está a recomeçar do zero",
            Language::En => "this computer is still starting over",
        }
    }
    #[must_use]
    pub fn account_unread() -> &'static str {
        match language::now() {
            Language::Pt => "não li em que conta este computador está",
            Language::En => "the account this computer is in couldn't be read",
        }
    }
    #[must_use]
    pub fn moves_open() -> &'static str {
        match language::now() {
            Language::Pt => "outro bridge-host tem abertas as mudanças de agentes",
            Language::En => "another bridge-host has the agents' moves open",
        }
    }
    #[must_use]
    pub fn not_copied() -> &'static str {
        match language::now() {
            Language::Pt => "não consegui copiar os dados para os conferir",
            Language::En => "the data couldn't be copied to be checked",
        }
    }
}
