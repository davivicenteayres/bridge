extension Words {
    public enum CrossingStep {
        public static var check: String { Language.now == .pt ? "Conferindo os dois computadores" : "Checking both computers" }
        public static var pauseWindows: String { Language.now == .pt ? "Pausando o agente no Windows" : "Pausing the agent on Windows" }
        public static var pauseMac: String { Language.now == .pt ? "Pausando o agente no Mac" : "Pausing the agent on your Mac" }
        public static var keepCode: String { Language.now == .pt ? "Guardando o código como está" : "Saving the code as it is" }
        public static var bringCode: String { Language.now == .pt ? "Trazendo o código" : "Bringing the code" }
        public static var sendCode: String { Language.now == .pt ? "Levando o código" : "Sending the code" }
        public static var bringTalk: String { Language.now == .pt ? "Trazendo a conversa" : "Bringing the conversation" }
        public static var sendTalk: String { Language.now == .pt ? "Levando a conversa" : "Sending the conversation" }
        public static var resumeMac: String { Language.now == .pt ? "Retomando no Mac" : "Resuming on your Mac" }
        public static var resumeWindows: String { Language.now == .pt ? "Retomando no Windows" : "Resuming on Windows" }
        public static var confirm: String { Language.now == .pt ? "Conferindo se ele voltou" : "Checking that it is back" }
        public static var freeWindows: String { Language.now == .pt ? "Liberando o Windows" : "Clearing it from Windows" }
        public static var tidyMac: String { Language.now == .pt ? "Arrumando o Mac" : "Tidying up your Mac" }
        public static var canceled: String { Language.now == .pt ? "Cancelado" : "Canceled" }
        public static func undoing(step: String) -> String { Language.now == .pt ? "desfazendo: \(step)" : "undoing: \(step)" }
    }
}

extension Words {
    public enum Crossing {
        public static func badAgent(id: String) -> String { Language.now == .pt ? "Agente inválido: \(id)" : "Invalid agent: \(id)" }
        public static var badProcess: String { Language.now == .pt ? "Processo inválido" : "Invalid process" }
        public static func badProject(project: String) -> String { Language.now == .pt ? "Projeto inválido: \(project)" : "Invalid project: \(project)" }
        public static func badMacFolder(folder: String) -> String {
            Language.now == .pt ? "Pasta do Mac inválida: \(folder)" : "Invalid folder on your Mac: \(folder)"
        }
        public static func badTab(tab: String) -> String { Language.now == .pt ? "Aba inválida: \(tab)" : "Invalid tab: \(tab)" }
        public static var nothingSaid: String {
            Language.now == .pt
                ? "Esse agente ainda não recebeu nenhuma mensagem, então não tem o que levar. Abra um novo no Mac."
                : "This agent hasn't received any message yet, so there is nothing to move. Start a new one on your Mac."
        }
        public static var folderUnknown: String { Language.now == .pt ? "não sei a pasta do agente no Windows" : "the agent's folder on Windows isn't known" }
        public static var folderUnknownFull: String {
            Language.now == .pt ? "Não sei a pasta do agente no Windows." : "The agent's folder on Windows isn't known."
        }
        public static func agentsUnread(why: String) -> String {
            Language.now == .pt ? "Não consegui ver os agentes do Windows: \(why)" : "Bridge couldn't see the agents on Windows: \(why)"
        }
        public static func agentMissing(id: String) -> String {
            Language.now == .pt ? "Não achei o agente \(id) no Windows." : "Agent \(id) wasn't found on Windows."
        }
        public static func notBackground(id: String) -> String {
            Language.now == .pt ? "O agente \(id) não é de segundo plano (claude --bg)." : "Agent \(id) isn't a background agent (claude --bg)."
        }
        public static func otherFolder(id: String) -> String {
            Language.now == .pt ? "O agente \(id) roda em outra pasta no Windows." : "Agent \(id) is running in another folder on Windows."
        }
        public static func talkUnread(why: String) -> String {
            Language.now == .pt ? "Não consegui olhar a conversa no Windows: \(why)" : "Bridge couldn't look at the conversation on Windows: \(why)"
        }
        public static func talkMissing(id: String) -> String {
            Language.now == .pt ? "Não achei a conversa \(id) no Windows." : "Conversation \(id) wasn't found on Windows."
        }
        public static func noFolderOnWindows(folder: String) -> String {
            Language.now == .pt ? "A pasta \(folder) não existe no Windows." : "The folder \(folder) doesn't exist on Windows."
        }
        public static func folderGone(folder: String) -> String {
            Language.now == .pt ? "A pasta \(folder) não existe mais no Windows." : "The folder \(folder) no longer exists on Windows."
        }
        public static var looseHeadWindows: String {
            Language.now == .pt
                ? "O projeto no Windows não está num branch (HEAD solto): ponha num branch antes de mover."
                : "The project on Windows isn't on a branch (detached HEAD). Put it on a branch before moving."
        }
        public static var looseHeadMac: String {
            Language.now == .pt
                ? "O projeto no Mac não está num branch (HEAD solto): ponha num branch antes de mandar."
                : "The project on your Mac isn't on a branch (detached HEAD). Put it on a branch before moving."
        }
        public static var standardMoved: String {
            Language.now == .pt ? "A pasta padrão do Mac mudou agora há pouco. Tente de novo." : "The default folder on your Mac just changed. Try again."
        }
        public static var standardNotTrusted: String {
            Language.now == .pt
                ? "O Claude ainda não confia na pasta padrão do Mac. Abra um agente nela uma vez e diga que confia."
                : "Claude Code doesn't trust the default folder on your Mac yet. Start an agent in it once and say you trust it."
        }
        public static var onMac: String { Language.now == .pt ? "do Mac" : "on your Mac" }
        public static var onWindows: String { Language.now == .pt ? "do Windows" : "on Windows" }
        public static func repoUnread(side: String, why: String) -> String {
            Language.now == .pt ? "Não consegui olhar o repo \(side): \(why)" : "Bridge couldn't look at the repo \(side): \(why)"
        }
        public static func repoShallow(side: String) -> String {
            Language.now == .pt
                ? "O repo \(side) é um clone raso: não dá pra conferir que é o mesmo repo dos dois lados. Rode `git fetch --unshallow` nele antes de mover."
                : "The repo \(side) is a shallow clone, so Bridge can't check that both sides have the same repo. Run `git fetch --unshallow` in it before moving."
        }
        public static func rootsMac(why: String) -> String {
            Language.now == .pt
                ? "Não consegui ler o começo do histórico do repo do Mac: \(why)" : "Bridge couldn't read the start of the repo's history on your Mac: \(why)"
        }
        public static func rootsWindows(why: String) -> String {
            Language.now == .pt
                ? "Não consegui ler o começo do histórico do repo do Windows: \(why)"
                : "Bridge couldn't read the start of the repo's history on Windows: \(why)"
        }
        public static func otherRepo(side: String) -> String {
            Language.now == .pt
                ? "A pasta \(side) é de outro repo (nenhum commit inicial em comum com o do outro computador): confira a pasta escolhida pro projeto antes de mover."
                : "The folder \(side) belongs to another repo (no first commit in common with the one on the other computer). Check the folder chosen for the project before moving."
        }
        public static func branchUnreadMac(branch: String) -> String {
            Language.now == .pt ? "Não consegui ler o branch \(branch) no Mac." : "Bridge couldn't read the branch \(branch) on your Mac."
        }
        public static func branchUnreadWindows(branch: String) -> String {
            Language.now == .pt ? "Não consegui ler o branch \(branch) no Windows." : "Bridge couldn't read the branch \(branch) on Windows."
        }
        public static func compareMac(branch: String, why: String) -> String {
            Language.now == .pt
                ? "Não consegui comparar o branch \(branch) do Mac com o do Windows: \(why)"
                : "Bridge couldn't compare the branch \(branch) on your Mac with the one on Windows: \(why)"
        }
        public static func compareWindows(branch: String, why: String) -> String {
            Language.now == .pt
                ? "Não consegui comparar o branch \(branch) do Windows com o do Mac: \(why)"
                : "Bridge couldn't compare the branch \(branch) on Windows with the one on your Mac: \(why)"
        }
        public static var noIdWindows: String {
            Language.now == .pt ? "a lista do Windows não trouxe o id curto do agente" : "the list from Windows came without the agent's short id"
        }
        public static var noIdMac: String {
            Language.now == .pt ? "a lista do Mac não trouxe o id curto do agente" : "the list from your Mac came without the agent's short id"
        }
        public static func stillOpenWindows(pid: String) -> String {
            Language.now == .pt ? "o Claude não fechou no Windows (processo \(pid))" : "Claude Code didn't close on Windows (process \(pid))"
        }
        public static func stillOpenMac(agent: String, pid: String) -> String {
            Language.now == .pt
                ? "o Claude do \(agent) não fechou no Mac (processo \(pid))" : "\(agent)'s Claude Code didn't close on your Mac (process \(pid))"
        }
        public static func stillRunsMac(agent: String) -> String {
            Language.now == .pt
                ? "o Claude do \(agent) ainda roda no Mac: feche a aba dele e tente de novo"
                : "\(agent)'s Claude Code is still running on your Mac. Close its tab and try again"
        }
        public static func notResumed(why: String) -> String {
            Language.now == .pt ? "não consegui retomar o agente no Windows: \(why)" : "Bridge couldn't resume the agent on Windows: \(why)"
        }
        public static var noBranch: String { Language.now == .pt ? "o projeto não está num branch" : "the project isn't on a branch" }
        public static var noBranchMac: String { Language.now == .pt ? "o projeto no Mac não está num branch" : "the project on your Mac isn't on a branch" }
        public static var oddGit: String { Language.now == .pt ? "saída inesperada do git no Windows" : "unexpected output from git on Windows" }
        public static func branchMoved(branch: String) -> String {
            Language.now == .pt
                ? "O branch \(branch) do Windows andou depois da travessia: o trabalho novo ficou, "
                : "The branch \(branch) on Windows moved on after the move. The new work stayed, "
        }
        public static func wipInHistory(commit: String) -> String {
            Language.now == .pt ? "e o commit WIP dela (\(commit)) ficou no histórico." : "and the move's WIP commit (\(commit)) stayed in the history."
        }
        public static func wipNotUndoneWindows(why: String) -> String {
            Language.now == .pt ? "não consegui desfazer o commit WIP no Windows: \(why)" : "Bridge couldn't undo the WIP commit on Windows: \(why)"
        }
        public static func wipNotUndoneMac(why: String) -> String {
            Language.now == .pt ? "não consegui desfazer o commit WIP no Mac: \(why)" : "Bridge couldn't undo the WIP commit on your Mac: \(why)"
        }
        public static var wipCovered: String {
            Language.now == .pt
                ? "não desfiz o commit WIP no Mac: o branch andou depois dele" : "the WIP commit on your Mac wasn't undone: the branch moved on after it"
        }
        public static func wipFailed(why: String) -> String {
            Language.now == .pt ? "o commit WIP falhou no Mac: \(why)" : "the WIP commit failed on your Mac: \(why)"
        }
        public static func wrongCommit(commit: String) -> String {
            Language.now == .pt
                ? "o branch no Windows não está no commit esperado (\(commit))" : "the branch on Windows isn't at the expected commit (\(commit))"
        }
        public static func notPackedWindows(why: String) -> String {
            Language.now == .pt ? "não consegui empacotar o código no Windows: \(why)" : "Bridge couldn't pack the code on Windows: \(why)"
        }
        public static func notPackedMac(why: String) -> String {
            Language.now == .pt ? "não consegui empacotar o código no Mac: \(why)" : "Bridge couldn't pack the code on your Mac: \(why)"
        }
        public static func codeNotCome(why: String) -> String {
            Language.now == .pt ? "o código não chegou do Windows: \(why)" : "the code didn't arrive from Windows: \(why)"
        }
        public static func codeNotGone(why: String) -> String {
            Language.now == .pt ? "o código não chegou ao Windows: \(why)" : "the code didn't arrive on Windows: \(why)"
        }
        public static func codeNotSent(why: String) -> String {
            Language.now == .pt ? "não consegui levar o código pro Windows: \(why)" : "Bridge couldn't send the code to Windows: \(why)"
        }
        public static var codeBroken: String { Language.now == .pt ? "o código não chegou inteiro no Windows" : "the code didn't arrive whole on Windows" }
        public static func codeNotFetched(why: String) -> String {
            Language.now == .pt ? "não consegui buscar o código do Windows: \(why)" : "Bridge couldn't fetch the code from Windows: \(why)"
        }
        public static var packGone: String {
            Language.now == .pt ? "o pacote do código sumiu do Windows antes de vir" : "the packed code disappeared from Windows before it came"
        }
        public static func notErasedWindows(why: String) -> String {
            Language.now == .pt ? "não consegui apagar no Windows: \(why)" : "Bridge couldn't delete it on Windows: \(why)"
        }
        public static func notErasedMac(path: String) -> String {
            Language.now == .pt ? "não consegui apagar no Mac: \(path)" : "Bridge couldn't delete it on your Mac: \(path)"
        }
        public static func existsMac(path: String) -> String { Language.now == .pt ? "já existe no Mac: \(path)" : "it already exists on your Mac: \(path)" }
        public static func existsWindows(path: String) -> String {
            Language.now == .pt ? "já existe no Windows: \(path)" : "it already exists on Windows: \(path)"
        }
        public static var fileGone: String {
            Language.now == .pt ? "o arquivo sumiu do Windows antes de vir" : "the file disappeared from Windows before it came"
        }
        public static func undoneMac(why: String) -> String {
            Language.now == .pt
                ? "não consegui apagar no Windows, então desfiz no Mac: \(why)" : "Bridge couldn't delete it on Windows, so it was undone on your Mac: \(why)"
        }
        public static func windowsUnseen(why: String) -> String {
            Language.now == .pt ? "não consegui olhar o Windows: \(why)" : "Bridge couldn't look at Windows: \(why)"
        }
        public static func windowsUnseenFull(why: String) -> String {
            Language.now == .pt ? "Não consegui olhar o Windows: \(why)" : "Bridge couldn't look at Windows: \(why)"
        }
        public static func missingMac(path: String) -> String { Language.now == .pt ? "não achei no Mac pra levar: \(path)" : "not found on your Mac: \(path)" }
        public static func otherOnWindows(path: String) -> String {
            Language.now == .pt ? "o Windows tem outro \(path): não troco" : "Windows has a different \(path), so it wasn't replaced"
        }
        public static func newerNotSent(why: String) -> String {
            Language.now == .pt
                ? "não consegui levar ao Windows a conversa mais nova do Mac: \(why)" : "Bridge couldn't send your Mac's newer conversation to Windows: \(why)"
        }
        public static var talkVanished: String {
            Language.now == .pt
                ? "a conversa sumiu de um dos dois computadores enquanto eu comparava"
                : "the conversation disappeared from one of the two computers while Bridge was comparing them"
        }
        public static func notSent(why: String) -> String {
            Language.now == .pt ? "não consegui levar ao Windows: \(why)" : "Bridge couldn't send it to Windows: \(why)"
        }
        public static var copyOpened: String {
            Language.now == .pt
                ? "o Claude abriu uma cópia da conversa em vez de retomar a mesma" : "Claude Code opened a copy of the conversation instead of resuming it"
        }
        public static var copyOpenedWindows: String {
            Language.now == .pt
                ? "o Claude abriu uma cópia da conversa no Windows em vez de retomar a mesma"
                : "Claude Code opened a copy of the conversation on Windows instead of resuming it"
        }
        public static var diverged: String {
            Language.now == .pt
                ? "a conversa mudou no Mac e no Windows: não troco nenhuma das duas"
                : "the conversation changed on both your Mac and Windows, so neither was replaced"
        }
        public static var notCompared: String {
            Language.now == .pt ? "não consegui ler a conversa do Windows pra comparar" : "Bridge couldn't read the conversation on Windows to compare"
        }
        public static func notComparedWhy(why: String) -> String {
            Language.now == .pt
                ? "não consegui ler a conversa do Windows pra comparar: \(why)" : "Bridge couldn't read the conversation on Windows to compare: \(why)"
        }
        public static func stillRunsThere(computer: String) -> String {
            Language.now == .pt
                ? "O agente ainda roda no \(computer) e não consegui pará-lo lá: pare um dos dois. Não mexi na conversa nem no código de lá."
                : "The agent is still running on \(computer) and Bridge couldn't stop it there. Stop one of the two. The conversation and the code there weren't touched."
        }
        public static func wokenThere(computer: String) -> String {
            Language.now == .pt
                ? "Outro programa acordou o agente no \(computer) no fim da mudança. Parei-o lá, e não mexi na conversa nem no código de lá."
                : "Another program woke the agent on \(computer) at the end of the move. Bridge stopped it there, and didn't touch the conversation or the code there."
        }
        public static func unseenThere(computer: String, why: String) -> String {
            Language.now == .pt
                ? "Não consegui ver os agentes do \(computer) (\(why)). Não mexi na conversa nem no código de lá: o agente pode ter sido acordado."
                : "Bridge couldn't see the agents on \(computer) (\(why)). The conversation and the code there weren't touched, because the agent may have been woken."
        }
        public static func staysListed(computer: String) -> String {
            Language.now == .pt
                ? "Ele continua na lista do Claude no \(computer), parado, porque trabalha num worktree do Claude: outro programa ainda pode acordá-lo."
                : "It is still in Claude Code's list on \(computer), stopped, because it works in a Claude Code worktree. Another program could still wake it."
        }
        public static var talkStayedUnknown: String {
            Language.now == .pt
                ? "Não sei a pasta do agente no Windows: a conversa ficou lá também."
                : "The agent's folder on Windows isn't known, so the conversation stayed there too."
        }
        public static func talkStayedWindows(why: String, path: String) -> String {
            Language.now == .pt
                ? "A conversa ficou também no Windows (\(why)): apague ~/\(path) lá."
                : "The conversation stayed on Windows too (\(why)). Delete ~/\(path) there."
        }
        public static func talkStayedMac(path: String) -> String {
            Language.now == .pt ? "A conversa ficou também no Mac: apague \(path)." : "The conversation stayed on your Mac too. Delete \(path)."
        }
        public static func listedWindows(why: String) -> String {
            Language.now == .pt ? "O agente continua na lista do Windows (\(why))." : "The agent is still in the list on Windows (\(why))."
        }
        public static func listedMac(path: String) -> String {
            Language.now == .pt ? "O agente continua na lista do Mac: apague \(path)." : "The agent is still in the list on your Mac. Delete \(path)."
        }
        public static func wipLeftWindows(commit: String) -> String {
            Language.now == .pt
                ? "O código do Windows ficou com o commit WIP da travessia (\(commit))."
                : "The code on Windows was left with the move's WIP commit (\(commit))."
        }
        public static func wipLeftMac(branch: String, commit: String) -> String {
            Language.now == .pt
                ? "O commit WIP da volta ficou no branch \(branch) do Mac (\(commit))."
                : "The WIP commit of the move back stayed on the branch \(branch) on your Mac (\(commit))."
        }
        public static func refLeft(ref: String) -> String { Language.now == .pt ? "Não apaguei a \(ref) no Windows." : "\(ref) wasn't deleted on Windows." }
        public static func fileMissingMac(what: String, agent: String, path: String) -> String {
            Language.now == .pt ? "Não achei no Mac \(what) do \(agent) (\(path))." : "\(agent): \(what) wasn't found on your Mac (\(path))."
        }
        public static func alreadyOnWindows(what: String, agent: String) -> String {
            Language.now == .pt
                ? "O Windows já tem \(what) do \(agent): nunca duas cópias." : "\(agent): Windows already has \(what), and there are never two copies."
        }
        public static func dirtyWindows(folder: String) -> String {
            Language.now == .pt
                ? "O repo no Windows (\(folder)) tem mudanças sem commit: o código que volta do Mac precisa de um checkout limpo."
                : "The repo on Windows (\(folder)) has uncommitted changes. The code coming back from your Mac needs a clean checkout."
        }
        public static func branchMovedMac(branch: String) -> String {
            Language.now == .pt
                ? "o branch \(branch) do Mac andou depois do commit da volta" : "the branch \(branch) on your Mac moved on after the commit of the move back"
        }
        public static var dirtyMidway: String {
            Language.now == .pt
                ? "o repo no Windows ganhou mudanças sem commit no meio da volta" : "the repo on Windows got uncommitted changes during the move back"
        }
        public static func gitFailedWindows(command: String, why: String, undone: String) -> String {
            Language.now == .pt ? "git \(command) falhou no Windows: \(why)\(undone)" : "git \(command) failed on Windows: \(why)\(undone)"
        }
        public static func gitFailedMac(command: String, why: String, undone: String) -> String {
            Language.now == .pt ? "git \(command) falhou no Mac: \(why)\(undone)" : "git \(command) failed on your Mac: \(why)\(undone)"
        }
        public static var repoWasUnknown: String {
            Language.now == .pt ? "não sei como o repo do Windows estava" : "it isn't known how the repo on Windows was before"
        }
        public static func codeKeptWindows(why: String) -> String {
            Language.now == .pt
                ? "não desfiz o código no Windows, pra não apagar nada: \(why)" : "the code on Windows wasn't undone, so that nothing is lost: \(why)"
        }
        public static func codeKeptMac(why: String) -> String {
            Language.now == .pt
                ? "não desfiz o código no Mac, pra não apagar nada: \(why)" : "the code on your Mac wasn't undone, so that nothing is lost: \(why)"
        }
        public static func repoNotBackWindows(why: String) -> String {
            Language.now == .pt ? "não consegui pôr o repo do Windows como estava: \(why)" : "Bridge couldn't put the repo on Windows back as it was: \(why)"
        }
        public static func repoNotBackMac(why: String) -> String {
            Language.now == .pt ? "não consegui pôr o repo do Mac como estava: \(why)" : "Bridge couldn't put the repo on your Mac back as it was: \(why)"
        }
        public static func presetUnknown(agent: String) -> String { Language.now == .pt ? "não sei o preset do \(agent)" : "\(agent)'s preset isn't known" }
        public static func resultsMac(why: String) -> String {
            Language.now == .pt ? "os resultados guardados da conversa, no Mac: \(why)" : "the conversation's saved results, on your Mac: \(why)"
        }
        public static func resultsWindows(why: String) -> String {
            Language.now == .pt ? "os resultados guardados da conversa, no Windows: \(why)" : "the conversation's saved results, on Windows: \(why)"
        }
        public static func resultsStayed(folder: String, computer: String, why: String) -> String {
            Language.now == .pt
                ? "Os resultados guardados da conversa ficaram também em \(folder), no \(computer) (\(why))."
                : "The conversation's saved results also stayed in \(folder), on \(computer) (\(why))."
        }
        public static var alreadyMoving: String {
            Language.now == .pt ? "Esse agente já está atravessando, ou já está no Mac." : "This agent is already moving, or already on your Mac."
        }
        public static func neverLeavesProject(project: String) -> String {
            Language.now == .pt
                ? "O projeto \(project) está marcado \"nunca sai daqui\": os agentes dele não mudam de computador."
                : "The project \(project) is marked “Never leaves this computer”, so its agents don't move."
        }
        public static var stopUnseenWindows: String {
            Language.now == .pt ? "não consegui ver se ele continua parado no Windows" : "Bridge couldn't see if it is still stopped on Windows"
        }
        public static var stopUnseenMac: String {
            Language.now == .pt ? "não consegui ver se ele continua parado no Mac" : "Bridge couldn't see if it is still stopped on your Mac"
        }
        public static func notStartedTwice(agent: String, here: String, there: String) -> String {
            Language.now == .pt
                ? "Não liguei o \(agent) no \(here), pra não ficarem dois: ele ainda pode estar rodando no \(there). Abra a Bridge de novo pra tentar outra vez."
                : "\(agent) wasn't started on \(here), so there aren't two: it may still be running on \(there). Open Bridge again to retry."
        }
        public static func wokenMidway(computer: String) -> String {
            Language.now == .pt
                ? "outro programa acordou o agente no \(computer) durante a mudança" : "another program woke the agent on \(computer) during the move"
        }
        public static func macUnseen(agent: String) -> String {
            Language.now == .pt
                ? "Não consegui ver os agentes do Mac, então a travessia do \(agent) fica como está até a Bridge abrir de novo."
                : "Bridge couldn't see the agents on your Mac, so \(agent)'s move stays as it is until you open Bridge again."
        }
        public static func journalLost(why: String) -> String {
            Language.now == .pt ? "não consegui guardar o diário da travessia: \(why)" : "Bridge couldn't save the record of the move: \(why)"
        }
        public static func journalBackLost(why: String) -> String {
            Language.now == .pt ? "não consegui guardar o diário da volta: \(why)" : "Bridge couldn't save the record of the move back: \(why)"
        }
        public static func notAwake(seconds: String) -> String {
            Language.now == .pt ? "o agente não apareceu ligado no Mac em \(seconds) s" : "the agent didn't show up running on your Mac within \(seconds) s"
        }
        public static var runUnseenWindows: String {
            Language.now == .pt ? "não consegui ver se ele ainda roda no Windows" : "Bridge couldn't see if it is still running on Windows"
        }
        public static func runUnseenMac(agent: String) -> String {
            Language.now == .pt ? "não consegui ver se o \(agent) ainda roda no Mac" : "Bridge couldn't see if \(agent) is still running on your Mac"
        }
        public static var notStuck: String {
            Language.now == .pt ? "Essa travessia não está mais presa: abra a Ponte de novo." : "This move is no longer stuck. Open Computers again."
        }
        public static func notUndone(why: String) -> String { Language.now == .pt ? "Não desfiz nada: \(why)" : "Nothing was undone: \(why)" }
        public static func notUndoneDiverged(agent: String) -> String {
            Language.now == .pt
                ? "Não desfiz nada: a conversa do \(agent) mudou no Mac e no Windows depois da travessia, e desfazer perderia turnos de um dos lados."
                : "Nothing was undone: \(agent)'s conversation changed on both your Mac and Windows after the move, and undoing would lose messages from one side."
        }
        public static func talkNotKept(folder: String, why: String) -> String {
            Language.now == .pt
                ? "não consegui guardar a conversa do Mac em \(folder): \(why)" : "Bridge couldn't keep your Mac's conversation in \(folder): \(why)"
        }
        public static var alreadyChanging: String { Language.now == .pt ? "Esse agente já está mudando de computador." : "This agent is already moving." }
        public static var notFromWindows: String {
            Language.now == .pt
                ? "Esse agente não veio do Windows pela Ponte: não há o que devolver."
                : "This agent didn't come from Windows through Bridge, so there is nothing to move back."
        }
        public static var stillCrossing: String {
            Language.now == .pt ? "Esse agente ainda está atravessando pro Mac." : "This agent is still moving to your Mac."
        }
        public static var backHalfway: String {
            Language.now == .pt
                ? "Uma volta desse agente ficou no meio: abra a Bridge de novo pra ela ser desfeita."
                : "A move back of this agent stopped halfway. Open Bridge again to undo it."
        }
        public static func neverLeavesAgent(agent: String) -> String {
            Language.now == .pt
                ? "O \(agent) está marcado \"nunca sai daqui\": ele fica neste Mac."
                : "\(agent) is marked “Never leaves this computer”, so it stays on this Mac."
        }
        public static func presetLost(agent: String) -> String {
            Language.now == .pt
                ? "Não sei com que preset o \(agent) rodava no Windows, então não consigo reabrir ele lá."
                : "It isn't known which preset \(agent) used on Windows, so Bridge can't start it there again."
        }
        public static var presetNotKnown: String {
            Language.now == .pt
                ? "não sei com que preset ele foi ligado, então não daria pra reabrir no Windows se a travessia desfizer"
                : "it isn't known which preset it was started with, so it couldn't be started on Windows again if the move is undone"
        }
        public static func noFolderOnMac(project: String) -> String {
            Language.now == .pt
                ? "o projeto \(project) ainda não tem pasta no Mac (escolha em Ajustes)"
                : "the project \(project) has no folder on your Mac yet (choose one in Settings)"
        }
        public static var talkUnknown: String { Language.now == .pt ? "não sei qual é a conversa dele" : "its conversation isn't known" }
        public static var listUnread: String {
            Language.now == .pt
                ? "não consegui ler a lista de projetos que nunca saem daqui, então ninguém muda de computador"
                : "Bridge couldn't read the list of projects that never leave this computer, so no agent can move"
        }
        public static func markedFolder(folder: String) -> String {
            Language.now == .pt
                ? "a pasta dele no Mac (\(folder)) está marcada \"nunca sai daqui\""
                : "its folder on your Mac (\(folder)) is marked “Never leaves this computer”"
        }
        public static var whereUnknown: String {
            Language.now == .pt
                ? "a Bridge ainda não sabe em que pasta do Mac ele continua." : "Bridge doesn't know yet which folder on your Mac it goes on in."
        }
        public static var tookLong: String { Language.now == .pt ? "demorou demais" : "it took too long" }
        public static var windowsSilent: String {
            Language.now == .pt ? "o Windows não respondeu (ele está livre, sem os agentes ligados?)" : "Windows didn't answer (is everything there paused?)"
        }
        public static func exit(code: String) -> String { Language.now == .pt ? "saída \(code)" : "exit code \(code)" }
        public static func copyOnMac(id: String) -> String {
            Language.now == .pt
                ? "O Mac já tem uma cópia da conversa \(id): nunca duas cópias."
                : "Your Mac already has a copy of conversation \(id), and there are never two copies."
        }
        public static func projectNotOnMac(folder: String) -> String {
            Language.now == .pt
                ? "O projeto não está no Mac (\(folder)): clone o repo aqui primeiro." : "The project isn't on your Mac (\(folder)). Clone the repo here first."
        }
        public static func notRepo(folder: String, why: String) -> String {
            Language.now == .pt ? "\(folder) não é um repo git: \(why)" : "\(folder) isn't a git repo: \(why)"
        }
        public static func dirtyMac(folder: String) -> String {
            Language.now == .pt
                ? "O repo no Mac tem mudanças sem commit em \(folder): o código que vem do Windows precisa de um checkout limpo."
                : "The repo on your Mac has uncommitted changes in \(folder). The code coming from Windows needs a clean checkout."
        }
        public static func losesMac(branch: String) -> String {
            Language.now == .pt
                ? "O branch \(branch) no Mac tem commits que o do Windows não tem: trazer o código do Windows tiraria esses commits do branch. Junte os dois (ou apague o do Mac) antes de mover."
                : "The branch \(branch) on your Mac has commits that the one on Windows doesn't. Bringing the code from Windows would drop them from the branch. Merge the two (or delete the one on your Mac) before moving."
        }
        public static func losesWindows(branch: String) -> String {
            Language.now == .pt
                ? "O branch \(branch) no Windows tem commits que o do Mac não tem: levar o código do Mac tiraria esses commits do branch. Junte os dois antes de mandar."
                : "The branch \(branch) on Windows has commits that the one on your Mac doesn't. Sending your Mac's code would drop them from the branch. Merge the two before moving."
        }
        public static var dirtyOnArrival: String {
            Language.now == .pt
                ? "a pasta do projeto no Mac ganhou mudanças sem commit no meio da ida, e a Bridge não mexeu nelas"
                : "the project folder on your Mac got uncommitted changes during the move, and Bridge left them alone"
        }
        public static var theTalk: String { Language.now == .pt ? "a conversa" : "the conversation" }
        public static var theKey: String { Language.now == .pt ? "a chave" : "the key" }
        public static var theCursor: String { Language.now == .pt ? "o cursor" : "the cursor" }
        public static var macClosing: String { Language.now == .pt ? "A Bridge do Mac está fechando." : "Bridge on your Mac is closing." }
        public static var macBusy: String {
            Language.now == .pt
                ? "O Mac já está desligando, religando ou atravessando alguém. Tente de novo daqui a pouco."
                : "Your Mac is already pausing, resuming or moving agents. Try again in a moment."
        }
        public static var endUnknown: String {
            Language.now == .pt ? "A travessia parou sem dizer como terminou." : "The move stopped without saying how it ended."
        }
        public static var backEndUnknown: String {
            Language.now == .pt ? "A volta parou sem dizer como terminou." : "The move back stopped without saying how it ended."
        }
        public static func ofSession(session: String, why: String) -> String {
            Language.now == .pt ? "Travessia \(session): \(why)" : "Move \(session): \(why)"
        }
        public static var commitsOnlyWindows: String {
            Language.now == .pt ? "o branch no Windows tem commits que o do Mac não tem" : "the branch on Windows has commits that the one on your Mac doesn't"
        }
        public static var otherStarted: String {
            Language.now == .pt
                ? "Outra coisa começou enquanto o Touch ID esperava. Ninguém saiu do Windows."
                : "Something else started while Touch ID was waiting. No agent left Windows."
        }
        public static var windowsNotBack: String { Language.now == .pt ? "o Windows não voltou ao trabalho" : "Windows didn't resume" }
        public static var workOnTop: String {
            Language.now == .pt ? "já há trabalho por cima dele, ou ele está em outro branch" : "there is already work on top of it, or it is on another branch"
        }
        public static var pushed: String { Language.now == .pt ? "ele já foi enviado pro remoto" : "it was already pushed to the remote" }
        public static func commitStayed(computer: String, commit: String, why: String) -> String {
            Language.now == .pt
                ? "O commit que a travessia fez no \(computer) (\(commit)) ficou lá, porque \(why). O trabalho está todo dentro dele."
                : "The commit the move made on \(computer) (\(commit)) stayed there, because \(why). All the work is in it."
        }
        public static func commitUnseen(computer: String, why: String) -> String {
            Language.now == .pt
                ? "não consegui ver se ficou um commit da travessia no \(computer): \(why)"
                : "Bridge couldn't see if a commit from the move was left on \(computer): \(why)"
        }
        public static func resultsLeft(count: Int, folder: String, computer: String) -> String {
            if count == 1 {
                Language.now == .pt
                    ? "\(count) arquivo guardado da conversa ficou em \(folder), no \(computer): mudou depois da cópia, ou é um atalho ou tem um nome ou caminho que o Windows não aceita."
                    : "\(count) saved file of the conversation stayed in \(folder), on \(computer): it changed after the copy, or it is a shortcut or has a name or path Windows doesn't accept."
            } else {
                Language.now == .pt
                    ? "\(count) arquivos guardados da conversa ficaram em \(folder), no \(computer): mudaram depois da cópia, ou são atalhos ou têm um nome ou caminho que o Windows não aceita."
                    : "\(count) saved files of the conversation stayed in \(folder), on \(computer): they changed after the copy, or they are shortcuts or have names or paths Windows doesn't accept."
            }
        }
    }
}

extension Words {
    public enum SideFiles {
        public static func unread(path: String) -> String { Language.now == .pt ? "não consegui ler \(path)" : "Bridge couldn't read \(path)" }
        public static func notMade(path: String) -> String { Language.now == .pt ? "não consegui criar \(path)" : "Bridge couldn't create \(path)" }
        public static var badPath: String { Language.now == .pt ? "a lista dos resultados tem um caminho inválido" : "the list of results has an invalid path" }
        public static func notWritten(path: String, why: String) -> String {
            Language.now == .pt ? "não consegui gravar \(path): \(why)" : "Bridge couldn't write \(path): \(why)"
        }
        public static func changed(path: String) -> String {
            Language.now == .pt ? "\(path) chegou diferente do que saiu" : "\(path) arrived different from how it left"
        }
        public static func notFolder(path: String) -> String {
            Language.now == .pt ? "\(path) é um atalho ou um arquivo, e não uma pasta" : "\(path) is a shortcut or a file, not a folder"
        }
        public static func notErased(path: String) -> String { Language.now == .pt ? "não consegui apagar \(path)" : "Bridge couldn't delete \(path)" }
        public static var oddAnswer: String {
            Language.now == .pt ? "O Windows respondeu num formato que não conheço." : "Windows answered in a format Bridge can't read."
        }
        public static var badWindowsPath: String { Language.now == .pt ? "caminho inválido pro Windows" : "invalid path for Windows" }
        public static var notBuilt: String {
            Language.now == .pt ? "não consegui montar o pedido pro Windows" : "Bridge couldn't build the request for Windows"
        }
        public static var linkInTheWay: String {
            Language.now == .pt
                ? "Há um atalho no lugar de uma pasta dos resultados no Windows." : "There is a shortcut where a results folder should be on Windows."
        }
    }
}

extension Words {
    public enum Bringing {
        public static var confirm: String { Language.now == .pt ? "Confirme com o Touch ID" : "Confirm with Touch ID" }
        public static var footnote: String {
            Language.now == .pt
                ? "Uma confirmação vale pra todos. Se cancelar, ninguém sai do Windows."
                : "One confirmation covers them all. If you cancel, no agent leaves Windows."
        }
        public static var trust: String {
            Language.now == .pt
                ? "Você também aprova: confiar na pasta padrão do Mac, daqui em diante."
                : "You also approve trusting the default folder on your Mac from now on."
        }
        public static var notTrusted: String {
            Language.now == .pt
                ? "O Claude não aceitou confiar na pasta padrão do Mac, pra onde ele iria."
                : "Claude Code didn't accept trusting the default folder on your Mac, where it was going."
        }
        public static var folderChanged: String {
            Language.now == .pt
                ? "A pasta dele no Mac mudou depois que você aprovou. Tente de novo." : "Its folder on your Mac changed after you approved. Try again."
        }
        public static var canceled: String { Language.now == .pt ? "Cancelado. Ninguém saiu do Windows." : "Canceled. No agent left Windows." }
        public static var notConfirmed: String {
            Language.now == .pt ? "O Touch ID não confirmou. Ninguém saiu do Windows." : "Touch ID didn't confirm. No agent left Windows."
        }
        public static var noLock: String {
            Language.now == .pt
                ? "Este Mac não tem como confirmar quem está aqui (nem Touch ID, nem senha). Ninguém saiu do Windows."
                : "This Mac can't confirm who is here (no Touch ID and no password). No agent left Windows."
        }
        public static func reason(count: Int) -> String {
            if count == 1 {
                Language.now == .pt ? "trazer \(count) agente do Windows pro Mac" : "move \(count) agent from Windows to your Mac"
            } else {
                Language.now == .pt ? "trazer \(count) agentes do Windows pro Mac" : "move \(count) agents from Windows to your Mac"
            }
        }
        public static var andTrust: String { Language.now == .pt ? " e confiar na pasta padrão do Mac" : " and trust the default folder on your Mac" }
        public static func lead(count: Int) -> String {
            if count == 1 {
                Language.now == .pt ? "Vem \(count) agente do Windows:" : "\(count) agent is coming from Windows:"
            } else {
                Language.now == .pt ? "Vêm \(count) agentes do Windows:" : "\(count) agents are coming from Windows:"
            }
        }
    }
}

extension Words {
    public enum StuckMove {
        public static func still(why: String) -> String { Language.now == .pt ? "A travessia continua presa: \(why)" : "The move is still stuck: \(why)" }
        public static func doneKept(folder: String) -> String {
            Language.now == .pt
                ? "Pronto: ele está rodando no Windows com a conversa de lá. A do Mac, que também tinha mudado, ficou guardada em \(folder)."
                : "Done. It is running on Windows with the conversation from there. Your Mac's copy, which had also changed, was kept in \(folder)."
        }
        public static var done: String {
            Language.now == .pt
                ? "Pronto: ele está rodando no Windows, com a conversa mais nova." : "Done. It is running on Windows with the newer conversation."
        }
        public static func title(agent: String) -> String { Language.now == .pt ? "A travessia do \(agent) ficou no meio" : "\(agent)'s move stopped halfway" }
        public static func lastStep(step: String) -> String {
            Language.now == .pt ? "O último passo feito foi \"\(step)\"." : "The last finished step was “\(step)”."
        }
        public static var noStep: String { Language.now == .pt ? "Nenhum passo tinha sido feito." : "No step had been finished." }
        public static func partlyUndone(last: String) -> String {
            Language.now == .pt ? "\(last) A Bridge já desfez parte dela." : "\(last) Bridge already undid part of it."
        }
        public static func leaveNote(folder: String) -> String {
            Language.now == .pt
                ? "\"Devolver ao Windows\" desfaz a travessia: para o que sobrou dele no Mac, leva de volta a conversa (a mais nova das duas), põe o código como estava e religa ele no Windows. Se ele já roda lá, continua rodando. Se a conversa mudou nos dois lados, fica a do Windows e a do Mac é guardada em \(folder); se o código do Windows andou depois da travessia, o trabalho novo fica e o commit da travessia fica no histórico."
                : "“Move back to Windows” undoes the move: it stops what is left of the agent on your Mac, takes back the newer of the two conversations, puts the code back as it was and resumes the agent on Windows. If it is already running there, it keeps running. If the conversation changed on both sides, the one on Windows stays and your Mac's is kept in \(folder). If the code on Windows moved on after the move, the new work stays and the move's commit stays in the history."
        }
        public static func unreadable(count: Int) -> String {
            if count == 1 {
                Language.now == .pt
                    ? "Não consigo ler uma mudança guardada neste Mac, e não mexi nela. Se voltou a uma versão antiga da Bridge, atualize-a."
                    : "Bridge can't read a move saved on this Mac, and left it alone. If you went back to an older Bridge, update it."
            } else {
                Language.now == .pt
                    ? "Não consigo ler \(count) mudanças guardadas neste Mac, e não mexi nelas. Se voltou a uma versão antiga da Bridge, atualize-a."
                    : "Bridge can't read \(count) moves saved on this Mac, and left them alone. If you went back to an older Bridge, update it."
            }
        }
    }
}

extension Words {
    public enum Projects {
        public static var nameTaken: String {
            Language.now == .pt
                ? "Já existe um projeto com esse nome. Dê outro nome a este." : "There is already a project with that name. Give this one another name."
        }
        public static var nameBad: String {
            Language.now == .pt ? "Escreva um nome curto para o projeto, numa linha só." : "Type a short name for the project, on a single line."
        }
        public static var unread: String {
            Language.now == .pt
                ? "Não consegui ler a lista das pastas dos projetos, e por isso não mexi nela."
                : "Bridge couldn't read the list of project folders, so it didn't change it."
        }
        public static func notKept(why: String) -> String { Language.now == .pt ? "Não consegui gravar: \(why)" : "Bridge couldn't save it: \(why)" }
    }
}

extension Words {
    public enum ToAgent {
        public static var stayedWindows: String {
            Language.now == .pt
                ? "A Bridge desfez a ida pro Mac: você continua no Windows, na mesma pasta. Continue de onde parou."
                : "Bridge undid the move to the Mac: you are still on Windows, in the same folder. Pick up where you left off."
        }
        public static func cameTalk(folder: String) -> String {
            Language.now == .pt
                ? "A Bridge te trouxe do Windows pro Mac. Tua pasta agora é \(folder). Só a conversa veio: os arquivos ficaram no Windows e não estão aqui. Continue de onde parou, e se precisar de um arquivo de lá, avise."
                : "Bridge moved you from Windows to the Mac. Your folder is now \(folder). Only the conversation came: the files stayed on Windows and aren't here. Pick up where you left off, and say so if you need a file from there."
        }
        public static func cameTalkFrom(folder: String, from: String) -> String {
            Language.now == .pt
                ? "A Bridge te trouxe do Windows pro Mac. Tua pasta agora é \(folder). Só a conversa veio: os arquivos ficaram no Windows, em \(from), e não estão aqui. Continue de onde parou, e se precisar de um arquivo de lá, avise."
                : "Bridge moved you from Windows to the Mac. Your folder is now \(folder). Only the conversation came: the files stayed on Windows, in \(from), and aren't here. Pick up where you left off, and say so if you need a file from there."
        }
        public static func came(folder: String, from: String) -> String {
            Language.now == .pt
                ? "A Bridge te trouxe do Windows pro Mac. Tua pasta agora é \(folder) (no Windows era \(from)). O código chegou como estava, com as mudanças ainda sem commit. Continue de onde parou; caminhos do Windows nas mensagens antigas agora ficam nesta pasta."
                : "Bridge moved you from Windows to the Mac. Your folder is now \(folder) (on Windows it was \(from)). The code arrived as it was, with the changes still uncommitted. Pick up where you left off. Windows paths in older messages are now in this folder."
        }
        public static func backTalk(folder: String, from: String) -> String {
            Language.now == .pt
                ? "A Bridge te levou de volta do Mac pro Windows. Tua pasta agora é \(folder). Só a conversa voltou: os arquivos feitos no Mac ficaram lá, em \(from), e os daqui estão como você deixou. Continue de onde parou, e se precisar de um arquivo de lá, avise."
                : "Bridge moved you back from the Mac to Windows. Your folder is now \(folder). Only the conversation came back: the files made on the Mac stayed there, in \(from), and the ones here are as you left them. Pick up where you left off, and say so if you need a file from there."
        }
        public static func back(folder: String, from: String) -> String {
            Language.now == .pt
                ? "A Bridge te levou de volta do Mac pro Windows. Tua pasta agora é \(folder) (no Mac era \(from)). O código chegou como estava, com as mudanças ainda sem commit. Continue de onde parou; caminhos do Mac nas mensagens recentes agora ficam nesta pasta."
                : "Bridge moved you back from the Mac to Windows. Your folder is now \(folder) (on the Mac it was \(from)). The code arrived as it was, with the changes still uncommitted. Pick up where you left off. Mac paths in recent messages are now in this folder."
        }
        public static func stayedMac(folder: String) -> String {
            Language.now == .pt
                ? "A Bridge tentou te levar de volta pro Windows, mas não deu e desfez tudo: você continua no Mac, em \(folder), com o código como estava. Continue de onde parou."
                : "Bridge tried to move you back to Windows, but it didn't work and everything was undone: you are still on the Mac, in \(folder), with the code as it was. Pick up where you left off."
        }
    }
}

extension Words {
    public enum ProjectFolder {
        public static func stayed(place: String, agent: String) -> String {
            Language.now == .pt
                ? "A pasta do projeto no \(place) mudou durante a travessia, e a Bridge não apagou nada lá: as mudanças do \(agent) e as novas continuam na pasta, sem commit. Antes de mudar ele de computador outra vez, guarde ou descarte o que está lá."
                : "The project folder on \(place) changed during the move, and Bridge deleted nothing there: \(agent)'s changes and the new ones are still in the folder, not committed. Before you move this agent again, save or discard what is there."
        }
        public static func committed(place: String, commit: String) -> String {
            Language.now == .pt
                ? "Entrou um commit na pasta do projeto no \(place) durante a travessia. A Bridge não apagou nada: ele continua lá, por cima do commit dela (\(commit))."
                : "A commit was added to the project folder on \(place) during the move. Bridge deleted nothing: it is still there, on top of Bridge's own commit (\(commit))."
        }
        public static func kept(place: String, commit: String) -> String {
            Language.now == .pt
                ? "A pasta do projeto no \(place) mudou durante a travessia. Antes de desfazer, a Bridge guardou tudo o que estava nela: pra ver, rode `git show \(commit)` nessa pasta."
                : "The project folder on \(place) changed during the move. Before undoing, Bridge saved everything in it: to see it, run `git show \(commit)` in that folder."
        }
        public static var oddGit: String { Language.now == .pt ? "saída inesperada do git" : "unexpected output from git" }
    }
}
