extension Words {
    public enum LanguageCard {
        public static var title: String { Language.now == .pt ? "Língua" : "Language" }
        public static var system: String { Language.now == .pt ? "Sistema" : "System" }
        public static var portuguese: String { Language.now == .pt ? "Português" : "Português" }
        public static var english: String { Language.now == .pt ? "English" : "English" }
        public static var notSaved: String { Language.now == .pt ? "Não consegui guardar a língua." : "Bridge couldn't save the language." }
    }
}

extension Words {
    public enum Opens {
        public static var noAnswer: String {
            Language.now == .pt
                ? "A Bridge que já está aberta não respondeu, por isso esta não abriu. Espere um pouco e abra de novo. Se continuar assim, reinicie o Windows."
                : "The Bridge that is already open didn't answer, so this one didn't open. Wait a moment and open it again. If it keeps happening, restart Windows."
        }
        public static var stillClosing: String {
            Language.now == .pt
                ? "A Bridge que você fechou ainda não terminou de sair, por isso esta não abriu. Espere um pouco e abra de novo. Se continuar assim, reinicie o Windows."
                : "The Bridge you closed hasn't finished quitting, so this one didn't open. Wait a moment and open it again. If it keeps happening, restart Windows."
        }
        public static var noScreen: String {
            Language.now == .pt
                ? "A Bridge não conseguiu abrir a tela. Use o Sair do ícone da Bridge na bandeja e abra a Bridge de novo."
                : "Bridge couldn't open its screen. Use Quit on the Bridge icon in the tray, then open Bridge again."
        }
    }
}

extension Words {
    public enum HereNow {
        public static func youAreOn(computer: String) -> String { Language.now == .pt ? "Você está no \(computer)." : "You're on \(computer)." }
        public static var unknown: String {
            Language.now == .pt
                ? "A Bridge não conseguiu saber em que computador está. Feche e abra de novo."
                : "Bridge couldn't tell which computer it's on. Close it and open it again."
        }
        public static func version(version: String) -> String { Language.now == .pt ? "Versão \(version)" : "Version \(version)" }
        public static func versionOf(day: String, version: String) -> String {
            Language.now == .pt ? "Versão de \(day) (\(version))" : "Version from \(day) (\(version))"
        }
    }
}

extension Words {
    public enum InSight {
        public static var cut: String {
            Language.now == .pt
                ? "Os seus outros computadores não veem este. Confira a conta no Perfil."
                : "Your other computers can't see this one. Check your account in Profile."
        }
        public static var noOne: String {
            Language.now == .pt ? "Nenhum dos seus outros computadores está vendo este agora." : "None of your other computers can see this one right now."
        }
        public static func byOne(name: String) -> String { Language.now == .pt ? "À vista de “\(name)”" : "Visible to “\(name)”" }
        public static func bySeveral(seeing: String) -> String { Language.now == .pt ? "À vista de \(seeing) computadores" : "Visible to \(seeing) computers" }
    }
}

extension Words {
    public enum MacReady {
        public static var onBattery: String {
            Language.now == .pt ? "O Mac está na bateria. Ligue na tomada pra trazer agentes." : "Your Mac is on battery. Plug it in to move agents here."
        }
        public static var lidSleeps: String {
            Language.now == .pt
                ? "Sem monitor externo, fechar a tampa faz o Mac dormir, e os agentes param até abrir de novo."
                : "Without an external display, closing the lid puts your Mac to sleep, and the agents stop until you open it again."
        }
    }
}

extension Words {
    public enum DoingElsewhere {
        public static var waits: String {
            Language.now == .pt ? "Um pedido no Windows espera a sua resposta." : "A request on Windows is waiting for your answer."
        }
        public static var going: String { Language.now == .pt ? "Um pedido no Windows ainda está em andamento." : "A request on Windows is still running." }
        public static var over: String {
            Language.now == .pt ? "Um pedido no Windows terminou. Veja o resultado." : "A request on Windows has finished. See the result."
        }
        public static var draft: String {
            Language.now == .pt ? "Você começou uma mensagem para um agente do Windows." : "You started a message to an agent on Windows."
        }
    }
}

extension Words {
    public enum KeyRegistered {
        public static func reason(code: String) -> String {
            Language.now == .pt ? "registrar a chave do Windows Hello com o código \(code)" : "register the Windows Hello key with the code \(code)"
        }
        public static var notConfirmed: String {
            Language.now == .pt ? "O Mac não confirmou que é você. A chave não foi registrada." : "The Mac didn't confirm it's you. The key wasn't registered."
        }
        public static var canceled: String {
            Language.now == .pt ? "A confirmação foi cancelada. A chave não foi registrada." : "The confirmation was canceled. The key wasn't registered."
        }
        public static var noLock: String {
            Language.now == .pt
                ? "Este Mac não tem senha nem Touch ID para confirmar que é você. A chave não foi registrada."
                : "This Mac has no password and no Touch ID to confirm it's you. The key wasn't registered."
        }
        public static func added(key: String) -> String { Language.now == .pt ? "Chave \"\(key)\" registrada." : "Key “\(key)” registered." }
        public static var expired: String {
            Language.now == .pt
                ? "O pedido venceu. Peça o registro de novo na Bridge do Windows." : "The request expired. Ask to register again in Bridge on Windows."
        }
        public static func notRemoved(why: String) -> String {
            Language.now == .pt ? "Não consegui tirar a chave (\(why))." : "Bridge couldn't remove the key (\(why))."
        }
    }
}

extension Words {
    public enum WindowsFiles {
        public static func invalidPath(path: String) -> String {
            Language.now == .pt ? "Caminho inválido pro Windows: \(path)" : "Not a valid path on Windows: \(path)"
        }
        public static var noAnswer: String { Language.now == .pt ? "O Windows não respondeu." : "Windows didn't answer." }
        public static var tooLong: String { Language.now == .pt ? "O Windows demorou demais." : "Windows took too long." }
        public static func exists(path: String) -> String { Language.now == .pt ? "Já existe: \(path)" : "Already exists: \(path)" }
        public static func missing(path: String) -> String { Language.now == .pt ? "Não achei: \(path)" : "Not found: \(path)" }
        public static func changed(path: String) -> String {
            Language.now == .pt
                ? "\(path) chegou diferente do que saiu (o hash não confere)." : "\(path) arrived different from what was sent (the hash doesn't match)."
        }
        public static var unknownAnswer: String {
            Language.now == .pt ? "O Windows respondeu num formato que não conheço." : "Windows answered in a format Bridge doesn't know."
        }
        public static func invalidMacPath(path: String) -> String {
            Language.now == .pt ? "Caminho do Mac inválido: \(path)" : "Not a valid path on your Mac: \(path)"
        }
        public static func notCreated(path: String, why: String) -> String {
            Language.now == .pt ? "Não consegui criar \(path) no Mac: \(why)" : "Bridge couldn't create \(path) on your Mac: \(why)"
        }
        public static func notWritten(path: String, why: String) -> String {
            Language.now == .pt ? "Não consegui gravar \(path) no Mac: \(why)" : "Bridge couldn't save \(path) on your Mac: \(why)"
        }
        public static func notErased(path: String) -> String {
            Language.now == .pt ? "Não consegui apagar \(path) no Windows." : "Bridge couldn't delete \(path) on Windows."
        }
        public static func exited(code: String) -> String { Language.now == .pt ? "O Windows saiu com erro \(code)" : "Windows exited with error \(code)" }
        public static var homeClosed: String {
            Language.now == .pt ? "A Bridge não usa o acesso de casa ao Windows." : "Bridge isn't using the SSH link to Windows."
        }
    }
}
