public enum SettingsTexts {
    public static let subtitle = "Como a Bridge trabalha, e o que nunca sai deste Mac"

    public static let sessions =
        "A Bridge responde sim por você quando o Claude Code pergunta se confia numa pasta nova ou mostra o aviso do ⚡."

    public static let ponte =
        "Liga de verdade o \"Trazer pra cá\" e o \"Mandar pro Windows\". \"Só liberar o Windows\" e \"Desligar tudo\" funcionam dos dois jeitos."

    public static let ponteDemo = "Na demonstração a Ponte funciona sempre, com um motor falso: nada sai de nenhum computador."

    public static let opensWithMac =
        "Quando você entra na sua conta do Mac, a Bridge abre sozinha, e os seus outros computadores voltam a ver este. Com a tampa fechada, o Mac dorme e ninguém o alcança."
    public static let opensWithMacWaits = "Falta o seu sim: ligue a Bridge em Ajustes do Sistema, Geral, Itens de Início."
    public static let opensWithMacFailed = "O macOS não deixou mudar isto agora. Tente de novo."

    public static let leavesOthers = "Ao sair da Bridge, este computador deixa de responder aos outros."

    public static let stayHere = "Os agentes dessas pastas, e das pastas dentro delas, não vão pra outro computador: nem os arquivos nem a conversa."

    public static let stayHereEmpty = "Nenhuma pasta marcada. Os agentes de qualquer pasta podem ir pro Windows."

    public static let defaultFolder =
        "Onde um agente abre neste Mac quando ninguém escolhe outra pasta. A Bridge cria a pasta na primeira vez."

    public static let defaultFolderTrust =
        "Confiar libera, daqui em diante, as permissões e os comandos que a própria pasta traz (.claude e .mcp.json). Só confie em pasta sua."

    public static let defaultFolderAsksLater = "A pasta mudou. A confiança vai ser pedida quando o primeiro agente abrir nela."

    public static let projectFolders = "Onde fica, neste Mac, cada projeto dos outros computadores. Sem pasta aqui, o agente desse projeto não vem."

    public static let projectFoldersEmpty = "Nenhuma pasta ainda. Os projetos do Windows de casa aparecem aqui sozinhos, quando há agentes rodando lá."

    public static let projectForgetStays = "A pasta e os arquivos continuam no computador."

    public static let projectSameName = "Use o mesmo nome que o projeto tem no outro computador."

    public static let connection = "Como a Bridge chega no Windows."

    public static let elo = "A Bridge do Windows vê este Mac e pede coisas pela conexão que o Mac abre. O que muda algo aqui pede o Windows Hello."

    public static let eloKeysEmpty = "Nenhuma chave do Windows Hello registrada: a Bridge do Windows só lê. Ela pede o registro, e você aceita aqui."

    public static let eloPairTitle = "A Bridge do Windows quer controlar este Mac"

    public static let eloPair =
        "Com essa chave, o Windows pode abrir e parar agentes, desligar tudo e mover agentes deste Mac, sempre com o Windows Hello."

    public static let eloPairCheck = "Confira se o Windows mostra o mesmo código. Se não for igual, recuse."

    public static let eloPairClash =
        "Chegaram dois pedidos de registro ao mesmo tempo. Nenhum foi aceito: peça de novo na Bridge do Windows."

    public static let terminal =
        "Os agentes em segundo plano também aparecem no `claude agents`, e uma conversa parada volta com `claude --resume`."

    public static let log = "O que a Bridge fez, comando a comando: cada passo da Ponte, os erros e por que ela fechou."

    public static let all = [
        subtitle, sessions, ponte, ponteDemo, leavesOthers, stayHere, stayHereEmpty, defaultFolder, defaultFolderTrust, defaultFolderAsksLater,
        projectFolders, projectFoldersEmpty, connection, elo, eloKeysEmpty,
        eloPairTitle, eloPair, eloPairCheck, eloPairClash, terminal, log,
    ]
}
