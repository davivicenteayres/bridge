pub mod new_agent {
    use crate::language::{self, Language};

    #[must_use]
    pub fn title(there: &str) -> String {
        match language::now() {
            Language::Pt => format!("Novo agente no {there}"),
            Language::En => format!("New agent on {there}"),
        }
    }
    #[must_use]
    pub fn about() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Abre em segundo plano, sem janela. Depois dá pra ver no terminal pela lista."
            }
            Language::En => {
                "Starts in the background, with no window. You can see it in the terminal later, from the list."
            }
        }
    }
    #[must_use]
    pub fn preset() -> &'static str {
        match language::now() {
            Language::Pt => "Preset",
            Language::En => "Preset",
        }
    }
    #[must_use]
    pub fn starts_with() -> &'static str {
        match language::now() {
            Language::Pt => "Começa com",
            Language::En => "Starts with",
        }
    }
    #[must_use]
    pub fn starts_with_line(model: &str, effort: &str, window: &str) -> String {
        match language::now() {
            Language::Pt => format!("{model} · esforço {effort} · janela {window}"),
            Language::En => format!("{model} · effort {effort} · window {window}"),
        }
    }
    #[must_use]
    pub fn no_confirmation() -> &'static str {
        match language::now() {
            Language::Pt => "Age sem pedir confirmação",
            Language::En => "Works without asking for confirmation",
        }
    }
    #[must_use]
    pub fn folder() -> &'static str {
        match language::now() {
            Language::Pt => "Pasta",
            Language::En => "Folder",
        }
    }
    #[must_use]
    pub fn standard() -> &'static str {
        match language::now() {
            Language::Pt => "Pasta padrão",
            Language::En => "Default folder",
        }
    }
    #[must_use]
    pub fn standard_at(path: &str) -> String {
        match language::now() {
            Language::Pt => format!("Pasta padrão ({path})"),
            Language::En => format!("Default folder ({path})"),
        }
    }
    #[must_use]
    pub fn used(there: &str) -> String {
        match language::now() {
            Language::Pt => format!("Já usadas no {there}"),
            Language::En => format!("Already used on {there}"),
        }
    }
    #[must_use]
    pub fn other() -> &'static str {
        match language::now() {
            Language::Pt => "Outra pasta…",
            Language::En => "Another folder…",
        }
    }
    #[must_use]
    pub fn path() -> &'static str {
        match language::now() {
            Language::Pt => "Caminho da pasta",
            Language::En => "Folder path",
        }
    }
    #[must_use]
    pub fn path_on_mac() -> &'static str {
        match language::now() {
            Language::Pt => "/caminho/do/projeto",
            Language::En => "/path/to/project",
        }
    }
    #[must_use]
    pub fn path_on_windows() -> &'static str {
        match language::now() {
            Language::Pt => "C:\\caminho\\do\\projeto",
            Language::En => "C:\\path\\to\\project",
        }
    }
    #[must_use]
    pub fn name() -> &'static str {
        match language::now() {
            Language::Pt => "Nome",
            Language::En => "Name",
        }
    }
    #[must_use]
    pub fn automatic() -> &'static str {
        match language::now() {
            Language::Pt => "automático",
            Language::En => "automatic",
        }
    }
    #[must_use]
    pub fn automatic_as(name: &str) -> String {
        match language::now() {
            Language::Pt => format!("automático ({name})"),
            Language::En => format!("automatic ({name})"),
        }
    }
    #[must_use]
    pub fn message() -> &'static str {
        match language::now() {
            Language::Pt => "Mensagem inicial",
            Language::En => "First message",
        }
    }
    #[must_use]
    pub fn message_note() -> &'static str {
        match language::now() {
            Language::Pt => "Opcional. Vazia, o agente abre e espera.",
            Language::En => "Optional. If empty, the agent starts and waits.",
        }
    }
    #[must_use]
    pub fn open() -> &'static str {
        match language::now() {
            Language::Pt => "Abrir",
            Language::En => "Start",
        }
    }
    #[must_use]
    pub fn again() -> &'static str {
        match language::now() {
            Language::Pt => "Tentar de novo",
            Language::En => "Try again",
        }
    }
    #[must_use]
    pub fn no_folder() -> &'static str {
        match language::now() {
            Language::Pt => "Escolha uma pasta.",
            Language::En => "Choose a folder.",
        }
    }
}

pub mod new_agent_on_mac {
    use crate::language::{self, Language};

    #[must_use]
    pub fn choose() -> &'static str {
        match language::now() {
            Language::Pt => "Escolher…",
            Language::En => "Choose…",
        }
    }
    #[must_use]
    pub fn choose_this() -> &'static str {
        match language::now() {
            Language::Pt => "Escolher",
            Language::En => "Choose",
        }
    }
    #[must_use]
    pub fn message_optional() -> &'static str {
        match language::now() {
            Language::Pt => "Mensagem inicial, opcional",
            Language::En => "First message, optional",
        }
    }
    #[must_use]
    pub fn open_terminal() -> &'static str {
        match language::now() {
            Language::Pt => "Abrir no terminal pra aceitar",
            Language::En => "Open the terminal to accept",
        }
    }
    #[must_use]
    pub fn copy_for_windows() -> &'static str {
        match language::now() {
            Language::Pt => "Copiar o comando pra colar no PowerShell do Windows",
            Language::En => "Copy the command to paste in PowerShell on Windows",
        }
    }
    #[must_use]
    pub fn trust_copied() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Copiei o comando. Cole no PowerShell do Windows, aceite a pasta no Claude Code e volte aqui pra abrir o agente."
            }
            Language::En => {
                "Command copied. Paste it in PowerShell on Windows, accept the folder in Claude Code and come back here to start the agent."
            }
        }
    }
    #[must_use]
    pub fn bypass_copied() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Copiei o comando. Cole no PowerShell do Windows, aceite o aviso do Claude Code (e a pasta, se ele perguntar), saia com /exit e volte aqui pra abrir o agente."
            }
            Language::En => {
                "Command copied. Paste it in PowerShell on Windows, accept Claude Code's warning (and the folder, if it asks), leave with /exit and come back here to start the agent."
            }
        }
    }
    #[must_use]
    pub fn trust_opened() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Abri o Claude Code nessa pasta no terminal. Aceite a pasta lá, feche a janela e volte aqui pra abrir o agente."
            }
            Language::En => {
                "Claude Code is open in this folder in the terminal. Accept the folder there, close the window and come back here to start the agent."
            }
        }
    }
    #[must_use]
    pub fn bypass_opened() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Abri o Claude Code no terminal. Aceite o aviso lá (e a pasta, se ele perguntar), saia com /exit e volte aqui pra abrir o agente."
            }
            Language::En => {
                "Claude Code is open in the terminal. Accept the warning there (and the folder, if it asks), leave with /exit and come back here to start the agent."
            }
        }
    }
    #[must_use]
    pub fn bad_folder() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Essa pasta tem um caractere que a Bridge não põe num comando. Confira o caminho."
            }
            Language::En => {
                "This folder has a character that Bridge doesn't put in a command. Check the path."
            }
        }
    }
}

pub mod new_agent_on_windows {
    use crate::language::{self, Language};

    #[must_use]
    pub fn opening() -> &'static str {
        match language::now() {
            Language::Pt => "Abrindo…",
            Language::En => "Starting…",
        }
    }
    #[must_use]
    pub fn loading() -> &'static str {
        match language::now() {
            Language::Pt => "Lendo os presets…",
            Language::En => "Reading the presets…",
        }
    }
    #[must_use]
    pub fn copy() -> &'static str {
        match language::now() {
            Language::Pt => "Copiar o comando",
            Language::En => "Copy the command",
        }
    }
    #[must_use]
    pub fn opened(name: &str, there: &str) -> String {
        match language::now() {
            Language::Pt => format!("O agente {name} abriu em segundo plano no {there}."),
            Language::En => format!("Agent {name} started in the background on {there}."),
        }
    }
    #[must_use]
    pub fn trust_copied() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Copiei o comando. Cole no PowerShell, aceite a pasta no Claude Code e volte aqui pra abrir o agente."
            }
            Language::En => {
                "Command copied. Paste it in PowerShell, accept the folder in Claude Code and come back here to start the agent."
            }
        }
    }
    #[must_use]
    pub fn bypass_copied() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Copiei o comando. Cole no PowerShell, aceite o aviso do Claude Code (e a pasta, se ele perguntar), saia com /exit e volte aqui pra abrir o agente."
            }
            Language::En => {
                "Command copied. Paste it in PowerShell, accept Claude Code's warning (and the folder, if it asks), leave with /exit and come back here to start the agent."
            }
        }
    }
    #[must_use]
    pub fn not_copied() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Não consegui copiar. Selecione o comando acima, copie e cole no PowerShell."
            }
            Language::En => {
                "Bridge couldn't copy it. Select the command above, copy it and paste it in PowerShell."
            }
        }
    }
}

pub mod claude_asks {
    use crate::language::{self, Language};

    #[must_use]
    pub fn trust_why(there: &str) -> String {
        match language::now() {
            Language::Pt => format!(
                "O Claude Code ainda não conhece essa pasta no {there}. Confiar libera, sem perguntar de novo, as permissões e os comandos que a própria pasta traz (em .claude e .mcp.json). Só confie em pasta sua ou de quem você conhece."
            ),
            Language::En => format!(
                "Claude Code doesn't know this folder on {there} yet. Trusting it allows, without asking again, the permissions and commands the folder itself brings (in .claude and .mcp.json). Only trust a folder that is yours or from someone you know."
            ),
        }
    }
    #[must_use]
    pub fn bypass_why(there: &str) -> String {
        match language::now() {
            Language::Pt => format!(
                "Esse preset age sem pedir confirmação (⚡), e o Claude Code do {there} ainda não teve o aviso desse modo aceito. Aceitar vale pra todos os agentes sem confirmação desse computador: eles rodam comandos e mexem em arquivos sem perguntar. Se não quiser, escolha um preset sem o ⚡."
            ),
            Language::En => format!(
                "This preset works without asking for confirmation (⚡), and the warning for that mode hasn't been accepted in Claude Code on {there} yet. Accepting covers every agent without confirmation on that computer: they run commands and change files without asking. If you don't want that, choose a preset without the ⚡."
            ),
        }
    }
    #[must_use]
    pub fn trust_button() -> &'static str {
        match language::now() {
            Language::Pt => "Confiar na pasta e abrir",
            Language::En => "Trust the folder and start",
        }
    }
    #[must_use]
    pub fn bypass_button() -> &'static str {
        match language::now() {
            Language::Pt => "Aceitar o modo sem confirmação e abrir",
            Language::En => "Accept the mode without confirmation and start",
        }
    }
    #[must_use]
    pub fn trust_failed(there: &str) -> String {
        match language::now() {
            Language::Pt => {
                format!("A Bridge tentou aceitar a pasta por você no {there} e não conseguiu.")
            }
            Language::En => {
                format!("Bridge tried to accept the folder for you on {there} and couldn't.")
            }
        }
    }
    #[must_use]
    pub fn bypass_failed(there: &str) -> String {
        match language::now() {
            Language::Pt => {
                format!("A Bridge tentou aceitar o aviso por você no {there} e não conseguiu.")
            }
            Language::En => {
                format!("Bridge tried to accept the warning for you on {there} and couldn't.")
            }
        }
    }
    #[must_use]
    pub fn trust_by_hand(there: &str) -> String {
        match language::now() {
            Language::Pt => format!(
                "O Claude Code ainda não conhece essa pasta no {there}. Ele só abre em segundo plano depois que você aceitar a pasta uma vez."
            ),
            Language::En => format!(
                "Claude Code doesn't know this folder on {there} yet. It only starts agents in the background there after you accept the folder once."
            ),
        }
    }
    #[must_use]
    pub fn bypass_by_hand(there: &str) -> String {
        match language::now() {
            Language::Pt => format!(
                "Esse preset age sem pedir confirmação (⚡), e o Claude Code do {there} só abre assim em segundo plano depois que você aceitar o aviso dele uma vez, no terminal. Aceitar vale pra todos os agentes sem confirmação desse computador: eles rodam comandos e mexem em arquivos sem perguntar. Se não quiser, escolha um preset sem o ⚡."
            ),
            Language::En => format!(
                "This preset works without asking for confirmation (⚡), and Claude Code on {there} only starts agents that way in the background after you accept its warning once, in the terminal. Accepting covers every agent without confirmation on that computer: they run commands and change files without asking. If you don't want that, choose a preset without the ⚡."
            ),
        }
    }
    #[must_use]
    pub fn home_folder(there: &str) -> String {
        match language::now() {
            Language::Pt => format!(
                "O Claude Code não guarda confiança pra pasta pessoal do {there}, então não abre agente em segundo plano nela. Escolha a pasta de um projeto."
            ),
            Language::En => format!(
                "Claude Code doesn't remember trust for the home folder on {there}, so it doesn't start background agents in it. Choose a project folder."
            ),
        }
    }
}

pub mod accepts_alone {
    use crate::language::{self, Language};

    #[must_use]
    pub fn question() -> &'static str {
        match language::now() {
            Language::Pt => "A Bridge pode aceitar sozinha os avisos do Claude Code?",
            Language::En => "Can Bridge accept Claude Code's warnings by itself?",
        }
    }
    #[must_use]
    pub fn two_questions() -> &'static str {
        match language::now() {
            Language::Pt => {
                "O Claude Code faz duas perguntas antes de abrir certos agentes em segundo plano, e a Bridge pode responder sim por você."
            }
            Language::En => {
                "Claude Code asks two questions before starting some agents in the background, and Bridge can answer yes for you."
            }
        }
    }
    #[must_use]
    pub fn new_folder() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Pasta nova: ele pergunta se você confia nela. Confiar libera, sem perguntar de novo, as permissões e os comandos que a própria pasta traz (em .claude e .mcp.json)."
            }
            Language::En => {
                "New folder: it asks whether you trust it. Trusting it allows, without asking again, the permissions and commands the folder itself brings (in .claude and .mcp.json)."
            }
        }
    }
    #[must_use]
    pub fn bypass() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Preset com ⚡: na primeira vez em cada computador, ele mostra o aviso do modo sem confirmação. Aceitar vale pra todos os agentes ⚡ daquele computador: eles rodam comandos e mexem em arquivos sem perguntar. O próprio aviso diz que esse modo é pra um ambiente isolado."
            }
            Language::En => {
                "Preset with ⚡: the first time on each computer, it shows the warning for the mode without confirmation. Accepting covers every ⚡ agent on that computer: they run commands and change files without asking. The warning itself says this mode is for an isolated environment."
            }
        }
    }
    #[must_use]
    pub fn choice() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Com o sim, a Bridge aceita os dois sozinha, no Mac e no Windows. Com o não, ela mostra um botão a cada vez, e você decide na hora."
            }
            Language::En => {
                "With yes, Bridge accepts both by itself, on your Mac and on Windows. With no, it shows a button each time, and you decide then."
            }
        }
    }
    #[must_use]
    pub fn change_later() -> &'static str {
        match language::now() {
            Language::Pt => "Dá pra trocar depois em Ajustes.",
            Language::En => "You can change this later in Settings.",
        }
    }
    #[must_use]
    pub fn no() -> &'static str {
        match language::now() {
            Language::Pt => "Não, eu decido a cada vez",
            Language::En => "No, let me decide each time",
        }
    }
    #[must_use]
    pub fn yes() -> &'static str {
        match language::now() {
            Language::Pt => "Sim, pode aceitar sozinha",
            Language::En => "Yes, accept them",
        }
    }
}

pub mod opening_refused {
    use crate::language::{self, Language};

    #[must_use]
    pub fn list_unread(why: &str) -> String {
        match language::now() {
            Language::Pt => format!(
                "Não consegui conferir os agentes que já rodam nesse computador, então não abri nada: {why}"
            ),
            Language::En => format!(
                "Bridge couldn't check the agents already running on that computer, so it started nothing: {why}"
            ),
        }
    }
    #[must_use]
    pub fn name_taken(name: &str) -> String {
        match language::now() {
            Language::Pt => format!(
                "Já existe um agente rodando com o nome {name} nesse computador. Escolha outro nome."
            ),
            Language::En => format!(
                "An agent named {name} is already running on that computer. Choose another name."
            ),
        }
    }
    #[must_use]
    pub fn nameless() -> &'static str {
        match language::now() {
            Language::Pt => "agente",
            Language::En => "agent",
        }
    }
}

pub mod session_steps {
    use crate::language::{self, Language};

    #[must_use]
    pub fn listing() -> &'static str {
        match language::now() {
            Language::Pt => "A lista de agentes",
            Language::En => "Listing the agents",
        }
    }
    #[must_use]
    pub fn opening() -> &'static str {
        match language::now() {
            Language::Pt => "Abrir o agente",
            Language::En => "Starting the agent",
        }
    }
    #[must_use]
    pub fn resuming() -> &'static str {
        match language::now() {
            Language::Pt => "Retomar o agente",
            Language::En => "Resuming the agent",
        }
    }
    #[must_use]
    pub fn stopping() -> &'static str {
        match language::now() {
            Language::Pt => "Parar o agente",
            Language::En => "Stopping the agent",
        }
    }
    #[must_use]
    pub fn turning_off() -> &'static str {
        match language::now() {
            Language::Pt => "Desligar os agentes",
            Language::En => "Turning the agents off",
        }
    }
    #[must_use]
    pub fn timed_out(what: &str) -> String {
        match language::now() {
            Language::Pt => format!("{what} passou do tempo."),
            Language::En => format!("{what} timed out."),
        }
    }
    #[must_use]
    pub fn timed_out_unseen(what: &str) -> String {
        match language::now() {
            Language::Pt => format!(
                "{what} passou do tempo e o agente não apareceu na lista. Confira a lista antes de tentar de novo."
            ),
            Language::En => format!(
                "{what} timed out and the agent didn't show in the list. Check the list before trying again."
            ),
        }
    }
    #[must_use]
    pub fn which_opened(what: &str) -> String {
        match language::now() {
            Language::Pt => format!("{what}: o Claude Code não disse qual agente abriu."),
            Language::En => format!("{what}: Claude Code didn't say which agent it started."),
        }
    }
    #[must_use]
    pub fn failed(what: &str, code: &str) -> String {
        match language::now() {
            Language::Pt => format!("{what} saiu com erro {code}"),
            Language::En => format!("{what} ended with error {code}"),
        }
    }
    #[must_use]
    pub fn strange_list(there: &str) -> String {
        match language::now() {
            Language::Pt => {
                format!("O Claude Code do {there} respondeu num formato que não conheço.")
            }
            Language::En => {
                format!("Claude Code on {there} answered in a format Bridge doesn't know.")
            }
        }
    }
}

pub mod session_errors {
    use crate::language::{self, Language};

    #[must_use]
    pub fn claude_missing() -> &'static str {
        match language::now() {
            Language::Pt => "Não achei o Claude Code nesse computador.",
            Language::En => "Claude Code isn't on that computer.",
        }
    }
    #[must_use]
    pub fn folder_missing(folder: &str) -> String {
        match language::now() {
            Language::Pt => format!("A pasta {folder} não existe nesse computador."),
            Language::En => format!("The folder {folder} doesn't exist on that computer."),
        }
    }
    #[must_use]
    pub fn still_running(id: &str) -> String {
        match language::now() {
            Language::Pt => {
                format!("O agente {id} ainda está rodando: retomar agora criaria uma cópia.")
            }
            Language::En => {
                format!("Agent {id} is still running: resuming now would create a copy.")
            }
        }
    }
    #[must_use]
    pub fn not_found(id: &str) -> String {
        match language::now() {
            Language::Pt => format!("Não achei o agente {id}."),
            Language::En => format!("Agent {id} wasn't found."),
        }
    }
    #[must_use]
    pub fn invalid_agent(id: &str) -> String {
        match language::now() {
            Language::Pt => format!("Agente inválido: {id}"),
            Language::En => format!("Invalid agent: {id}"),
        }
    }
    #[must_use]
    pub fn invalid_name() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Nome de agente inválido: use letras, números, ponto, - e _ (até 64), começando com letra ou número."
            }
            Language::En => {
                "Invalid agent name: use letters, numbers, period, - and _ (up to 64), starting with a letter or number."
            }
        }
    }
    #[must_use]
    pub fn invalid_kept_name() -> &'static str {
        match language::now() {
            Language::Pt => "Nome de agente inválido.",
            Language::En => "Invalid agent name.",
        }
    }
    #[must_use]
    pub fn invalid_folder(folder: &str) -> String {
        match language::now() {
            Language::Pt => format!("Pasta inválida: {folder}"),
            Language::En => format!("Invalid folder: {folder}"),
        }
    }
    #[must_use]
    pub fn empty_prompt() -> &'static str {
        match language::now() {
            Language::Pt => "O recado do agente está vazio.",
            Language::En => "The agent's message is empty.",
        }
    }
    #[must_use]
    pub fn long_prompt(most: &str) -> String {
        match language::now() {
            Language::Pt => format!("O recado do agente passou de {most} caracteres."),
            Language::En => format!("The agent's message is over {most} characters."),
        }
    }
    #[must_use]
    pub fn dash_prompt() -> &'static str {
        match language::now() {
            Language::Pt => "O recado do agente não pode começar com -.",
            Language::En => "The agent's message can't start with -.",
        }
    }
    #[must_use]
    pub fn control_prompt() -> &'static str {
        match language::now() {
            Language::Pt => "O recado do agente tem um caractere de controle.",
            Language::En => "The agent's message has a control character.",
        }
    }
    #[must_use]
    pub fn own_option(option: &str) -> String {
        match language::now() {
            Language::Pt => format!("A opção {option} é da Bridge, não do preset."),
            Language::En => format!("The option {option} belongs to Bridge, not to the preset."),
        }
    }
    #[must_use]
    pub fn bad_option() -> &'static str {
        match language::now() {
            Language::Pt => "Uma opção do preset é longa demais ou tem caractere de controle.",
            Language::En => "An option in the preset is too long or has a control character.",
        }
    }
    #[must_use]
    pub fn long_command() -> &'static str {
        match language::now() {
            Language::Pt => {
                "O comando ficou grande demais pro Windows; encurte o prompt ou as opções."
            }
            Language::En => {
                "The command is too long for Windows; shorten the prompt or the options."
            }
        }
    }
    #[must_use]
    pub fn in_worktree() -> &'static str {
        match language::now() {
            Language::Pt => {
                "ele trabalha num worktree do Claude, e tirá-lo da lista podia apagar o que está lá"
            }
            Language::En => {
                "it works in a Claude Code worktree, and removing it from the list could delete what is there"
            }
        }
    }
    #[must_use]
    pub fn name_dash() -> &'static str {
        match language::now() {
            Language::Pt => "O nome não pode começar com “-”.",
            Language::En => "The name can't start with “-”.",
        }
    }
    #[must_use]
    pub fn name_long() -> &'static str {
        match language::now() {
            Language::Pt => "O nome pode ter até 80 caracteres.",
            Language::En => "The name can have up to 80 characters.",
        }
    }
    #[must_use]
    pub fn name_control() -> &'static str {
        match language::now() {
            Language::Pt => "O nome tem um caractere que não dá pra usar.",
            Language::En => "The name has a character that can't be used.",
        }
    }
    #[must_use]
    pub fn not_back(why: &str) -> String {
        match language::now() {
            Language::Pt => format!("O agente não voltou: {why}."),
            Language::En => format!("The agent didn't come back: {why}."),
        }
    }
    #[must_use]
    pub fn back_unasked(agent: &str) -> String {
        match language::now() {
            Language::Pt => format!(
                "O agente {agent} voltou a rodar, mas o Claude Code não repete a pergunta. Mande uma mensagem pra ele continuar."
            ),
            Language::En => format!(
                "Agent {agent} is running again, but Claude Code won't repeat its question. Send a message to let it continue."
            ),
        }
    }
    #[must_use]
    pub fn back_unsure(agent: &str) -> String {
        match language::now() {
            Language::Pt => format!(
                "O agente {agent} voltou a rodar. Não deu pra saber se ele tinha uma pergunta pra você. Mande uma mensagem pra ele continuar."
            ),
            Language::En => format!(
                "Agent {agent} is running again. Bridge couldn't tell whether the agent had a question for you. Send a message to let it continue."
            ),
        }
    }
    #[must_use]
    pub fn copy_opened(agent: &str, id: &str) -> String {
        match language::now() {
            Language::Pt => format!(
                "O Claude Code abriu uma cópia de {agent} ({id}) em vez de o retomar, e o original continua na lista, sem rodar. Continue na cópia e tire o original da lista."
            ),
            Language::En => format!(
                "Claude Code started a copy of {agent} ({id}) instead of resuming it, and the original is still in the list, not running. Continue in the copy and remove the original from the list."
            ),
        }
    }
    #[must_use]
    pub fn list_unchecked(why: &str) -> String {
        match language::now() {
            Language::Pt => format!("não deu pra conferir na lista ({why})"),
            Language::En => format!("Bridge couldn't check the list ({why})"),
        }
    }
    #[must_use]
    pub fn marked_failed() -> &'static str {
        match language::now() {
            Language::Pt => "o Claude Code marcou o agente como falha",
            Language::En => "Claude Code marked the agent as failed",
        }
    }
    #[must_use]
    pub fn not_up() -> &'static str {
        match language::now() {
            Language::Pt => "ele não ficou de pé depois de retomar",
            Language::En => "it didn't stay up after resuming",
        }
    }
    #[must_use]
    pub fn not_listed() -> &'static str {
        match language::now() {
            Language::Pt => "ele não apareceu na lista depois de retomar",
            Language::En => "it didn't show in the list after resuming",
        }
    }
}

pub mod session_errors_on_mac {
    use crate::language::{self, Language};

    #[must_use]
    pub fn unreachable() -> &'static str {
        match language::now() {
            Language::Pt => "Não alcancei o Windows. Ele está ligado e na mesma rede de casa?",
            Language::En => "Bridge couldn't reach Windows. Is it on and on the same network?",
        }
    }
    #[must_use]
    pub fn copy_not_stopped(id: &str, why: &str) -> String {
        match language::now() {
            Language::Pt => format!(
                "o Claude abriu uma cópia ({id}) em vez de retomar o agente, e a cópia não parou: {why}"
            ),
            Language::En => format!(
                "Claude Code opened a copy ({id}) instead of resuming the agent, and the copy didn't stop: {why}"
            ),
        }
    }
    #[must_use]
    pub fn token_only_for_kiwi() -> &'static str {
        match language::now() {
            Language::Pt => "o token do assento só vai pro kiwi",
            Language::En => "the token only goes to kiwi",
        }
    }
    #[must_use]
    pub fn in_time() -> &'static str {
        match language::now() {
            Language::Pt => "sem resposta em tempo",
            Language::En => "no answer in time",
        }
    }
    #[must_use]
    pub fn power_shell(code: &str) -> String {
        match language::now() {
            Language::Pt => format!("O PowerShell do Windows saiu com erro {code}"),
            Language::En => format!("PowerShell on Windows ended with error {code}"),
        }
    }
}

pub mod session_errors_on_windows {
    use crate::language::{self, Language};

    #[must_use]
    pub fn stop_first(id: &str) -> String {
        match language::now() {
            Language::Pt => {
                format!("O agente {id} ainda está rodando: ele só sai da lista depois de parar.")
            }
            Language::En => {
                format!("Agent {id} is still running: it only leaves the list after it stops.")
            }
        }
    }
    #[must_use]
    pub fn not_in_list(id: &str) -> String {
        match language::now() {
            Language::Pt => format!("Não achei o agente {id} na lista."),
            Language::En => format!("Agent {id} isn't in the list."),
        }
    }
    #[must_use]
    pub fn copy_not_stopped(id: &str, why: &str) -> String {
        match language::now() {
            Language::Pt => {
                format!("O agente já estava rodando, e a cópia {id} que abriu não parou: {why}")
            }
            Language::En => format!(
                "The agent was already running, and the copy {id} that opened didn't stop: {why}"
            ),
        }
    }
    #[must_use]
    pub fn no_terminal(why: &str) -> String {
        match language::now() {
            Language::Pt => format!("não consegui abrir um terminal: {why}"),
            Language::En => format!("Bridge couldn't open a terminal: {why}"),
        }
    }
    #[must_use]
    pub fn not_run(program: &str, why: &str) -> String {
        match language::now() {
            Language::Pt => format!("não consegui rodar {program}: {why}"),
            Language::En => format!("Bridge couldn't run {program}: {why}"),
        }
    }
    #[must_use]
    pub fn terminal_unread(why: &str) -> String {
        match language::now() {
            Language::Pt => format!("não consegui ler o terminal: {why}"),
            Language::En => format!("Bridge couldn't read the terminal: {why}"),
        }
    }
    #[must_use]
    pub fn terminal_unwritten(why: &str) -> String {
        match language::now() {
            Language::Pt => format!("não consegui escrever no terminal: {why}"),
            Language::En => format!("Bridge couldn't write to the terminal: {why}"),
        }
    }
    #[must_use]
    pub fn version_unknown(there: &str) -> String {
        match language::now() {
            Language::Pt => format!(
                "Não deu pra saber a versão do Claude Code do {there}, então ele abriu sem poder consultar arquivos fora da pasta."
            ),
            Language::En => format!(
                "Bridge couldn't tell the version of Claude Code on {there}, so the agent started without being able to read files outside the folder."
            ),
        }
    }
    #[must_use]
    pub fn version_old(needs: &str, there: &str, has: &str) -> String {
        match language::now() {
            Language::Pt => format!(
                "Ele abriu sem poder consultar arquivos fora da pasta: isso pede o Claude Code {needs} ou mais novo, e o do {there} é o {has}."
            ),
            Language::En => format!(
                "The agent started without being able to read files outside the folder: that needs Claude Code {needs} or newer, and the one on {there} is {has}."
            ),
        }
    }
}

pub mod paused_agents {
    use crate::language::{self, Language};

    #[must_use]
    pub fn note() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Estacionado enquanto o Windows está livre. Volta de onde parou quando você tocar em \"Religar o Windows\", na Ponte."
            }
            Language::En => {
                "Paused with everything on Windows. It picks up where it left off when you press “Resume all on Windows”, in Computers."
            }
        }
    }
    #[must_use]
    pub fn unknown() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Não consegui ver quem está estacionado no Windows, então o \"Retomar\" e o \"Parar\" ficam desligados até eu conseguir."
            }
            Language::En => {
                "Bridge couldn't see which agents are paused on Windows, so \"Resume\" and \"Stop\" stay off until it can."
            }
        }
    }
    #[must_use]
    pub fn resume_message() -> &'static str {
        match language::now() {
            Language::Pt => {
                "A pessoa te religou pela Bridge. Continue de onde parou e confira se ficou algo pela metade."
            }
            Language::En => {
                "The person resumed you from Bridge. Continue where you left off and check whether anything was left half done."
            }
        }
    }
}

pub mod own_failures {
    use crate::language::{self, Language};

    #[must_use]
    pub fn not_opened(program: &str) -> String {
        match language::now() {
            Language::Pt => format!(
                "a Bridge não conseguiu abrir o {program}. Confira se ele está instalado neste computador"
            ),
            Language::En => format!(
                "Bridge couldn't open {program}. Check that it's installed on this computer"
            ),
        }
    }
    #[must_use]
    pub fn input_unread() -> &'static str {
        match language::now() {
            Language::Pt => "a Bridge não conseguiu ler o que ia enviar. Tente de novo",
            Language::En => "Bridge couldn't read what it was about to send. Try again",
        }
    }
    #[must_use]
    pub fn not_prepared() -> &'static str {
        match language::now() {
            Language::Pt => {
                "a Bridge não conseguiu preparar o pedido. Atualize a Bridge nos dois computadores e tente de novo"
            }
            Language::En => {
                "Bridge couldn't prepare the request. Update Bridge on both computers and try again"
            }
        }
    }
    #[must_use]
    pub fn code_damaged() -> &'static str {
        match language::now() {
            Language::Pt => "o código chegou incompleto ou estragado. Tente de novo",
            Language::En => "the code arrived incomplete or damaged. Try again",
        }
    }
    #[must_use]
    pub fn code_unchecked() -> &'static str {
        match language::now() {
            Language::Pt => {
                "a Bridge não conseguiu conferir o código que chegou. Veja se há espaço no disco e tente de novo"
            }
            Language::En => {
                "Bridge couldn't check the code that arrived. Make sure the disk has free space and try again"
            }
        }
    }
    #[must_use]
    pub fn work_not_kept(why: &str) -> String {
        match language::now() {
            Language::Pt => format!("não deu para guardar as mudanças sem commit: {why}"),
            Language::En => format!("the uncommitted changes couldn't be saved: {why}"),
        }
    }
    #[must_use]
    pub fn mac_not_answering() -> &'static str {
        match language::now() {
            Language::Pt => {
                "O Mac não conseguiu responder. Atualize a Bridge no Mac e tente de novo."
            }
            Language::En => "Your Mac couldn't answer. Update Bridge on your Mac and try again.",
        }
    }
}

pub mod after_opening {
    use crate::language::{self, Language};

    #[must_use]
    pub fn not_yet(name: &str, there: &str) -> String {
        match language::now() {
            Language::Pt => format!(
                "O agente {name} está na lista do {there}, mas ainda não começou a rodar. Se continuar assim, use Retomar na linha dele."
            ),
            Language::En => format!(
                "Agent {name} is in the list on {there}, but it isn't running yet. If it stays that way, use Resume on its row."
            ),
        }
    }
    #[must_use]
    pub fn failed(name: &str, there: &str) -> String {
        match language::now() {
            Language::Pt => format!(
                "O agente {name} está na lista do {there}, mas o Claude Code o marcou como falha. Tire-o da lista antes de abrir outro."
            ),
            Language::En => format!(
                "Agent {name} is in the list on {there}, but Claude Code marked it as failed. Remove it from the list before starting another one."
            ),
        }
    }
    #[must_use]
    pub fn unseen(name: &str, there: &str) -> String {
        match language::now() {
            Language::Pt => format!(
                "O Claude Code disse que abriu o agente {name}, mas a Bridge não conseguiu confirmar na lista do {there}. Veja a lista antes de abrir outro."
            ),
            Language::En => format!(
                "Claude Code said it started agent {name}, but Bridge couldn't confirm it in the list on {there}. Check the list before starting another one."
            ),
        }
    }
}
