pub mod mode_step {
    use crate::language::{self, Language};

    #[must_use]
    pub fn reach() -> &'static str {
        match language::now() {
            Language::Pt => "Alcançar o Windows",
            Language::En => "Reach Windows",
        }
    }
    #[must_use]
    pub fn list() -> &'static str {
        match language::now() {
            Language::Pt => "Ver os agentes abertos",
            Language::En => "Look at the running agents",
        }
    }
    #[must_use]
    pub fn wait() -> &'static str {
        match language::now() {
            Language::Pt => "Esperar os turnos acabarem",
            Language::En => "Wait for the agents to finish what they are doing",
        }
    }
    #[must_use]
    pub fn stop() -> &'static str {
        match language::now() {
            Language::Pt => "Parar os agentes",
            Language::En => "Pause the agents",
        }
    }
    #[must_use]
    pub fn free() -> &'static str {
        match language::now() {
            Language::Pt => "Liberar a memória do Windows",
            Language::En => "Free the memory on Windows",
        }
    }
    #[must_use]
    pub fn resume() -> &'static str {
        match language::now() {
            Language::Pt => "Retomar os agentes",
            Language::En => "Resume the agents",
        }
    }
}

pub mod mode_run {
    use crate::language::{self, Language};

    #[must_use]
    pub fn canceled() -> &'static str {
        match language::now() {
            Language::Pt => "Cancelado: nenhum agente foi parado",
            Language::En => "Canceled: no agent was paused",
        }
    }
    #[must_use]
    pub fn is_back() -> &'static str {
        match language::now() {
            Language::Pt => "O Windows voltou ao trabalho.",
            Language::En => "Windows is back at work.",
        }
    }
    #[must_use]
    pub fn back() -> &'static str {
        match language::now() {
            Language::Pt => "O Windows voltou ao trabalho",
            Language::En => "Windows resumed",
        }
    }
    #[must_use]
    pub fn not_reached() -> &'static str {
        match language::now() {
            Language::Pt => "Não alcancei o Windows",
            Language::En => "Bridge couldn't reach Windows",
        }
    }
    #[must_use]
    pub fn no_store() -> &'static str {
        match language::now() {
            Language::Pt => "Esta Bridge não tem onde guardar os agentes estacionados",
            Language::En => "Bridge has nowhere to keep the paused agents",
        }
    }
    #[must_use]
    pub fn nobody_parked() -> &'static str {
        match language::now() {
            Language::Pt => "Nenhum agente estava estacionado",
            Language::En => "No agents were paused",
        }
    }
    #[must_use]
    pub fn already(agent: &str) -> String {
        match language::now() {
            Language::Pt => format!("já estava rodando: {agent}"),
            Language::En => format!("was already running: {agent}"),
        }
    }
    #[must_use]
    pub fn resumed(agent: &str) -> String {
        match language::now() {
            Language::Pt => format!("retomado: {agent}"),
            Language::En => format!("resumed: {agent}"),
        }
    }
    #[must_use]
    pub fn just_canceled() -> &'static str {
        match language::now() {
            Language::Pt => "Cancelado",
            Language::En => "Canceled",
        }
    }
    #[must_use]
    pub fn of(back: &str, total: &str) -> String {
        match language::now() {
            Language::Pt => format!("{back} de {total}"),
            Language::En => format!("{back} of {total}"),
        }
    }
    #[must_use]
    pub fn counts(running: &str, sleeping: &str) -> String {
        match language::now() {
            Language::Pt => format!("{running} rodando, {sleeping} dormindo"),
            Language::En => format!("{running} running, {sleeping} sleeping"),
        }
    }
    #[must_use]
    pub fn unchecked(why: &str) -> String {
        match language::now() {
            Language::Pt => {
                format!("Parei os agentes, mas não consegui conferir se ficaram parados: {why}")
            }
            Language::En => format!(
                "The agents were paused, but Bridge couldn't check that they stayed that way: {why}"
            ),
        }
    }
    #[must_use]
    pub fn woken_by(agents: &str) -> String {
        match language::now() {
            Language::Pt => {
                format!("O Windows não ficou livre: outro programa voltou a ligar {agents}")
            }
            Language::En => format!(
                "Not everything on Windows is paused: another program started {agents} again"
            ),
        }
    }
    #[must_use]
    pub fn memory(free: &str, total: &str) -> String {
        match language::now() {
            Language::Pt => format!(" · {free} livres de {total}"),
            Language::En => format!(" · {free} free of {total}"),
        }
    }
    #[must_use]
    pub fn now() -> &'static str {
        match language::now() {
            Language::Pt => "Desligando agora, sem esperar",
            Language::En => "Pausing now, without waiting",
        }
    }
    #[must_use]
    pub fn nobody_runs() -> &'static str {
        match language::now() {
            Language::Pt => "Nenhum agente rodando",
            Language::En => "No agents running",
        }
    }
    #[must_use]
    pub fn busy(agents: &str) -> String {
        match language::now() {
            Language::Pt => format!("ainda trabalhando: {agents}"),
            Language::En => format!("still working: {agents}"),
        }
    }
    #[must_use]
    pub fn nobody_stopped() -> &'static str {
        match language::now() {
            Language::Pt => "Ninguém foi parado",
            Language::En => "No agent was paused",
        }
    }
    #[must_use]
    pub fn nobody_open() -> &'static str {
        match language::now() {
            Language::Pt => "Nenhum agente aberto",
            Language::En => "No agents running",
        }
    }
    #[must_use]
    pub fn may_wake(agents: &str) -> String {
        match language::now() {
            Language::Pt => {
                format!("{agents} na lista do Claude: outro programa ainda pode acordar")
            }
            Language::En => {
                format!("{agents}: still in Claude Code's list, so another program could wake them")
            }
        }
    }
    #[must_use]
    pub fn stopped(total: &str) -> String {
        match language::now() {
            Language::Pt => format!("{total} parados"),
            Language::En => format!("{total} paused"),
        }
    }
    #[must_use]
    pub fn unreachable() -> &'static str {
        match language::now() {
            Language::Pt => "Não alcancei o Windows. Ele está ligado e na mesma rede de casa?",
            Language::En => "Bridge couldn't reach Windows. Is it on and on the same network?",
        }
    }
    #[must_use]
    pub fn took_long(what: &str) -> String {
        match language::now() {
            Language::Pt => format!("{what} passou do tempo"),
            Language::En => format!("{what} took too long"),
        }
    }
    #[must_use]
    pub fn exited(what: &str, code: &str) -> String {
        match language::now() {
            Language::Pt => format!("{what} saiu com erro {code}"),
            Language::En => format!("{what} ended with error {code}"),
        }
    }
    #[must_use]
    pub fn not_back(total: &str) -> String {
        match language::now() {
            Language::Pt => {
                format!("{total} agente(s) não voltaram; ficam guardados pra tentar de novo")
            }
            Language::En => {
                format!("{total} agent(s) didn't resume; they are kept so you can try again")
            }
        }
    }
    #[must_use]
    pub fn back_with(total: &str) -> String {
        match language::now() {
            Language::Pt => format!("O Windows voltou ao trabalho: {total} agente(s) retomados"),
            Language::En => format!("Windows resumed: {total} agent(s) back"),
        }
    }
    #[must_use]
    pub fn free_with(total: &str) -> String {
        match language::now() {
            Language::Pt => format!("O Windows está livre · {total} agente(s) guardados"),
            Language::En => format!("Everything on Windows is paused · {total} agent(s) kept"),
        }
    }
    #[must_use]
    pub fn no_history(why: &str) -> String {
        match language::now() {
            Language::Pt => format!("não gravei o histórico: {why}"),
            Language::En => format!("the history wasn't saved: {why}"),
        }
    }
}

pub mod parking {
    use crate::language::{self, Language};

    #[must_use]
    pub fn parking_mac() -> &'static str {
        match language::now() {
            Language::Pt => "Estacionando os agentes do Mac…",
            Language::En => "Pausing the agents on your Mac…",
        }
    }
    #[must_use]
    pub fn nobody_on_mac() -> &'static str {
        match language::now() {
            Language::Pt => "Nenhum agente rodando no Mac.",
            Language::En => "No agents running on your Mac.",
        }
    }
    #[must_use]
    pub fn resuming_mac() -> &'static str {
        match language::now() {
            Language::Pt => "Retomando os agentes do Mac…",
            Language::En => "Resuming the agents on your Mac…",
        }
    }
    #[must_use]
    pub fn some_back(done: &str, total: &str, left: &str) -> String {
        match language::now() {
            Language::Pt => format!("{done} de {total} voltaram; {left} não."),
            Language::En => format!("{done} of {total} resumed; {left} didn't."),
        }
    }
    #[must_use]
    pub fn end_of_day() -> &'static str {
        match language::now() {
            Language::Pt => "FIM DO DIA",
            Language::En => "END OF THE DAY",
        }
    }
    #[must_use]
    pub fn end_of_day_plain() -> &'static str {
        match language::now() {
            Language::Pt => "Fim do dia",
            Language::En => "End of the day",
        }
    }
    #[must_use]
    pub fn resume() -> &'static str {
        match language::now() {
            Language::Pt => "Retomar",
            Language::En => "Resume",
        }
    }
    #[must_use]
    pub fn only_mac() -> &'static str {
        match language::now() {
            Language::Pt => "Desligar só o Mac",
            Language::En => "Pause only your Mac",
        }
    }
    #[must_use]
    pub fn all() -> &'static str {
        match language::now() {
            Language::Pt => "Desligar tudo",
            Language::En => "Pause all",
        }
    }
    #[must_use]
    pub fn ask_only_mac() -> &'static str {
        match language::now() {
            Language::Pt => "Desligar só os agentes deste Mac?",
            Language::En => "Pause only the agents on this Mac?",
        }
    }
    #[must_use]
    pub fn ask_all() -> &'static str {
        match language::now() {
            Language::Pt => "Desligar todos os agentes?",
            Language::En => "Pause all agents?",
        }
    }
    #[must_use]
    pub fn now() -> &'static str {
        match language::now() {
            Language::Pt => "Desligar agora, sem esperar",
            Language::En => "Pause now, without waiting",
        }
    }
    #[must_use]
    pub fn running_on_mac(running: &str) -> String {
        match language::now() {
            Language::Pt => format!("{running} neste Mac"),
            Language::En => format!("{running} on this Mac"),
        }
    }
    #[must_use]
    pub fn running_on_windows(running: &str) -> String {
        match language::now() {
            Language::Pt => format!("{running} neste Windows"),
            Language::En => format!("{running} on this Windows computer"),
        }
    }
    #[must_use]
    pub fn nobody() -> &'static str {
        match language::now() {
            Language::Pt => "Nenhum agente rodando",
            Language::En => "No agents running",
        }
    }
    #[must_use]
    pub fn only_mac_keeps() -> &'static str {
        match language::now() {
            Language::Pt => "\"Desligar só o Mac\" desliga só os daqui. Os do Windows continuam.",
            Language::En => {
                "“Pause only your Mac” pauses only the agents here. The ones on Windows keep running."
            }
        }
    }
    #[must_use]
    pub fn only_mac_away() -> &'static str {
        match language::now() {
            Language::Pt => {
                "O Windows está ligado pela internet: \"Desligar só o Mac\" desliga só os daqui, e os do Windows continuam."
            }
            Language::En => {
                "Windows is linked over the internet: “Pause only your Mac” pauses only the agents here, and the ones on Windows keep running."
            }
        }
    }
    #[must_use]
    pub fn windows_free() -> &'static str {
        match language::now() {
            Language::Pt => "Windows livre",
            Language::En => "Windows: all paused",
        }
    }
    #[must_use]
    pub fn windows_silent() -> &'static str {
        match language::now() {
            Language::Pt => "Windows sem resposta",
            Language::En => "Windows: no answer",
        }
    }
    #[must_use]
    pub fn mac_silent() -> &'static str {
        match language::now() {
            Language::Pt => "Mac sem resposta",
            Language::En => "Mac: no answer",
        }
    }
    #[must_use]
    pub fn how() -> &'static str {
        match language::now() {
            Language::Pt => {
                "\"Desligar tudo\" estaciona cada um num ponto seguro, e \"Retomar\" traz de volta."
            }
            Language::En => {
                "“Pause all” pauses each one at a safe point, and “Resume” brings them back."
            }
        }
    }
    #[must_use]
    pub fn on_mac(agents: &str) -> String {
        match language::now() {
            Language::Pt => format!("No Mac: {agents}."),
            Language::En => format!("On your Mac: {agents}."),
        }
    }
    #[must_use]
    pub fn on_windows(agents: &str) -> String {
        match language::now() {
            Language::Pt => format!("No Windows: {agents}, e o Windows fica livre."),
            Language::En => format!("On Windows: {agents}. Everything there is paused."),
        }
    }
    #[must_use]
    pub fn windows_goes_on() -> &'static str {
        match language::now() {
            Language::Pt => "Os agentes do Windows continuam.",
            Language::En => "The agents on Windows keep running.",
        }
    }
    #[must_use]
    pub fn windows_away() -> &'static str {
        match language::now() {
            Language::Pt => "O Windows está ligado pela internet, e os agentes de lá continuam.",
            Language::En => "Windows is linked over the internet, and its agents keep running.",
        }
    }
    #[must_use]
    pub fn mac_away() -> &'static str {
        match language::now() {
            Language::Pt => "O Mac está ligado pela internet, e os agentes de lá continuam.",
            Language::En => "Your Mac is linked over the internet, and its agents keep running.",
        }
    }
    #[must_use]
    pub fn mac_quiet() -> &'static str {
        match language::now() {
            Language::Pt => "O Mac não responde, então ele fica como está.",
            Language::En => "Your Mac isn't responding, so it stays as it is.",
        }
    }
    #[must_use]
    pub fn in_background() -> &'static str {
        match language::now() {
            Language::Pt => "São os agentes em segundo plano (claude --bg).",
            Language::En => "These are the background agents (claude --bg).",
        }
    }
    #[must_use]
    pub fn terminals(agents: &str) -> String {
        match language::now() {
            Language::Pt => format!("Ficam ligados os abertos num terminal: {agents}."),
            Language::En => format!("The ones open in a terminal keep running: {agents}."),
        }
    }
    #[must_use]
    pub fn picks_up() -> &'static str {
        match language::now() {
            Language::Pt => "O \"Retomar\" traz cada um de volta de onde parou.",
            Language::En => "“Resume” brings each one back where it left off.",
        }
    }
    #[must_use]
    pub fn finishing() -> &'static str {
        match language::now() {
            Language::Pt => "terminando o turno",
            Language::En => "finishing its task",
        }
    }
    #[must_use]
    pub fn returning() -> &'static str {
        match language::now() {
            Language::Pt => "voltando…",
            Language::En => "resuming…",
        }
    }
    #[must_use]
    pub fn stopping() -> &'static str {
        match language::now() {
            Language::Pt => "parando…",
            Language::En => "pausing…",
        }
    }
    #[must_use]
    pub fn parked() -> &'static str {
        match language::now() {
            Language::Pt => "estacionado",
            Language::En => "paused",
        }
    }
    #[must_use]
    pub fn may_wake() -> &'static str {
        match language::now() {
            Language::Pt => "estacionado, mas outro programa ainda pode acordar",
            Language::En => "paused, but another program could still wake it",
        }
    }
    #[must_use]
    pub fn is_back() -> &'static str {
        match language::now() {
            Language::Pt => "voltou",
            Language::En => "resumed",
        }
    }
    #[must_use]
    pub fn mac_is_back() -> &'static str {
        match language::now() {
            Language::Pt => "O Mac voltou do \"Desligar tudo\".",
            Language::En => "The Mac is back from “Pause all”.",
        }
    }
    #[must_use]
    pub fn still_working() -> &'static str {
        match language::now() {
            Language::Pt => "Ainda está trabalhando. Ficou ligado.",
            Language::En => "It is still working. It keeps running.",
        }
    }
    #[must_use]
    pub fn left_on() -> &'static str {
        match language::now() {
            Language::Pt => "Ficou ligado.",
            Language::En => "It keeps running.",
        }
    }
    #[must_use]
    pub fn gone_meanwhile() -> &'static str {
        match language::now() {
            Language::Pt => "Já não estava aberto quando a espera acabou.",
            Language::En => "It was no longer running when the wait ended.",
        }
    }
    #[must_use]
    pub fn canceled() -> &'static str {
        match language::now() {
            Language::Pt => "Cancelado. Ficou ligado.",
            Language::En => "Canceled. It keeps running.",
        }
    }
    #[must_use]
    pub fn opened_one(agent: &str) -> String {
        match language::now() {
            Language::Pt => format!("{agent} abriu enquanto isso e continua ligado."),
            Language::En => format!("{agent} started in the meantime and keeps running."),
        }
    }
    #[must_use]
    pub fn opened_many(agents: &str) -> String {
        match language::now() {
            Language::Pt => format!("{agents} abriram enquanto isso e continuam ligados."),
            Language::En => format!("{agents} started in the meantime and keep running."),
        }
    }
    #[must_use]
    pub fn not_found() -> &'static str {
        match language::now() {
            Language::Pt => "Não achei o agente em segundo plano dele. Ficou como estava.",
            Language::En => "Its background agent wasn't found. It stays as it was.",
        }
    }
    #[must_use]
    pub fn not_stopped(why: &str) -> String {
        match language::now() {
            Language::Pt => format!("Não consegui parar ({why}). Ficou ligado."),
            Language::En => format!("Bridge couldn't pause it ({why}). It keeps running."),
        }
    }
    #[must_use]
    pub fn unchecked(why: &str) -> String {
        match language::now() {
            Language::Pt => format!("Parei, mas não consegui conferir se ficou parado: {why}"),
            Language::En => {
                format!("It was paused, but Bridge couldn't check that it stayed that way: {why}")
            }
        }
    }
    #[must_use]
    pub fn woken() -> &'static str {
        match language::now() {
            Language::Pt => "Outro programa voltou a ligar. Ficou ligado.",
            Language::En => "Another program started it again. It keeps running.",
        }
    }
    #[must_use]
    pub fn it(what: &str) -> String {
        match language::now() {
            Language::Pt => format!("Ele {what}."),
            Language::En => format!("It {what}."),
        }
    }
    #[must_use]
    pub fn without_options() -> &'static str {
        match language::now() {
            Language::Pt => "voltou sem as opções dele: confira o modelo e as permissões",
            Language::En => "came back without its options: check the model and the permissions",
        }
    }
    #[must_use]
    pub fn safe_point(opening: &str) -> String {
        match language::now() {
            Language::Pt => format!(
                "{opening} Você foi parado num ponto seguro e voltou de onde estava: confira se ficou algo pela metade."
            ),
            Language::En => format!(
                "{opening} You were paused at a safe point and are back where you were: check if anything was left half done."
            ),
        }
    }
    #[must_use]
    pub fn windows_unknown(why: &str) -> String {
        match language::now() {
            Language::Pt => {
                format!("O Windows não respondeu, então não sei quem está estacionado lá ({why}).")
            }
            Language::En => format!(
                "Windows didn't answer, so it isn't known which agents are paused there ({why})."
            ),
        }
    }
    #[must_use]
    pub fn record_unread(path: &str) -> String {
        match language::now() {
            Language::Pt => format!(
                "Não consegui ler o diário de quem está estacionado ({path}); nada foi retomado."
            ),
            Language::En => format!(
                "Bridge couldn't read the record of paused agents ({path}), so nothing was resumed."
            ),
        }
    }
    #[must_use]
    pub fn record_unwritten(path: &str) -> String {
        match language::now() {
            Language::Pt => {
                format!("Não consegui gravar o diário de quem está estacionado ({path}).")
            }
            Language::En => format!("Bridge couldn't save the record of paused agents ({path})."),
        }
    }
    #[must_use]
    pub fn record_place() -> &'static str {
        match language::now() {
            Language::Pt => "o diário de quem está estacionado no Windows",
            Language::En => "the record of paused agents on Windows",
        }
    }
    #[must_use]
    pub fn no_connection() -> &'static str {
        match language::now() {
            Language::Pt => "sem conexão",
            Language::En => "no connection",
        }
    }
    #[must_use]
    pub fn took_long() -> &'static str {
        match language::now() {
            Language::Pt => "passou do tempo",
            Language::En => "it took too long",
        }
    }
    #[must_use]
    pub fn agent() -> &'static str {
        match language::now() {
            Language::Pt => "agente",
            Language::En => "agent",
        }
    }
    #[must_use]
    pub fn parked_mac(count: usize) -> String {
        if count == 1 {
            match language::now() {
                Language::Pt => format!("{count} agente estacionado no Mac"),
                Language::En => format!("{count} agent paused on your Mac"),
            }
        } else {
            match language::now() {
                Language::Pt => format!("{count} agentes estacionados no Mac"),
                Language::En => format!("{count} agents paused on your Mac"),
            }
        }
    }
    #[must_use]
    pub fn parked_windows(count: usize) -> String {
        if count == 1 {
            match language::now() {
                Language::Pt => format!("{count} agente estacionado no Windows"),
                Language::En => format!("{count} agent paused on Windows"),
            }
        } else {
            match language::now() {
                Language::Pt => format!("{count} agentes estacionados no Windows"),
                Language::En => format!("{count} agents paused on Windows"),
            }
        }
    }
    #[must_use]
    pub fn some_parked(done: &str, total: &str, left: &str) -> String {
        match language::now() {
            Language::Pt => format!("{done} de {total} estacionados no Mac; {left}."),
            Language::En => format!("{done} of {total} paused on your Mac; {left}."),
        }
    }
    #[must_use]
    pub fn left(count: usize) -> String {
        if count == 1 {
            match language::now() {
                Language::Pt => format!("{count} ficou ligado"),
                Language::En => format!("{count} keeps running"),
            }
        } else {
            match language::now() {
                Language::Pt => format!("{count} ficaram ligados"),
                Language::En => format!("{count} keep running"),
            }
        }
    }
    #[must_use]
    pub fn back_on_mac(count: usize) -> String {
        if count == 1 {
            match language::now() {
                Language::Pt => format!("{count} agente voltou no Mac."),
                Language::En => format!("{count} agent resumed on your Mac."),
            }
        } else {
            match language::now() {
                Language::Pt => format!("{count} agentes voltaram no Mac."),
                Language::En => format!("{count} agents resumed on your Mac."),
            }
        }
    }
    #[must_use]
    pub fn running(count: usize) -> String {
        if count == 1 {
            match language::now() {
                Language::Pt => format!("{count} agente rodando"),
                Language::En => format!("{count} agent running"),
            }
        } else {
            match language::now() {
                Language::Pt => format!("{count} agentes rodando"),
                Language::En => format!("{count} agents running"),
            }
        }
    }
    #[must_use]
    pub fn open_stay(count: usize) -> String {
        if count == 1 {
            match language::now() {
                Language::Pt => "O que está aberto num terminal fica como está.".to_owned(),
                Language::En => "The one open in a terminal stays as it is.".to_owned(),
            }
        } else {
            match language::now() {
                Language::Pt => format!("Os {count} abertos num terminal ficam como estão."),
                Language::En => format!("The {count} open in a terminal stay as they are."),
            }
        }
    }
    #[must_use]
    pub fn one_open_stays() -> &'static str {
        match language::now() {
            Language::Pt => "O aberto num terminal fica como está.",
            Language::En => "The one open in a terminal stays as it is.",
        }
    }
    #[must_use]
    pub fn terminal_left(count: usize) -> String {
        if count == 1 {
            match language::now() {
                Language::Pt => format!("{count} agente aberto num terminal ficou ligado."),
                Language::En => format!("{count} agent open in a terminal keeps running."),
            }
        } else {
            match language::now() {
                Language::Pt => format!("{count} agentes abertos num terminal ficaram ligados."),
                Language::En => format!("{count} agents open in a terminal keep running."),
            }
        }
    }
    #[must_use]
    pub fn others_go_on() -> &'static str {
        match language::now() {
            Language::Pt => "Os agentes dos seus outros computadores continuam.",
            Language::En => "The agents on your other computers keep running.",
        }
    }
}

pub mod day_end {
    use crate::language::{self, Language};

    #[must_use]
    pub fn hello() -> &'static str {
        match language::now() {
            Language::Pt => "Esperando o Windows Hello pro pedido ao Mac…",
            Language::En => "Waiting for Windows Hello to ask your Mac…",
        }
    }
    #[must_use]
    pub fn mac_accepted() -> &'static str {
        match language::now() {
            Language::Pt => "O Mac aceitou.",
            Language::En => "Your Mac accepted.",
        }
    }
    #[must_use]
    pub fn only_windows() -> &'static str {
        match language::now() {
            Language::Pt => "Liberar só o Windows",
            Language::En => "Pause only Windows",
        }
    }
    #[must_use]
    pub fn ask_only_windows() -> &'static str {
        match language::now() {
            Language::Pt => "Liberar só o Windows?",
            Language::En => "Pause only Windows?",
        }
    }
    #[must_use]
    pub fn free_now() -> &'static str {
        match language::now() {
            Language::Pt => "Liberar agora",
            Language::En => "Pause now",
        }
    }
    #[must_use]
    pub fn away_how() -> &'static str {
        match language::now() {
            Language::Pt => {
                "O Mac está ligado pela internet: \"Liberar só o Windows\" desliga só os daqui, e os do Mac continuam."
            }
            Language::En => {
                "Your Mac is linked over the internet: “Pause only Windows” pauses only the agents here, and the ones on your Mac keep running."
            }
        }
    }
    #[must_use]
    pub fn silent_how() -> &'static str {
        match language::now() {
            Language::Pt => {
                "O Mac não responde: \"Liberar só o Windows\" desliga só os daqui, e o Mac fica como está."
            }
            Language::En => {
                "Your Mac isn't responding: “Pause only Windows” pauses only the agents here, and your Mac stays as it is."
            }
        }
    }
    #[must_use]
    pub fn mac_first() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Primeiro o Mac pede o Windows Hello. Se você recusar, ou se o Mac disser não, nada muda em lado nenhum."
            }
            Language::En => {
                "Your Mac asks for Windows Hello first. If you decline, or your Mac says no, nothing changes anywhere."
            }
        }
    }
    #[must_use]
    pub fn unknown() -> &'static str {
        match language::now() {
            Language::Pt => "A Bridge respondeu num formato que a tela não conhece.",
            Language::En => "Bridge got an answer this screen can't read.",
        }
    }
    #[must_use]
    pub fn resumes_windows() -> &'static str {
        match language::now() {
            Language::Pt => "Retomando os do Windows…",
            Language::En => "Resuming the agents on Windows…",
        }
    }
    #[must_use]
    pub fn frees_windows() -> &'static str {
        match language::now() {
            Language::Pt => "Liberando só o Windows…",
            Language::En => "Pausing only Windows…",
        }
    }
    #[must_use]
    pub fn resumes_both() -> &'static str {
        match language::now() {
            Language::Pt => "Retomando: o Mac primeiro, depois o Windows…",
            Language::En => "Resuming: your Mac first, then Windows…",
        }
    }
    #[must_use]
    pub fn pauses_both() -> &'static str {
        match language::now() {
            Language::Pt => "Desligando: o Mac primeiro, depois o Windows…",
            Language::En => "Pausing: your Mac first, then Windows…",
        }
    }
    #[must_use]
    pub fn unseen() -> &'static str {
        match language::now() {
            Language::Pt => "Não consegui ver os agentes deste Windows. Liberar mesmo assim?",
            Language::En => "Bridge couldn't see the agents on this computer. Pause anyway?",
        }
    }
    #[must_use]
    pub fn is_free() -> &'static str {
        match language::now() {
            Language::Pt => "O Windows está livre.",
            Language::En => "Everything on Windows is paused.",
        }
    }
    #[must_use]
    pub fn no_text() -> &'static str {
        match language::now() {
            Language::Pt => "erro sem texto",
            Language::En => "an error without details",
        }
    }
    #[must_use]
    pub fn odd_state() -> &'static str {
        match language::now() {
            Language::Pt => {
                "O núcleo mandou o estado do Windows numa forma que a tela não conhece."
            }
            Language::En => "Bridge got the state of Windows in a form this screen can't read.",
        }
    }
    #[must_use]
    pub fn counting() -> &'static str {
        match language::now() {
            Language::Pt => "Contando os agentes daqui antes de liberar.",
            Language::En => "Counting the agents here before pausing.",
        }
    }
    #[must_use]
    pub fn free_kept(count: usize) -> String {
        if count == 1 {
            match language::now() {
                Language::Pt => format!("O Windows está livre · {count} agente guardado."),
                Language::En => format!("Everything on Windows is paused · {count} agent kept."),
            }
        } else {
            match language::now() {
                Language::Pt => format!("O Windows está livre · {count} agentes guardados."),
                Language::En => format!("Everything on Windows is paused · {count} agents kept."),
            }
        }
    }
    #[must_use]
    pub fn seeing() -> &'static str {
        match language::now() {
            Language::Pt => "Vendo se o Windows está livre…",
            Language::En => "Checking if Windows is paused…",
        }
    }
}

pub mod still_working {
    use crate::language::{self, Language};

    #[must_use]
    pub fn wait() -> &'static str {
        match language::now() {
            Language::Pt => "Esperar mais",
            Language::En => "Keep waiting",
        }
    }
    #[must_use]
    pub fn stop() -> &'static str {
        match language::now() {
            Language::Pt => "Parar mesmo assim",
            Language::En => "Pause anyway",
        }
    }
    #[must_use]
    pub fn keep() -> &'static str {
        match language::now() {
            Language::Pt => "Deixar ligado",
            Language::En => "Keep running",
        }
    }
    #[must_use]
    pub fn cost(button: &str) -> String {
        match language::now() {
            Language::Pt => {
                format!("\"{button}\" para todos agora, e o que estiver no meio se perde.")
            }
            Language::En => {
                format!("“{button}” pauses them all now, and whatever is half done is lost.")
            }
        }
    }
    #[must_use]
    pub fn mac_not(reason: &str) -> String {
        match language::now() {
            Language::Pt => {
                format!("O Mac ainda não desligou: {reason}. Nenhum agente do Mac foi parado.")
            }
            Language::En => {
                format!("Your Mac isn't paused yet: {reason}. No agent on your Mac was paused.")
            }
        }
    }
    #[must_use]
    pub fn windows_not(reason: &str) -> String {
        match language::now() {
            Language::Pt => format!(
                "O Windows ainda não está livre: {reason}. Nenhum agente do Windows foi parado."
            ),
            Language::En => {
                format!("Windows isn't paused yet: {reason}. No agent on Windows was paused.")
            }
        }
    }
    #[must_use]
    pub fn slow_one(agents: &str, time: &str) -> String {
        match language::now() {
            Language::Pt => format!("{agents} continua trabalhando depois de {time}"),
            Language::En => format!("{agents} is still working after {time}"),
        }
    }
    #[must_use]
    pub fn slow_many(agents: &str, time: &str) -> String {
        match language::now() {
            Language::Pt => format!("{agents} continuam trabalhando depois de {time}"),
            Language::En => format!("{agents} are still working after {time}"),
        }
    }
    #[must_use]
    pub fn unread(time: &str) -> String {
        match language::now() {
            Language::Pt => format!("passaram {time} e não consegui ver se os agentes terminaram"),
            Language::En => format!("{time} passed and Bridge couldn't see if the agents finished"),
        }
    }
    #[must_use]
    pub fn changed_one(agents: &str) -> String {
        match language::now() {
            Language::Pt => format!("{agents} começou a trabalhar depois da pergunta"),
            Language::En => format!("{agents} started working after the question"),
        }
    }
    #[must_use]
    pub fn changed_many(agents: &str) -> String {
        match language::now() {
            Language::Pt => format!("{agents} começaram a trabalhar depois da pergunta"),
            Language::En => format!("{agents} started working after the question"),
        }
    }
    #[must_use]
    pub fn and_seconds(minutes: &str, seconds: &str) -> String {
        match language::now() {
            Language::Pt => format!("{minutes} min e {seconds} s"),
            Language::En => format!("{minutes} min {seconds} s"),
        }
    }
    #[must_use]
    pub fn and(head: &str, last: &str) -> String {
        match language::now() {
            Language::Pt => format!("{head} e {last}"),
            Language::En => format!("{head} and {last}"),
        }
    }
}

pub mod menu_bar {
    use crate::language::{self, Language};

    #[must_use]
    pub fn memory() -> &'static str {
        match language::now() {
            Language::Pt => "RAM livre",
            Language::En => "Free memory",
        }
    }
    #[must_use]
    pub fn cancel() -> &'static str {
        match language::now() {
            Language::Pt => "Cancelar",
            Language::En => "Cancel",
        }
    }
    #[must_use]
    pub fn confirm() -> &'static str {
        match language::now() {
            Language::Pt => "Confirmar",
            Language::En => "Confirm",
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
    pub fn quit() -> &'static str {
        match language::now() {
            Language::Pt => "Sair",
            Language::En => "Quit",
        }
    }
    #[must_use]
    pub fn background(total: &str) -> String {
        match language::now() {
            Language::Pt => format!("{total} em segundo plano"),
            Language::En => format!("{total} in the background"),
        }
    }
    #[must_use]
    pub fn ask_now() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Liberar o Windows agora? Os agentes param no meio do que estiverem fazendo."
            }
            Language::En => {
                "Pause all on Windows now? The agents stop in the middle of what they are doing."
            }
        }
    }
    #[must_use]
    pub fn ask(minutes: &str) -> String {
        match language::now() {
            Language::Pt => format!(
                "Liberar o Windows? Os agentes esperam terminar o que estão fazendo (até {minutes} min). Se alguém não terminar, a Bridge pergunta antes de parar."
            ),
            Language::En => format!(
                "Pause all on Windows? The agents finish what they are doing first (up to {minutes} min). If one doesn't finish, Bridge asks before stopping it."
            ),
        }
    }
    #[must_use]
    pub fn working() -> &'static str {
        match language::now() {
            Language::Pt => "Windows trabalhando",
            Language::En => "Windows is working",
        }
    }
    #[must_use]
    pub fn free() -> &'static str {
        match language::now() {
            Language::Pt => "Windows livre",
            Language::En => "Windows: all paused",
        }
    }
    #[must_use]
    pub fn away() -> &'static str {
        match language::now() {
            Language::Pt => "Windows fora do ar",
            Language::En => "Windows is offline",
        }
    }
    #[must_use]
    pub fn unknown() -> &'static str {
        match language::now() {
            Language::Pt => "Estado desconhecido",
            Language::En => "Unknown state",
        }
    }
    #[must_use]
    pub fn looking() -> &'static str {
        match language::now() {
            Language::Pt => "Procurando o Windows…",
            Language::En => "Looking for Windows…",
        }
    }
    #[must_use]
    pub fn resuming() -> &'static str {
        match language::now() {
            Language::Pt => "Religando o Windows",
            Language::En => "Resuming Windows",
        }
    }
    #[must_use]
    pub fn freeing() -> &'static str {
        match language::now() {
            Language::Pt => "Liberando o Windows",
            Language::En => "Pausing all on Windows",
        }
    }
    #[must_use]
    pub fn free_of(free: &str, total: &str) -> String {
        match language::now() {
            Language::Pt => format!("{free} de {total}"),
            Language::En => format!("{free} of {total}"),
        }
    }
}

pub mod leaving {
    use crate::language::{self, Language};

    #[must_use]
    pub fn moving() -> &'static str {
        match language::now() {
            Language::Pt => "Um agente está mudando de computador",
            Language::En => "An agent is moving right now",
        }
    }
    #[must_use]
    pub fn moving_why() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Se você sair agora, a mudança para no meio, e a Bridge só a resolve quando abrir de novo."
            }
            Language::En => {
                "If you quit now, the move stops halfway, and Bridge only sorts it out when you open it again."
            }
        }
    }
    #[must_use]
    pub fn wait() -> &'static str {
        match language::now() {
            Language::Pt => "Esperar",
            Language::En => "Wait",
        }
    }
    #[must_use]
    pub fn anyway() -> &'static str {
        match language::now() {
            Language::Pt => "Sair mesmo assim",
            Language::En => "Quit anyway",
        }
    }
    #[must_use]
    pub fn unseen() -> &'static str {
        match language::now() {
            Language::Pt => "Os seus outros computadores deixam de ver este",
            Language::En => "Your other computers will stop seeing this one",
        }
    }
    #[must_use]
    pub fn unseen_why() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Eles voltam a vê-lo quando a Bridge abrir. Para continuar à vista, feche só a janela: a Bridge fica na barra de menus."
            }
            Language::En => {
                "They see it again when you open Bridge. To stay visible, just close the window: Bridge stays in the menu bar."
            }
        }
    }
    #[must_use]
    pub fn to_applications() -> &'static str {
        match language::now() {
            Language::Pt => "Arraste a Bridge para Aplicativos",
            Language::En => "Drag Bridge to Applications",
        }
    }
    #[must_use]
    pub fn to_applications_why() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Aberta daqui, ela não consegue se atualizar nem abrir com o Mac. Arraste o ícone para a pasta Aplicativos e abra a Bridge de lá."
            }
            Language::En => {
                "From here, Bridge can't update itself or open with your Mac. Drag its icon to the Applications folder and open it from there."
            }
        }
    }
}

pub mod frame {
    use crate::language::{self, Language};

    #[must_use]
    pub fn discard_ask(what: &str) -> String {
        match language::now() {
            Language::Pt => format!("Descartar as alterações em {what}?"),
            Language::En => format!("Discard the changes in {what}?"),
        }
    }
    #[must_use]
    pub fn discard() -> &'static str {
        match language::now() {
            Language::Pt => "Descartar",
            Language::En => "Discard",
        }
    }
    #[must_use]
    pub fn keep_editing() -> &'static str {
        match language::now() {
            Language::Pt => "Continuar editando",
            Language::En => "Keep editing",
        }
    }
    #[must_use]
    pub fn lost() -> &'static str {
        match language::now() {
            Language::Pt => "O que você mudou e não salvou se perde.",
            Language::En => "Anything you changed and didn't save is lost.",
        }
    }
    #[must_use]
    pub fn refresh() -> &'static str {
        match language::now() {
            Language::Pt => "Atualizar",
            Language::En => "Refresh",
        }
    }
    #[must_use]
    pub fn refresh_help() -> &'static str {
        match language::now() {
            Language::Pt => "Olhar os computadores agora",
            Language::En => "Check the computers now",
        }
    }
    #[must_use]
    pub fn tabs() -> &'static str {
        match language::now() {
            Language::Pt => "Abas",
            Language::En => "Tabs",
        }
    }
    #[must_use]
    pub fn demo() -> &'static str {
        match language::now() {
            Language::Pt => "Demonstração",
            Language::En => "Demo",
        }
    }
    #[must_use]
    pub fn connected() -> &'static str {
        match language::now() {
            Language::Pt => "Windows · conectado",
            Language::En => "Windows · connected",
        }
    }
    #[must_use]
    pub fn offline() -> &'static str {
        match language::now() {
            Language::Pt => "Windows · fora do ar",
            Language::En => "Windows · offline",
        }
    }
    #[must_use]
    pub fn searching() -> &'static str {
        match language::now() {
            Language::Pt => "Windows · procurando…",
            Language::En => "Windows · searching…",
        }
    }
    #[must_use]
    pub fn minimize() -> &'static str {
        match language::now() {
            Language::Pt => "Minimizar a janela",
            Language::En => "Minimize the window",
        }
    }
    #[must_use]
    pub fn maximize() -> &'static str {
        match language::now() {
            Language::Pt => "Maximizar a janela",
            Language::En => "Maximize the window",
        }
    }
    #[must_use]
    pub fn restore() -> &'static str {
        match language::now() {
            Language::Pt => "Restaurar a janela",
            Language::En => "Restore the window",
        }
    }
    #[must_use]
    pub fn close() -> &'static str {
        match language::now() {
            Language::Pt => "Fechar a janela",
            Language::En => "Close the window",
        }
    }
    #[must_use]
    pub fn you_are_here(computer: &str) -> String {
        match language::now() {
            Language::Pt => format!("{computer}: você está aqui"),
            Language::En => format!("{computer}: you are here"),
        }
    }
    #[must_use]
    pub fn copied(command: &str, agent: &str) -> String {
        match language::now() {
            Language::Pt => format!(
                "Copiei o comando {command}. Cole no terminal do Windows pra ver o agente {agent}."
            ),
            Language::En => format!(
                "The command {command} was copied. Paste it in the Windows terminal to see the agent {agent}."
            ),
        }
    }
    #[must_use]
    pub fn demo_opens(agent: &str) -> String {
        match language::now() {
            Language::Pt => format!(
                "Na demonstração nada abre. No app de verdade, o agente {agent} abriria no terminal padrão."
            ),
            Language::En => format!(
                "Nothing opens in the demo. In the real app, the agent {agent} would open in the default terminal."
            ),
        }
    }
    #[must_use]
    pub fn demo_focus() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Na demonstração nenhuma janela muda. No app de verdade, o terminal desse agente viria pra frente."
            }
            Language::En => {
                "No window changes in the demo. In the real app, this agent's terminal would come to the front."
            }
        }
    }
    #[must_use]
    pub fn started(agent: &str, computer: &str) -> String {
        match language::now() {
            Language::Pt => format!("O agente {agent} abriu em segundo plano no {computer}."),
            Language::En => format!("The agent {agent} started in the background on {computer}."),
        }
    }
    #[must_use]
    pub fn resumed(agent: &str, computer: &str) -> String {
        match language::now() {
            Language::Pt => {
                format!("O agente {agent} voltou a rodar no {computer}, na mesma conversa.")
            }
            Language::En => {
                format!("Agent {agent} is running again on {computer}, in the same conversation.")
            }
        }
    }
    #[must_use]
    pub fn demo_nothing() -> &'static str {
        match language::now() {
            Language::Pt => "Na demonstração nada abre.",
            Language::En => "Nothing opens in the demo.",
        }
    }
}
