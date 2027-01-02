extension Words {
    public enum NewAgent {
        public static func title(there: String) -> String { Language.now == .pt ? "Novo agente no \(there)" : "New agent on \(there)" }
        public static var about: String {
            Language.now == .pt
                ? "Abre em segundo plano, sem janela. Depois dá pra ver no terminal pela lista."
                : "Starts in the background, with no window. You can see it in the terminal later, from the list."
        }
        public static var preset: String { Language.now == .pt ? "Preset" : "Preset" }
        public static var startsWith: String { Language.now == .pt ? "Começa com" : "Starts with" }
        public static func startsWithLine(model: String, effort: String, window: String) -> String {
            Language.now == .pt ? "\(model) · esforço \(effort) · janela \(window)" : "\(model) · effort \(effort) · window \(window)"
        }
        public static var noConfirmation: String { Language.now == .pt ? "Age sem pedir confirmação" : "Works without asking for confirmation" }
        public static var folder: String { Language.now == .pt ? "Pasta" : "Folder" }
        public static var standard: String { Language.now == .pt ? "Pasta padrão" : "Default folder" }
        public static func standardAt(path: String) -> String { Language.now == .pt ? "Pasta padrão (\(path))" : "Default folder (\(path))" }
        public static func used(there: String) -> String { Language.now == .pt ? "Já usadas no \(there)" : "Already used on \(there)" }
        public static var other: String { Language.now == .pt ? "Outra pasta…" : "Another folder…" }
        public static var path: String { Language.now == .pt ? "Caminho da pasta" : "Folder path" }
        public static var pathOnMac: String { Language.now == .pt ? "/caminho/do/projeto" : "/path/to/project" }
        public static var pathOnWindows: String { Language.now == .pt ? "C:\\caminho\\do\\projeto" : "C:\\path\\to\\project" }
        public static var name: String { Language.now == .pt ? "Nome" : "Name" }
        public static var automatic: String { Language.now == .pt ? "automático" : "automatic" }
        public static func automaticAs(name: String) -> String { Language.now == .pt ? "automático (\(name))" : "automatic (\(name))" }
        public static var message: String { Language.now == .pt ? "Mensagem inicial" : "First message" }
        public static var messageNote: String {
            Language.now == .pt ? "Opcional. Vazia, o agente abre e espera." : "Optional. If empty, the agent starts and waits."
        }
        public static var open: String { Language.now == .pt ? "Abrir" : "Start" }
        public static var again: String { Language.now == .pt ? "Tentar de novo" : "Try again" }
        public static var noFolder: String { Language.now == .pt ? "Escolha uma pasta." : "Choose a folder." }
    }
}

extension Words {
    public enum NewAgentOnMac {
        public static var choose: String { Language.now == .pt ? "Escolher…" : "Choose…" }
        public static var chooseThis: String { Language.now == .pt ? "Escolher" : "Choose" }
        public static var messageOptional: String { Language.now == .pt ? "Mensagem inicial, opcional" : "First message, optional" }
        public static var openTerminal: String { Language.now == .pt ? "Abrir no terminal pra aceitar" : "Open the terminal to accept" }
        public static var copyForWindows: String {
            Language.now == .pt ? "Copiar o comando pra colar no PowerShell do Windows" : "Copy the command to paste in PowerShell on Windows"
        }
        public static var trustCopied: String {
            Language.now == .pt
                ? "Copiei o comando. Cole no PowerShell do Windows, aceite a pasta no Claude Code e volte aqui pra abrir o agente."
                : "Command copied. Paste it in PowerShell on Windows, accept the folder in Claude Code and come back here to start the agent."
        }
        public static var bypassCopied: String {
            Language.now == .pt
                ? "Copiei o comando. Cole no PowerShell do Windows, aceite o aviso do Claude Code (e a pasta, se ele perguntar), saia com /exit e volte aqui pra abrir o agente."
                : "Command copied. Paste it in PowerShell on Windows, accept Claude Code's warning (and the folder, if it asks), leave with /exit and come back here to start the agent."
        }
        public static var trustOpened: String {
            Language.now == .pt
                ? "Abri o Claude Code nessa pasta no terminal. Aceite a pasta lá, feche a janela e volte aqui pra abrir o agente."
                : "Claude Code is open in this folder in the terminal. Accept the folder there, close the window and come back here to start the agent."
        }
        public static var bypassOpened: String {
            Language.now == .pt
                ? "Abri o Claude Code no terminal. Aceite o aviso lá (e a pasta, se ele perguntar), saia com /exit e volte aqui pra abrir o agente."
                : "Claude Code is open in the terminal. Accept the warning there (and the folder, if it asks), leave with /exit and come back here to start the agent."
        }
        public static var badFolder: String {
            Language.now == .pt
                ? "Essa pasta tem um caractere que a Bridge não põe num comando. Confira o caminho."
                : "This folder has a character that Bridge doesn't put in a command. Check the path."
        }
    }
}

extension Words {
    public enum NewAgentOnWindows {
        public static var opening: String { Language.now == .pt ? "Abrindo…" : "Starting…" }
        public static var loading: String { Language.now == .pt ? "Lendo os presets…" : "Reading the presets…" }
        public static var copy: String { Language.now == .pt ? "Copiar o comando" : "Copy the command" }
        public static func opened(name: String, there: String) -> String {
            Language.now == .pt ? "O agente \(name) abriu em segundo plano no \(there)." : "Agent \(name) started in the background on \(there)."
        }
        public static var trustCopied: String {
            Language.now == .pt
                ? "Copiei o comando. Cole no PowerShell, aceite a pasta no Claude Code e volte aqui pra abrir o agente."
                : "Command copied. Paste it in PowerShell, accept the folder in Claude Code and come back here to start the agent."
        }
        public static var bypassCopied: String {
            Language.now == .pt
                ? "Copiei o comando. Cole no PowerShell, aceite o aviso do Claude Code (e a pasta, se ele perguntar), saia com /exit e volte aqui pra abrir o agente."
                : "Command copied. Paste it in PowerShell, accept Claude Code's warning (and the folder, if it asks), leave with /exit and come back here to start the agent."
        }
        public static var notCopied: String {
            Language.now == .pt
                ? "Não consegui copiar. Selecione o comando acima, copie e cole no PowerShell."
                : "Bridge couldn't copy it. Select the command above, copy it and paste it in PowerShell."
        }
    }
}

extension Words {
    public enum ClaudeAsks {
        public static func trustWhy(there: String) -> String {
            Language.now == .pt
                ? "O Claude Code ainda não conhece essa pasta no \(there). Confiar libera, sem perguntar de novo, as permissões e os comandos que a própria pasta traz (em .claude e .mcp.json). Só confie em pasta sua ou de quem você conhece."
                : "Claude Code doesn't know this folder on \(there) yet. Trusting it allows, without asking again, the permissions and commands the folder itself brings (in .claude and .mcp.json). Only trust a folder that is yours or from someone you know."
        }
        public static func bypassWhy(there: String) -> String {
            Language.now == .pt
                ? "Esse preset age sem pedir confirmação (⚡), e o Claude Code do \(there) ainda não teve o aviso desse modo aceito. Aceitar vale pra todos os agentes sem confirmação desse computador: eles rodam comandos e mexem em arquivos sem perguntar. Se não quiser, escolha um preset sem o ⚡."
                : "This preset works without asking for confirmation (⚡), and the warning for that mode hasn't been accepted in Claude Code on \(there) yet. Accepting covers every agent without confirmation on that computer: they run commands and change files without asking. If you don't want that, choose a preset without the ⚡."
        }
        public static var trustButton: String { Language.now == .pt ? "Confiar na pasta e abrir" : "Trust the folder and start" }
        public static var bypassButton: String {
            Language.now == .pt ? "Aceitar o modo sem confirmação e abrir" : "Accept the mode without confirmation and start"
        }
        public static func trustFailed(there: String) -> String {
            Language.now == .pt
                ? "A Bridge tentou aceitar a pasta por você no \(there) e não conseguiu."
                : "Bridge tried to accept the folder for you on \(there) and couldn't."
        }
        public static func bypassFailed(there: String) -> String {
            Language.now == .pt
                ? "A Bridge tentou aceitar o aviso por você no \(there) e não conseguiu."
                : "Bridge tried to accept the warning for you on \(there) and couldn't."
        }
        public static func trustByHand(there: String) -> String {
            Language.now == .pt
                ? "O Claude Code ainda não conhece essa pasta no \(there). Ele só abre em segundo plano depois que você aceitar a pasta uma vez."
                : "Claude Code doesn't know this folder on \(there) yet. It only starts agents in the background there after you accept the folder once."
        }
        public static func bypassByHand(there: String) -> String {
            Language.now == .pt
                ? "Esse preset age sem pedir confirmação (⚡), e o Claude Code do \(there) só abre assim em segundo plano depois que você aceitar o aviso dele uma vez, no terminal. Aceitar vale pra todos os agentes sem confirmação desse computador: eles rodam comandos e mexem em arquivos sem perguntar. Se não quiser, escolha um preset sem o ⚡."
                : "This preset works without asking for confirmation (⚡), and Claude Code on \(there) only starts agents that way in the background after you accept its warning once, in the terminal. Accepting covers every agent without confirmation on that computer: they run commands and change files without asking. If you don't want that, choose a preset without the ⚡."
        }
        public static func homeFolder(there: String) -> String {
            Language.now == .pt
                ? "O Claude Code não guarda confiança pra pasta pessoal do \(there), então não abre agente em segundo plano nela. Escolha a pasta de um projeto."
                : "Claude Code doesn't remember trust for the home folder on \(there), so it doesn't start background agents in it. Choose a project folder."
        }
    }
}

extension Words {
    public enum AcceptsAlone {
        public static var question: String {
            Language.now == .pt ? "A Bridge pode aceitar sozinha os avisos do Claude Code?" : "Can Bridge accept Claude Code's warnings by itself?"
        }
        public static var twoQuestions: String {
            Language.now == .pt
                ? "O Claude Code faz duas perguntas antes de abrir certos agentes em segundo plano, e a Bridge pode responder sim por você."
                : "Claude Code asks two questions before starting some agents in the background, and Bridge can answer yes for you."
        }
        public static var newFolder: String {
            Language.now == .pt
                ? "Pasta nova: ele pergunta se você confia nela. Confiar libera, sem perguntar de novo, as permissões e os comandos que a própria pasta traz (em .claude e .mcp.json)."
                : "New folder: it asks whether you trust it. Trusting it allows, without asking again, the permissions and commands the folder itself brings (in .claude and .mcp.json)."
        }
        public static var bypass: String {
            Language.now == .pt
                ? "Preset com ⚡: na primeira vez em cada computador, ele mostra o aviso do modo sem confirmação. Aceitar vale pra todos os agentes ⚡ daquele computador: eles rodam comandos e mexem em arquivos sem perguntar. O próprio aviso diz que esse modo é pra um ambiente isolado."
                : "Preset with ⚡: the first time on each computer, it shows the warning for the mode without confirmation. Accepting covers every ⚡ agent on that computer: they run commands and change files without asking. The warning itself says this mode is for an isolated environment."
        }
        public static var choice: String {
            Language.now == .pt
                ? "Com o sim, a Bridge aceita os dois sozinha, no Mac e no Windows. Com o não, ela mostra um botão a cada vez, e você decide na hora."
                : "With yes, Bridge accepts both by itself, on your Mac and on Windows. With no, it shows a button each time, and you decide then."
        }
        public static var changeLater: String { Language.now == .pt ? "Dá pra trocar depois em Ajustes." : "You can change this later in Settings." }
        public static var no: String { Language.now == .pt ? "Não, eu decido a cada vez" : "No, let me decide each time" }
        public static var yes: String { Language.now == .pt ? "Sim, pode aceitar sozinha" : "Yes, accept them" }
    }
}

extension Words {
    public enum OpeningRefused {
        public static func listUnread(why: String) -> String {
            Language.now == .pt
                ? "Não consegui conferir os agentes que já rodam nesse computador, então não abri nada: \(why)"
                : "Bridge couldn't check the agents already running on that computer, so it started nothing: \(why)"
        }
        public static func nameTaken(name: String) -> String {
            Language.now == .pt
                ? "Já existe um agente rodando com o nome \(name) nesse computador. Escolha outro nome."
                : "An agent named \(name) is already running on that computer. Choose another name."
        }
        public static var nameless: String { Language.now == .pt ? "agente" : "agent" }
    }
}

extension Words {
    public enum SessionSteps {
        public static var listing: String { Language.now == .pt ? "A lista de agentes" : "Listing the agents" }
        public static var opening: String { Language.now == .pt ? "Abrir o agente" : "Starting the agent" }
        public static var resuming: String { Language.now == .pt ? "Retomar o agente" : "Resuming the agent" }
        public static var stopping: String { Language.now == .pt ? "Parar o agente" : "Stopping the agent" }
        public static var turningOff: String { Language.now == .pt ? "Desligar os agentes" : "Turning the agents off" }
        public static func timedOut(what: String) -> String { Language.now == .pt ? "\(what) passou do tempo." : "\(what) timed out." }
        public static func timedOutUnseen(what: String) -> String {
            Language.now == .pt
                ? "\(what) passou do tempo e o agente não apareceu na lista. Confira a lista antes de tentar de novo."
                : "\(what) timed out and the agent didn't show in the list. Check the list before trying again."
        }
        public static func whichOpened(what: String) -> String {
            Language.now == .pt ? "\(what): o Claude Code não disse qual agente abriu." : "\(what): Claude Code didn't say which agent it started."
        }
        public static func failed(what: String, code: String) -> String {
            Language.now == .pt ? "\(what) saiu com erro \(code)" : "\(what) ended with error \(code)"
        }
        public static func strangeList(there: String) -> String {
            Language.now == .pt
                ? "O Claude Code do \(there) respondeu num formato que não conheço." : "Claude Code on \(there) answered in a format Bridge doesn't know."
        }
    }
}

extension Words {
    public enum SessionErrors {
        public static var claudeMissing: String { Language.now == .pt ? "Não achei o Claude Code nesse computador." : "Claude Code isn't on that computer." }
        public static func folderMissing(folder: String) -> String {
            Language.now == .pt ? "A pasta \(folder) não existe nesse computador." : "The folder \(folder) doesn't exist on that computer."
        }
        public static func stillRunning(id: String) -> String {
            Language.now == .pt
                ? "O agente \(id) ainda está rodando: retomar agora criaria uma cópia." : "Agent \(id) is still running: resuming now would create a copy."
        }
        public static func notFound(id: String) -> String { Language.now == .pt ? "Não achei o agente \(id)." : "Agent \(id) wasn't found." }
        public static func invalidAgent(id: String) -> String { Language.now == .pt ? "Agente inválido: \(id)" : "Invalid agent: \(id)" }
        public static var invalidName: String {
            Language.now == .pt
                ? "Nome de agente inválido: use letras, números, ponto, - e _ (até 64), começando com letra ou número."
                : "Invalid agent name: use letters, numbers, period, - and _ (up to 64), starting with a letter or number."
        }
        public static var invalidKeptName: String { Language.now == .pt ? "Nome de agente inválido." : "Invalid agent name." }
        public static func invalidFolder(folder: String) -> String { Language.now == .pt ? "Pasta inválida: \(folder)" : "Invalid folder: \(folder)" }
        public static var emptyPrompt: String { Language.now == .pt ? "O recado do agente está vazio." : "The agent's message is empty." }
        public static func longPrompt(most: String) -> String {
            Language.now == .pt ? "O recado do agente passou de \(most) caracteres." : "The agent's message is over \(most) characters."
        }
        public static var dashPrompt: String { Language.now == .pt ? "O recado do agente não pode começar com -." : "The agent's message can't start with -." }
        public static var controlPrompt: String {
            Language.now == .pt ? "O recado do agente tem um caractere de controle." : "The agent's message has a control character."
        }
        public static func ownOption(option: String) -> String {
            Language.now == .pt ? "A opção \(option) é da Bridge, não do preset." : "The option \(option) belongs to Bridge, not to the preset."
        }
        public static var badOption: String {
            Language.now == .pt
                ? "Uma opção do preset é longa demais ou tem caractere de controle." : "An option in the preset is too long or has a control character."
        }
        public static var longCommand: String {
            Language.now == .pt
                ? "O comando ficou grande demais pro Windows; encurte o prompt ou as opções."
                : "The command is too long for Windows; shorten the prompt or the options."
        }
        public static var inWorktree: String {
            Language.now == .pt
                ? "ele trabalha num worktree do Claude, e tirá-lo da lista podia apagar o que está lá"
                : "it works in a Claude Code worktree, and removing it from the list could delete what is there"
        }
        public static var nameDash: String { Language.now == .pt ? "O nome não pode começar com “-”." : "The name can't start with “-”." }
        public static var nameLong: String { Language.now == .pt ? "O nome pode ter até 80 caracteres." : "The name can have up to 80 characters." }
        public static var nameControl: String {
            Language.now == .pt ? "O nome tem um caractere que não dá pra usar." : "The name has a character that can't be used."
        }
        public static func notBack(why: String) -> String { Language.now == .pt ? "O agente não voltou: \(why)." : "The agent didn't come back: \(why)." }
        public static func backUnasked(agent: String) -> String {
            Language.now == .pt
                ? "O agente \(agent) voltou a rodar, mas o Claude Code não repete a pergunta. Mande uma mensagem pra ele continuar."
                : "Agent \(agent) is running again, but Claude Code won't repeat its question. Send a message to let it continue."
        }
        public static func backUnsure(agent: String) -> String {
            Language.now == .pt
                ? "O agente \(agent) voltou a rodar. Não deu pra saber se ele tinha uma pergunta pra você. Mande uma mensagem pra ele continuar."
                : "Agent \(agent) is running again. Bridge couldn't tell whether the agent had a question for you. Send a message to let it continue."
        }
        public static func copyOpened(agent: String, id: String) -> String {
            Language.now == .pt
                ? "O Claude Code abriu uma cópia de \(agent) (\(id)) em vez de o retomar, e o original continua na lista, sem rodar. Continue na cópia e tire o original da lista."
                : "Claude Code started a copy of \(agent) (\(id)) instead of resuming it, and the original is still in the list, not running. Continue in the copy and remove the original from the list."
        }
        public static func listUnchecked(why: String) -> String {
            Language.now == .pt ? "não deu pra conferir na lista (\(why))" : "Bridge couldn't check the list (\(why))"
        }
        public static var markedFailed: String { Language.now == .pt ? "o Claude Code marcou o agente como falha" : "Claude Code marked the agent as failed" }
        public static var notUp: String { Language.now == .pt ? "ele não ficou de pé depois de retomar" : "it didn't stay up after resuming" }
        public static var notListed: String {
            Language.now == .pt ? "ele não apareceu na lista depois de retomar" : "it didn't show in the list after resuming"
        }
    }
}

extension Words {
    public enum SessionErrorsOnMac {
        public static var unreachable: String {
            Language.now == .pt
                ? "Não alcancei o Windows. Ele está ligado e na mesma rede de casa?" : "Bridge couldn't reach Windows. Is it on and on the same network?"
        }
        public static func copyNotStopped(id: String, why: String) -> String {
            Language.now == .pt
                ? "o Claude abriu uma cópia (\(id)) em vez de retomar o agente, e a cópia não parou: \(why)"
                : "Claude Code opened a copy (\(id)) instead of resuming the agent, and the copy didn't stop: \(why)"
        }
        public static var tokenOnlyForKiwi: String { Language.now == .pt ? "o token do assento só vai pro kiwi" : "the token only goes to kiwi" }
        public static var inTime: String { Language.now == .pt ? "sem resposta em tempo" : "no answer in time" }
        public static func powerShell(code: String) -> String {
            Language.now == .pt ? "O PowerShell do Windows saiu com erro \(code)" : "PowerShell on Windows ended with error \(code)"
        }
    }
}

extension Words {
    public enum SessionErrorsOnWindows {
        public static func stopFirst(id: String) -> String {
            Language.now == .pt
                ? "O agente \(id) ainda está rodando: ele só sai da lista depois de parar."
                : "Agent \(id) is still running: it only leaves the list after it stops."
        }
        public static func notInList(id: String) -> String { Language.now == .pt ? "Não achei o agente \(id) na lista." : "Agent \(id) isn't in the list." }
        public static func copyNotStopped(id: String, why: String) -> String {
            Language.now == .pt
                ? "O agente já estava rodando, e a cópia \(id) que abriu não parou: \(why)"
                : "The agent was already running, and the copy \(id) that opened didn't stop: \(why)"
        }
        public static func noTerminal(why: String) -> String {
            Language.now == .pt ? "não consegui abrir um terminal: \(why)" : "Bridge couldn't open a terminal: \(why)"
        }
        public static func notRun(program: String, why: String) -> String {
            Language.now == .pt ? "não consegui rodar \(program): \(why)" : "Bridge couldn't run \(program): \(why)"
        }
        public static func terminalUnread(why: String) -> String {
            Language.now == .pt ? "não consegui ler o terminal: \(why)" : "Bridge couldn't read the terminal: \(why)"
        }
        public static func terminalUnwritten(why: String) -> String {
            Language.now == .pt ? "não consegui escrever no terminal: \(why)" : "Bridge couldn't write to the terminal: \(why)"
        }
        public static func versionUnknown(there: String) -> String {
            Language.now == .pt
                ? "Não deu pra saber a versão do Claude Code do \(there), então ele abriu sem poder consultar arquivos fora da pasta."
                : "Bridge couldn't tell the version of Claude Code on \(there), so the agent started without being able to read files outside the folder."
        }
        public static func versionOld(needs: String, there: String, has: String) -> String {
            Language.now == .pt
                ? "Ele abriu sem poder consultar arquivos fora da pasta: isso pede o Claude Code \(needs) ou mais novo, e o do \(there) é o \(has)."
                : "The agent started without being able to read files outside the folder: that needs Claude Code \(needs) or newer, and the one on \(there) is \(has)."
        }
    }
}

extension Words {
    public enum PausedAgents {
        public static var note: String {
            Language.now == .pt
                ? "Estacionado enquanto o Windows está livre. Volta de onde parou quando você tocar em \"Religar o Windows\", na Ponte."
                : "Paused with everything on Windows. It picks up where it left off when you press “Resume all on Windows”, in Computers."
        }
        public static var unknown: String {
            Language.now == .pt
                ? "Não consegui ver quem está estacionado no Windows, então o \"Retomar\" e o \"Parar\" ficam desligados até eu conseguir."
                : "Bridge couldn't see which agents are paused on Windows, so \"Resume\" and \"Stop\" stay off until it can."
        }
        public static var resumeMessage: String {
            Language.now == .pt
                ? "A pessoa te religou pela Bridge. Continue de onde parou e confira se ficou algo pela metade."
                : "The person resumed you from Bridge. Continue where you left off and check whether anything was left half done."
        }
    }
}

extension Words {
    public enum OwnFailures {
        public static func notOpened(program: String) -> String {
            Language.now == .pt
                ? "a Bridge não conseguiu abrir o \(program). Confira se ele está instalado neste computador"
                : "Bridge couldn't open \(program). Check that it's installed on this computer"
        }
        public static var inputUnread: String {
            Language.now == .pt ? "a Bridge não conseguiu ler o que ia enviar. Tente de novo" : "Bridge couldn't read what it was about to send. Try again"
        }
        public static var notPrepared: String {
            Language.now == .pt
                ? "a Bridge não conseguiu preparar o pedido. Atualize a Bridge nos dois computadores e tente de novo"
                : "Bridge couldn't prepare the request. Update Bridge on both computers and try again"
        }
        public static var codeDamaged: String {
            Language.now == .pt ? "o código chegou incompleto ou estragado. Tente de novo" : "the code arrived incomplete or damaged. Try again"
        }
        public static var codeUnchecked: String {
            Language.now == .pt
                ? "a Bridge não conseguiu conferir o código que chegou. Veja se há espaço no disco e tente de novo"
                : "Bridge couldn't check the code that arrived. Make sure the disk has free space and try again"
        }
        public static func workNotKept(why: String) -> String {
            Language.now == .pt ? "não deu para guardar as mudanças sem commit: \(why)" : "the uncommitted changes couldn't be saved: \(why)"
        }
        public static var macNotAnswering: String {
            Language.now == .pt
                ? "O Mac não conseguiu responder. Atualize a Bridge no Mac e tente de novo."
                : "Your Mac couldn't answer. Update Bridge on your Mac and try again."
        }
    }
}

extension Words {
    public enum AfterOpening {
        public static func notYet(name: String, there: String) -> String {
            Language.now == .pt
                ? "O agente \(name) está na lista do \(there), mas ainda não começou a rodar. Se continuar assim, use Retomar na linha dele."
                : "Agent \(name) is in the list on \(there), but it isn't running yet. If it stays that way, use Resume on its row."
        }
        public static func failed(name: String, there: String) -> String {
            Language.now == .pt
                ? "O agente \(name) está na lista do \(there), mas o Claude Code o marcou como falha. Tire-o da lista antes de abrir outro."
                : "Agent \(name) is in the list on \(there), but Claude Code marked it as failed. Remove it from the list before starting another one."
        }
        public static func unseen(name: String, there: String) -> String {
            Language.now == .pt
                ? "O Claude Code disse que abriu o agente \(name), mas a Bridge não conseguiu confirmar na lista do \(there). Veja a lista antes de abrir outro."
                : "Claude Code said it started agent \(name), but Bridge couldn't confirm it in the list on \(there). Check the list before starting another one."
        }
    }
}
