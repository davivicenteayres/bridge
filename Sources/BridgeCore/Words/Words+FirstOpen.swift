extension Words {
    public enum FirstPage {
        public static var lineOne: String { Language.now == .pt ? "Todos os seus agentes," : "All your agents," }
        public static var lineTwo: String { Language.now == .pt ? "em todos os seus computadores." : "on all your computers." }
        public static var noLogin: String { Language.now == .pt ? "Entrar ainda não funciona nesta versão." : "Signing in doesn't work in this version yet." }
        public static var failed: String { Language.now == .pt ? "Não deu pra entrar. Tente de novo." : "Bridge couldn't sign you in. Try again." }
        public static var sealed: String { Language.now == .pt ? "Cifrado de ponta a ponta." : "End-to-end encrypted." }
        public static var sealedMore: String {
            Language.now == .pt ? "Nem nós conseguimos ler o que passa entre os seus computadores." : "Not even we can read what passes between your computers."
        }
        public static var how: String { Language.now == .pt ? "Como funciona" : "How it works" }
        public static var howMore: String {
            Language.now == .pt
                ? "Ao juntar dois computadores, eles trocam chaves, e você digita em cada um o número que aparece no outro. Depois disso, só eles abrem o que passa pela ponte."
                : "When you link two computers, they exchange keys, and you type on each one the number shown on the other. From then on, only they can open what passes between them."
        }
        public static var skip: String { Language.now == .pt ? "Pular" : "Skip" }
        public static var welcome: String { Language.now == .pt ? "Boas-vindas à Bridge" : "Welcome to Bridge" }
        public static var linked: String {
            Language.now == .pt ? "Seus computadores estão ligados. Pode começar." : "Your computers are linked. You're ready to start."
        }
        public static var notLinked: String { Language.now == .pt ? "Pode começar." : "You're ready to start." }
        public static var start: String { Language.now == .pt ? "Começar" : "Start" }
        public static var later: String { Language.now == .pt ? "Entrar depois" : "Sign in later" }
        public static var stillTrying: String { Language.now == .pt ? "Sem resposta até agora. Ainda tentando…" : "No response yet. Still trying…" }
        public static func filmTold(locks: String) -> String {
            Language.now == .pt
                ? "No outro computador, abra a Bridge e entre com a mesma conta. Digite em cada um o número que aparece no outro e confirme com \(locks). Depois, o outro computador aparece na aba Ponte, e abrir um agente nele é igual a abrir neste."
                : "On the other computer, open Bridge and sign in with the same account. On each one, type the number shown on the other and confirm with \(locks). Then the other computer appears in the Computers tab, and starting an agent there is just like starting one here."
        }
        public static var macFirst: String {
            Language.now == .pt
                ? "o Touch ID ou a senha no Mac e o Windows Hello no Windows" : "Touch ID or your password on your Mac and Windows Hello on Windows"
        }
        public static var windowsFirst: String {
            Language.now == .pt
                ? "o Windows Hello no Windows e o Touch ID ou a senha no Mac" : "Windows Hello on Windows and Touch ID or your password on your Mac"
        }
    }
}

extension Words {
    public enum FirstFilm {
        public static var title: String { Language.now == .pt ? "Como juntar outro computador" : "How to link another computer" }
        public static var found: String { Language.now == .pt ? "Achou o computador" : "Found the computer" }
        public static var keys: String { Language.now == .pt ? "Trocou as chaves" : "Exchanged keys" }
        public static var numbers: String { Language.now == .pt ? "Conferiu os números" : "Checked the numbers" }
        public static var tunnel: String { Language.now == .pt ? "Abriu o túnel" : "Opened the tunnel" }
        public static var add: String { Language.now == .pt ? "Juntar computador" : "Add computer" }
        public static var answered: String { Language.now == .pt ? "Um computador respondeu." : "A computer answered." }
        public static var waiting: String { Language.now == .pt ? "Esperando o outro computador…" : "Waiting for the other computer…" }
        public static var another: String { Language.now == .pt ? "Há outro computador na sua conta." : "Another computer is in your account." }
        public static var pairAsk: String { Language.now == .pt ? "Quer juntar os dois?" : "Link the two?" }
        public static var pair: String { Language.now == .pt ? "Juntar" : "Link" }
        public static var numberHere: String { Language.now == .pt ? "O número deste computador" : "This computer's number" }
        public static var typeTheirs: String { Language.now == .pt ? "Digite o que aparece no outro computador" : "Type the number shown on the other one" }
        public static var onlySeen: String { Language.now == .pt ? "Digite só um número que você está vendo" : "Only type a number you can see" }
        public static var onYours: String { Language.now == .pt ? "num computador seu." : "on a computer of yours." }
        public static var confirmed: String { Language.now == .pt ? "Confirmado" : "Confirmed" }
        public static var confirm: String { Language.now == .pt ? "Confirme que é você" : "Confirm it's you" }
        public static func linkedTo(name: String) -> String { Language.now == .pt ? "Ligado ao \(name)" : "Linked to \(name)" }
        public static var sealed: String { Language.now == .pt ? "Pela internet, cifrado de ponta a ponta" : "Over the internet, end-to-end encrypted" }
        public static var around: String {
            Language.now == .pt ? "Este computador no centro. Os outros em volta." : "This computer in the center. The others around it."
        }
        public static var addOne: String { Language.now == .pt ? "+ Computador" : "+ Computer" }
        public static var empty: String { Language.now == .pt ? "Nenhum agente aberto." : "No agents running." }
        public static var linkedEmpty: String { Language.now == .pt ? "Ligado. Nenhum agente aberto." : "Linked. No agents running." }
        public static var working: String { Language.now == .pt ? "b1 trabalhando" : "b1 working" }
        public static var newAgent: String { Language.now == .pt ? "+ Agente" : "+ Agent" }
        public static var same: String {
            Language.now == .pt
                ? "Abrir um agente no outro computador é igual a abrir neste." : "Starting an agent on the other computer is just like starting one here."
        }
    }
}

extension Words {
    public enum FirstHub {
        public static var desktop: String { Language.now == .pt ? "Desktop" : "Desktop" }
        public static var laptop: String { Language.now == .pt ? "Notebook" : "Laptop" }
        public static var cloud: String { Language.now == .pt ? "Nuvem" : "Cloud" }
        public static var server: String { Language.now == .pt ? "Servidor" : "Server" }
        public static var otherDesktop: String { Language.now == .pt ? "Outro desktop" : "Another desktop" }
        public static var cloudVm: String { Language.now == .pt ? "VM na nuvem" : "Cloud VM" }
        public static var otherLaptop: String { Language.now == .pt ? "Outro notebook" : "Another laptop" }
        public static var youAreHere: String { Language.now == .pt ? "Você está aqui" : "You are here" }
    }
}
