pub mod settings_page {
    use crate::language::{self, Language};

    #[must_use]
    pub fn subtitle() -> &'static str {
        match language::now() {
            Language::Pt => "Como a Bridge trabalha, e o que nunca sai deste Mac",
            Language::En => "How Bridge works, and what never leaves this Mac",
        }
    }
    #[must_use]
    pub fn works_on_mac() -> &'static str {
        match language::now() {
            Language::Pt => "Como a Bridge trabalha neste Mac.",
            Language::En => "How Bridge works on this Mac.",
        }
    }
    #[must_use]
    pub fn works_on_windows() -> &'static str {
        match language::now() {
            Language::Pt => "Como a Bridge trabalha neste Windows.",
            Language::En => "How Bridge works on this Windows computer.",
        }
    }
    #[must_use]
    pub fn works() -> &'static str {
        match language::now() {
            Language::Pt => "Como a Bridge trabalha.",
            Language::En => "How Bridge works.",
        }
    }
    #[must_use]
    pub fn accept() -> &'static str {
        match language::now() {
            Language::Pt => "Aceitar sozinha os avisos do Claude Code",
            Language::En => "Accept Claude Code's prompts automatically",
        }
    }
    #[must_use]
    pub fn accept_says() -> &'static str {
        match language::now() {
            Language::Pt => {
                "A Bridge responde sim por você quando o Claude Code pergunta se confia numa pasta nova ou mostra o aviso do ⚡."
            }
            Language::En => {
                "Bridge answers yes for you when Claude Code asks whether you trust a new folder or shows the ⚡ warning."
            }
        }
    }
    #[must_use]
    pub fn learn_more() -> &'static str {
        match language::now() {
            Language::Pt => "Saiba mais",
            Language::En => "Learn more",
        }
    }
    #[must_use]
    pub fn live() -> &'static str {
        match language::now() {
            Language::Pt => "Ponte ao vivo (em teste)",
            Language::En => "Live moves (in testing)",
        }
    }
    #[must_use]
    pub fn live_says() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Liga de verdade o \"Trazer pra cá\" e o \"Mandar pro Windows\". \"Só liberar o Windows\" e \"Desligar tudo\" funcionam dos dois jeitos."
            }
            Language::En => {
                "Makes “Move here” and “Move to Windows” work for real. “Just pause all on Windows” and “Pause all” work either way."
            }
        }
    }
    #[must_use]
    pub fn live_demo() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Na demonstração a Ponte funciona sempre, com um motor falso: nada sai de nenhum computador."
            }
            Language::En => {
                "In the demo, moving always works, with a pretend engine: nothing leaves any computer."
            }
        }
    }
    #[must_use]
    pub fn others() -> &'static str {
        match language::now() {
            Language::Pt => "Os seus outros computadores",
            Language::En => "Your other computers",
        }
    }
    #[must_use]
    pub fn leaves_others() -> &'static str {
        match language::now() {
            Language::Pt => "Ao sair da Bridge, este computador deixa de responder aos outros.",
            Language::En => "When you quit Bridge, this computer stops answering the others.",
        }
    }
    #[must_use]
    pub fn connection() -> &'static str {
        match language::now() {
            Language::Pt => "Conexão com o Windows",
            Language::En => "Connection to Windows",
        }
    }
    #[must_use]
    pub fn connection_says() -> &'static str {
        match language::now() {
            Language::Pt => "Como a Bridge chega no Windows.",
            Language::En => "How Bridge reaches Windows.",
        }
    }
    #[must_use]
    pub fn connection_mac() -> &'static str {
        match language::now() {
            Language::Pt => "Conexão com o Mac",
            Language::En => "Connection to your Mac",
        }
    }
    #[must_use]
    pub fn terminal() -> &'static str {
        match language::now() {
            Language::Pt => "No terminal",
            Language::En => "In the terminal",
        }
    }
    #[must_use]
    pub fn terminal_says() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Os agentes em segundo plano também aparecem no `claude agents`, e uma conversa parada volta com `claude --resume`."
            }
            Language::En => {
                "Background agents also show in `claude agents`, and a stopped conversation comes back with `claude --resume`."
            }
        }
    }
    #[must_use]
    pub fn log() -> &'static str {
        match language::now() {
            Language::Pt => "Log",
            Language::En => "Log",
        }
    }
    #[must_use]
    pub fn log_says() -> &'static str {
        match language::now() {
            Language::Pt => {
                "O que a Bridge fez, comando a comando: cada passo da Ponte, os erros e por que ela fechou."
            }
            Language::En => {
                "What Bridge did, command by command: every step of a move, the errors and why it closed."
            }
        }
    }
    #[must_use]
    pub fn no_text() -> &'static str {
        match language::now() {
            Language::Pt => "erro sem texto",
            Language::En => "error with no text",
        }
    }
    #[must_use]
    pub fn strange() -> &'static str {
        match language::now() {
            Language::Pt => "O núcleo mandou ajustes numa forma que a tela não conhece.",
            Language::En => "Bridge's core sent settings in a format this screen doesn't know.",
        }
    }
}

pub mod settings_mac {
    use crate::language::{self, Language};

    #[must_use]
    pub fn at_start() -> &'static str {
        match language::now() {
            Language::Pt => "Ao ligar o Mac",
            Language::En => "When your Mac starts",
        }
    }
    #[must_use]
    pub fn open() -> &'static str {
        match language::now() {
            Language::Pt => "Abrir a Bridge com o Mac",
            Language::En => "Open Bridge with your Mac",
        }
    }
    #[must_use]
    pub fn open_says() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Quando você entra na sua conta do Mac, a Bridge abre sozinha, e os seus outros computadores voltam a ver este. Com a tampa fechada, o Mac dorme e ninguém o alcança."
            }
            Language::En => {
                "When you log in to your Mac, Bridge opens by itself and your other computers see this one again. With the lid closed, your Mac sleeps and nothing can reach it."
            }
        }
    }
    #[must_use]
    pub fn open_waits() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Falta o seu sim: ligue a Bridge em Ajustes do Sistema, Geral, Itens de Início."
            }
            Language::En => {
                "Your approval is missing: turn on Bridge in System Settings, General, Login Items."
            }
        }
    }
    #[must_use]
    pub fn open_failed() -> &'static str {
        match language::now() {
            Language::Pt => "O macOS não deixou mudar isto agora. Tente de novo.",
            Language::En => "macOS didn't allow this change right now. Try again.",
        }
    }
    #[must_use]
    pub fn system_settings() -> &'static str {
        match language::now() {
            Language::Pt => "Abrir os Ajustes do Sistema",
            Language::En => "Open System Settings",
        }
    }
    #[must_use]
    pub fn link() -> &'static str {
        match language::now() {
            Language::Pt => "Elo com o Windows",
            Language::En => "Link with Windows",
        }
    }
    #[must_use]
    pub fn link_on() -> &'static str {
        match language::now() {
            Language::Pt => "A Bridge do Windows pode pedir coisas a este Mac",
            Language::En => "Bridge on Windows can ask this Mac for things",
        }
    }
    #[must_use]
    pub fn link_says() -> &'static str {
        match language::now() {
            Language::Pt => {
                "A Bridge do Windows vê este Mac e pede coisas pela conexão que o Mac abre. O que muda algo aqui pede o Windows Hello."
            }
            Language::En => {
                "Bridge on Windows sees this Mac and asks for things over the connection your Mac opens. Anything that changes something here needs Windows Hello."
            }
        }
    }
    #[must_use]
    pub fn no_keys() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Nenhuma chave do Windows Hello registrada: a Bridge do Windows só lê. Ela pede o registro, e você aceita aqui."
            }
            Language::En => {
                "No Windows Hello key registered: Bridge on Windows can only read. It asks to register, and you approve here."
            }
        }
    }
    #[must_use]
    pub fn key_added(ago: &str) -> String {
        match language::now() {
            Language::Pt => format!("chave do Windows Hello, registrada {ago}"),
            Language::En => format!("Windows Hello key, registered {ago}"),
        }
    }
    #[must_use]
    pub fn remove() -> &'static str {
        match language::now() {
            Language::Pt => "Tirar",
            Language::En => "Remove",
        }
    }
    #[must_use]
    pub fn remove_key(name: &str) -> String {
        match language::now() {
            Language::Pt => format!("Tirar a chave {name}"),
            Language::En => format!("Remove the key {name}"),
        }
    }
    #[must_use]
    pub fn remove_ask(name: &str) -> String {
        match language::now() {
            Language::Pt => format!("Tirar a chave \"{name}\"?"),
            Language::En => format!("Remove the key “{name}”?"),
        }
    }
    #[must_use]
    pub fn remove_says() -> &'static str {
        match language::now() {
            Language::Pt => {
                "A Bridge do Windows deixa de mudar coisas neste Mac até registrar uma chave de novo."
            }
            Language::En => {
                "Bridge on Windows can't change anything on this Mac until it registers a key again."
            }
        }
    }
    #[must_use]
    pub fn pair_title() -> &'static str {
        match language::now() {
            Language::Pt => "A Bridge do Windows quer controlar este Mac",
            Language::En => "Bridge on Windows wants to control this Mac",
        }
    }
    #[must_use]
    pub fn pair_says() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Com essa chave, o Windows pode abrir e parar agentes, desligar tudo e mover agentes deste Mac, sempre com o Windows Hello."
            }
            Language::En => {
                "With this key, Windows can start and stop agents, pause all and move agents on this Mac, always with Windows Hello."
            }
        }
    }
    #[must_use]
    pub fn pair_check() -> &'static str {
        match language::now() {
            Language::Pt => "Confira se o Windows mostra o mesmo código. Se não for igual, recuse.",
            Language::En => {
                "Check that Windows shows the same code. If it's different, don't approve it."
            }
        }
    }
    #[must_use]
    pub fn pair_clash() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Chegaram dois pedidos de registro ao mesmo tempo. Nenhum foi aceito: peça de novo na Bridge do Windows."
            }
            Language::En => {
                "Two requests to register came at the same time. Neither was approved: ask again from Bridge on Windows."
            }
        }
    }
}

pub mod settings_windows {
    use crate::language::{self, Language};

    #[must_use]
    pub fn here() -> &'static str {
        match language::now() {
            Language::Pt => "Neste Windows",
            Language::En => "On this Windows computer",
        }
    }
    #[must_use]
    pub fn here_says() -> &'static str {
        match language::now() {
            Language::Pt => {
                "O que é da própria Bridge neste Windows, e não muda nada no Mac: quando ela abre e o fundo da janela."
            }
            Language::En => {
                "What belongs to Bridge on this Windows computer and changes nothing on your Mac: when it opens and the window background."
            }
        }
    }
    #[must_use]
    pub fn open() -> &'static str {
        match language::now() {
            Language::Pt => "Abrir com o Windows",
            Language::En => "Open with Windows",
        }
    }
    #[must_use]
    pub fn open_says() -> &'static str {
        match language::now() {
            Language::Pt => {
                "A Bridge abre sozinha quando você entra no Windows e fica na bandeja, sem janela. É ela que o Mac procura pra ligar o elo."
            }
            Language::En => {
                "Bridge opens by itself when you sign in to Windows and stays in the tray, with no window. Your Mac looks for it to start the link."
            }
        }
    }
    #[must_use]
    pub fn open_off() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Desligado, o Mac perde o elo quando o Windows reinicia, até você abrir a Bridge. Vale ligar."
            }
            Language::En => {
                "When this is off, your Mac loses the link when Windows restarts, until you open Bridge. It's worth turning on."
            }
        }
    }
    #[must_use]
    pub fn not_answered() -> &'static str {
        match language::now() {
            Language::Pt => "Você ainda não respondeu. Até lá, a Bridge pergunta a cada aviso.",
            Language::En => "You haven't answered yet. Until then, Bridge asks at every prompt.",
        }
    }
    #[must_use]
    pub fn reading() -> &'static str {
        match language::now() {
            Language::Pt => "Lendo os ajustes…",
            Language::En => "Loading settings…",
        }
    }
    #[must_use]
    pub fn on_mac() -> &'static str {
        match language::now() {
            Language::Pt => "Esse ajuste fica na Bridge do Mac.",
            Language::En => "This setting is in Bridge on your Mac.",
        }
    }
    #[must_use]
    pub fn changes_on_mac() -> &'static str {
        match language::now() {
            Language::Pt => "Muda no Mac",
            Language::En => "Change it on your Mac",
        }
    }
    #[must_use]
    pub fn agents_says() -> &'static str {
        match language::now() {
            Language::Pt => "O que a Bridge faz quando abre um agente do Claude Code.",
            Language::En => "What Bridge does when it starts a Claude Code agent.",
        }
    }
    #[must_use]
    pub fn moves() -> &'static str {
        match language::now() {
            Language::Pt => "Ponte ao vivo",
            Language::En => "Live moves",
        }
    }
    #[must_use]
    pub fn moves_says() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Liga de verdade a travessia dos agentes entre o Mac e o Windows, pelos botões da Ponte nas duas Bridges."
            }
            Language::En => {
                "Makes moving agents between your Mac and Windows work for real, from the buttons in Computers on both."
            }
        }
    }
    #[must_use]
    pub fn moves_on() -> &'static str {
        match language::now() {
            Language::Pt => "Ligada no Mac: os agentes atravessam pela Ponte.",
            Language::En => "On, on your Mac: agents can move between computers.",
        }
    }
    #[must_use]
    pub fn moves_off() -> &'static str {
        match language::now() {
            Language::Pt => "Desligada no Mac: nenhum agente atravessa pela Ponte.",
            Language::En => "Off, on your Mac: no agent moves between computers.",
        }
    }
    #[must_use]
    pub fn list() -> &'static str {
        match language::now() {
            Language::Pt => "Lista",
            Language::En => "List",
        }
    }
    #[must_use]
    pub fn no_stay_here() -> &'static str {
        match language::now() {
            Language::Pt => "Nenhuma pasta marcada no Mac.",
            Language::En => "No folders marked on your Mac.",
        }
    }
    #[must_use]
    pub fn stay_here_unread() -> &'static str {
        match language::now() {
            Language::Pt => {
                "O Mac não conseguiu ler essa lista. Enquanto isso, nenhum agente muda de computador."
            }
            Language::En => {
                "Your Mac couldn't read this list. Until it can, no agent moves between computers."
            }
        }
    }
    #[must_use]
    pub fn mac_standard() -> &'static str {
        match language::now() {
            Language::Pt => "Pasta padrão dos agentes no Mac",
            Language::En => "Default folder for agents on your Mac",
        }
    }
    #[must_use]
    pub fn mac_projects() -> &'static str {
        match language::now() {
            Language::Pt => "Pastas no Mac",
            Language::En => "Folders on your Mac",
        }
    }
    #[must_use]
    pub fn mac_projects_say() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Onde fica, no Mac, o repo de cada projeto do Windows. Sem pasta lá, o agente não vem."
            }
            Language::En => {
                "Where the repo of each Windows project is on your Mac. Without a folder there, the agent can't move."
            }
        }
    }
    #[must_use]
    pub fn no_mac_projects() -> &'static str {
        match language::now() {
            Language::Pt => "Nenhum projeto com pasta escolhida no Mac.",
            Language::En => "No project has a folder chosen on your Mac.",
        }
    }
    #[must_use]
    pub fn mac_opens() -> &'static str {
        match language::now() {
            Language::Pt => "Quem abre a conexão é o Mac: o elo liga nos Ajustes da Bridge de lá.",
            Language::En => {
                "Your Mac opens the connection: turn on the link in Bridge's Settings there."
            }
        }
    }
    #[must_use]
    pub fn no_log() -> &'static str {
        match language::now() {
            Language::Pt => "A Bridge não achou onde gravar o log neste computador.",
            Language::En => "Bridge couldn't find where to save the log on this computer.",
        }
    }
    #[must_use]
    pub fn notices_off() -> &'static str {
        match language::now() {
            Language::Pt => "As notificações da Bridge estão desligadas no Windows",
            Language::En => "Bridge notifications are turned off in Windows",
        }
    }
    #[must_use]
    pub fn notices_say() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Quando um computador espera a sua autorização, só o ícone da bandeja e a janela dizem. O pedido acaba em poucos minutos."
            }
            Language::En => {
                "When a computer is waiting for your approval, only the tray icon and the window show it. The request ends in a few minutes."
            }
        }
    }
    #[must_use]
    pub fn notices_open() -> &'static str {
        match language::now() {
            Language::Pt => "Abrir as Configurações",
            Language::En => "Open Windows Settings",
        }
    }
    #[must_use]
    pub fn notices_failed() -> &'static str {
        match language::now() {
            Language::Pt => "Não deu pra abrir as Configurações do Windows.",
            Language::En => "Windows Settings couldn't be opened.",
        }
    }
    #[must_use]
    pub fn open_not_set(why: &str) -> String {
        match language::now() {
            Language::Pt => {
                format!("Não deu pra registrar a Bridge pra abrir com o Windows: {why}")
            }
            Language::En => format!("Bridge couldn't be set to open with Windows: {why}"),
        }
    }
    #[must_use]
    pub fn open_not_unset(why: &str) -> String {
        match language::now() {
            Language::Pt => format!("Não deu pra tirar a Bridge do abrir com o Windows: {why}"),
            Language::En => format!("Bridge couldn't be stopped from opening with Windows: {why}"),
        }
    }
    #[must_use]
    pub fn open_no_reason() -> &'static str {
        match language::now() {
            Language::Pt => "sem mensagem de erro",
            Language::En => "no error message",
        }
    }
    #[must_use]
    pub fn open_only_windows() -> &'static str {
        match language::now() {
            Language::Pt => "Abrir com o sistema só existe na Bridge do Windows.",
            Language::En => "Opening with the system only exists in Bridge for Windows.",
        }
    }
    #[must_use]
    pub fn open_no_program() -> &'static str {
        match language::now() {
            Language::Pt => "Não achei o caminho do programa da Bridge.",
            Language::En => "Bridge couldn't find where its own program is.",
        }
    }
    #[must_use]
    pub fn open_quotes() -> &'static str {
        match language::now() {
            Language::Pt => "O caminho do programa da Bridge tem aspas: não dá pra registrar.",
            Language::En => {
                "The path to Bridge's program has quotation marks, so it can't be set to open with Windows."
            }
        }
    }
    #[must_use]
    pub fn notices_not_opened(why: &str) -> String {
        match language::now() {
            Language::Pt => format!("Não deu pra abrir as Configurações do Windows: {why}"),
            Language::En => format!("Windows Settings couldn't be opened: {why}"),
        }
    }
    #[must_use]
    pub fn notices_only_windows() -> &'static str {
        match language::now() {
            Language::Pt => "Isto é das Configurações do Windows.",
            Language::En => "This is in Windows Settings.",
        }
    }
    #[must_use]
    pub fn log_not_made() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Não deu para criar a pasta do log. Veja se há espaço no disco e tente de novo."
            }
            Language::En => {
                "Bridge couldn't create the log folder. Make sure the disk has free space and try again."
            }
        }
    }
    #[must_use]
    pub fn log_not_opened() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Não deu para abrir a pasta do log. Abra-a pelo Explorador de Arquivos: o caminho está aqui em cima."
            }
            Language::En => {
                "Bridge couldn't open the log folder. Open it in File Explorer: the path is shown above."
            }
        }
    }
}

pub mod settings_folders {
    use crate::language::{self, Language};

    #[must_use]
    pub fn standard() -> &'static str {
        match language::now() {
            Language::Pt => "Pasta padrão dos agentes",
            Language::En => "Default folder for agents",
        }
    }
    #[must_use]
    pub fn standard_short() -> &'static str {
        match language::now() {
            Language::Pt => "Pasta padrão",
            Language::En => "Default folder",
        }
    }
    #[must_use]
    pub fn standard_mac() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Onde um agente abre neste Mac quando ninguém escolhe outra pasta. A Bridge cria a pasta na primeira vez."
            }
            Language::En => {
                "Where an agent starts on this Mac when nobody chooses another folder. Bridge creates the folder the first time."
            }
        }
    }
    #[must_use]
    pub fn standard_here() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Onde um agente abre neste computador quando ninguém escolhe outra pasta. A Bridge cria a pasta na primeira vez."
            }
            Language::En => {
                "Where an agent starts on this computer when nobody chooses another folder. Bridge creates the folder the first time."
            }
        }
    }
    #[must_use]
    pub fn trust() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Confiar libera, daqui em diante, as permissões e os comandos que a própria pasta traz (.claude e .mcp.json). Só confie em pasta sua."
            }
            Language::En => {
                "Trusting it allows, from now on, the permissions and commands the folder itself brings (.claude and .mcp.json). Only trust a folder of yours."
            }
        }
    }
    #[must_use]
    pub fn asks_later() -> &'static str {
        match language::now() {
            Language::Pt => {
                "A pasta mudou. A confiança vai ser pedida quando o primeiro agente abrir nela."
            }
            Language::En => {
                "The folder changed. You'll be asked to trust it when the first agent starts in it."
            }
        }
    }
    #[must_use]
    pub fn asks_if_needed() -> &'static str {
        match language::now() {
            Language::Pt => {
                "A pasta mudou. Se faltar a confiança, ela é pedida quando o primeiro agente abrir nela."
            }
            Language::En => {
                "The folder changed. If it isn't trusted yet, you'll be asked when the first agent starts in it."
            }
        }
    }
    #[must_use]
    pub fn unknown() -> &'static str {
        match language::now() {
            Language::Pt => "não sei qual é",
            Language::En => "unknown",
        }
    }
    #[must_use]
    pub fn back_to(folder: &str) -> String {
        match language::now() {
            Language::Pt => format!("Voltar pra {folder}"),
            Language::En => format!("Back to {folder}"),
        }
    }
    #[must_use]
    pub fn change() -> &'static str {
        match language::now() {
            Language::Pt => "Trocar…",
            Language::En => "Change…",
        }
    }
    #[must_use]
    pub fn use_ask(folder: &str) -> String {
        match language::now() {
            Language::Pt => format!("Usar {folder} como pasta padrão?"),
            Language::En => format!("Use {folder} as the default folder?"),
        }
    }
    #[must_use]
    pub fn trust_and_use() -> &'static str {
        match language::now() {
            Language::Pt => "Confiar e usar",
            Language::En => "Trust and use",
        }
    }
    #[must_use]
    pub fn using() -> &'static str {
        match language::now() {
            Language::Pt => "Trocando…",
            Language::En => "Changing…",
        }
    }
    #[must_use]
    pub fn pick() -> &'static str {
        match language::now() {
            Language::Pt => "Usar",
            Language::En => "Use",
        }
    }
    #[must_use]
    pub fn where_start() -> &'static str {
        match language::now() {
            Language::Pt => "Onde os agentes abrem quando ninguém escolhe outra pasta?",
            Language::En => "Where should agents start when nobody chooses another folder?",
        }
    }
    #[must_use]
    pub fn not_saved(why: &str) -> String {
        match language::now() {
            Language::Pt => format!("Não consegui gravar: {why}"),
            Language::En => format!("Bridge couldn't save it: {why}"),
        }
    }
    #[must_use]
    pub fn reading() -> &'static str {
        match language::now() {
            Language::Pt => "Lendo a pasta padrão…",
            Language::En => "Loading the default folder…",
        }
    }
    #[must_use]
    pub fn strange() -> &'static str {
        match language::now() {
            Language::Pt => "O núcleo mandou a pasta padrão numa forma que a tela não conhece.",
            Language::En => {
                "Bridge's core sent the default folder in a format this screen doesn't know."
            }
        }
    }
    #[must_use]
    pub fn new_path() -> &'static str {
        match language::now() {
            Language::Pt => "Caminho da nova pasta padrão",
            Language::En => "Path of the new default folder",
        }
    }
    #[must_use]
    pub fn projects() -> &'static str {
        match language::now() {
            Language::Pt => "Pastas dos projetos",
            Language::En => "Project folders",
        }
    }
    #[must_use]
    pub fn projects_mac() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Onde fica, neste Mac, cada projeto dos outros computadores. Sem pasta aqui, o agente desse projeto não vem."
            }
            Language::En => {
                "Where each project from your other computers is on this Mac. Without a folder here, that project's agents can't move here."
            }
        }
    }
    #[must_use]
    pub fn projects_windows() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Onde fica, neste Windows, cada projeto dos outros computadores. Sem pasta aqui, o agente desse projeto não vem."
            }
            Language::En => {
                "Where each project from your other computers is on this Windows computer. Without a folder here, that project's agents can't move here."
            }
        }
    }
    #[must_use]
    pub fn no_projects_mac() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Nenhuma pasta ainda. Os projetos do Windows de casa aparecem aqui sozinhos, quando há agentes rodando lá."
            }
            Language::En => {
                "No folders yet. Projects from the Windows computer linked over SSH show up here by themselves when agents are running there."
            }
        }
    }
    #[must_use]
    pub fn no_projects() -> &'static str {
        match language::now() {
            Language::Pt => "Nenhuma pasta ainda.",
            Language::En => "No folders yet.",
        }
    }
    #[must_use]
    pub fn reading_projects() -> &'static str {
        match language::now() {
            Language::Pt => "Lendo as pastas dos projetos…",
            Language::En => "Loading project folders…",
        }
    }
    #[must_use]
    pub fn strange_projects() -> &'static str {
        match language::now() {
            Language::Pt => {
                "O núcleo mandou as pastas dos projetos numa forma que a tela não conhece."
            }
            Language::En => {
                "Bridge's core sent the project folders in a format this screen doesn't know."
            }
        }
    }
    #[must_use]
    pub fn add() -> &'static str {
        match language::now() {
            Language::Pt => "Adicionar pasta…",
            Language::En => "Add folder…",
        }
    }
    #[must_use]
    pub fn choose() -> &'static str {
        match language::now() {
            Language::Pt => "Escolher…",
            Language::En => "Choose…",
        }
    }
    #[must_use]
    pub fn use_this() -> &'static str {
        match language::now() {
            Language::Pt => "Usar esta",
            Language::En => "Use this one",
        }
    }
    #[must_use]
    pub fn forget() -> &'static str {
        match language::now() {
            Language::Pt => "Esquecer",
            Language::En => "Forget",
        }
    }
    #[must_use]
    pub fn forget_ask(project: &str) -> String {
        match language::now() {
            Language::Pt => format!("Esquecer {project}?"),
            Language::En => format!("Forget {project}?"),
        }
    }
    #[must_use]
    pub fn stays() -> &'static str {
        match language::now() {
            Language::Pt => "A pasta e os arquivos continuam no computador.",
            Language::En => "The folder and its files stay on the computer.",
        }
    }
    #[must_use]
    pub fn keep() -> &'static str {
        match language::now() {
            Language::Pt => "Guardar",
            Language::En => "Save",
        }
    }
    #[must_use]
    pub fn keeping() -> &'static str {
        match language::now() {
            Language::Pt => "Guardando…",
            Language::En => "Saving…",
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
    pub fn project_name() -> &'static str {
        match language::now() {
            Language::Pt => "Nome do projeto",
            Language::En => "Project name",
        }
    }
    #[must_use]
    pub fn same_name() -> &'static str {
        match language::now() {
            Language::Pt => "Use o mesmo nome que o projeto tem no outro computador.",
            Language::En => "Use the same name the project has on the other computer.",
        }
    }
    #[must_use]
    pub fn which_folder() -> &'static str {
        match language::now() {
            Language::Pt => "Qual é a pasta do projeto neste Mac?",
            Language::En => "Which folder is the project in on this Mac?",
        }
    }
    #[must_use]
    pub fn where_is(project: &str) -> String {
        match language::now() {
            Language::Pt => format!("Onde fica o projeto {project} neste Mac?"),
            Language::En => format!("Where is the project {project} on this Mac?"),
        }
    }
    #[must_use]
    pub fn no_folder() -> &'static str {
        match language::now() {
            Language::Pt => "sem pasta",
            Language::En => "no folder",
        }
    }
    #[must_use]
    pub fn on_mac(project: &str, folder: &str) -> String {
        match language::now() {
            Language::Pt => format!("{project} no Mac: {folder}"),
            Language::En => format!("{project} on your Mac: {folder}"),
        }
    }
    #[must_use]
    pub fn stay_here() -> &'static str {
        match language::now() {
            Language::Pt => "Nunca sai daqui",
            Language::En => "Never leaves this computer",
        }
    }
    #[must_use]
    pub fn stay_here_says() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Os agentes dessas pastas, e das pastas dentro delas, não vão pra outro computador: nem os arquivos nem a conversa."
            }
            Language::En => {
                "Agents in these folders, and in the folders inside them, don't move to another computer: neither the files nor the conversation."
            }
        }
    }
    #[must_use]
    pub fn stay_here_none() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Nenhuma pasta marcada. Os agentes de qualquer pasta podem ir pro Windows."
            }
            Language::En => "No folders marked. Agents in any folder can move to Windows.",
        }
    }
    #[must_use]
    pub fn marked(day: &str) -> String {
        match language::now() {
            Language::Pt => format!("marcado {day}"),
            Language::En => format!("marked {day}"),
        }
    }
    #[must_use]
    pub fn unmark() -> &'static str {
        match language::now() {
            Language::Pt => "Tirar a marca",
            Language::En => "Unmark",
        }
    }
    #[must_use]
    pub fn unmark_of(folder: &str) -> String {
        match language::now() {
            Language::Pt => format!("Tirar a marca de {folder}"),
            Language::En => format!("Unmark {folder}"),
        }
    }
    #[must_use]
    pub fn unmark_ask(folder: &str) -> String {
        match language::now() {
            Language::Pt => format!("Tirar a marca de {folder}?"),
            Language::En => format!("Unmark {folder}?"),
        }
    }
    #[must_use]
    pub fn unmark_says() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Os agentes dessa pasta vão poder mudar de computador, levando os arquivos e a conversa."
            }
            Language::En => {
                "Agents in this folder will be able to move to another computer, taking the files and the conversation with them."
            }
        }
    }
    #[must_use]
    pub fn mark() -> &'static str {
        match language::now() {
            Language::Pt => "Marcar",
            Language::En => "Mark",
        }
    }
    #[must_use]
    pub fn mark_folder() -> &'static str {
        match language::now() {
            Language::Pt => "Marcar pasta…",
            Language::En => "Mark folder…",
        }
    }
    #[must_use]
    pub fn mark_which() -> &'static str {
        match language::now() {
            Language::Pt => "Escolha as pastas cujos agentes nunca saem deste Mac",
            Language::En => "Choose the folders whose agents never leave this Mac",
        }
    }
    #[must_use]
    pub fn already_marked(count: usize) -> String {
        if count == 1 {
            match language::now() {
                Language::Pt => "Uma pasta já estava dentro de uma marca.".to_owned(),
                Language::En => "One folder was already inside a marked one.".to_owned(),
            }
        } else {
            match language::now() {
                Language::Pt => format!("{count} pastas já estavam dentro de uma marca."),
                Language::En => format!("{count} folders were already inside a marked one."),
            }
        }
    }
    #[must_use]
    pub fn list_not_saved(why: &str) -> String {
        match language::now() {
            Language::Pt => format!("Não consegui gravar a lista: {why}"),
            Language::En => format!("Bridge couldn't save the list: {why}"),
        }
    }
    #[must_use]
    pub fn list_unread(why: &str) -> String {
        match language::now() {
            Language::Pt => format!(
                "Não consegui ler a lista de projetos que nunca saem daqui ({why}). Por segurança, nenhum agente muda de computador até isso ser resolvido."
            ),
            Language::En => format!(
                "Bridge couldn't read the list of projects that never leave this computer ({why}). To be safe, no agent moves between computers until this is fixed."
            ),
        }
    }
    #[must_use]
    pub fn never_leaves(agent: &str, folder: &str, there: &str) -> String {
        match language::now() {
            Language::Pt => format!(
                "O {agent} trabalha em {folder}, marcado como \"nunca sai daqui\": nem os arquivos nem a conversa dele vão pro {there}. Ele fica neste Mac."
            ),
            Language::En => format!(
                "{agent} works in {folder}, marked “Never leaves this computer”: neither its files nor its conversation go to {there}. It stays on this Mac."
            ),
        }
    }
}

pub mod settings_folder_not {
    use crate::language::{self, Language};

    #[must_use]
    pub fn whole_home() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Essa pasta alcança a tua pasta pessoal inteira. Escolha uma pasta de dentro dela."
            }
            Language::En => "This folder covers your whole home folder. Choose a folder inside it.",
        }
    }
    #[must_use]
    pub fn whole_disk() -> &'static str {
        match language::now() {
            Language::Pt => "Essa pasta é o disco inteiro. Escolha uma pasta de dentro dele.",
            Language::En => "This folder is the whole disk. Choose a folder inside it.",
        }
    }
    #[must_use]
    pub fn not_there() -> &'static str {
        match language::now() {
            Language::Pt => "Essa pasta não existe neste computador.",
            Language::En => "This folder doesn't exist on this computer.",
        }
    }
    #[must_use]
    pub fn unread() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Não consegui ler qual é a pasta padrão deste computador. Escolha de novo nos Ajustes."
            }
            Language::En => {
                "Bridge couldn't read which folder is the default on this computer. Choose it again in Settings."
            }
        }
    }
    #[must_use]
    pub fn gone(folder: &str) -> String {
        match language::now() {
            Language::Pt => {
                format!("A pasta padrão, {folder}, não existe mais. Troque nos Ajustes.")
            }
            Language::En => {
                format!("The default folder, {folder}, no longer exists. Change it in Settings.")
            }
        }
    }
    #[must_use]
    pub fn not_made(folder: &str) -> String {
        match language::now() {
            Language::Pt => format!("Não consegui criar a pasta padrão, {folder}."),
            Language::En => format!("Bridge couldn't create the default folder, {folder}."),
        }
    }
    #[must_use]
    pub fn unread_on(place: &str) -> String {
        match language::now() {
            Language::Pt => format!(
                "Não consegui ler qual é a pasta padrão do {place}. Escolha de novo nos Ajustes de lá."
            ),
            Language::En => format!(
                "Bridge couldn't read the default folder on {place}. Choose it again in Settings there."
            ),
        }
    }
    #[must_use]
    pub fn gone_on(place: &str, folder: &str) -> String {
        match language::now() {
            Language::Pt => format!(
                "A pasta padrão do {place}, {folder}, não existe mais. Troque nos Ajustes de lá."
            ),
            Language::En => format!(
                "The default folder on {place}, {folder}, no longer exists. Change it in Settings there."
            ),
        }
    }
    #[must_use]
    pub fn gone_somewhere_on(place: &str) -> String {
        match language::now() {
            Language::Pt => {
                format!("A pasta padrão do {place} não existe mais. Troque nos Ajustes de lá.")
            }
            Language::En => format!(
                "The default folder on {place} no longer exists. Change it in Settings there."
            ),
        }
    }
    #[must_use]
    pub fn not_made_on(place: &str, folder: &str) -> String {
        match language::now() {
            Language::Pt => format!("Não consegui criar a pasta padrão do {place}, {folder}."),
            Language::En => {
                format!("Bridge couldn't create the default folder on {place}, {folder}.")
            }
        }
    }
    #[must_use]
    pub fn not_made_somewhere_on(place: &str) -> String {
        match language::now() {
            Language::Pt => format!("Não consegui criar a pasta padrão do {place}."),
            Language::En => format!("Bridge couldn't create the default folder on {place}."),
        }
    }
    #[must_use]
    pub fn name_taken() -> &'static str {
        match language::now() {
            Language::Pt => "Já existe um projeto com esse nome. Dê outro nome a este.",
            Language::En => {
                "There is already a project with that name. Give this one another name."
            }
        }
    }
    #[must_use]
    pub fn name_bad() -> &'static str {
        match language::now() {
            Language::Pt => "Escreva um nome curto para o projeto, numa linha só.",
            Language::En => "Type a short name for the project, on a single line.",
        }
    }
    #[must_use]
    pub fn projects_unread() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Não consegui ler a lista das pastas dos projetos, e por isso não mexi nela."
            }
            Language::En => {
                "Bridge couldn't read the list of project folders, so it didn't change it."
            }
        }
    }
    #[must_use]
    pub fn project_gone() -> &'static str {
        match language::now() {
            Language::Pt => "Esse projeto já não está na lista.",
            Language::En => "This project is no longer in the list.",
        }
    }
}

pub mod settings_look {
    use crate::language::{self, Language};

    #[must_use]
    pub fn title() -> &'static str {
        match language::now() {
            Language::Pt => "Aparência",
            Language::En => "Appearance",
        }
    }
    #[must_use]
    pub fn on_mac() -> &'static str {
        match language::now() {
            Language::Pt => "Como a Bridge fica neste Mac. Cada computador guarda a sua escolha.",
            Language::En => "How Bridge looks on this Mac. Each computer keeps its own choice.",
        }
    }
    #[must_use]
    pub fn on_windows() -> &'static str {
        match language::now() {
            Language::Pt => "Como a Bridge fica neste Windows.",
            Language::En => "How Bridge looks on this Windows computer.",
        }
    }
    #[must_use]
    pub fn keeps() -> &'static str {
        match language::now() {
            Language::Pt => "Cada computador guarda a sua escolha.",
            Language::En => "Each computer keeps its own choice.",
        }
    }
    #[must_use]
    pub fn usual() -> &'static str {
        match language::now() {
            Language::Pt => "o visual de sempre",
            Language::En => "the usual look",
        }
    }
    #[must_use]
    pub fn search() -> &'static str {
        match language::now() {
            Language::Pt => "Buscar tema",
            Language::En => "Search themes",
        }
    }
    #[must_use]
    pub fn search_in(side: &str) -> String {
        match language::now() {
            Language::Pt => format!("Buscar tema: {side}"),
            Language::En => format!("Search themes: {side}"),
        }
    }
    #[must_use]
    pub fn mode() -> &'static str {
        match language::now() {
            Language::Pt => "Modo",
            Language::En => "Mode",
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
    pub fn dark() -> &'static str {
        match language::now() {
            Language::Pt => "Escuro",
            Language::En => "Dark",
        }
    }
    #[must_use]
    pub fn light() -> &'static str {
        match language::now() {
            Language::Pt => "Claro",
            Language::En => "Light",
        }
    }
    #[must_use]
    pub fn text_size() -> &'static str {
        match language::now() {
            Language::Pt => "Tamanho do texto",
            Language::En => "Text size",
        }
    }
    #[must_use]
    pub fn small() -> &'static str {
        match language::now() {
            Language::Pt => "Pequeno",
            Language::En => "Small",
        }
    }
    #[must_use]
    pub fn normal() -> &'static str {
        match language::now() {
            Language::Pt => "Padrão",
            Language::En => "Default",
        }
    }
    #[must_use]
    pub fn large() -> &'static str {
        match language::now() {
            Language::Pt => "Grande",
            Language::En => "Large",
        }
    }
    #[must_use]
    pub fn larger() -> &'static str {
        match language::now() {
            Language::Pt => "Maior",
            Language::En => "Larger",
        }
    }
    #[must_use]
    pub fn largest() -> &'static str {
        match language::now() {
            Language::Pt => "Máximo",
            Language::En => "Largest",
        }
    }
    #[must_use]
    pub fn motion() -> &'static str {
        match language::now() {
            Language::Pt => "Movimento",
            Language::En => "Motion",
        }
    }
    #[must_use]
    pub fn full() -> &'static str {
        match language::now() {
            Language::Pt => "Completo",
            Language::En => "Full",
        }
    }
    #[must_use]
    pub fn reduced() -> &'static str {
        match language::now() {
            Language::Pt => "Reduzido",
            Language::En => "Reduced",
        }
    }
    #[must_use]
    pub fn motion_mac() -> &'static str {
        match language::now() {
            Language::Pt => "O Reduzir movimento do Mac vale sempre.",
            Language::En => "Reduce motion on your Mac always applies.",
        }
    }
    #[must_use]
    pub fn motion_windows() -> &'static str {
        match language::now() {
            Language::Pt => "Os Efeitos de animação desligados no Windows valem sempre.",
            Language::En => "Animation effects turned off in Windows always apply.",
        }
    }
    #[must_use]
    pub fn dark_theme() -> &'static str {
        match language::now() {
            Language::Pt => "Tema escuro",
            Language::En => "Dark theme",
        }
    }
    #[must_use]
    pub fn light_theme() -> &'static str {
        match language::now() {
            Language::Pt => "Tema claro",
            Language::En => "Light theme",
        }
    }
    #[must_use]
    pub fn no_theme() -> &'static str {
        match language::now() {
            Language::Pt => "Nenhum tema com esse nome.",
            Language::En => "No theme with that name.",
        }
    }
    #[must_use]
    pub fn reading() -> &'static str {
        match language::now() {
            Language::Pt => "Lendo a aparência…",
            Language::En => "Loading appearance…",
        }
    }
    #[must_use]
    pub fn strange() -> &'static str {
        match language::now() {
            Language::Pt => "O núcleo mandou a aparência numa forma que a tela não conhece.",
            Language::En => {
                "Bridge's core sent the appearance in a format this screen doesn't know."
            }
        }
    }
    #[must_use]
    pub fn theme_not_here() -> &'static str {
        match language::now() {
            Language::Pt => "Esse tema não existe deste lado.",
            Language::En => "This theme doesn't exist on this side.",
        }
    }
    #[must_use]
    pub fn not_a_side(word: &str) -> String {
        match language::now() {
            Language::Pt => format!("\"{word}\" não é um lado: só dark ou light."),
            Language::En => format!("“{word}” isn't a side: only dark or light."),
        }
    }
    #[must_use]
    pub fn not_a_mode(word: &str) -> String {
        match language::now() {
            Language::Pt => format!("\"{word}\" não é um modo: só Sistema, Escuro ou Claro."),
            Language::En => format!("“{word}” isn't a mode: only System, Dark or Light."),
        }
    }
    #[must_use]
    pub fn not_a_size(word: &str) -> String {
        match language::now() {
            Language::Pt => {
                format!("\"{word}\" não é um tamanho: só Pequeno, Padrão, Grande, Maior ou Máximo.")
            }
            Language::En => {
                format!("“{word}” isn't a size: only Small, Default, Large, Larger or Largest.")
            }
        }
    }
    #[must_use]
    pub fn not_a_motion(word: &str) -> String {
        match language::now() {
            Language::Pt => format!("\"{word}\" não é um movimento: só Completo ou Reduzido."),
            Language::En => format!("“{word}” isn't a motion: only Full or Reduced."),
        }
    }
    #[must_use]
    pub fn mode_not_set(why: &str) -> String {
        match language::now() {
            Language::Pt => format!("A janela não trocou de modo: {why}"),
            Language::En => format!("The window didn't change mode: {why}"),
        }
    }
    #[must_use]
    pub fn mode_stuck(why: &str, stuck: &str) -> String {
        match language::now() {
            Language::Pt => format!("{why} E a janela não voltou ao modo de antes: {stuck}"),
            Language::En => {
                format!("{why} And the window didn't go back to the earlier mode: {stuck}")
            }
        }
    }
    #[must_use]
    pub fn unreadable(why: &str) -> String {
        match language::now() {
            Language::Pt => format!("Não consegui ler os ajustes: {why}"),
            Language::En => format!("Bridge couldn't read the settings: {why}"),
        }
    }
    #[must_use]
    pub fn unwritable(why: &str) -> String {
        match language::now() {
            Language::Pt => format!("Não consegui gravar os ajustes: {why}"),
            Language::En => format!("Bridge couldn't save the settings: {why}"),
        }
    }
}

pub mod settings_glass {
    use crate::language::{self, Language};

    #[must_use]
    pub fn name() -> &'static str {
        match language::now() {
            Language::Pt => "Vidro da janela",
            Language::En => "Window glass",
        }
    }
    #[must_use]
    pub fn reading() -> &'static str {
        match language::now() {
            Language::Pt => "Lendo o vidro da janela…",
            Language::En => "Loading window glass…",
        }
    }
    #[must_use]
    pub fn next_opening() -> &'static str {
        match language::now() {
            Language::Pt => "Vale quando a Bridge abrir de novo.",
            Language::En => "Applies the next time Bridge opens.",
        }
    }
    #[must_use]
    pub fn none() -> &'static str {
        match language::now() {
            Language::Pt => "Nenhum",
            Language::En => "None",
        }
    }
    #[must_use]
    pub fn mica() -> &'static str {
        match language::now() {
            Language::Pt => {
                "O material das janelas do Windows 11: a cor do papel de parede, bem de leve."
            }
            Language::En => {
                "The Windows 11 window material: a light touch of your wallpaper's color."
            }
        }
    }
    #[must_use]
    pub fn acrylic() -> &'static str {
        match language::now() {
            Language::Pt => "Um vidro fosco: o que está atrás da janela aparece desfocado.",
            Language::En => "Frosted glass: what is behind the window shows blurred.",
        }
    }
    #[must_use]
    pub fn plain() -> &'static str {
        match language::now() {
            Language::Pt => "O fundo de sempre da Bridge, sem efeito do Windows.",
            Language::En => "Bridge's usual background, with no Windows effect.",
        }
    }
    #[must_use]
    pub fn strange() -> &'static str {
        match language::now() {
            Language::Pt => "O núcleo mandou o vidro da janela numa forma que a tela não conhece.",
            Language::En => {
                "Bridge's core sent the window glass in a format this screen doesn't know."
            }
        }
    }
    #[must_use]
    pub fn effects_off() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Os efeitos de transparência estão desligados no Windows (Personalização › Cores)."
            }
            Language::En => {
                "Transparency effects are turned off in Windows (Personalization › Colors)."
            }
        }
    }
    #[must_use]
    pub fn version_unknown() -> &'static str {
        match language::now() {
            Language::Pt => "Não deu pra saber a versão deste Windows.",
            Language::En => "This computer's Windows version couldn't be found.",
        }
    }
    #[must_use]
    pub fn only_eleven() -> &'static str {
        match language::now() {
            Language::Pt => "O Mica só existe no Windows 11.",
            Language::En => "Mica only exists in Windows 11.",
        }
    }
    #[must_use]
    pub fn too_old() -> &'static str {
        match language::now() {
            Language::Pt => "Este Windows é antigo demais pro Acrylic.",
            Language::En => "This version of Windows is too old for Acrylic.",
        }
    }
    #[must_use]
    pub fn not_a_glass(word: &str) -> String {
        match language::now() {
            Language::Pt => {
                format!("\"{word}\" não é um vidro da janela: só Mica, Acrylic ou Nenhum.")
            }
            Language::En => format!("“{word}” isn't a window glass: only Mica, Acrylic or None."),
        }
    }
}

pub mod settings_pair {
    use crate::language::{self, Language};

    #[must_use]
    pub fn code(code: &str) -> String {
        match language::now() {
            Language::Pt => format!("Código {code}"),
            Language::En => format!("Code {code}"),
        }
    }
    #[must_use]
    pub fn key(name: &str) -> String {
        match language::now() {
            Language::Pt => format!("chave \"{name}\""),
            Language::En => format!("key “{name}”"),
        }
    }
    #[must_use]
    pub fn replaces(name: &str, day: &str, clock: &str) -> String {
        match language::now() {
            Language::Pt => format!("Substitui a chave \"{name}\" registrada em {day} às {clock}."),
            Language::En => format!("Replaces the key “{name}” registered on {day}, {clock}."),
        }
    }
    #[must_use]
    pub fn lasts() -> &'static str {
        match language::now() {
            Language::Pt => "Vale por 5 minutos.",
            Language::En => "It lasts 5 minutes.",
        }
    }
    #[must_use]
    pub fn refuse() -> &'static str {
        match language::now() {
            Language::Pt => "Recusar",
            Language::En => "Don't approve",
        }
    }
    #[must_use]
    pub fn accept() -> &'static str {
        match language::now() {
            Language::Pt => "Aceitar no aviso do macOS",
            Language::En => "Approve in the macOS prompt",
        }
    }
}
