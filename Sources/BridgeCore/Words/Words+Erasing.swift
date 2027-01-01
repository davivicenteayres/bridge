extension Words {
    public enum EraseAsk {
        public static var title: String { Language.now == .pt ? "Apagar os dados da Bridge neste computador" : "Erase Bridge's data on this computer" }
        public static var about: String {
            Language.now == .pt
                ? "Para vender, dar ou começar de novo. O que é seu fica: os agentes, as conversas e o código."
                : "For selling it, giving it away or starting over. What's yours stays: agents, conversations and code."
        }
        public static var button: String { Language.now == .pt ? "Apagar…" : "Erase…" }
        public static var question: String { Language.now == .pt ? "Apagar os dados da Bridge neste computador?" : "Erase Bridge's data on this computer?" }
        public static var goesTitle: String { Language.now == .pt ? "O que sai" : "What goes" }
        public static var goesLinks: String {
            Language.now == .pt
                ? "As ligações com os seus outros computadores. Este sai da sua conta."
                : "The links with your other computers. This one is signed out of your account."
        }
        public static var goesSettings: String {
            Language.now == .pt ? "As chaves, os presets, os ajustes, o histórico e o log." : "Keys, presets, settings, history and the log."
        }
        public static var goesOpens: String { Language.now == .pt ? "Abrir a Bridge com o computador." : "Opening Bridge when the computer starts." }
        public static var staysTitle: String { Language.now == .pt ? "O que fica" : "What stays" }
        public static var staysAgents: String {
            Language.now == .pt ? "Os agentes abertos, as conversas e o código." : "Running agents, conversations and code."
        }
        public static var staysProgram: String { Language.now == .pt ? "O programa. Ele fecha no fim." : "The app. It closes at the end." }
        public static var warning: String { Language.now == .pt ? "Não dá para desfazer." : "This can't be undone." }
        public static var confirm: String { Language.now == .pt ? "Apagar" : "Erase" }
        public static var busy: String { Language.now == .pt ? "Apagando…" : "Erasing…" }
    }
}

extension Words {
    public enum EraseTold {
        public static var notOpened: String {
            Language.now == .pt
                ? "Não consegui abrir o programa que apaga os dados. Nada foi apagado."
                : "Bridge couldn't open the program that erases the data. Nothing was erased."
        }
        public static var notSure: String {
            Language.now == .pt
                ? "Não sei se os dados foram todos apagados. Feche a Bridge, abra de novo e confira."
                : "Bridge can't tell whether all the data was erased. Quit Bridge, open it again and check."
        }
        public static var stillOpens: String {
            Language.now == .pt
                ? "O Mac ainda abre a Bridge sozinho. Tire-a em Ajustes do Sistema, Geral, Itens de Início."
                : "Your Mac still opens Bridge by itself. Remove it in System Settings, General, Login Items."
        }
        public static var closes: String { Language.now == .pt ? "A Bridge fecha agora." : "Bridge closes now." }
    }
}

extension Words {
    public enum EraseDone {
        public static var hadNone: String { Language.now == .pt ? "A Bridge não tinha dados neste computador." : "Bridge had no data on this computer." }
        public static var erased: String {
            Language.now == .pt ? "Os dados da Bridge foram apagados deste computador." : "Bridge's data was erased from this computer."
        }
        public static var stillInTheAccount: String {
            Language.now == .pt
                ? "O servidor não respondeu: este computador ainda aparece na conta. Tire-o dela em outro computador seu."
                : "The server didn't answer: this computer still shows in your account. Remove it from another computer of yours."
        }
        public static var othersShowIt: String {
            Language.now == .pt
                ? "Nos seus outros computadores ele ainda aparece, sem ligação, até você escolher Esquecer."
                : "Your other computers still show it, not linked, until you choose Forget."
        }
        public static var keyLeft: String {
            Language.now == .pt
                ? "Uma chave deste computador não saiu. A Bridge tenta de novo quando for aberta."
                : "One of this computer's keys wasn't deleted. Bridge tries again the next time it opens."
        }
        public static func logLeft(place: String) -> String { Language.now == .pt ? "O log ficou em \(place)." : "The log is still in \(place)." }
    }
}

extension Words {
    public enum EraseNot {
        public static var nothing: String { Language.now == .pt ? "Nada foi apagado." : "Nothing was erased." }
        public static var administrator: String {
            Language.now == .pt
                ? "A Bridge não apaga os dados como administrador. Nada foi apagado." : "Bridge doesn't erase its data as administrator. Nothing was erased."
        }
        public static func shortcut(place: String) -> String {
            Language.now == .pt
                ? "A pasta de dados da Bridge é um atalho para \(place), e eu não apago o que está em outro lugar."
                : "Bridge's data folder is a shortcut to \(place), and Bridge doesn't erase what's somewhere else."
        }
        public static var openTerminal: String {
            Language.now == .pt
                ? "A Bridge ainda está aberta em outro terminal. Feche-a e tente de novo." : "Bridge is still open in another terminal. Close it and try again."
        }
        public static var openHere: String {
            Language.now == .pt
                ? "A Bridge ainda está aberta neste computador, ou outro programa usa os arquivos dela. Feche-os e tente de novo."
                : "Bridge is still open on this computer, or another program is using its files. Close them and try again."
        }
        public static var updating: String {
            Language.now == .pt
                ? "Uma atualização da Bridge ficou pela metade. Rode antes: bridge-host install"
                : "A Bridge update was left unfinished. First run: bridge-host install"
        }
        public static var disk: String {
            Language.now == .pt ? "O disco não deixou mexer nos dados da Bridge. Tente de novo." : "The disk didn't let Bridge change its data. Try again."
        }
        public static var halfway: String {
            Language.now == .pt
                ? "Comecei a apagar os dados da Bridge e não acabei. Tente de novo, ou abra a Bridge: ela acaba sozinha."
                : "Bridge started erasing its data and didn't finish. Try again, or open Bridge: it finishes by itself."
        }
        public static var movingTerminal: String {
            Language.now == .pt
                ? "Espere acabar, ou recomece antes: bridge-host start-over" : "Wait for it to finish, or start over first: bridge-host start-over"
        }
        public static var movingHere: String {
            Language.now == .pt
                ? "Espere acabar, ou resolva no cartão do agente, na aba Ponte."
                : "Wait for it to finish, or sort it out on the agent's card, in the Computers tab."
        }
        public static var unreadTerminal: String {
            Language.now == .pt
                ? "Não consigo ler o registro de uma mudança de agente. Ponha-o de lado antes: bridge-host install --set-aside"
                : "Bridge can't read the record of an agent's move. Set it aside first: bridge-host install --set-aside"
        }
        public static var unreadHere: String {
            Language.now == .pt
                ? "Não consigo ler o registro de uma mudança de agente. Ponha-o de lado na aba Ponte e tente de novo."
                : "Bridge can't read the record of an agent's move. Set it aside in the Computers tab and try again."
        }
        public static func fromWindows(place: String) -> String {
            Language.now == .pt
                ? "Há agentes que vieram do Windows e não voltaram. Devolva-os, ou tire os arquivos deles daqui: \(place)"
                : "Some agents came from Windows and haven't gone back. Send them back, or move their files out of here: \(place)"
        }
        public static func parked(place: String) -> String {
            Language.now == .pt
                ? "Há agentes parados à espera de voltar. Traga-os de volta, ou tire a lista deles daqui: \(place)"
                : "Some agents are paused, waiting to come back. Bring them back, or move their list out of here: \(place)"
        }
        public static func work(place: String) -> String {
            Language.now == .pt
                ? "Há trabalho seu guardado aqui. Mude a pasta de lugar, ou apague-a, e tente de novo: \(place)"
                : "Some of your work is kept here. Move the folder somewhere else, or delete it, and try again: \(place)"
        }
    }
}

extension Words {
    public enum EraseLeaves {
        public static var kept: String { Language.now == .pt ? "Os dados da Bridge ficaram neste computador." : "Bridge's data is still on this computer." }
        public static var administrator: String {
            Language.now == .pt
                ? "Os dados da Bridge ficaram neste computador: ela não os apaga como administrador."
                : "Bridge's data is still on this computer: Bridge doesn't erase it as administrator."
        }
        public static var shortcut: String {
            Language.now == .pt
                ? "Os dados da Bridge ficaram neste computador, porque a pasta deles é um atalho para outro lugar:"
                : "Bridge's data is still on this computer, because its folder is a shortcut to somewhere else:"
        }
        public static var open: String {
            Language.now == .pt
                ? "Os dados da Bridge ficaram neste computador, porque a Bridge ou outro programa ainda usa os arquivos dela."
                : "Bridge's data is still on this computer, because Bridge or another program is using its files."
        }
        public static var updating: String {
            Language.now == .pt
                ? "Os dados da Bridge ficaram neste computador, porque uma atualização ficou pela metade."
                : "Bridge's data is still on this computer, because an update was left unfinished."
        }
        public static var disk: String {
            Language.now == .pt
                ? "Os dados da Bridge ficaram neste computador, porque o disco não deixou mexer neles."
                : "Bridge's data is still on this computer, because the disk didn't let Bridge change it."
        }
        public static var workInOne: String {
            Language.now == .pt
                ? "Os dados da Bridge ficaram neste computador, porque há trabalho seu guardado aqui:"
                : "Bridge's data is still on this computer, because some of your work is kept here:"
        }
        public static var workInMany: String {
            Language.now == .pt
                ? "Os dados da Bridge ficaram neste computador, porque há trabalho seu guardado nestas pastas:"
                : "Bridge's data is still on this computer, because some of your work is kept in these folders:"
        }
        public static var halfway: String {
            Language.now == .pt ? "Comecei a apagar os dados da Bridge e não acabei." : "Bridge started erasing its data and didn't finish."
        }
        public static var unread: String {
            Language.now == .pt ? "Não consigo ler o registro de uma mudança de agente." : "Bridge can't read the record of an agent's move."
        }
        public static var fromWindows: String {
            Language.now == .pt ? "Há agentes que vieram do Windows e não voltaram." : "Some agents came from Windows and haven't gone back."
        }
        public static var parked: String { Language.now == .pt ? "Há agentes parados à espera de voltar." : "Some agents are paused, waiting to come back." }
        public static var work: String { Language.now == .pt ? "Há trabalho seu guardado aqui:" : "Some of your work is kept here:" }
        public static var later: String {
            Language.now == .pt
                ? "O programa sai agora. Para apagar os dados depois, instale a Bridge de novo e abra os Ajustes."
                : "The app is removed now. To erase the data later, install Bridge again and open Settings."
        }
        public static var laterMovesOne: String {
            Language.now == .pt
                ? "O programa sai agora. Para apagar os dados depois, mude essa pasta de lugar, instale a Bridge de novo e abra os Ajustes."
                : "The app is removed now. To erase the data later, move that folder somewhere else, install Bridge again and open Settings."
        }
        public static var laterMovesMany: String {
            Language.now == .pt
                ? "O programa sai agora. Para apagar os dados depois, mude essas pastas de lugar, instale a Bridge de novo e abra os Ajustes."
                : "The app is removed now. To erase the data later, move those folders somewhere else, install Bridge again and open Settings."
        }
        public static var laterSolves: String {
            Language.now == .pt
                ? "O programa sai agora. Para apagar os dados depois, instale a Bridge de novo, resolva isto e abra os Ajustes."
                : "The app is removed now. To erase the data later, install Bridge again, sort this out and open Settings."
        }
        public static var finishes: String {
            Language.now == .pt
                ? "O programa sai agora. Para acabar, instale a Bridge de novo e abra-a: ela acaba sozinha."
                : "The app is removed now. To finish, install Bridge again and open it: it finishes by itself."
        }
    }
}

extension Words {
    public enum EraseTerminal {
        public static var goes: String {
            Language.now == .pt
                ? "Sai deste computador: as pontes, as chaves, a conta, os ajustes e o serviço da Bridge."
                : "What goes from this computer: links, keys, the account, settings and the Bridge service."
        }
        public static var stays: String {
            Language.now == .pt ? "Fica: os agentes, as conversas, o código e este programa." : "What stays: agents, conversations, code and this program."
        }
        public static var typeYes: String { Language.now == .pt ? "Para apagar, escreva sim:" : "To erase, type yes:" }
    }
}
