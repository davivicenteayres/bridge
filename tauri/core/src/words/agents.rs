pub mod agent_list {
    use crate::language::{self, Language};

    #[must_use]
    pub fn title() -> &'static str {
        match language::now() {
            Language::Pt => "Agentes",
            Language::En => "Agents",
        }
    }
    #[must_use]
    pub fn looking() -> &'static str {
        match language::now() {
            Language::Pt => "Procurando os agentes…",
            Language::En => "Looking for the agents…",
        }
    }
    #[must_use]
    pub fn looking_short() -> &'static str {
        match language::now() {
            Language::Pt => "procurando…",
            Language::En => "looking…",
        }
    }
    #[must_use]
    pub fn agents(count: usize) -> String {
        if count == 1 {
            match language::now() {
                Language::Pt => format!("{count} agente"),
                Language::En => format!("{count} agent"),
            }
        } else {
            match language::now() {
                Language::Pt => format!("{count} agentes"),
                Language::En => format!("{count} agents"),
            }
        }
    }
    #[must_use]
    pub fn no_agents() -> &'static str {
        match language::now() {
            Language::Pt => "nenhum agente",
            Language::En => "no agents",
        }
    }
    #[must_use]
    pub fn agents_on(count: usize, there: &str) -> String {
        if count == 1 {
            match language::now() {
                Language::Pt => format!("{count} agente no {there}."),
                Language::En => format!("{count} agent on {there}."),
            }
        } else {
            match language::now() {
                Language::Pt => format!("{count} agentes no {there}."),
                Language::En => format!("{count} agents on {there}."),
            }
        }
    }
    #[must_use]
    pub fn agents_on_both(count: usize, here: &str, others: &str, there: &str) -> String {
        if count == 1 {
            match language::now() {
                Language::Pt => format!("{count} agente no {here}, {others} no {there}."),
                Language::En => format!("{count} agent on {here}, {others} on {there}."),
            }
        } else {
            match language::now() {
                Language::Pt => format!("{count} agentes no {here}, {others} no {there}."),
                Language::En => format!("{count} agents on {here}, {others} on {there}."),
            }
        }
    }
    #[must_use]
    pub fn with_terminal(agents: &str, open: &str) -> String {
        match language::now() {
            Language::Pt => format!("{agents} · {open} num terminal"),
            Language::En => format!("{agents} · {open} in a terminal"),
        }
    }
    #[must_use]
    pub fn new_agent() -> &'static str {
        match language::now() {
            Language::Pt => "Agente",
            Language::En => "Agent",
        }
    }
    #[must_use]
    pub fn background() -> &'static str {
        match language::now() {
            Language::Pt => "Em segundo plano",
            Language::En => "In the background",
        }
    }
    #[must_use]
    pub fn in_terminal() -> &'static str {
        match language::now() {
            Language::Pt => "Abertos num terminal",
            Language::En => "Open in a terminal",
        }
    }
    #[must_use]
    pub fn close() -> &'static str {
        match language::now() {
            Language::Pt => "Fechar",
            Language::En => "Close",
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
    pub fn open_in_terminal() -> &'static str {
        match language::now() {
            Language::Pt => "Abrir no terminal",
            Language::En => "Open in terminal",
        }
    }
    #[must_use]
    pub fn go_to_terminal() -> &'static str {
        match language::now() {
            Language::Pt => "Ir pro terminal",
            Language::En => "Go to terminal",
        }
    }
    #[must_use]
    pub fn copy_folder() -> &'static str {
        match language::now() {
            Language::Pt => "Copiar a pasta",
            Language::En => "Copy the folder",
        }
    }
    #[must_use]
    pub fn copy_conversation() -> &'static str {
        match language::now() {
            Language::Pt => "Copiar o id da conversa",
            Language::En => "Copy the conversation ID",
        }
    }
    #[must_use]
    pub fn copy_resume() -> &'static str {
        match language::now() {
            Language::Pt => "Copiar comando de retomar",
            Language::En => "Copy the resume command",
        }
    }
    #[must_use]
    pub fn running_for() -> &'static str {
        match language::now() {
            Language::Pt => "Há quanto tempo este agente está rodando",
            Language::En => "How long this agent has been running",
        }
    }
    #[must_use]
    pub fn no_known_id() -> &'static str {
        match language::now() {
            Language::Pt => "Este agente não tem um id que a Bridge reconheça.",
            Language::En => "This agent has no ID that Bridge recognizes.",
        }
    }
}

pub mod agent_states {
    use crate::language::{self, Language};

    #[must_use]
    pub fn ready() -> &'static str {
        match language::now() {
            Language::Pt => "pronto",
            Language::En => "ready",
        }
    }
    #[must_use]
    pub fn working() -> &'static str {
        match language::now() {
            Language::Pt => "trabalhando",
            Language::En => "working",
        }
    }
    #[must_use]
    pub fn waiting() -> &'static str {
        match language::now() {
            Language::Pt => "esperando",
            Language::En => "waiting",
        }
    }
    #[must_use]
    pub fn needs_you() -> &'static str {
        match language::now() {
            Language::Pt => "precisa de você",
            Language::En => "needs you",
        }
    }
    #[must_use]
    pub fn left_waiting() -> &'static str {
        match language::now() {
            Language::Pt => "precisa de você · não está rodando",
            Language::En => "needs you · not running",
        }
    }
    #[must_use]
    pub fn asleep() -> &'static str {
        match language::now() {
            Language::Pt => "dormindo",
            Language::En => "asleep",
        }
    }
    #[must_use]
    pub fn stopped() -> &'static str {
        match language::now() {
            Language::Pt => "parado",
            Language::En => "stopped",
        }
    }
    #[must_use]
    pub fn failed() -> &'static str {
        match language::now() {
            Language::Pt => "falhou",
            Language::En => "failed",
        }
    }
    #[must_use]
    pub fn unknown() -> &'static str {
        match language::now() {
            Language::Pt => "sem estado",
            Language::En => "no status",
        }
    }
    #[must_use]
    pub fn ready_hint() -> &'static str {
        match language::now() {
            Language::Pt => "Aberto, esperando a primeira mensagem.",
            Language::En => "Open, waiting for the first message.",
        }
    }
    #[must_use]
    pub fn left_waiting_hint() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Esperava uma resposta sua, e o processo dele já não está rodando. Retome para continuar a mesma conversa."
            }
            Language::En => {
                "It was waiting for your answer, and its process is no longer running. Resume it to continue the same conversation."
            }
        }
    }
}

pub mod mac_agent_states {
    use crate::language::{self, Language};

    #[must_use]
    pub fn working() -> &'static str {
        match language::now() {
            Language::Pt => "Está no meio de um turno.",
            Language::En => "In the middle of a turn.",
        }
    }
    #[must_use]
    pub fn waiting() -> &'static str {
        match language::now() {
            Language::Pt => "Terminou o turno e espera a próxima mensagem.",
            Language::En => "Finished its turn and is waiting for the next message.",
        }
    }
    #[must_use]
    pub fn needs_you() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Parou numa pergunta ou num pedido de permissão. Abra o agente pra responder."
            }
            Language::En => {
                "Stopped at a question or a permission request. Open the agent to answer."
            }
        }
    }
    #[must_use]
    pub fn asleep() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Ficou parado e o Claude Code encerrou o processo pra poupar o computador. Ele volta de onde parou quando alguém abre ou responde."
            }
            Language::En => {
                "It was idle, so Claude Code ended the process to save resources. It picks up where it left off when someone opens it or answers."
            }
        }
    }
    #[must_use]
    pub fn stopped() -> &'static str {
        match language::now() {
            Language::Pt => "Foi parado. A conversa está guardada.",
            Language::En => "It was stopped. The conversation is saved.",
        }
    }
    #[must_use]
    pub fn failed() -> &'static str {
        match language::now() {
            Language::Pt => "O processo caiu. A conversa está guardada.",
            Language::En => "The process crashed. The conversation is saved.",
        }
    }
    #[must_use]
    pub fn unknown() -> &'static str {
        match language::now() {
            Language::Pt => "O Claude Code não disse o estado deste agente.",
            Language::En => "Claude Code didn't give this agent's status.",
        }
    }
}

pub mod mac_agent_list {
    use crate::language::{self, Language};

    #[must_use]
    pub fn looking_here() -> &'static str {
        match language::now() {
            Language::Pt => "Procurando os agentes deste Mac…",
            Language::En => "Looking for the agents on this Mac…",
        }
    }
    #[must_use]
    pub fn none_here() -> &'static str {
        match language::now() {
            Language::Pt => "Nenhum agente em segundo plano aqui.",
            Language::En => "No agents in the background here.",
        }
    }
    #[must_use]
    pub fn none_on_windows() -> &'static str {
        match language::now() {
            Language::Pt => "Nenhum agente em segundo plano no Windows.",
            Language::En => "No agents in the background on Windows.",
        }
    }
    #[must_use]
    pub fn windows_free() -> &'static str {
        match language::now() {
            Language::Pt => "livre pra você",
            Language::En => "all paused",
        }
    }
    #[must_use]
    pub fn windows_silent() -> &'static str {
        match language::now() {
            Language::Pt => "sem resposta",
            Language::En => "not responding",
        }
    }
    #[must_use]
    pub fn windows_is_free() -> &'static str {
        match language::now() {
            Language::Pt => {
                "O Windows está livre. Os agentes de lá estão estacionados e continuam de onde pararam quando ele voltar ao trabalho."
            }
            Language::En => {
                "Everything on Windows is paused. Its agents pick up where they left off when you resume it."
            }
        }
    }
    #[must_use]
    pub fn windows_is_silent() -> &'static str {
        match language::now() {
            Language::Pt => {
                "O Windows não responde. Ele pode estar desligado, dormindo ou fora da rede."
            }
            Language::En => "Windows isn't responding. It may be off, asleep or off the network.",
        }
    }
    #[must_use]
    pub fn windows_not_yet() -> &'static str {
        match language::now() {
            Language::Pt => "Esperando o Windows responder…",
            Language::En => "Waiting for Windows to respond…",
        }
    }
    #[must_use]
    pub fn you_are_here() -> &'static str {
        match language::now() {
            Language::Pt => "você está aqui",
            Language::En => "you are here",
        }
    }
    #[must_use]
    pub fn new_on(there: &str) -> String {
        match language::now() {
            Language::Pt => format!("Novo agente no {there}"),
            Language::En => format!("New agent on {there}"),
        }
    }
    #[must_use]
    pub fn new_on_help(there: &str) -> String {
        match language::now() {
            Language::Pt => format!(
                "Abre um agente em segundo plano no {there}, a partir de um preset, sem janela"
            ),
            Language::En => format!(
                "Starts an agent in the background on {there}, from a preset, with no window"
            ),
        }
    }
    #[must_use]
    pub fn in_terminal_help() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Agentes abertos numa janela de terminal. O botão de terminal leva até a aba deles. O \"Desligar tudo\" não mexe neles."
            }
            Language::En => {
                "Agents open in a terminal window. The terminal button takes you to their tab. “Pause all” leaves them alone."
            }
        }
    }
    #[must_use]
    pub fn others() -> &'static str {
        match language::now() {
            Language::Pt => "Outros agentes",
            Language::En => "Other agents",
        }
    }
    #[must_use]
    pub fn copy_command() -> &'static str {
        match language::now() {
            Language::Pt => "Copiar comando",
            Language::En => "Copy command",
        }
    }
    #[must_use]
    pub fn copy_open_command() -> &'static str {
        match language::now() {
            Language::Pt => "Copiar o comando que abre o agente",
            Language::En => "Copy the command that opens the agent",
        }
    }
    #[must_use]
    pub fn opens_help() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Abre o agente no terminal padrão. Fechar o terminal não fecha o agente."
            }
            Language::En => {
                "Opens the agent in the default terminal. Closing the terminal doesn't close the agent."
            }
        }
    }
    #[must_use]
    pub fn copies_help() -> &'static str {
        match language::now() {
            Language::Pt => "Copia o claude attach pra colar no terminal do Windows",
            Language::En => "Copies claude attach to paste in the terminal on Windows",
        }
    }
    #[must_use]
    pub fn goes_help() -> &'static str {
        match language::now() {
            Language::Pt => "Traz pra frente a janela e a aba do terminal onde esse agente roda",
            Language::En => "Brings forward the terminal window and tab where this agent runs",
        }
    }
    #[must_use]
    pub fn agent_id(id: &str) -> String {
        match language::now() {
            Language::Pt => format!("Agente {id}"),
            Language::En => format!("Agent {id}"),
        }
    }
    #[must_use]
    pub fn open_one(name: &str) -> String {
        match language::now() {
            Language::Pt => format!("Abrir o agente {name} no terminal"),
            Language::En => format!("Open agent {name} in the terminal"),
        }
    }
    #[must_use]
    pub fn copy_one(name: &str) -> String {
        match language::now() {
            Language::Pt => format!("Copiar o comando que abre o agente {name} no Windows"),
            Language::En => format!("Copy the command that opens agent {name} on Windows"),
        }
    }
    #[must_use]
    pub fn opens_one_help(id: &str) -> String {
        match language::now() {
            Language::Pt => format!(
                "Abre o agente no terminal padrão deste Mac (claude attach {id}). Fechar a janela não fecha o agente."
            ),
            Language::En => format!(
                "Opens the agent in this Mac's default terminal (claude attach {id}). Closing the window doesn't close the agent."
            ),
        }
    }
    #[must_use]
    pub fn copies_one_help(id: &str) -> String {
        match language::now() {
            Language::Pt => format!(
                "Copia o comando claude attach {id}, pra você colar no terminal do Windows."
            ),
            Language::En => format!(
                "Copies the command claude attach {id}, for you to paste in the terminal on Windows."
            ),
        }
    }
    #[must_use]
    pub fn stop_help() -> &'static str {
        match language::now() {
            Language::Pt => "Para o agente e tira da lista. A conversa fica guardada.",
            Language::En => {
                "Stops the agent and removes it from the list. The conversation stays saved."
            }
        }
    }
    #[must_use]
    pub fn remove_help() -> &'static str {
        match language::now() {
            Language::Pt => "Tira da lista o agente que não roda mais. A conversa fica guardada.",
            Language::En => {
                "Removes from the list an agent that no longer runs. The conversation stays saved."
            }
        }
    }
}

pub mod windows_agent_list {
    use crate::language::{self, Language};

    #[must_use]
    pub fn looking_here() -> &'static str {
        match language::now() {
            Language::Pt => "Olhando os agentes…",
            Language::En => "Checking the agents…",
        }
    }
    #[must_use]
    pub fn none_here() -> &'static str {
        match language::now() {
            Language::Pt => "Nenhum agente aqui.",
            Language::En => "No agents here.",
        }
    }
    #[must_use]
    pub fn none_on(there: &str) -> String {
        match language::now() {
            Language::Pt => format!("Nenhum agente no {there}."),
            Language::En => format!("No agents on {there}."),
        }
    }
    #[must_use]
    pub fn shows_when_linked(there: &str) -> String {
        match language::now() {
            Language::Pt => format!(
                "Os agentes do {there} aparecem aqui quando as duas Bridges estiverem ligadas."
            ),
            Language::En => {
                format!("The agents on {there} show here when the two computers are linked.")
            }
        }
    }
    #[must_use]
    pub fn more_for(name: &str) -> String {
        match language::now() {
            Language::Pt => format!("Mais opções do agente {name}"),
            Language::En => format!("More options for agent {name}"),
        }
    }
    #[must_use]
    pub fn in_terminal() -> &'static str {
        match language::now() {
            Language::Pt => "no terminal",
            Language::En => "in terminal",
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
    pub fn resume() -> &'static str {
        match language::now() {
            Language::Pt => "Retomar",
            Language::En => "Resume",
        }
    }
    #[must_use]
    pub fn resume_one(name: &str) -> String {
        match language::now() {
            Language::Pt => format!("Retomar o agente {name}"),
            Language::En => format!("Resume agent {name}"),
        }
    }
    #[must_use]
    pub fn open_one(name: &str, there: &str) -> String {
        match language::now() {
            Language::Pt => format!("Abrir o agente {name} no terminal do {there}"),
            Language::En => format!("Open agent {name} in the terminal on {there}"),
        }
    }
    #[must_use]
    pub fn go_to_one(name: &str, there: &str) -> String {
        match language::now() {
            Language::Pt => format!("Ir pro terminal do agente {name} no {there}"),
            Language::En => format!("Go to the terminal of agent {name} on {there}"),
        }
    }
    #[must_use]
    pub fn send_to_mac(name: &str) -> String {
        match language::now() {
            Language::Pt => format!("Mandar o agente {name} pro Mac"),
            Language::En => format!("Move agent {name} to your Mac"),
        }
    }
    #[must_use]
    pub fn stop_on(name: &str, there: &str) -> String {
        match language::now() {
            Language::Pt => format!("Parar o agente {name} no {there}"),
            Language::En => format!("Stop agent {name} on {there}"),
        }
    }
    #[must_use]
    pub fn copy_open() -> &'static str {
        match language::now() {
            Language::Pt => "Copiar comando de abrir",
            Language::En => "Copy the open command",
        }
    }
    #[must_use]
    pub fn resumed() -> &'static str {
        match language::now() {
            Language::Pt => "Retomado.",
            Language::En => "Resumed.",
        }
    }
    #[must_use]
    pub fn copied(text: &str) -> String {
        match language::now() {
            Language::Pt => format!("Copiado: {text}"),
            Language::En => format!("Copied: {text}"),
        }
    }
    #[must_use]
    pub fn not_copied() -> &'static str {
        match language::now() {
            Language::Pt => "Não consegui copiar.",
            Language::En => "Bridge couldn't copy it.",
        }
    }
    #[must_use]
    pub fn no_core() -> &'static str {
        match language::now() {
            Language::Pt => "A Bridge não conseguiu falar com o núcleo. Feche e abra de novo.",
            Language::En => "Bridge couldn't reach its core. Close it and open it again.",
        }
    }
    #[must_use]
    pub fn strange_core() -> &'static str {
        match language::now() {
            Language::Pt => "O núcleo respondeu num formato que a tela não conhece.",
            Language::En => "The core answered in a format this screen doesn't know.",
        }
    }
    #[must_use]
    pub fn no_role() -> &'static str {
        match language::now() {
            Language::Pt => "Sem papel",
            Language::En => "No role",
        }
    }
    #[must_use]
    pub fn resting() -> &'static str {
        match language::now() {
            Language::Pt => "descansando",
            Language::En => "resting",
        }
    }
    #[must_use]
    pub fn crossing() -> &'static str {
        match language::now() {
            Language::Pt => "atravessando…",
            Language::En => "moving…",
        }
    }
}

pub mod end_agent {
    use crate::language::{self, Language};

    #[must_use]
    pub fn stop() -> &'static str {
        match language::now() {
            Language::Pt => "Parar",
            Language::En => "Stop",
        }
    }
    #[must_use]
    pub fn remove() -> &'static str {
        match language::now() {
            Language::Pt => "Tirar da lista",
            Language::En => "Remove from list",
        }
    }
    #[must_use]
    pub fn stop_one(name: &str) -> String {
        match language::now() {
            Language::Pt => format!("Parar o agente {name}"),
            Language::En => format!("Stop agent {name}"),
        }
    }
    #[must_use]
    pub fn remove_one(name: &str) -> String {
        match language::now() {
            Language::Pt => format!("Tirar da lista o agente {name}"),
            Language::En => format!("Remove agent {name} from the list"),
        }
    }
    #[must_use]
    pub fn asks_stop(name: &str) -> String {
        match language::now() {
            Language::Pt => format!("Parar o agente {name}?"),
            Language::En => format!("Stop agent {name}?"),
        }
    }
    #[must_use]
    pub fn asks_remove(name: &str) -> String {
        match language::now() {
            Language::Pt => format!("Tirar da lista o agente {name}?"),
            Language::En => format!("Remove agent {name} from the list?"),
        }
    }
    #[must_use]
    pub fn stops(there: &str) -> String {
        match language::now() {
            Language::Pt => format!("O agente para no {there} e sai da lista."),
            Language::En => format!("The agent stops on {there} and leaves the list."),
        }
    }
    #[must_use]
    pub fn not_running(there: &str) -> String {
        match language::now() {
            Language::Pt => format!("O agente não está mais rodando no {there}. Ele sai da lista."),
            Language::En => {
                format!("The agent is no longer running on {there}. It leaves the list.")
            }
        }
    }
    #[must_use]
    pub fn conversation_kept() -> &'static str {
        match language::now() {
            Language::Pt => "A conversa fica guardada: dá pra voltar a ela com claude --resume.",
            Language::En => {
                "The conversation stays saved: you can return to it with claude --resume."
            }
        }
    }
    #[must_use]
    pub fn worktree_stays() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Se ele trabalha num worktree do Claude, continua na lista, parado, pra não perder o que está lá."
            }
            Language::En => {
                "If it works in a Claude Code worktree, it stays in the list, stopped, so nothing there is lost."
            }
        }
    }
    #[must_use]
    pub fn left(name: &str, there: &str) -> String {
        match language::now() {
            Language::Pt => format!("O agente {name} saiu da lista do {there}."),
            Language::En => format!("Agent {name} left the list on {there}."),
        }
    }
    #[must_use]
    pub fn stopped_but_listed(name: &str, why: &str) -> String {
        match language::now() {
            Language::Pt => format!("O agente {name} parou, mas continua na lista: {why}"),
            Language::En => format!("Agent {name} stopped, but is still in the list: {why}"),
        }
    }
    #[must_use]
    pub fn not_stopped(name: &str, why: &str) -> String {
        match language::now() {
            Language::Pt => format!("Não parei o agente {name}: {why}"),
            Language::En => format!("Bridge didn't stop agent {name}: {why}"),
        }
    }
    #[must_use]
    pub fn no_known_id() -> &'static str {
        match language::now() {
            Language::Pt => "Esse agente não tem um id que a Bridge reconheça.",
            Language::En => "That agent has no ID that Bridge recognizes.",
        }
    }
}

pub mod end_agent_on_mac {
    use crate::language::{self, Language};

    #[must_use]
    pub fn no_id() -> &'static str {
        match language::now() {
            Language::Pt => "sem id",
            Language::En => "no ID",
        }
    }
    #[must_use]
    pub fn removing() -> &'static str {
        match language::now() {
            Language::Pt => "Tirar o agente da lista",
            Language::En => "Removing the agent from the list",
        }
    }
}

pub mod end_agent_on_windows {
    use crate::language::{self, Language};

    #[must_use]
    pub fn not_removed(name: &str, why: &str) -> String {
        match language::now() {
            Language::Pt => format!("Não tirei o agente {name} da lista: {why}"),
            Language::En => format!("Bridge didn't remove agent {name} from the list: {why}"),
        }
    }
}

pub mod sending {
    use crate::language::{self, Language};

    #[must_use]
    pub fn send() -> &'static str {
        match language::now() {
            Language::Pt => "Enviar mensagem",
            Language::En => "Send message",
        }
    }
    #[must_use]
    pub fn send_to(name: &str) -> String {
        match language::now() {
            Language::Pt => format!("Enviar mensagem ao agente {name}"),
            Language::En => format!("Send a message to agent {name}"),
        }
    }
    #[must_use]
    pub fn message_for(name: &str) -> String {
        match language::now() {
            Language::Pt => format!("Mensagem pra {name}"),
            Language::En => format!("Message to {name}"),
        }
    }
    #[must_use]
    pub fn message() -> &'static str {
        match language::now() {
            Language::Pt => "Mensagem",
            Language::En => "Message",
        }
    }
    #[must_use]
    pub fn send_it() -> &'static str {
        match language::now() {
            Language::Pt => "Enviar",
            Language::En => "Send",
        }
    }
    #[must_use]
    pub fn sending_now() -> &'static str {
        match language::now() {
            Language::Pt => "Enviando…",
            Language::En => "Sending…",
        }
    }
    #[must_use]
    pub fn send_help() -> &'static str {
        match language::now() {
            Language::Pt => "Escreve uma mensagem pra este agente, sem abrir o terminal",
            Language::En => "Write a message to this agent without opening the terminal",
        }
    }
    #[must_use]
    pub fn send_keys() -> &'static str {
        match language::now() {
            Language::Pt => "Envia a mensagem (⌘↩)",
            Language::En => "Sends the message (⌘↩)",
        }
    }
    #[must_use]
    pub fn copy_open_command() -> &'static str {
        match language::now() {
            Language::Pt => "Copiar o comando que abre o agente",
            Language::En => "Copy the command that opens the agent",
        }
    }
    #[must_use]
    pub fn write_there() -> &'static str {
        match language::now() {
            Language::Pt => "Este agente está aberto num terminal: escreve pra ele lá.",
            Language::En => "This agent is open in a terminal: write to it there.",
        }
    }
}

pub mod message_answers {
    use crate::language::{self, Language};

    #[must_use]
    pub fn delivered() -> &'static str {
        match language::now() {
            Language::Pt => "Entregue.",
            Language::En => "Delivered.",
        }
    }
    #[must_use]
    pub fn queued() -> &'static str {
        match language::now() {
            Language::Pt => "Na fila: ele lê quando terminar.",
            Language::En => "Queued: the agent reads it when it finishes.",
        }
    }
    #[must_use]
    pub fn queued_behind_permission() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Na fila: ele está esperando resposta a um pedido de permissão. Abra o agente para responder."
            }
            Language::En => {
                "Queued: the agent is waiting for an answer to a permission request. Open it to answer."
            }
        }
    }
    #[must_use]
    pub fn queued_on_the_mac() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Na fila: ele está esperando resposta a um pedido de permissão. Abra o agente no Mac para responder."
            }
            Language::En => {
                "Queued: the agent is waiting for an answer to a permission request. Open it on your Mac to answer."
            }
        }
    }
    #[must_use]
    pub fn needs_answer() -> &'static str {
        match language::now() {
            Language::Pt => "Não entregue. Ele está esperando uma resposta tua.",
            Language::En => "Not delivered. The agent is waiting for an answer from you.",
        }
    }
    #[must_use]
    pub fn not_delivered(why: &str) -> String {
        match language::now() {
            Language::Pt => format!("Não entregue: {why}"),
            Language::En => format!("Not delivered: {why}"),
        }
    }
    #[must_use]
    pub fn unsure(why: &str) -> String {
        match language::now() {
            Language::Pt => {
                format!("Não sei se chegou: {why} Confere no agente antes de mandar de novo.")
            }
            Language::En => format!(
                "It's not clear whether it arrived: {why} Check the agent before sending again."
            ),
        }
    }
    #[must_use]
    pub fn strange_core() -> &'static str {
        match language::now() {
            Language::Pt => "o núcleo respondeu num formato que a tela não conhece.",
            Language::En => "the core answered in a format this screen doesn't know.",
        }
    }
    #[must_use]
    pub fn silent_core() -> &'static str {
        match language::now() {
            Language::Pt => "o núcleo não respondeu.",
            Language::En => "the core didn't answer.",
        }
    }
}

pub mod message_reasons {
    use crate::language::{self, Language};

    #[must_use]
    pub fn as_command() -> &'static str {
        match language::now() {
            Language::Pt => "o Claude Code leria essa mensagem como um comando.",
            Language::En => "Claude Code would read this message as a command.",
        }
    }
    #[must_use]
    pub fn claude_refused() -> &'static str {
        match language::now() {
            Language::Pt => "o Claude Code recusou a mensagem.",
            Language::En => "Claude Code refused the message.",
        }
    }
    #[must_use]
    pub fn no_conversation() -> &'static str {
        match language::now() {
            Language::Pt => "o Claude Code não achou mais essa conversa.",
            Language::En => "Claude Code can no longer find this conversation.",
        }
    }
    #[must_use]
    pub fn no_terminal() -> &'static str {
        match language::now() {
            Language::Pt => "não consegui abrir o terminal invisível.",
            Language::En => "Bridge couldn't open the invisible terminal.",
        }
    }
    #[must_use]
    pub fn not_confirmed() -> &'static str {
        match language::now() {
            Language::Pt => "o Claude Code não confirmou.",
            Language::En => "Claude Code didn't confirm.",
        }
    }
    #[must_use]
    pub fn agent_gone() -> &'static str {
        match language::now() {
            Language::Pt => "não achei mais esse agente.",
            Language::En => "this agent is no longer there.",
        }
    }
    #[must_use]
    pub fn in_terminal() -> &'static str {
        match language::now() {
            Language::Pt => "esse agente está aberto num terminal.",
            Language::En => "this agent is open in a terminal.",
        }
    }
    #[must_use]
    pub fn timed_out() -> &'static str {
        match language::now() {
            Language::Pt => "o Claude Code passou do tempo.",
            Language::En => "Claude Code timed out.",
        }
    }
    #[must_use]
    pub fn who_woke() -> &'static str {
        match language::now() {
            Language::Pt => "o Claude Code não disse qual agente acordou.",
            Language::En => "Claude Code didn't say which agent it woke.",
        }
    }
    #[must_use]
    pub fn copy_stopped() -> &'static str {
        match language::now() {
            Language::Pt => {
                "o Claude Code abriu uma cópia do agente em vez de acordar ele. Parei a cópia."
            }
            Language::En => {
                "Claude Code opened a copy of the agent instead of waking it. Bridge stopped the copy."
            }
        }
    }
    #[must_use]
    pub fn told_on_the_mac() -> &'static str {
        match language::now() {
            Language::Pt => "o motivo está na Bridge do Mac: tenta por lá.",
            Language::En => "the reason is in Bridge on your Mac: try from there.",
        }
    }
    #[must_use]
    pub fn unclear() -> &'static str {
        match language::now() {
            Language::Pt => "a resposta do Claude Code não foi clara.",
            Language::En => "Claude Code's answer wasn't clear.",
        }
    }
}

pub mod message_failures {
    use crate::language::{self, Language};

    #[must_use]
    pub fn bad_agent() -> &'static str {
        match language::now() {
            Language::Pt => "agente inválido.",
            Language::En => "invalid agent.",
        }
    }
    #[must_use]
    pub fn too_big() -> &'static str {
        match language::now() {
            Language::Pt => "a mensagem ficou grande demais pro Windows.",
            Language::En => "the message is too long for Windows.",
        }
    }
    #[must_use]
    pub fn not_woken(code: &str) -> String {
        match language::now() {
            Language::Pt => format!("o Claude Code não acordou o agente (erro {code})."),
            Language::En => format!("Claude Code didn't wake the agent (error {code})."),
        }
    }
    #[must_use]
    pub fn copy_stayed(id: &str, why: &str) -> String {
        match language::now() {
            Language::Pt => format!("o Claude Code abriu uma cópia ({id}), e ela não parou: {why}"),
            Language::En => format!("Claude Code opened a copy ({id}), and it didn't stop: {why}"),
        }
    }
    #[must_use]
    pub fn waking() -> &'static str {
        match language::now() {
            Language::Pt => "Acordar o agente",
            Language::En => "Waking the agent",
        }
    }
}

pub mod message_failures_on_mac {
    use crate::language::{self, Language};

    #[must_use]
    pub fn windows_dropped() -> &'static str {
        match language::now() {
            Language::Pt => "a conexão com o Windows caiu.",
            Language::En => "the connection to Windows dropped.",
        }
    }
}

pub mod message_failures_on_windows {
    use crate::language::{self, Language};

    #[must_use]
    pub fn ran_again() -> &'static str {
        match language::now() {
            Language::Pt => "o agente voltou a rodar antes da mensagem.",
            Language::En => "the agent started running again before the message.",
        }
    }
    #[must_use]
    pub fn sending() -> &'static str {
        match language::now() {
            Language::Pt => "Enviar a mensagem",
            Language::En => "Sending the message",
        }
    }
    #[must_use]
    pub fn no_claude() -> &'static str {
        match language::now() {
            Language::Pt => "não consegui chamar o Claude Code.",
            Language::En => "Bridge couldn't run Claude Code.",
        }
    }
}

pub mod message_to_mac {
    use crate::language::{self, Language};

    #[must_use]
    pub fn old_bridge() -> &'static str {
        match language::now() {
            Language::Pt => {
                "a Bridge do Mac ainda não recebe mensagens daqui. Atualiza a Bridge de lá."
            }
            Language::En => {
                "Bridge on your Mac can't receive messages from here yet. Update Bridge there."
            }
        }
    }
    #[must_use]
    pub fn not_there() -> &'static str {
        match language::now() {
            Language::Pt => "não achei esse agente em segundo plano no Mac.",
            Language::En => "that background agent wasn't found on your Mac.",
        }
    }
    #[must_use]
    pub fn refused() -> &'static str {
        match language::now() {
            Language::Pt => "você recusou o pedido.",
            Language::En => "you declined the request.",
        }
    }
    #[must_use]
    pub fn expired() -> &'static str {
        match language::now() {
            Language::Pt => "o pedido venceu antes da aprovação.",
            Language::En => "the request expired before it was approved.",
        }
    }
    #[must_use]
    pub fn strange() -> &'static str {
        match language::now() {
            Language::Pt => "o Mac respondeu num formato que esta Bridge não conhece.",
            Language::En => "your Mac answered in a format this Bridge can't read.",
        }
    }
    #[must_use]
    pub fn waits_there() -> &'static str {
        match language::now() {
            Language::Pt => "ele está esperando uma resposta tua. Responde no Mac.",
            Language::En => "it is waiting for your answer. Answer on your Mac.",
        }
    }
    #[must_use]
    pub fn no_reason() -> &'static str {
        match language::now() {
            Language::Pt => "o Mac não disse o motivo.",
            Language::En => "your Mac didn't say why.",
        }
    }
}

pub mod message_checks {
    use crate::language::{self, Language};

    #[must_use]
    pub fn hidden(code: &str) -> String {
        match language::now() {
            Language::Pt => format!(
                "A mensagem tem um caractere que não aparece na tela (U+{code}). Tire e tente de novo."
            ),
            Language::En => format!(
                "The message has a character that doesn't show on screen (U+{code}). Remove it and try again."
            ),
        }
    }
    #[must_use]
    pub fn blank() -> &'static str {
        match language::now() {
            Language::Pt => "A mensagem está em branco.",
            Language::En => "The message is empty.",
        }
    }
    #[must_use]
    pub fn too_long(most: &str) -> String {
        match language::now() {
            Language::Pt => format!("A mensagem passou de {most} caracteres."),
            Language::En => format!("The message is over {most} characters."),
        }
    }
    #[must_use]
    pub fn starts_like_command() -> &'static str {
        match language::now() {
            Language::Pt => {
                "A mensagem não pode começar com -, / nem !: o Claude Code pode ler como comando."
            }
            Language::En => {
                "The message can't start with -, / or !, because Claude Code may read it as a command."
            }
        }
    }
}

pub mod stays_awake {
    use crate::language::{self, Language};

    #[must_use]
    pub fn reason(count: usize) -> String {
        if count == 1 {
            match language::now() {
                Language::Pt => "Bridge: 1 agente veio de outro computador".to_owned(),
                Language::En => "Bridge: 1 agent came from another computer".to_owned(),
            }
        } else {
            match language::now() {
                Language::Pt => format!("Bridge: {count} agentes vieram de outro computador"),
                Language::En => format!("Bridge: {count} agents came from another computer"),
            }
        }
    }
    #[must_use]
    pub fn line(count: usize) -> String {
        if count == 1 {
            match language::now() {
                Language::Pt => "Não dorme enquanto 1 agente de fora está aqui.".to_owned(),
                Language::En => {
                    "Won't sleep by itself while 1 agent from another computer is here.".to_owned()
                }
            }
        } else {
            match language::now() {
                Language::Pt => format!("Não dorme enquanto {count} agentes de fora estão aqui."),
                Language::En => format!(
                    "Won't sleep by itself while {count} agents from another computer are here."
                ),
            }
        }
    }
    #[must_use]
    pub fn on_battery(count: usize) -> String {
        if count == 1 {
            match language::now() {
                Language::Pt => {
                    "Na bateria, pode dormir mesmo com 1 agente de fora aqui.".to_owned()
                }
                Language::En => {
                    "On battery, it can still go to sleep with 1 agent from another computer here."
                        .to_owned()
                }
            }
        } else {
            match language::now() {
                Language::Pt => {
                    format!("Na bateria, pode dormir mesmo com {count} agentes de fora aqui.")
                }
                Language::En => format!(
                    "On battery, it can still go to sleep with {count} agents from another computer here."
                ),
            }
        }
    }
    #[must_use]
    pub fn mac() -> &'static str {
        match language::now() {
            Language::Pt => "Com a Bridge aberta, o Mac não dorme sozinho.",
            Language::En => "While Bridge is open, your Mac won't sleep by itself.",
        }
    }
    #[must_use]
    pub fn windows() -> &'static str {
        match language::now() {
            Language::Pt => "Na tomada e com a Bridge aberta, o Windows não dorme sozinho.",
            Language::En => {
                "While it's plugged in and Bridge is open, Windows won't sleep by itself."
            }
        }
    }
    #[must_use]
    pub fn lid() -> &'static str {
        match language::now() {
            Language::Pt => "Se você fechar a tampa, ele dorme.",
            Language::En => "Closing the lid still puts it to sleep.",
        }
    }
}
