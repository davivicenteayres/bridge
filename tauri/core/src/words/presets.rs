pub mod presets_page {
    use crate::language::{self, Language};

    #[must_use]
    pub fn line() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Um preset diz como o agente nasce. Vale em todos os seus computadores."
            }
            Language::En => "A preset sets how an agent starts. It applies on all your computers.",
        }
    }
    #[must_use]
    pub fn tab_line() -> &'static str {
        match language::now() {
            Language::Pt => "Como cada agente liga: modelo, esforço, ferramentas e permissões.",
            Language::En => "How each agent starts: model, effort, tools and permissions.",
        }
    }
    #[must_use]
    pub fn new_one() -> &'static str {
        match language::now() {
            Language::Pt => "Novo preset",
            Language::En => "New preset",
        }
    }
    #[must_use]
    pub fn none() -> &'static str {
        match language::now() {
            Language::Pt => "Nenhum preset.",
            Language::En => "No presets.",
        }
    }
    #[must_use]
    pub fn reading() -> &'static str {
        match language::now() {
            Language::Pt => "Lendo os presets…",
            Language::En => "Loading presets…",
        }
    }
    #[must_use]
    pub fn unnamed() -> &'static str {
        match language::now() {
            Language::Pt => "Sem nome",
            Language::En => "Untitled",
        }
    }
    #[must_use]
    pub fn unsaved() -> &'static str {
        match language::now() {
            Language::Pt => "não salvo",
            Language::En => "not saved",
        }
    }
    #[must_use]
    pub fn label(name: &str) -> String {
        match language::now() {
            Language::Pt => format!("Preset {name}"),
            Language::En => format!("Preset {name}"),
        }
    }
    #[must_use]
    pub fn skips() -> &'static str {
        match language::now() {
            Language::Pt => "Age sem pedir confirmação",
            Language::En => "Works without asking for confirmation",
        }
    }
    #[must_use]
    pub fn skips_too() -> &'static str {
        match language::now() {
            Language::Pt => "age sem pedir confirmação",
            Language::En => "works without asking for confirmation",
        }
    }
    #[must_use]
    pub fn effort_of(effort: &str) -> String {
        match language::now() {
            Language::Pt => format!("esforço {effort}"),
            Language::En => format!("{effort} effort"),
        }
    }
    #[must_use]
    pub fn one_lead() -> &'static str {
        match language::now() {
            Language::Pt => "o lead é um só",
            Language::En => "there is only one lead",
        }
    }
    #[must_use]
    pub fn turn_into(name: &str) -> String {
        match language::now() {
            Language::Pt => format!("os agentes viram {name}-1, {name}-2, {name}-3…"),
            Language::En => format!("agents become {name}-1, {name}-2, {name}-3…"),
        }
    }
    #[must_use]
    pub fn tools_lead() -> &'static str {
        match language::now() {
            Language::Pt => "Ferramentas do preset",
            Language::En => "Preset tools",
        }
    }
    #[must_use]
    pub fn but_not() -> &'static str {
        match language::now() {
            Language::Pt => ", fora",
            Language::En => ", except",
        }
    }
}

pub mod preset_buttons {
    use crate::language::{self, Language};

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
    pub fn turn_on() -> &'static str {
        match language::now() {
            Language::Pt => "Ligar",
            Language::En => "Turn on",
        }
    }
    #[must_use]
    pub fn reset() -> &'static str {
        match language::now() {
            Language::Pt => "Voltar ao ccd",
            Language::En => "Reset to ccd",
        }
    }
    #[must_use]
    pub fn reset_hint() -> &'static str {
        match language::now() {
            Language::Pt => "Põe os valores do ccd de volta",
            Language::En => "Puts the ccd values back",
        }
    }
    #[must_use]
    pub fn delete() -> &'static str {
        match language::now() {
            Language::Pt => "Apagar",
            Language::En => "Delete",
        }
    }
    #[must_use]
    pub fn duplicate() -> &'static str {
        match language::now() {
            Language::Pt => "Duplicar",
            Language::En => "Duplicate",
        }
    }
    #[must_use]
    pub fn save_first() -> &'static str {
        match language::now() {
            Language::Pt => "Salve antes de duplicar",
            Language::En => "Save before duplicating",
        }
    }
    #[must_use]
    pub fn copy_hint() -> &'static str {
        match language::now() {
            Language::Pt => "Uma cópia, que nasce pedindo confirmação",
            Language::En => "A copy, which starts out asking for confirmation",
        }
    }
    #[must_use]
    pub fn save() -> &'static str {
        match language::now() {
            Language::Pt => "Salvar",
            Language::En => "Save",
        }
    }
}

pub mod preset_asks {
    use crate::language::{self, Language};

    #[must_use]
    pub fn discard_in(name: &str) -> String {
        match language::now() {
            Language::Pt => format!("Descartar as alterações em {name}?"),
            Language::En => format!("Discard the changes to {name}?"),
        }
    }
    #[must_use]
    pub fn discard_yours() -> &'static str {
        match language::now() {
            Language::Pt => "Descartar o que você mudou?",
            Language::En => "Discard your changes?",
        }
    }
    #[must_use]
    pub fn discard_says() -> &'static str {
        match language::now() {
            Language::Pt => "O que você mudou e não salvou se perde.",
            Language::En => "Anything you changed and didn't save is lost.",
        }
    }
    #[must_use]
    pub fn skip(name: &str) -> String {
        match language::now() {
            Language::Pt => format!("Deixar o {name} agir sem pedir confirmação?"),
            Language::En => format!("Let {name} work without asking for confirmation?"),
        }
    }
    #[must_use]
    pub fn skip_says() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Os agentes deste preset vão rodar comandos, mudar arquivos e usar a rede sem perguntar antes. Ligue só num preset em que você confia."
            }
            Language::En => {
                "Agents with this preset will run commands, change files and use the network without asking first. Turn it on only for a preset you trust."
            }
        }
    }
    #[must_use]
    pub fn reset(name: &str) -> String {
        match language::now() {
            Language::Pt => format!("Voltar o {name} aos valores do ccd?"),
            Language::En => format!("Reset {name} to the ccd values?"),
        }
    }
    #[must_use]
    pub fn reset_says() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Modelo, esforço, janela, ferramentas, permissões e instruções voltam a ser os do ccd."
            }
            Language::En => {
                "Model, effort, window, tools, permissions and instructions go back to the ones from ccd."
            }
        }
    }
    #[must_use]
    pub fn delete(name: &str) -> String {
        match language::now() {
            Language::Pt => format!("Apagar o preset {name}?"),
            Language::En => format!("Delete the preset {name}?"),
        }
    }
    #[must_use]
    pub fn delete_says() -> &'static str {
        match language::now() {
            Language::Pt => "Os agentes que já estão ligados com ele continuam rodando.",
            Language::En => "Agents already running with it keep running.",
        }
    }
}

pub mod preset_fields {
    use crate::language::{self, Language};

    #[must_use]
    pub fn name_and_shortcut() -> &'static str {
        match language::now() {
            Language::Pt => "Nome e atalho",
            Language::En => "Name and shortcut",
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
    pub fn shortcut() -> &'static str {
        match language::now() {
            Language::Pt => "Atalho",
            Language::En => "Shortcut",
        }
    }
    #[must_use]
    pub fn program() -> &'static str {
        match language::now() {
            Language::Pt => "Programa",
            Language::En => "Program",
        }
    }
    #[must_use]
    pub fn others_later() -> &'static str {
        match language::now() {
            Language::Pt => "os outros entram depois",
            Language::En => "the others come later",
        }
    }
    #[must_use]
    pub fn model() -> &'static str {
        match language::now() {
            Language::Pt => "Modelo",
            Language::En => "Model",
        }
    }
    #[must_use]
    pub fn effort() -> &'static str {
        match language::now() {
            Language::Pt => "Esforço",
            Language::En => "Effort",
        }
    }
    #[must_use]
    pub fn window() -> &'static str {
        match language::now() {
            Language::Pt => "Janela de contexto",
            Language::En => "Context window",
        }
    }
    #[must_use]
    pub fn tools() -> &'static str {
        match language::now() {
            Language::Pt => "Ferramentas",
            Language::En => "Tools",
        }
    }
    #[must_use]
    pub fn lean() -> &'static str {
        match language::now() {
            Language::Pt => "Enxuto",
            Language::En => "Lean",
        }
    }
    #[must_use]
    pub fn lean_hint() -> &'static str {
        match language::now() {
            Language::Pt => "menos ferramentas, mais rápido e barato",
            Language::En => "fewer tools, faster and cheaper",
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
    pub fn full_hint() -> &'static str {
        match language::now() {
            Language::Pt => "tudo que o Claude Code tem",
            Language::En => "everything Claude Code has",
        }
    }
    #[must_use]
    pub fn other_mcps() -> &'static str {
        match language::now() {
            Language::Pt => "outros MCPs",
            Language::En => "other MCPs",
        }
    }
    #[must_use]
    pub fn all_mcps() -> &'static str {
        match language::now() {
            Language::Pt => "todos os MCPs",
            Language::En => "all MCPs",
        }
    }
    #[must_use]
    pub fn permissions() -> &'static str {
        match language::now() {
            Language::Pt => "Permissões",
            Language::En => "Permissions",
        }
    }
    #[must_use]
    pub fn outside() -> &'static str {
        match language::now() {
            Language::Pt => "Arquivos de fora",
            Language::En => "Files outside the folder",
        }
    }
    #[must_use]
    pub fn outside_hint() -> &'static str {
        match language::now() {
            Language::Pt => "o resto da sua pasta de usuário",
            Language::En => "the rest of your user folder",
        }
    }
    #[must_use]
    pub fn instructions() -> &'static str {
        match language::now() {
            Language::Pt => "Instruções extras",
            Language::En => "Extra instructions",
        }
    }
    #[must_use]
    pub fn character() -> &'static str {
        match language::now() {
            Language::Pt => "Personagem",
            Language::En => "Character",
        }
    }
    #[must_use]
    pub fn character_hint() -> &'static str {
        match language::now() {
            Language::Pt => "o desenho que os agentes deste preset levam na tela",
            Language::En => "the drawing agents with this preset show on screen",
        }
    }
    #[must_use]
    pub fn no_character() -> &'static str {
        match language::now() {
            Language::Pt => "Nenhum",
            Language::En => "None",
        }
    }
    #[must_use]
    pub fn keys() -> &'static str {
        match language::now() {
            Language::Pt => {
                "O preset vai junto quando o agente muda de computador. Chaves e senhas nunca são copiadas: cada computador usa as suas."
            }
            Language::En => {
                "The preset goes along when the agent moves to another computer. Keys and passwords are never copied: each computer uses its own."
            }
        }
    }
}

pub mod preset_skip {
    use crate::language::{self, Language};

    #[must_use]
    pub fn name() -> &'static str {
        match language::now() {
            Language::Pt => "Agir sem pedir confirmação",
            Language::En => "Work without asking for confirmation",
        }
    }
    #[must_use]
    pub fn on() -> &'static str {
        match language::now() {
            Language::Pt => "O agente roda comandos sozinho. Em preset novo, isso nasce desligado.",
            Language::En => {
                "The agent runs commands on its own. In a new preset, this starts out off."
            }
        }
    }
    #[must_use]
    pub fn off() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Vale o modo de permissão do Claude Code: no manual, o agente pergunta antes de rodar comandos e mudar arquivos; no automático, o Claude Code decide."
            }
            Language::En => {
                "Claude Code's permission mode applies: in manual, the agent asks before running commands and changing files; in automatic, Claude Code decides."
            }
        }
    }
}

pub mod preset_reads {
    use crate::language::{self, Language};

    #[must_use]
    pub fn name() -> &'static str {
        match language::now() {
            Language::Pt => "Pode consultar arquivos fora da pasta",
            Language::En => "Can read files outside the folder",
        }
    }
    #[must_use]
    pub fn on() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Ele abre qualquer arquivo da sua pasta de usuário, chaves também. Procurar ou mudar algo de fora segue o modo de permissão do Claude Code. Pra proteger uma pasta, ponha uma regra pra ela nas permissões do Claude Code: um hook sozinho não vê atalhos. Mudar aqui vale pros agentes abertos daqui em diante."
            }
            Language::En => {
                "It can open any file in your user folder, keys included. Searching or changing anything outside follows Claude Code's permission mode. To protect a folder, add a rule for it in Claude Code's permissions: a hook alone doesn't see shortcuts. Changes here apply to agents started from now on."
            }
        }
    }
    #[must_use]
    pub fn off() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Vale o modo de permissão do Claude Code: no manual, o agente pede antes de ler algo de fora; no automático, já lê sem pedir. A resposta vale enquanto o agente estiver aberto. Para abrir arquivos sem perguntar, ligue a caixinha. Mudar aqui vale pros agentes abertos daqui em diante."
            }
            Language::En => {
                "Claude Code's permission mode applies: in manual, the agent asks before reading anything outside; in automatic, it reads without asking. Your answer lasts while the agent is running. To open files without being asked, tick the box. Changes here apply to agents started from now on."
            }
        }
    }
    #[must_use]
    pub fn locked() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Com \"Agir sem pedir confirmação\" ligado, o agente já lê e muda arquivos de fora sem perguntar."
            }
            Language::En => {
                "With \"Work without asking for confirmation\" on, the agent already reads and changes files outside without asking."
            }
        }
    }
}

pub mod preset_elsewhere {
    use crate::language::{self, Language};

    #[must_use]
    pub fn name() -> &'static str {
        match language::now() {
            Language::Pt => "Pode abrir de outro computador",
            Language::En => "Can be started from another computer",
        }
    }
    #[must_use]
    pub fn on() -> &'static str {
        match language::now() {
            Language::Pt => {
                "Os seus outros computadores podem abrir um agente com este preset aqui, na pasta padrão ou numa das Pastas dos projetos, depois de você confirmar lá."
            }
            Language::En => {
                "Your other computers can start an agent with this preset here, in the default folder or one of the Project folders, after you confirm there."
            }
        }
    }
    #[must_use]
    pub fn off() -> &'static str {
        match language::now() {
            Language::Pt => "Só abre por aqui.",
            Language::En => "Starts only from here.",
        }
    }
    #[must_use]
    pub fn only_home() -> &'static str {
        match language::now() {
            Language::Pt => "Hoje, só o Windows de casa.",
            Language::En => "Today, only the Windows computer linked over SSH.",
        }
    }
    #[must_use]
    pub fn also_others() -> &'static str {
        match language::now() {
            Language::Pt => "Permitir também os outros computadores",
            Language::En => "Allow the other computers too",
        }
    }
}

pub mod preset_efforts {
    use crate::language::{self, Language};

    #[must_use]
    pub fn low() -> &'static str {
        match language::now() {
            Language::Pt => "baixo",
            Language::En => "low",
        }
    }
    #[must_use]
    pub fn medium() -> &'static str {
        match language::now() {
            Language::Pt => "médio",
            Language::En => "medium",
        }
    }
    #[must_use]
    pub fn high() -> &'static str {
        match language::now() {
            Language::Pt => "alto",
            Language::En => "high",
        }
    }
    #[must_use]
    pub fn xhigh() -> &'static str {
        match language::now() {
            Language::Pt => "extra alto",
            Language::En => "extra high",
        }
    }
    #[must_use]
    pub fn extra() -> &'static str {
        match language::now() {
            Language::Pt => "extra",
            Language::En => "extra",
        }
    }
    #[must_use]
    pub fn max() -> &'static str {
        match language::now() {
            Language::Pt => "máximo",
            Language::En => "maximum",
        }
    }
}

pub mod preset_roles {
    use crate::language::{self, Language};

    #[must_use]
    pub fn yours() -> &'static str {
        match language::now() {
            Language::Pt => "Criado por você",
            Language::En => "Created by you",
        }
    }
    #[must_use]
    pub fn lead() -> &'static str {
        match language::now() {
            Language::Pt => "Coordena a equipe e cuida do quadro",
            Language::En => "Coordinates the team and looks after the board",
        }
    }
    #[must_use]
    pub fn builder() -> &'static str {
        match language::now() {
            Language::Pt => "Escreve código e roda testes",
            Language::En => "Writes code and runs tests",
        }
    }
    #[must_use]
    pub fn reviewer() -> &'static str {
        match language::now() {
            Language::Pt => "Revisa o que os outros fizeram",
            Language::En => "Reviews what the others did",
        }
    }
    #[must_use]
    pub fn bug_hunter() -> &'static str {
        match language::now() {
            Language::Pt => "Caça bugs e reproduz falhas",
            Language::En => "Hunts bugs and reproduces failures",
        }
    }
    #[must_use]
    pub fn explorer() -> &'static str {
        match language::now() {
            Language::Pt => "Pesquisa e testa ideias",
            Language::En => "Researches and tries out ideas",
        }
    }
    #[must_use]
    pub fn releaser() -> &'static str {
        match language::now() {
            Language::Pt => "Prepara e publica versões",
            Language::En => "Prepares and publishes releases",
        }
    }
}

pub mod preset_problems {
    use crate::language::{self, Language};

    #[must_use]
    pub fn needs_name() -> &'static str {
        match language::now() {
            Language::Pt => "O preset precisa de um nome.",
            Language::En => "The preset needs a name.",
        }
    }
    #[must_use]
    pub fn bad_shortcut() -> &'static str {
        match language::now() {
            Language::Pt => {
                "O atalho só pode ter letras minúsculas e hífen, sem número no fim (o número é da aba: b1, b2)."
            }
            Language::En => {
                "The shortcut can only have lowercase letters and hyphens, with no number at the end (the number belongs to the tab: b1, b2)."
            }
        }
    }
    #[must_use]
    pub fn only_claude() -> &'static str {
        match language::now() {
            Language::Pt => "Por enquanto o único programa é o claude.",
            Language::En => "For now, claude is the only program.",
        }
    }
    #[must_use]
    pub fn window_size() -> &'static str {
        match language::now() {
            Language::Pt => "A janela vai de 50k a 1M tokens.",
            Language::En => "The window goes from 50k to 1M tokens.",
        }
    }
    #[must_use]
    pub fn shortcut_taken(shortcut: &str) -> String {
        match language::now() {
            Language::Pt => format!("O atalho \"{shortcut}\" já é de outro preset."),
            Language::En => {
                format!("The shortcut \"{shortcut}\" already belongs to another preset.")
            }
        }
    }
    #[must_use]
    pub fn not_found(id: &str) -> String {
        match language::now() {
            Language::Pt => format!("Não achei o preset {id}."),
            Language::En => format!("Bridge couldn't find the preset {id}."),
        }
    }
    #[must_use]
    pub fn built_in(name: &str) -> String {
        match language::now() {
            Language::Pt => format!(
                "O {name} vem do ccd e não pode ser apagado; dá pra voltar aos valores dele."
            ),
            Language::En => format!(
                "{name} comes from ccd and can't be deleted; you can reset it to its values."
            ),
        }
    }
    #[must_use]
    pub fn unreadable(why: &str) -> String {
        match language::now() {
            Language::Pt => format!("Não consegui ler os presets: {why}"),
            Language::En => format!("Bridge couldn't read the presets: {why}"),
        }
    }
    #[must_use]
    pub fn unwritable(why: &str) -> String {
        match language::now() {
            Language::Pt => format!("Não consegui gravar os presets: {why}"),
            Language::En => format!("Bridge couldn't save the presets: {why}"),
        }
    }
    #[must_use]
    pub fn unknown_model(model: &str) -> String {
        match language::now() {
            Language::Pt => format!("modelo desconhecido: {model}"),
            Language::En => format!("unknown model: {model}"),
        }
    }
    #[must_use]
    pub fn model_not_listed(model: &str) -> String {
        match language::now() {
            Language::Pt => format!(
                "O modelo {model} não está na lista do Claude Code deste computador. Escolha outro modelo no preset."
            ),
            Language::En => format!(
                "The model {model} isn't on this computer's Claude Code list. Choose another model in the preset."
            ),
        }
    }
}

pub mod preset_hints {
    use crate::language::{self, Language};

    #[must_use]
    pub fn program() -> &'static str {
        match language::now() {
            Language::Pt => "quem roda o agente",
            Language::En => "what runs the agent",
        }
    }
    #[must_use]
    pub fn effort() -> &'static str {
        match language::now() {
            Language::Pt => "o quanto ele pensa",
            Language::En => "how much it thinks",
        }
    }
    #[must_use]
    pub fn window() -> &'static str {
        match language::now() {
            Language::Pt => "quando resumir a conversa",
            Language::En => "when to summarize the conversation",
        }
    }
    #[must_use]
    pub fn instructions() -> &'static str {
        match language::now() {
            Language::Pt => "o que ele ouve ao nascer",
            Language::En => "what it is told when it starts",
        }
    }
    #[must_use]
    pub fn optional() -> &'static str {
        match language::now() {
            Language::Pt => "opcional",
            Language::En => "optional",
        }
    }
    #[must_use]
    pub fn all_tools() -> &'static str {
        match language::now() {
            Language::Pt => "todas as ferramentas",
            Language::En => "all tools",
        }
    }
}

pub mod preset_bits {
    use crate::language::{self, Language};

    #[must_use]
    pub fn shortcut_hint() -> &'static str {
        match language::now() {
            Language::Pt => "atalho",
            Language::En => "shortcut",
        }
    }
    #[must_use]
    pub fn no_shortcut() -> &'static str {
        match language::now() {
            Language::Pt => "sem atalho",
            Language::En => "no shortcut",
        }
    }
    #[must_use]
    pub fn others() -> &'static str {
        match language::now() {
            Language::Pt => "os seus outros computadores",
            Language::En => "your other computers",
        }
    }
    #[must_use]
    pub fn from_outside() -> &'static str {
        match language::now() {
            Language::Pt => "De fora",
            Language::En => "Remote start",
        }
    }
    #[must_use]
    pub fn from_outside_tag() -> &'static str {
        match language::now() {
            Language::Pt => "de fora",
            Language::En => "remote",
        }
    }
    #[must_use]
    pub fn million() -> &'static str {
        match language::now() {
            Language::Pt => "1 milhão",
            Language::En => "1 million",
        }
    }
    #[must_use]
    pub fn thousands(tokens: &str) -> String {
        match language::now() {
            Language::Pt => format!("{tokens} mil"),
            Language::En => format!("{tokens}k"),
        }
    }
    #[must_use]
    pub fn copied(name: &str) -> String {
        match language::now() {
            Language::Pt => format!("{name} (cópia)"),
            Language::En => format!("{name} (copy)"),
        }
    }
}
