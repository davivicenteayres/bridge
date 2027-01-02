extension Words {
    public enum ProfilePage {
        public static func lastTime(site: String) -> String {
            Language.now == .pt
                ? "Da última vez você entrou com \(site), e o servidor já não o aceita. Entrar de outra forma abre outra conta."
                : "Last time you signed in with \(site), and the server no longer accepts it. Signing in another way opens a different account."
        }
        public static var thisMac: String { Language.now == .pt ? "Este Mac" : "This Mac" }
        public static var thisWindows: String { Language.now == .pt ? "Este Windows" : "This Windows computer" }
        public static var another: String { Language.now == .pt ? "Outro computador" : "Another computer" }
        public static var saysMac: String { Language.now == .pt ? "Diz ser um Mac." : "Says it is a Mac." }
        public static var saysWindows: String { Language.now == .pt ? "Diz ser um Windows." : "Says it is a Windows computer." }
        public static var saysLinux: String { Language.now == .pt ? "Diz ser um Linux." : "Says it is a Linux computer." }
        public static func byCodeToday(clock: String) -> String {
            Language.now == .pt ? "entrou por código, no terminal, hoje, \(clock)" : "joined with a code, in the terminal, today, \(clock)"
        }
        public static func byCodeOn(day: String) -> String {
            Language.now == .pt ? "entrou por código, no terminal, em \(day)" : "joined with a code, in the terminal, on \(day)"
        }
        public static var youAreHere: String { Language.now == .pt ? "você está aqui" : "you are here" }
        public static var forgotten: String { Language.now == .pt ? "esquecido" : "forgotten" }
        public static var linked: String { Language.now == .pt ? "com ponte" : "linked" }
        public static var linkedToYours: String { Language.now == .pt ? "ligado a outro seu" : "linked to another of yours" }
        public static var notLinked: String { Language.now == .pt ? "sem ponte" : "not linked" }
        public static var forgottenByAnother: String { Language.now == .pt ? "Esquecido por outro computador" : "Forgotten by another computer" }
        public static func ofSite(site: String) -> String { Language.now == .pt ? "do \(site)" : "on \(site)" }
        public static func inSite(site: String) -> String { Language.now == .pt ? "no \(site)" : "on \(site)" }
        public static func opening(site: String) -> String { Language.now == .pt ? "Abrindo o \(site)…" : "Opening \(site)…" }
        public static var inBrowser: String {
            Language.now == .pt ? "Termine de entrar no navegador. Esta tela espera por você." : "Finish signing in in the browser. This screen waits for you."
        }
        public static var leftOld: String { Language.now == .pt ? "Este computador saiu da conta antiga" : "This computer left the old account" }
        public static var stillListed: String {
            Language.now == .pt
                ? "O servidor não respondeu, e ele ainda aparece na conta antiga." : "The server didn't answer, and it still shows in the old account."
        }
        public static var forgetFirst: String {
            Language.now == .pt
                ? "Nos seus outros computadores ele ainda aparece, sem ligação. Escolha Esquecer nele, em cada um, antes de juntar de novo."
                : "It still shows on your other computers, not linked. Choose Forget on it, on each one, before linking again."
        }
        public static var sameAccount: String {
            Language.now == .pt
                ? "Entre com a mesma conta em todos os seus computadores, e eles se encontram."
                : "Sign in with the same account on all your computers, and they find each other."
        }
        public static var without: String {
            Language.now == .pt
                ? "Sem entrar, a Bridge só chega aos outros computadores pela rede de casa."
                : "Without signing in, Bridge only reaches your other computers over SSH."
        }
        public static var enterYours: String { Language.now == .pt ? "Entre na sua conta" : "Sign in to your account" }
        public static func enterWith(site: String) -> String { Language.now == .pt ? "Entrar com \(site)" : "Sign in with \(site)" }
        public static var change: String { Language.now == .pt ? "Trocar de conta…" : "Switch account…" }
        public static var openLog: String { Language.now == .pt ? "Abrir o log" : "Open the log" }
        public static var yours: String { Language.now == .pt ? "A sua conta" : "Your account" }
        public static var you: String { Language.now == .pt ? "Você" : "You" }
        public static var noServer: String {
            Language.now == .pt
                ? "Sem contato com o servidor. O que é deste computador continua funcionando."
                : "No connection to the server. Everything on this computer keeps working."
        }
        public static var notOpened: String {
            Language.now == .pt
                ? "Não deu para abrir a sua conta agora. A Bridge tenta de novo sozinha."
                : "Your account couldn't be opened right now. Bridge tries again on its own."
        }
        public static var talking: String { Language.now == .pt ? "Falando com o servidor…" : "Contacting the server…" }
        public static var choosePhoto: String { Language.now == .pt ? "Trocar foto…" : "Change photo…" }
        public static var accountPhoto: String { Language.now == .pt ? "Usar a da conta" : "Use the account's photo" }
        public static var removePhoto: String { Language.now == .pt ? "Tirar a foto" : "Remove photo" }
        public static var photoNotOpened: String {
            Language.now == .pt ? "Não consegui abrir essa imagem. Escolha outra." : "Bridge couldn't open that image. Choose another one."
        }
        public static var photoTooBig: String { Language.now == .pt ? "Essa imagem é grande demais." : "That image is too large." }
        public static var nickname: String { Language.now == .pt ? "Apelido" : "Nickname" }
        public static var nicknameLine: String {
            Language.now == .pt ? "É assim que os seus computadores mostram você." : "This is how your computers show you."
        }
        public static func signedInWith(site: String) -> String { Language.now == .pt ? "Entrou com o \(site)" : "Signed in with \(site)" }
        public static func twoSteps(sites: String) -> String {
            Language.now == .pt
                ? "Ligue a verificação em duas etapas \(sites), se ainda não ligou." : "Turn on two-step verification \(sites), if you haven't yet."
        }
        public static var leave: String { Language.now == .pt ? "Sair…" : "Sign out…" }
        public static var computers: String { Language.now == .pt ? "Computadores nesta conta" : "Computers in this account" }
        public static var notMe: String { Language.now == .pt ? "Não fui eu" : "This wasn't me" }
        public static var deleteAccount: String { Language.now == .pt ? "Apagar a conta" : "Delete the account" }
        public static var deleteLine: String {
            Language.now == .pt
                ? "Tira do nosso servidor tudo o que ele guarda da sua conta. Fica só um número sem nome, por 30 dias, para avisar os seus computadores."
                : "Removes everything our server keeps about your account. Only a number with no name stays, for 30 days, to tell your computers."
        }
        public static var delete: String { Language.now == .pt ? "Apagar…" : "Delete…" }
        public static var deleteIt: String { Language.now == .pt ? "Apagar a conta…" : "Delete the account…" }
        public static func open(site: String) -> String { Language.now == .pt ? "Abrir o \(site)" : "Open \(site)" }
        public static var blocked: String { Language.now == .pt ? "Esta conta está bloqueada" : "This account is blocked" }
        public static func blockedAsk(sites: String) -> String {
            Language.now == .pt
                ? "Dois computadores se esqueceram um ao outro. Troque a senha \(sites) e peça para apagar a conta: em 7 dias ela recomeça limpa. Os que não foram esquecidos continuam ligados."
                : "Two computers forgot each other. Change your password \(sites) and ask to delete the account: in 7 days it starts over clean. The ones that weren't forgotten stay linked."
        }
        public static func blockedMarked(sites: String) -> String {
            Language.now == .pt
                ? "Dois computadores se esqueceram um ao outro. Troque a senha \(sites). Os que não foram esquecidos continuam ligados."
                : "Two computers forgot each other. Change your password \(sites). The ones that weren't forgotten stay linked."
        }
    }
}

extension Words {
    public enum ProfileMarked {
        public static func title(day: String, clock: String) -> String {
            Language.now == .pt ? "A conta será apagada em \(day), \(clock)" : "The account will be deleted on \(day), \(clock)"
        }
        public static var byYou: String { Language.now == .pt ? "Você pediu neste computador." : "You asked for it on this computer." }
        public static func byNamed(name: String) -> String { Language.now == .pt ? "Quem pediu foi “\(name)”." : "“\(name)” asked for it." }
        public static func byEntered(entered: String) -> String {
            Language.now == .pt ? "Quem pediu foi o computador que \(entered)." : "It was asked for by the computer that \(entered)."
        }
        public static var byAnother: String { Language.now == .pt ? "Quem pediu foi outro computador." : "Another computer asked for it." }
        public static func notYou(sites: String) -> String {
            Language.now == .pt ? "Se não foi você, cancele e troque a senha \(sites)." : "If it wasn't you, cancel it and change your password \(sites)."
        }
        public static func cancelOn(name: String) -> String {
            Language.now == .pt ? "Para cancelar, abra a Bridge em “\(name)”." : "To cancel, open Bridge on “\(name)”."
        }
        public static func cancelEntered(entered: String) -> String {
            Language.now == .pt ? "Para cancelar, abra a Bridge no computador que \(entered)." : "To cancel, open Bridge on the computer that \(entered)."
        }
        public static var cannotCancel: String { Language.now == .pt ? "Daqui não dá para cancelar." : "It can't be canceled from here." }
        public static var keep: String { Language.now == .pt ? "Não apagar" : "Don't delete" }
    }
}

extension Words {
    public enum ProfileAsks {
        public static var leave: String { Language.now == .pt ? "Sair da conta?" : "Sign out?" }
        public static var leaveSays: String {
            Language.now == .pt
                ? "Os seus outros computadores deixam de encontrar este até você entrar de novo. As pontes ficam guardadas, e os agentes abertos continuam."
                : "Your other computers can't find this one until you sign in again. The links are kept, and running agents keep going."
        }
        public static var leaveYes: String { Language.now == .pt ? "Sair" : "Sign out" }
        public static var change: String { Language.now == .pt ? "Trocar de conta?" : "Switch account?" }
        public static var changeSays: String {
            Language.now == .pt
                ? "As pontes deste computador caem, e você junta os outros de novo com a conta nova. Os agentes continuam."
                : "This computer's links are removed, and you link the others again with the new account. The agents keep running."
        }
        public static var changeAlone: String {
            Language.now == .pt
                ? "Este é o único computador da conta antiga. Ela fica vazia no nosso servidor."
                : "This is the only computer in the old account. The account stays empty on our server."
        }
        public static var changeYes: String { Language.now == .pt ? "Trocar de conta" : "Switch account" }
        public static var deleteOld: String { Language.now == .pt ? "Apagar a conta antiga…" : "Delete the old account…" }
        public static var delete: String { Language.now == .pt ? "Apagar a conta?" : "Delete the account?" }
        public static var deleteSays: String {
            Language.now == .pt
                ? "O servidor apaga o que guarda dela. Sem a conta, os seus computadores deixam de se encontrar, mesmo em casa. As pontes ficam guardadas e voltam quando eles entrarem de novo nela."
                : "The server deletes what it keeps about it. Without the account, your computers stop finding each other, even on the same network. The links are kept and come back when they sign in to it again."
        }
        public static func notToldOne(who: String) -> String {
            Language.now == .pt
                ? "\(who) ainda não soube que foi esquecido. Se apagar agora, só vai saber ao entrar de novo na mesma conta."
                : "\(who) hasn't heard yet that it was forgotten. If you delete now, it only finds out when it signs in to the same account again."
        }
        public static func notToldMany(who: String) -> String {
            Language.now == .pt
                ? "\(who) ainda não souberam que foram esquecidos. Se apagar agora, só vão saber ao entrar de novo na mesma conta."
                : "\(who) haven't heard yet that they were forgotten. If you delete now, they only find out when they sign in to the same account again."
        }
        public static var now: String { Language.now == .pt ? "Daqui, apaga na hora." : "From here, it is deleted right away." }
        public static var noUndo: String { Language.now == .pt ? "Não dá para desfazer." : "This can't be undone." }
        public static var nowYes: String { Language.now == .pt ? "Entrar de novo e apagar" : "Sign in again and delete" }
        public static func nowYesWith(site: String) -> String { Language.now == .pt ? "Entrar com \(site) e apagar" : "Sign in with \(site) and delete" }
        public static var week: String { Language.now == .pt ? "Daqui, leva 7 dias." : "From here, it takes 7 days." }
        public static var startsClean: String { Language.now == .pt ? "Depois disso, ela recomeça limpa." : "After that, it starts over clean." }
        public static var allTold: String {
            Language.now == .pt
                ? "Todos os seus computadores são avisados, e os mais antigos da conta podem cancelar."
                : "All your computers are told, and the oldest ones in the account can cancel it."
        }
        public static var weekYes: String { Language.now == .pt ? "Entrar de novo e marcar" : "Sign in again and schedule" }
        public static func weekYesWith(site: String) -> String { Language.now == .pt ? "Entrar com \(site) e marcar" : "Sign in with \(site) and schedule" }
        public static var removed: String { Language.now == .pt ? "O computador saiu da sua conta" : "The computer left your account" }
        public static var removedSays: String {
            Language.now == .pt
                ? "Ele não tem ponte com este computador nem com os que estão ligados a este."
                : "It isn't linked to this computer or to the ones linked to this one."
        }
        public static func someone(sites: String) -> String {
            Language.now == .pt ? "Alguém entrou na sua conta \(sites)." : "Someone got into your account \(sites)."
        }
        public static var someoneAgain: String {
            Language.now == .pt ? "Se você não trocar a senha, essa pessoa entra de novo." : "If you don't change the password, that person gets in again."
        }
        public static func changePassword(sites: String) -> String { Language.now == .pt ? "Troque a senha \(sites)." : "Change your password \(sites)." }
        public static var dropOthers: String {
            Language.now == .pt ? "Lá, desconecte os aparelhos que não conhece." : "There, sign out everything you don't recognize."
        }
        public static var notNow: String { Language.now == .pt ? "Agora não" : "Not now" }
        public static var confirmsMac: String {
            Language.now == .pt
                ? "Antes, este Mac confirma que é você, com o Touch ID ou a senha dele." : "First, this Mac confirms it's you, with Touch ID or its password."
        }
        public static var confirmsWindows: String {
            Language.now == .pt ? "Antes, o Windows Hello confirma que é você." : "First, Windows Hello confirms it's you."
        }
        public static var noLockMac: String {
            Language.now == .pt
                ? "Este Mac não tem senha nem Touch ID. Só entrar de novo na conta confirma que é você."
                : "This Mac has no password and no Touch ID. Only signing in again confirms it's you."
        }
        public static var noLockWindows: String {
            Language.now == .pt
                ? "Este Windows não tem o Windows Hello. Só entrar de novo na conta confirma que é você."
                : "Windows Hello isn't set up on this computer. Only signing in again confirms it's you."
        }
        public static var reasonMac: String { Language.now == .pt ? "apagar a sua conta da Bridge" : "delete your Bridge account" }
        public static var reasonWindows: String { Language.now == .pt ? "Apagar a sua conta da Bridge" : "Delete your Bridge account" }
        public static var waits: String { Language.now == .pt ? "Esperando você confirmar." : "Waiting for you to confirm." }
        public static var notPresent: String {
            Language.now == .pt ? "Não deu para confirmar que é você. Nada foi apagado." : "Bridge couldn't confirm it's you. Nothing was deleted."
        }
    }
}

extension Words {
    public enum ProfileRefusals {
        public static var noAccountPhoto: String {
            Language.now == .pt
                ? "A foto da sua conta não está mais guardada aqui. Escolha outra." : "Your account's photo is no longer saved here. Choose another one."
        }
        public static var notConfirmed: String {
            Language.now == .pt ? "Não foi confirmado. Ninguém foi esquecido." : "It wasn't confirmed. No computer was forgotten."
        }
        public static var boxFailed: String {
            Language.now == .pt
                ? "Não deu para abrir a confirmação, e ninguém foi esquecido. Tente de novo."
                : "The confirmation couldn't be opened, and no computer was forgotten. Try again."
        }
        public static var unsure: String {
            Language.now == .pt ? "Não sei se deu certo. Confira aqui como ficou." : "Bridge doesn't know whether it worked. Check here how it ended up."
        }
        public static var sameGroup: String {
            Language.now == .pt
                ? "Ele tem ponte com um computador ligado a este. Para o tirar, esqueça-o na Ponte."
                : "It is linked to a computer that is linked to this one. To remove it, forget it in Computers."
        }
        public static var notNewer: String {
            Language.now == .pt
                ? "Ele está na conta há mais tempo do que este. Tire-o a partir de um computador mais antigo."
                : "It has been in the account longer than this one. Remove it from an older computer."
        }
        public static var noPower: String {
            Language.now == .pt
                ? "Este computador não pode tirar outros: entrou por código, ou ainda não está ligado a um dos seus. Tire-o a partir de outro."
                : "This computer can't remove others: it joined with a code, or isn't linked to one of yours yet. Remove it from another one."
        }
        public static var notThere: String { Language.now == .pt ? "Ele não está mais na conta." : "It is no longer in the account." }
        public static var forgotten: String { Language.now == .pt ? "Ele já foi esquecido." : "It was already forgotten." }
        public static var needsUpdate: String { Language.now == .pt ? "Atualize a Bridge e tente de novo." : "Update Bridge and try again." }
        public static var mayNotCancel: String {
            Language.now == .pt
                ? "Só um dos computadores mais antigos da conta pode cancelar." : "Only one of the oldest computers in the account can cancel it."
        }
        public static var noServer: String {
            Language.now == .pt
                ? "Sem ligação com o servidor. Confira a internet e tente de novo." : "No connection to the server. Check the internet and try again."
        }
        public static var noAnswer: String { Language.now == .pt ? "O servidor não respondeu. Tente de novo." : "The server didn't answer. Try again." }
        public static var moving: String {
            Language.now == .pt
                ? "Há um agente mudando de computador. Espere ele chegar. Se ele parou, resolva no cartão dele. Se não há cartão, ligue o outro computador, ou esqueça-o aqui se já não o tem, e tente de novo."
                : "An agent is moving between computers. Wait for it to arrive. If it stopped, settle it on its card. If there is no card, turn on the other computer, or forget it here if you no longer have it, and try again."
        }
        public static var busy: String {
            Language.now == .pt ? "Outro pedido está em andamento. Espere ele acabar." : "Another request is in progress. Wait for it to finish."
        }
        public static var nothingChanged: String {
            Language.now == .pt ? "Não deu certo, e nada mudou. Tente de novo." : "It didn't work, and nothing changed. Try again."
        }
    }
}

extension Words {
    public enum ProfileLogin {
        public static func saidNo(site: String) -> String {
            Language.now == .pt ? "O \(site) não autorizou a entrada." : "\(site) didn't authorize the sign-in."
        }
        public static func providerBusy(site: String) -> String {
            Language.now == .pt ? "O \(site) não respondeu. Tente de novo daqui a pouco." : "\(site) didn't answer. Try again in a moment."
        }
        public static func providerClosed(site: String) -> String {
            Language.now == .pt
                ? "A entrada com o \(site) ainda não está disponível. Use a outra opção." : "Signing in with \(site) isn't available yet. Use the other option."
        }
        public static var notOpenYet: String {
            Language.now == .pt ? "A Bridge ainda não está aberta a novas contas." : "Bridge isn't open to new accounts yet."
        }
        public static var expired: String { Language.now == .pt ? "O login passou do tempo. Tente de novo." : "The sign-in timed out. Try again." }
        public static var inAnotherAccount: String {
            Language.now == .pt
                ? "Este computador ainda está ligado a outra conta. Entre com ela, ou troque de conta."
                : "This computer is still tied to another account. Sign in with that one, or switch account."
        }
        public static var tooManyMachines: String {
            Language.now == .pt ? "Esta conta já tem computadores demais." : "This account already has too many computers."
        }
        public static var tooManyToday: String {
            Language.now == .pt ? "Foram muitas tentativas. Tente amanhã." : "There were too many attempts. Try tomorrow."
        }
        public static var notOpened: String {
            Language.now == .pt ? "A Bridge não conseguiu abrir o login. Tente de novo." : "Bridge couldn't open the sign-in page. Try again."
        }
        public static var reopen: String {
            Language.now == .pt ? "Se continuar, feche a Bridge e abra de novo." : "If it keeps happening, close Bridge and open it again."
        }
    }
}
