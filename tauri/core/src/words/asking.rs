pub mod asks {
    use crate::language::{self, Language};

    #[must_use]
    pub fn the_agent() -> &'static str {
        match language::now() {
            Language::Pt => "o agente",
            Language::En => "the agent",
        }
    }
    #[must_use]
    pub fn to_windows(who: &str) -> String {
        match language::now() {
            Language::Pt => format!("Trazer {who} pra cá"),
            Language::En => format!("Move {who} here"),
        }
    }
    #[must_use]
    pub fn to_mac(who: &str) -> String {
        match language::now() {
            Language::Pt => format!("Mandar {who} pro Mac"),
            Language::En => format!("Move {who} to your Mac"),
        }
    }
    #[must_use]
    pub fn stop(who: &str) -> String {
        match language::now() {
            Language::Pt => format!("Parar {who} no Mac"),
            Language::En => format!("Stop {who} on your Mac"),
        }
    }
    #[must_use]
    pub fn message(who: &str) -> String {
        match language::now() {
            Language::Pt => format!("Enviar uma mensagem pra {who} no Mac"),
            Language::En => format!("Send a message to {who} on your Mac"),
        }
    }
    #[must_use]
    pub fn park() -> &'static str {
        match language::now() {
            Language::Pt => "Desligar tudo no Mac",
            Language::En => "Pause all on your Mac",
        }
    }
    #[must_use]
    pub fn park_now() -> &'static str {
        match language::now() {
            Language::Pt => "Desligar tudo no Mac agora, sem esperar",
            Language::En => "Pause all on your Mac now, without waiting",
        }
    }
    #[must_use]
    pub fn resume() -> &'static str {
        match language::now() {
            Language::Pt => "Religar o Mac",
            Language::En => "Resume all on your Mac",
        }
    }
    #[must_use]
    pub fn start(place: &str) -> String {
        match language::now() {
            Language::Pt => format!("Abrir um agente {place}"),
            Language::En => format!("Start an agent {place}"),
        }
    }
    #[must_use]
    pub fn start_preset(preset: &str, place: &str) -> String {
        match language::now() {
            Language::Pt => format!("Abrir um agente {preset} {place}"),
            Language::En => format!("Start a {preset} agent {place}"),
        }
    }
    #[must_use]
    pub fn in_default() -> &'static str {
        match language::now() {
            Language::Pt => "na pasta padrão do Mac",
            Language::En => "in the default folder on your Mac",
        }
    }
    #[must_use]
    pub fn in_project(project: &str) -> String {
        match language::now() {
            Language::Pt => format!("em {project} no Mac"),
            Language::En => format!("in {project} on your Mac"),
        }
    }
    #[must_use]
    pub fn many(total: &str) -> String {
        match language::now() {
            Language::Pt => format!("Trazer {total} agentes pra cá"),
            Language::En => format!("Move {total} agents here"),
        }
    }
    #[must_use]
    pub fn step(what: &str, at: &str, of: &str) -> String {
        match language::now() {
            Language::Pt => format!("{what} ({at} de {of})"),
            Language::En => format!("{what} ({at} of {of})"),
        }
    }
    #[must_use]
    pub fn busy() -> &'static str {
        match language::now() {
            Language::Pt => "Já tem uma ação no Mac em andamento. Espere ela terminar.",
            Language::En => {
                "There is already an action in progress on your Mac. Wait for it to finish."
            }
        }
    }
    #[must_use]
    pub fn link_down() -> &'static str {
        match language::now() {
            Language::Pt => "O elo com o Mac caiu.",
            Language::En => "The link with your Mac dropped.",
        }
    }
    #[must_use]
    pub fn no_answer() -> &'static str {
        match language::now() {
            Language::Pt => "O Mac não respondeu a tempo.",
            Language::En => "Your Mac didn't answer in time.",
        }
    }
    #[must_use]
    pub fn unknown_answer() -> &'static str {
        match language::now() {
            Language::Pt => "O Mac respondeu num formato que esta Bridge não conhece.",
            Language::En => "Your Mac answered in a format this Bridge can't read.",
        }
    }
    #[must_use]
    pub fn not_signable() -> &'static str {
        match language::now() {
            Language::Pt => "O Mac mandou uma aprovação que esta Bridge não sabe assinar.",
            Language::En => "Your Mac sent an approval this Bridge can't sign.",
        }
    }
    #[must_use]
    pub fn old_mac() -> &'static str {
        match language::now() {
            Language::Pt => {
                "A Bridge do Mac está desatualizada. Atualize lá pra abrir um agente daqui."
            }
            Language::En => {
                "Bridge on your Mac is out of date. Update it there to start an agent from here."
            }
        }
    }
    #[must_use]
    pub fn some_agent() -> &'static str {
        match language::now() {
            Language::Pt => "um agente",
            Language::En => "an agent",
        }
    }
}

pub mod approval {
    use crate::language::{self, Language};

    #[must_use]
    pub fn trust() -> &'static str {
        match language::now() {
            Language::Pt => "Confiar na pasta padrão do Mac, daqui em diante",
            Language::En => "Trust the default folder on your Mac from now on",
        }
    }
    #[must_use]
    pub fn expired() -> &'static str {
        match language::now() {
            Language::Pt => "O pedido venceu antes da aprovação: nada mudou no Mac.",
            Language::En => {
                "The request expired before it was approved. Nothing changed on your Mac."
            }
        }
    }
    #[must_use]
    pub fn busy() -> &'static str {
        match language::now() {
            Language::Pt => "Já tinha outra aprovação aberta na tela: nada mudou no Mac.",
            Language::En => {
                "Another approval was already open on the screen. Nothing changed on your Mac."
            }
        }
    }
    #[must_use]
    pub fn refused() -> &'static str {
        match language::now() {
            Language::Pt => "Você recusou o pedido: nada mudou no Mac.",
            Language::En => "You declined the request. Nothing changed on your Mac.",
        }
    }
    #[must_use]
    pub fn canceled() -> &'static str {
        match language::now() {
            Language::Pt => "Você cancelou o Windows Hello: nada mudou no Mac.",
            Language::En => "You canceled Windows Hello. Nothing changed on your Mac.",
        }
    }
    #[must_use]
    pub fn stopped() -> &'static str {
        match language::now() {
            Language::Pt => "O Windows Hello parou no meio: nada mudou no Mac.",
            Language::En => "Windows Hello stopped halfway. Nothing changed on your Mac.",
        }
    }
    #[must_use]
    pub fn hello_failed(what: &str) -> String {
        match language::now() {
            Language::Pt => format!("O Windows Hello {what}: nada mudou no Mac."),
            Language::En => format!("Windows Hello {what}. Nothing changed on your Mac."),
        }
    }
}

pub mod start_there {
    use crate::language::{self, Language};

    #[must_use]
    pub fn not_offered() -> &'static str {
        match language::now() {
            Language::Pt => "O Mac não oferece esse preset ou esse projeto pra abrir de fora.",
            Language::En => {
                "Your Mac doesn't allow that preset or project to be started from another computer."
            }
        }
    }
    #[must_use]
    pub fn no_start() -> &'static str {
        match language::now() {
            Language::Pt => "O Mac não oferece abrir agentes de fora.",
            Language::En => "Your Mac doesn't allow starting agents from another computer.",
        }
    }
    #[must_use]
    pub fn started() -> &'static str {
        match language::now() {
            Language::Pt => "O agente abriu no Mac.",
            Language::En => "The agent started on your Mac.",
        }
    }
    #[must_use]
    pub fn started_named(name: &str) -> String {
        match language::now() {
            Language::Pt => format!("O agente {name} abriu no Mac."),
            Language::En => format!("The agent {name} started on your Mac."),
        }
    }
}

pub mod pair_mac {
    use crate::language::{self, Language};

    #[must_use]
    pub fn no_link() -> &'static str {
        match language::now() {
            Language::Pt => {
                "O elo com o Mac não está ligado. Ligue nos Ajustes da Bridge do Mac e tente de novo."
            }
            Language::En => {
                "The link with your Mac is off. Turn it on in Settings in Bridge on your Mac and try again."
            }
        }
    }
    #[must_use]
    pub fn mac_too_old() -> &'static str {
        match language::now() {
            Language::Pt => "A Bridge do Mac ainda não aceita registro. Atualize a Bridge do Mac.",
            Language::En => {
                "Bridge on your Mac can't register this computer yet. Update Bridge on your Mac."
            }
        }
    }
    #[must_use]
    pub fn no_hello() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Este Windows não tem o Windows Hello configurado. Configure um PIN ou a biometria nos Ajustes do Windows."
            }
            Language::En => {
                "Windows Hello isn't set up on this computer. Set up a PIN or biometrics in Windows Settings."
            }
        }
    }
    #[must_use]
    pub fn hello(why: &str) -> String {
        match language::now() {
            Language::Pt => format!("Não deu pra usar o Windows Hello: {why}."),
            Language::En => format!("Windows Hello couldn't be used: {why}."),
        }
    }
    #[must_use]
    pub fn timed_out() -> &'static str {
        match language::now() {
            Language::Pt => "O Mac não respondeu ao registro. Tente de novo.",
            Language::En => "Your Mac didn't answer the registration. Try again.",
        }
    }
    #[must_use]
    pub fn dropped() -> &'static str {
        match language::now() {
            Language::Pt => "O elo caiu no meio do registro. Tente de novo.",
            Language::En => "The link dropped during the registration. Try again.",
        }
    }
    #[must_use]
    pub fn halfway() -> &'static str {
        match language::now() {
            Language::Pt => "a chamada parou no meio",
            Language::En => "the call stopped halfway",
        }
    }
}

pub mod both_ends {
    use crate::language::{self, Language};

    #[must_use]
    pub fn nothing_changed() -> &'static str {
        match language::now() {
            Language::Pt => "Nada mudou no Mac nem no Windows.",
            Language::En => "Nothing changed on your Mac or on Windows.",
        }
    }
    #[must_use]
    pub fn mac_down() -> &'static str {
        match language::now() {
            Language::Pt => "o Mac não responde",
            Language::En => "your Mac isn't responding",
        }
    }
    #[must_use]
    pub fn refused() -> &'static str {
        match language::now() {
            Language::Pt => "Você recusou o pedido.",
            Language::En => "You declined the request.",
        }
    }
    #[must_use]
    pub fn expired() -> &'static str {
        match language::now() {
            Language::Pt => "O pedido venceu sem resposta.",
            Language::En => "The request expired without an answer.",
        }
    }
    #[must_use]
    pub fn mac_not_paused(why: &str) -> String {
        match language::now() {
            Language::Pt => format!("O Mac não desligou: {why}."),
            Language::En => format!("Your Mac wasn't paused: {why}."),
        }
    }
    #[must_use]
    pub fn mac_not_resumed(why: &str) -> String {
        match language::now() {
            Language::Pt => format!("O Mac não religou: {why}."),
            Language::En => format!("Your Mac didn't resume: {why}."),
        }
    }
    #[must_use]
    pub fn mac_paused() -> &'static str {
        match language::now() {
            Language::Pt => "O Mac desligou.",
            Language::En => "Your Mac is paused.",
        }
    }
    #[must_use]
    pub fn mac_resumed() -> &'static str {
        match language::now() {
            Language::Pt => "O Mac religou.",
            Language::En => "Your Mac resumed.",
        }
    }
    #[must_use]
    pub fn mac_paused_but(why: &str) -> String {
        match language::now() {
            Language::Pt => format!("O Mac desligou, mas com problema: {why}."),
            Language::En => format!("Your Mac is paused, but with a problem: {why}."),
        }
    }
    #[must_use]
    pub fn mac_resumed_but(why: &str) -> String {
        match language::now() {
            Language::Pt => format!("O Mac religou, mas com problema: {why}."),
            Language::En => format!("Your Mac resumed, but with a problem: {why}."),
        }
    }
    #[must_use]
    pub fn windows_not_back(why: &str) -> String {
        match language::now() {
            Language::Pt => format!(
                "O Windows não voltou ao trabalho: {why}. O \"Religar o Windows\" continua à mão."
            ),
            Language::En => {
                format!("Windows didn't resume: {why}. “Resume all on Windows” is still there.")
            }
        }
    }
    #[must_use]
    pub fn windows_not_free(why: &str) -> String {
        match language::now() {
            Language::Pt => {
                format!("O Windows não ficou livre: {why}. O \"Liberar\" continua à mão.")
            }
            Language::En => {
                format!("Windows wasn't paused: {why}. “Pause all on Windows” is still there.")
            }
        }
    }
    #[must_use]
    pub fn mac_as_was(why: &str) -> String {
        match language::now() {
            Language::Pt => format!("O Mac ficou como estava: {why}."),
            Language::En => format!("Your Mac stayed as it was: {why}."),
        }
    }
    #[must_use]
    pub fn switching() -> &'static str {
        match language::now() {
            Language::Pt => "O Windows já está trocando de estado. Espere terminar.",
            Language::En => "Windows is already pausing or resuming. Wait for it to finish.",
        }
    }
    #[must_use]
    pub fn only_windows() -> &'static str {
        match language::now() {
            Language::Pt => "Só a Bridge do Windows libera e religa o próprio Windows.",
            Language::En => "Only Bridge on Windows can pause and resume Windows itself.",
        }
    }
    #[must_use]
    pub fn unknown_ask(target: &str) -> String {
        match language::now() {
            Language::Pt => format!("Pedido desconhecido: {target}"),
            Language::En => format!("Unknown request: {target}"),
        }
    }
}

pub mod windows_run {
    use crate::language::{self, Language};

    #[must_use]
    pub fn working_for(agents: &str, time: &str) -> String {
        match language::now() {
            Language::Pt => format!("ainda trabalhando: {agents} · esperando há {time}"),
            Language::En => format!("still working: {agents} · waiting for {time}"),
        }
    }
    #[must_use]
    pub fn copy_stopped(id: &str) -> String {
        match language::now() {
            Language::Pt => format!(" (a cópia {id} foi parada)"),
            Language::En => format!(" (the copy {id} was stopped)"),
        }
    }
    #[must_use]
    pub fn copy_not_stopped(id: &str, why: &str) -> String {
        match language::now() {
            Language::Pt => format!(" (a cópia {id} não parou: {why})"),
            Language::En => format!(" (the copy {id} didn't stop: {why})"),
        }
    }
    #[must_use]
    pub fn without_options(agent: &str) -> String {
        match language::now() {
            Language::Pt => {
                format!("{agent} voltou sem as opções dele: confira o modelo e as permissões")
            }
            Language::En => format!(
                "{agent} came back without its options: check the model and the permissions"
            ),
        }
    }
    #[must_use]
    pub fn not_back(agent: &str, why: &str) -> String {
        match language::now() {
            Language::Pt => format!("não voltou: {agent}: {why}"),
            Language::En => format!("didn't resume: {agent}: {why}"),
        }
    }
    #[must_use]
    pub fn agent_not_back(agent: &str, why: &str) -> String {
        match language::now() {
            Language::Pt => format!("{agent} não voltou: {why}"),
            Language::En => format!("{agent} didn't resume: {why}"),
        }
    }
    #[must_use]
    pub fn some_resumed(back: &str, total: &str, rest: &str) -> String {
        match language::now() {
            Language::Pt => format!("{back} de {total} retomados; {rest}"),
            Language::En => format!("{back} of {total} resumed; {rest}"),
        }
    }
    #[must_use]
    pub fn kept_back(count: usize) -> String {
        if count == 1 {
            match language::now() {
                Language::Pt => {
                    format!("{count} agente não voltou e fica guardado pra tentar de novo")
                }
                Language::En => {
                    format!("{count} agent didn't resume and is kept so you can try again")
                }
            }
        } else {
            match language::now() {
                Language::Pt => {
                    format!("{count} agentes não voltaram e ficam guardados pra tentar de novo")
                }
                Language::En => {
                    format!("{count} agents didn't resume and are kept so you can try again")
                }
            }
        }
    }
    #[must_use]
    pub fn back_with(count: usize) -> String {
        if count == 1 {
            match language::now() {
                Language::Pt => format!("O Windows voltou ao trabalho: {count} agente retomado"),
                Language::En => format!("Windows resumed: {count} agent back"),
            }
        } else {
            match language::now() {
                Language::Pt => format!("O Windows voltou ao trabalho: {count} agentes retomados"),
                Language::En => format!("Windows resumed: {count} agents back"),
            }
        }
    }
    #[must_use]
    pub fn free_kept(count: usize) -> String {
        if count == 1 {
            match language::now() {
                Language::Pt => format!("O Windows está livre · {count} agente guardado"),
                Language::En => format!("Everything on Windows is paused · {count} agent kept"),
            }
        } else {
            match language::now() {
                Language::Pt => format!("O Windows está livre · {count} agentes guardados"),
                Language::En => format!("Everything on Windows is paused · {count} agents kept"),
            }
        }
    }
}

pub mod hello_errors {
    use crate::language::{self, Language};

    #[must_use]
    pub fn unsupported() -> &'static str {
        match language::now() {
            Language::Pt => "o Windows Hello não está configurado neste Windows",
            Language::En => "Windows Hello isn't set up on this computer",
        }
    }
    #[must_use]
    pub fn exists() -> &'static str {
        match language::now() {
            Language::Pt => "a chave da Bridge já existe no Windows Hello",
            Language::En => "Bridge's key already exists in Windows Hello",
        }
    }
    #[must_use]
    pub fn no_key() -> &'static str {
        match language::now() {
            Language::Pt => "a chave da Bridge não existe no Windows Hello",
            Language::En => "Bridge's key doesn't exist in Windows Hello",
        }
    }
    #[must_use]
    pub fn canceled() -> &'static str {
        match language::now() {
            Language::Pt => "o pedido foi cancelado",
            Language::En => "the request was canceled",
        }
    }
    #[must_use]
    pub fn locked() -> &'static str {
        match language::now() {
            Language::Pt => "o Windows Hello está bloqueado por tentativas erradas",
            Language::En => "Windows Hello is locked after wrong attempts",
        }
    }
    #[must_use]
    pub fn failed(why: &str) -> String {
        match language::now() {
            Language::Pt => format!("o Windows Hello falhou: {why}"),
            Language::En => format!("Windows Hello failed: {why}"),
        }
    }
}

pub mod hello_went {
    use crate::language::{self, Language};

    #[must_use]
    pub fn unsupported() -> &'static str {
        match language::now() {
            Language::Pt => "não está configurado neste Windows",
            Language::En => "isn't set up on this computer",
        }
    }
    #[must_use]
    pub fn exists() -> &'static str {
        match language::now() {
            Language::Pt => "já tem a chave da Bridge",
            Language::En => "already has Bridge's key",
        }
    }
    #[must_use]
    pub fn no_key() -> &'static str {
        match language::now() {
            Language::Pt => "não tem a chave da Bridge",
            Language::En => "doesn't have Bridge's key",
        }
    }
    #[must_use]
    pub fn canceled() -> &'static str {
        match language::now() {
            Language::Pt => "foi cancelado",
            Language::En => "was canceled",
        }
    }
    #[must_use]
    pub fn locked() -> &'static str {
        match language::now() {
            Language::Pt => "está bloqueado por tentativas erradas",
            Language::En => "is locked after wrong attempts",
        }
    }
    #[must_use]
    pub fn failed(why: &str) -> String {
        match language::now() {
            Language::Pt => format!("falhou ({why})"),
            Language::En => format!("failed ({why})"),
        }
    }
}

pub mod mac_seen {
    use crate::language::{self, Language};

    #[must_use]
    pub fn not_linked() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Os agentes do Mac aparecem aqui quando as duas Bridges estiverem ligadas."
            }
            Language::En => "The agents on your Mac show here once Bridge is linked on both.",
        }
    }
    #[must_use]
    pub fn link_lost() -> &'static str {
        match language::now() {
            Language::Pt => "O elo com o Mac caiu.",
            Language::En => "The link with your Mac dropped.",
        }
    }
    #[must_use]
    pub fn no_answer_yet() -> &'static str {
        match language::now() {
            Language::Pt => {
                "O Mac está ligado, mas não respondeu. A Bridge de lá pode estar desatualizada."
            }
            Language::En => {
                "Your Mac is linked but didn't answer. Bridge there may be out of date."
            }
        }
    }
    #[must_use]
    pub fn no_answer() -> &'static str {
        match language::now() {
            Language::Pt => "O Mac está ligado, mas não respondeu.",
            Language::En => "Your Mac is linked but didn't answer.",
        }
    }
    #[must_use]
    pub fn home_closed() -> &'static str {
        match language::now() {
            Language::Pt => "A Bridge não usa o acesso de casa ao Mac.",
            Language::En => "Bridge doesn't use the home access to your Mac.",
        }
    }
    #[must_use]
    pub fn unknown_answer() -> &'static str {
        match language::now() {
            Language::Pt => "O Mac respondeu num formato que esta Bridge não conhece.",
            Language::En => "Your Mac answered in a format this Bridge can't read.",
        }
    }
}

pub mod stuck_move {
    use crate::language::{self, Language};

    #[must_use]
    pub fn title(agent: &str) -> String {
        match language::now() {
            Language::Pt => format!("A travessia do {agent} ficou no meio"),
            Language::En => format!("The move of {agent} stopped halfway"),
        }
    }
    #[must_use]
    pub fn no_step() -> &'static str {
        match language::now() {
            Language::Pt => "Nenhum passo tinha sido feito.",
            Language::En => "No step had been done.",
        }
    }
    #[must_use]
    pub fn last_step(step: &str) -> String {
        match language::now() {
            Language::Pt => format!("O último passo feito foi \"{step}\"."),
            Language::En => format!("The last step done was “{step}”."),
        }
    }
    #[must_use]
    pub fn partly_undone(last: &str) -> String {
        match language::now() {
            Language::Pt => format!("{last} A Bridge já desfez parte dela."),
            Language::En => format!("{last} Bridge has already undone part of it."),
        }
    }
    #[must_use]
    pub fn began(since: &str) -> String {
        match language::now() {
            Language::Pt => format!("Começou {since}."),
            Language::En => format!("Started {since}."),
        }
    }
    #[must_use]
    pub fn note() -> &'static str {
        match language::now() {
            Language::Pt => "O \"Devolver ao Windows\" se faz na Bridge do Mac, por enquanto.",
            Language::En => "For now, move it back to Windows from Bridge on your Mac.",
        }
    }
}

pub mod since_then {
    use crate::language::{self, Language};

    #[must_use]
    pub fn just_now() -> &'static str {
        match language::now() {
            Language::Pt => "agora",
            Language::En => "now",
        }
    }
    #[must_use]
    pub fn seconds(seconds: &str) -> String {
        match language::now() {
            Language::Pt => format!("há {seconds} s"),
            Language::En => format!("{seconds} s ago"),
        }
    }
    #[must_use]
    pub fn minutes(minutes: &str) -> String {
        match language::now() {
            Language::Pt => format!("há {minutes} min"),
            Language::En => format!("{minutes} min ago"),
        }
    }
    #[must_use]
    pub fn hours(hours: &str) -> String {
        match language::now() {
            Language::Pt => format!("há {hours} h"),
            Language::En => format!("{hours} h ago"),
        }
    }
    #[must_use]
    pub fn hours_and_minutes(hours: &str, minutes: &str) -> String {
        match language::now() {
            Language::Pt => format!("há {hours} h {minutes} min"),
            Language::En => format!("{hours} h {minutes} min ago"),
        }
    }
    #[must_use]
    pub fn days(days: &str, hours: &str) -> String {
        match language::now() {
            Language::Pt => format!("há {days} d {hours} h"),
            Language::En => format!("{days} d {hours} h ago"),
        }
    }
}

pub mod tray_menu {
    use crate::language::{self, Language};

    #[must_use]
    pub fn free() -> &'static str {
        match language::now() {
            Language::Pt => "Liberar o Windows",
            Language::En => "Pause all on Windows",
        }
    }
    #[must_use]
    pub fn wake() -> &'static str {
        match language::now() {
            Language::Pt => "Religar o Windows",
            Language::En => "Resume all on Windows",
        }
    }
    #[must_use]
    pub fn quit() -> &'static str {
        match language::now() {
            Language::Pt => "Sair",
            Language::En => "Quit",
        }
    }
    #[must_use]
    pub fn quit_answering() -> &'static str {
        match language::now() {
            Language::Pt => "Sair (este computador deixa de responder aos outros)",
            Language::En => "Quit (this computer stops answering the others)",
        }
    }
    #[must_use]
    pub fn open() -> &'static str {
        match language::now() {
            Language::Pt => "Abrir a Bridge",
            Language::En => "Open Bridge",
        }
    }
    #[must_use]
    pub fn asks_about_move() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Um agente está mudando de computador. Se você sair agora, a mudança para no meio, e a Bridge só a resolve quando abrir de novo.\n\nSair mesmo assim?"
            }
            Language::En => {
                "An agent is moving to another computer. If you quit now, the move stops halfway, and Bridge only sorts it out when it opens again.\n\nQuit anyway?"
            }
        }
    }
    #[must_use]
    pub fn tells_others() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Os seus outros computadores deixam de ver este até a Bridge abrir de novo. Para continuar à vista, feche só a janela: a Bridge fica na bandeja.\n\nSair da Bridge?"
            }
            Language::En => {
                "Your other computers stop seeing this one until Bridge opens again. To stay visible, just close the window: Bridge stays in the tray.\n\nQuit Bridge?"
            }
        }
    }
    #[must_use]
    pub fn unseen() -> &'static str {
        match language::now() {
            Language::Pt => "Bridge: nenhum dos seus outros computadores está vendo este",
            Language::En => "Bridge: none of your other computers can see this one",
        }
    }
    #[must_use]
    pub fn seen_by_one() -> &'static str {
        match language::now() {
            Language::Pt => "Bridge: à vista de 1 computador",
            Language::En => "Bridge: visible to 1 computer",
        }
    }
    #[must_use]
    pub fn seen_by_many(many: &str) -> String {
        match language::now() {
            Language::Pt => format!("Bridge: à vista de {many} computadores"),
            Language::En => format!("Bridge: visible to {many} computers"),
        }
    }
}

pub mod paused_list {
    use crate::language::{self, Language};

    #[must_use]
    pub fn safe_point(opening: &str) -> String {
        match language::now() {
            Language::Pt => format!(
                "{opening} Você foi parado num ponto seguro e voltou de onde estava: confira se ficou algo pela metade."
            ),
            Language::En => format!(
                "{opening} You were stopped at a safe point and resumed where you were: check whether anything was left half done."
            ),
        }
    }
    #[must_use]
    pub fn unread(path: &str) -> String {
        match language::now() {
            Language::Pt => format!(
                "Não consegui ler o diário de quem está estacionado ({path}); nada foi retomado."
            ),
            Language::En => format!(
                "Bridge couldn't read the record of the paused agents ({path}); nothing was resumed."
            ),
        }
    }
    #[must_use]
    pub fn unwritten(path: &str) -> String {
        match language::now() {
            Language::Pt => {
                format!("Não consegui gravar o diário de quem está estacionado ({path}).")
            }
            Language::En => {
                format!("Bridge couldn't save the record of the paused agents ({path}).")
            }
        }
    }
}
