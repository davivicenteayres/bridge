extension Words {
    public enum Join {
        public static var title: String { Language.now == .pt ? "Juntar computador" : "Add computer" }
        public static var calling: String { Language.now == .pt ? "Falando com o servidor…" : "Contacting the server…" }
        public static var openThere: String { Language.now == .pt ? "Abra “Juntar computador” no outro também" : "Open “Add computer” on the other one too" }
        public static var sameAccount: String {
            Language.now == .pt
                ? "Nele, entre na Bridge com a mesma conta e deixe esta tela aberta nos dois."
                : "Sign in to Bridge there with the same account, and keep this screen open on both."
        }
        public static var onLinux: String {
            Language.now == .pt ? "Num Linux, escreva bridge-host join no terminal dele." : "On Linux, type bridge-host join in its terminal."
        }
        public static func found(system: String, entered: String) -> String {
            Language.now == .pt ? "Achei um computador que diz ser um \(system) e \(entered)." : "Found a computer that says it is \(system) and \(entered)."
        }
        public static var saysMac: String { Language.now == .pt ? "Mac" : "a Mac" }
        public static var saysWindows: String { Language.now == .pt ? "Windows" : "a Windows computer" }
        public static var saysLinux: String { Language.now == .pt ? "Linux" : "a Linux computer" }
        public static var saysOther: String { Language.now == .pt ? "computador de outro tipo" : "another kind of computer" }
        public static func yoursToday(clock: String) -> String {
            Language.now == .pt ? "entrou na sua conta hoje, \(clock)" : "joined your account today, \(clock)"
        }
        public static func yoursOn(day: String) -> String { Language.now == .pt ? "entrou na sua conta em \(day)" : "joined your account on \(day)" }
        public static var numberHere: String { Language.now == .pt ? "O número deste computador" : "This computer's number" }
        public static func numberSpelled(digits: String) -> String {
            Language.now == .pt ? "O número deste computador: \(digits)" : "This computer's number: \(digits)"
        }
        public static var typeTheirs: String { Language.now == .pt ? "Digite o número que aparece no outro" : "Type the number shown on the other one" }
        public static var ownNumber: String {
            Language.now == .pt
                ? "Esse é o número daqui. Digite o que aparece no outro." : "That is this computer's own number. Type the one shown on the other computer."
        }
        public static var onlySeen: String {
            Language.now == .pt ? "Digite só um número que você está vendo num computador seu." : "Only type a number you can see on a computer of yours."
        }
        public static var confirmTouch: String { Language.now == .pt ? "Confirme no aviso do macOS" : "Confirm in the macOS prompt" }
        public static func touchShows(number: String) -> String {
            Language.now == .pt
                ? "O aviso do macOS vai mostrar o número que você digitou: \(number)." : "The macOS prompt will show the number you typed: \(number)."
        }
        public static var confirmHello: String { Language.now == .pt ? "Confirme com o Windows Hello" : "Confirm with Windows Hello" }
        public static func helloAsks(twice: String, number: String) -> String {
            Language.now == .pt
                ? "O Windows vai perguntar \(twice): uma cria a chave deste computador, a outra aprova o número \(number)."
                : "Windows will ask \(twice): once to create this computer's key, and once to approve the number \(number)."
        }
        public static var twice: String { Language.now == .pt ? "duas vezes seguidas" : "twice in a row" }
        public static var nothingWithout: String { Language.now == .pt ? "Sem a confirmação, nada fica ligado." : "Nothing is linked until you confirm." }
        public static var confirmThere: String { Language.now == .pt ? "Falta confirmar no outro computador" : "Now confirm on the other computer" }
        public static var readyHere: String {
            Language.now == .pt ? "Este já está pronto. Digite lá o número daqui e confirme." : "This one is ready. Type this number there and confirm."
        }
        public static var nothingPasses: String {
            Language.now == .pt ? "Se ele não confirmar, nada passa entre os dois." : "Until it confirms, nothing passes between the two."
        }
        public static var needsYes: String { Language.now == .pt ? "Falta o sim de um computador seu" : "One of your computers has to approve" }
        public static var nothingWithoutYes: String { Language.now == .pt ? "Sem esse sim, nada fica ligado." : "Nothing is linked without that approval." }
        public static var unsure: String { Language.now == .pt ? "Não sei se o outro terminou" : "It's not clear if the other one finished" }
        public static var joinBoth: String { Language.now == .pt ? "Junte os dois de novo." : "Add the two again." }
        public static var joinAgain: String { Language.now == .pt ? "Juntar de novo" : "Add again" }
        public static var linked: String { Language.now == .pt ? "Os dois estão ligados" : "The two are linked" }
        public static func saysName(name: String) -> String {
            Language.now == .pt ? "O outro diz chamar-se \(name)." : "The other one says its name is \(name)."
        }
        public static var noNameYet: String { Language.now == .pt ? "Ele ainda não disse como se chama." : "It hasn't said its name yet." }
        public static var mayName: String {
            Language.now == .pt ? "Você pode dar um nome; ele muda só neste computador." : "You can give it a name. It changes only on this computer."
        }
        public static var mayRename: String {
            Language.now == .pt ? "Você pode dar outro nome; ele muda só neste computador." : "You can give it another name. It changes only on this computer."
        }
        public static var itsName: String { Language.now == .pt ? "Nome do outro computador" : "The other computer's name" }
        public static var seeIt: String { Language.now == .pt ? "Ver na Ponte" : "See it in Computers" }
        public static var openAgent: String { Language.now == .pt ? "Abrir um agente nele" : "Start an agent there" }
        public static var seeAccount: String { Language.now == .pt ? "Ver a conta" : "See the account" }
        public static func endsIn(left: String) -> String { Language.now == .pt ? "Acaba em \(left)" : "Ends in \(left)" }
    }
}

extension Words {
    public enum JoinStep {
        public static var found: String { Language.now == .pt ? "Achou o computador" : "Found the computer" }
        public static var keys: String { Language.now == .pt ? "Trocou as chaves" : "Exchanged keys" }
        public static var numbers: String { Language.now == .pt ? "Conferiu os números" : "Checked the numbers" }
        public static var linked: String { Language.now == .pt ? "Abriu a ponte" : "Linked" }
        public static var isDone: String { Language.now == .pt ? "feito" : "done" }
        public static var isBad: String { Language.now == .pt ? "falhou" : "failed" }
        public static var isOpen: String { Language.now == .pt ? "não se sabe" : "not clear" }
        public static var isNow: String { Language.now == .pt ? "agora" : "now" }
        public static var isAhead: String { Language.now == .pt ? "por fazer" : "to do" }
    }
}

extension Words {
    public enum JoinEnd {
        public static var inBoth: String { Language.now == .pt ? "Comece de novo nos dois." : "Start again on both." }
        public static var nothing: String { Language.now == .pt ? "Nada foi ligado." : "Nothing was linked." }
        public static var notEqual: String {
            Language.now == .pt ? "Os números não são iguais. Nada foi ligado." : "The numbers don't match. Nothing was linked."
        }
        public static var stopNow: String {
            Language.now == .pt
                ? "Se você digitou certo, pare: alguém pode estar no meio da ligação."
                : "If you typed it right, stop: someone may be in the middle of the connection."
        }
        public static var typedRight: String {
            Language.now == .pt
                ? "Se foi digitado certo, pare: alguém pode estar no meio da ligação."
                : "If it was typed right, stop: someone may be in the middle of the connection."
        }
        public static var byMistake: String {
            Language.now == .pt ? "Se foi engano, comece de novo nos dois. Os números mudam." : "If it was a typo, start again on both. The numbers change."
        }
        public static var wrongThere: String {
            Language.now == .pt
                ? "O número digitado no outro não é este. Nada foi ligado." : "The number typed on the other one isn't this one. Nothing was linked."
        }
        public static var otherStopped: String { Language.now == .pt ? "O outro computador parou" : "The other computer stopped" }
        public static var expired: String { Language.now == .pt ? "Passaram os 5 minutos" : "The 5 minutes are up" }
        public static var numbersExpired: String {
            Language.now == .pt ? "Os números venceram. Comece de novo nos dois." : "The numbers expired. Start again on both."
        }
        public static var notConfirmed: String { Language.now == .pt ? "Você não confirmou" : "You didn't confirm" }
        public static var wasCanceled: String {
            Language.now == .pt ? "A confirmação não foi feita. Comece de novo nos dois." : "The confirmation wasn't completed. Start again on both."
        }
        public static var twoOthers: String { Language.now == .pt ? "Há outros dois se juntando agora" : "Two other computers are being added right now" }
        public static var oneAtATime: String {
            Language.now == .pt
                ? "Só dá um par de cada vez nesta conta. Se não é você, veja os computadores da conta."
                : "This account can add one pair at a time. If this isn't you, check the computers in the account."
        }
        public static var enough: String { Language.now == .pt ? "Chega por hoje" : "Too many tries today" }
        public static var tomorrow: String {
            Language.now == .pt ? "Foram muitas tentativas neste computador. Tente amanhã." : "There were too many tries on this computer. Try again tomorrow."
        }
        public static var noServer: String { Language.now == .pt ? "Sem ligação com o servidor" : "No connection to the server" }
        public static var stillLinked: String {
            Language.now == .pt
                ? "Quem já está ligado continua ligado. Confira a internet." : "Computers that are already linked stay linked. Check the internet."
        }
        public static var moving: String { Language.now == .pt ? "Há um agente mudando de computador" : "An agent is moving right now" }
        public static var waitMove: String {
            Language.now == .pt
                ? "Nada foi ligado. Espere ele chegar e junte de novo." : "Nothing was linked. Wait for it to arrive and add the computer again."
        }
        public static func noAnswer(lock: String) -> String { Language.now == .pt ? "O \(lock) não respondeu" : "\(lock) didn't respond" }
        public static var checkLock: String {
            Language.now == .pt
                ? "Nada foi ligado. Confira se ele está ativo neste computador e comece de novo nos dois."
                : "Nothing was linked. Check that it is on for this computer and start again on both."
        }
        public static var forgotten: String { Language.now == .pt ? "Este computador foi esquecido" : "This computer was forgotten" }
        public static var forgottenBy: String {
            Language.now == .pt ? "Outro computador seu esqueceu este. Nada foi ligado." : "Another computer of yours forgot this one. Nothing was linked."
        }
        public static var saidNo: String { Language.now == .pt ? "Você disse que não no outro computador" : "You said no on the other computer" }
        public static var differentLinks: String {
            Language.now == .pt ? "Os dois já têm pontes diferentes. Nada foi ligado." : "Each one already has its own links. Nothing was linked."
        }
        public static var otherAccount: String { Language.now == .pt ? "As pontes daqui são de outra conta" : "The links here belong to another account" }
        public static var enterOther: String {
            Language.now == .pt
                ? "Entre nela de novo, ou use “Trocar de conta…” para começar com esta. Nada foi ligado."
                : "Sign in to that account again, or use “Switch account…” to start with this one. Nothing was linked."
        }
        public static var oldHere: String { Language.now == .pt ? "A Bridge daqui é antiga" : "Bridge here is out of date" }
        public static var updateHere: String {
            Language.now == .pt ? "Nada foi ligado. Atualize a Bridge e tente de novo." : "Nothing was linked. Update Bridge and try again."
        }
        public static var enterFirst: String { Language.now == .pt ? "Entre na conta primeiro" : "Sign in first" }
        public static var bothNeed: String { Language.now == .pt ? "Os dois computadores precisam da mesma conta." : "Both computers need the same account." }
        public static var failed: String { Language.now == .pt ? "Não deu para juntar" : "The computer wasn't added" }
        public static var failedLine: String { Language.now == .pt ? "Nada foi ligado. Comece de novo nos dois." : "Nothing was linked. Start again on both." }
    }
}

extension Words {
    public enum Vouch {
        public static func ask(server: String) -> String {
            Language.now == .pt ? "Autorizar mais um computador em “\(server)”?" : "Approve one more computer on “\(server)”?"
        }
        public static var aComputer: String { Language.now == .pt ? "um computador seu" : "one of your computers" }
        public static func known(name: String, server: String) -> String {
            Language.now == .pt
                ? "“\(name)” vai poder abrir e parar agentes em “\(server)”." : "“\(name)” will be able to start and stop agents on “\(server)”."
        }
        public static func unknown(server: String) -> String {
            Language.now == .pt
                ? "O computador novo vai poder abrir e parar agentes em “\(server)”." : "The new computer will be able to start and stop agents on “\(server)”."
        }
        public static func confirmMac(number: String) -> String {
            Language.now == .pt
                ? "Confirme no aviso do macOS o número que você digitou: \(number)." : "In the macOS prompt, confirm the number you typed: \(number)."
        }
        public static func confirm(lock: String, number: String) -> String {
            Language.now == .pt ? "Confirme com o \(lock) o número que você digitou: \(number)." : "Confirm with \(lock) the number you typed: \(number)."
        }
        public static var typeNew: String {
            Language.now == .pt ? "Digite o número que aparece no computador novo" : "Type the number shown on the new computer"
        }
        public static var notYou: String {
            Language.now == .pt ? "Se não foi você que pediu, escolha Não autorizar." : "If you didn't ask for this, choose Don't approve."
        }
        public static var deny: String { Language.now == .pt ? "Não autorizar" : "Don't approve" }
        public static var approve: String { Language.now == .pt ? "Autorizar" : "Approve" }
        public static var elsewhere: String { Language.now == .pt ? "Já foi respondido em outro computador." : "Already answered on another computer." }
        public static var tooLate: String { Language.now == .pt ? "O tempo acabou" : "Time is up" }
        public static var startThere: String {
            Language.now == .pt ? "Nada foi ligado. Comece de novo no computador novo." : "Nothing was linked. Start again on the new computer."
        }
        public static var gone: String { Language.now == .pt ? "Este pedido já acabou" : "This request has ended" }
        public static var nothingHere: String { Language.now == .pt ? "Daqui, nada foi ligado." : "Nothing was linked from here." }
        public static var notOpened: String { Language.now == .pt ? "Não deu para abrir a confirmação" : "The confirmation didn't open" }
        public static var unsure: String { Language.now == .pt ? "Não sei se a autorização chegou" : "It's not clear if the approval got there" }
        public static var lookThere: String {
            Language.now == .pt
                ? "Veja no computador novo se ele ficou ligado. Se não ficou, comece de novo nele."
                : "Check on the new computer if it got linked. If it didn't, start again there."
        }
        public static var approved: String { Language.now == .pt ? "Autorizado" : "Approved" }
        public static func mayOpen(server: String) -> String {
            Language.now == .pt ? "O computador novo já pode abrir agentes em \(server)." : "The new computer can now start agents on \(server)."
        }
        public static var byMistake: String {
            Language.now == .pt
                ? "Se foi engano, comece de novo no computador novo. O número muda." : "If it was a typo, start again on the new computer. The number changes."
        }
        public static var wasCanceled: String {
            Language.now == .pt
                ? "A confirmação não foi feita. Nada foi ligado. Comece de novo no computador novo."
                : "The confirmation wasn't completed. Nothing was linked. Start again on the new computer."
        }
        public static var failed: String { Language.now == .pt ? "Não deu para autorizar" : "The approval didn't work" }
        public static func onNamed(name: String) -> String { Language.now == .pt ? "em “\(name)”" : "on “\(name)”" }
        public static var onMac: String { Language.now == .pt ? "no Mac" : "on your Mac" }
        public static var onWindows: String { Language.now == .pt ? "no Windows" : "on Windows" }
        public static var onLinux: String { Language.now == .pt ? "no Linux" : "on Linux" }
        public static var onOther: String { Language.now == .pt ? "em outro computador seu" : "on another computer of yours" }
        public static func openThere(place: String) -> String {
            Language.now == .pt ? "Agora abra a Bridge \(place) e digite lá este número." : "Now open Bridge \(place) and type this number there."
        }
        public static func takesOut(name: String) -> String {
            Language.now == .pt
                ? "Para o tirar de “\(name)”, você confirma a seguir. Saem também os que ele deixou entrar lá."
                : "To remove it from “\(name)”, you confirm next. The ones it let in there leave too."
        }
        public static func leavesToo(name: String, server: String) -> String {
            Language.now == .pt
                ? "“\(name)” também perde a ligação com “\(server)”: entrou nele com o sim deste computador."
                : "“\(name)” also loses its link with “\(server)”: it got in with this computer's approval."
        }
        public static func otherLeavesToo(server: String) -> String {
            Language.now == .pt
                ? "Outro computador seu também perde a ligação com “\(server)”: entrou nele com o sim deste computador."
                : "Another computer of yours also loses its link with “\(server)”: it got in with this computer's approval."
        }
    }
}

extension Words {
    public enum StartAgain {
        public static func named(name: String) -> String { Language.now == .pt ? "“\(name)”" : "“\(name)”" }
        public static var theOther: String { Language.now == .pt ? "o outro" : "the other one" }
        public static var anotherYours: String { Language.now == .pt ? "outro computador seu" : "another computer of yours" }
        public static var byAll: String { Language.now == .pt ? "Todos os seus computadores esqueceram este" : "All your computers forgot this one" }
        public static func tookOut(by: String, here: String, from: String) -> String {
            Language.now == .pt ? "“\(by)” tirou \(here) de \(from)" : "“\(by)” removed \(here) from \(from)"
        }
        public static var byOther: String { Language.now == .pt ? "Outro computador seu esqueceu este" : "Another computer of yours forgot this one" }
        public static func byNamed(name: String) -> String { Language.now == .pt ? "“\(name)” esqueceu este computador" : "“\(name)” forgot this computer" }
        public static var fromZero: String {
            Language.now == .pt
                ? "Para juntar de novo, ele começa do zero: as pontes daqui caem e você entra na conta de novo. Os agentes continuam."
                : "To add it again, it starts over: the links here go away and you sign in again. The agents keep going."
        }
        public static func notYouAll(it: String) -> String {
            Language.now == .pt
                ? "Se não foi você, esqueça \(it) primeiro. Depois, comece do zero." : "If this wasn't you, forget \(it) first. Then start over."
        }
        public static func notYou(it: String) -> String {
            Language.now == .pt
                ? "Se não foi você, esqueça \(it). Continuam as pontes com quem ainda não esqueceu este computador."
                : "If this wasn't you, forget \(it). The links with computers that haven't forgotten this one stay."
        }
        public static func receivesOnly(it: String) -> String {
            Language.now == .pt
                ? "Ele só recebe agentes, por isso este computador continua na sua conta. Esqueça \(it) aqui também."
                : "It is receive-only, so this computer stays in your account. Forget \(it) here too."
        }
        public static var runThere: String {
            Language.now == .pt
                ? "Para juntar os dois de novo, rode nele `bridge-host start-over` e depois `bridge-host join`."
                : "To add the two again, run `bridge-host start-over` there, and then `bridge-host join`."
        }
        public static func forget(it: String) -> String { Language.now == .pt ? "Esquecer \(it)" : "Forget \(it)" }
        public static var start: String { Language.now == .pt ? "Começar do zero" : "Start over" }
    }
}

extension Words {
    public enum Forgetting {
        public static var some: String { Language.now == .pt ? "Um computador" : "A computer" }
        public static func wasForgotten(name: String) -> String { Language.now == .pt ? "\(name) foi esquecido." : "\(name) was forgotten." }
        public static func oneWaits(name: String, others: String) -> String {
            Language.now == .pt ? "\(name) foi esquecido. Ainda não soube: \(others)." : "\(name) was forgotten. Hasn't heard yet: \(others)."
        }
        public static func manyWait(name: String, others: String) -> String {
            Language.now == .pt ? "\(name) foi esquecido. Ainda não souberam: \(others)." : "\(name) was forgotten. Haven't heard yet: \(others)."
        }
        public static func ask(name: String) -> String { Language.now == .pt ? "Esquecer “\(name)”?" : "Forget “\(name)”?" }
        public static var begin: String { Language.now == .pt ? "Esquecer…" : "Forget…" }
        public static var forget: String { Language.now == .pt ? "Esquecer" : "Forget" }
        public static func which(entered: String) -> String { Language.now == .pt ? "É o que \(entered)." : "It's the one that \(entered)." }
        public static var dropsNow: String {
            Language.now == .pt
                ? "A ligação cai agora, e ele só volta se você juntar os dois de novo." : "The link drops now, and it only comes back if you add the two again."
        }
        public static var agentsStay: String {
            Language.now == .pt ? "Os agentes já abertos nele continuam lá." : "The agents already running there stay there."
        }
        public static var othersToo: String {
            Language.now == .pt
                ? "Os seus outros computadores também o esquecem, assim que souberem." : "Your other computers forget it too, as soon as they hear about it."
        }
        public static var details: String { Language.now == .pt ? "Mais detalhes" : "More details" }
        public static func selling(name: String) -> String {
            Language.now == .pt
                ? "Vai vender ou dar “\(name)”? Antes, apague tudo o que está nele." : "Selling or giving away “\(name)”? Erase everything on it first."
        }
        public static func doingWaits(name: String) -> String {
            Language.now == .pt ? "Um pedido no \(name) espera a sua resposta." : "A request on \(name) is waiting for your answer."
        }
        public static func doingGoes(name: String) -> String {
            Language.now == .pt ? "Um pedido no \(name) ainda está em andamento." : "A request on \(name) is still in progress."
        }
        public static func doingOver(name: String) -> String {
            Language.now == .pt ? "Um pedido no \(name) terminou. Veja o resultado." : "A request on \(name) finished. See the result."
        }
        public static func doingDraft(name: String) -> String {
            Language.now == .pt ? "Você começou uma mensagem para um agente do \(name)." : "You started a message to an agent on \(name)."
        }
        public static func inAccount(name: String) -> String { Language.now == .pt ? "\(name) na sua conta" : "\(name) in your account" }
        public static func isCut(name: String) -> String {
            Language.now == .pt ? "A ponte pela internet com o \(name) está parada." : "The link over the internet with \(name) is stopped."
        }
        public static func alsoThere(name: String) -> String {
            Language.now == .pt
                ? "O \(name) também está na sua conta: a Bridge chega a ele fora de casa."
                : "\(name) is also in your account: Bridge can reach it on any network."
        }
        public static var show: String { Language.now == .pt ? "Ver" : "Show" }
    }
}

extension Words {
    public enum Hub {
        public static var looking: String { Language.now == .pt ? "Procurando…" : "Searching…" }
        public static var silent: String { Language.now == .pt ? "Não responde agora" : "Not responding now" }
        public static var noClaude: String { Language.now == .pt ? "Falta o Claude" : "Claude Code is missing" }
        public static func joinedToday(clock: String) -> String { Language.now == .pt ? "entrou hoje, \(clock)" : "joined today, \(clock)" }
        public static func joinedOn(day: String) -> String { Language.now == .pt ? "entrou em \(day)" : "joined on \(day)" }
        public static var aMac: String { Language.now == .pt ? "Um Mac" : "A Mac" }
        public static var aWindows: String { Language.now == .pt ? "Um Windows" : "A Windows computer" }
        public static var aLinux: String { Language.now == .pt ? "Um Linux" : "A Linux computer" }
        public static var other: String { Language.now == .pt ? "Outro computador" : "Another computer" }
        public static var agoLess: String { Language.now == .pt ? "Visto há menos de 1 minuto" : "Seen less than 1 minute ago" }
        public static func agoMinutes(count: Int) -> String {
            if count == 1 {
                Language.now == .pt ? "Visto há \(count) minuto" : "Seen \(count) minute ago"
            } else {
                Language.now == .pt ? "Visto há \(count) minutos" : "Seen \(count) minutes ago"
            }
        }
        public static func agoHours(count: Int) -> String {
            if count == 1 {
                Language.now == .pt ? "Visto há \(count) hora" : "Seen \(count) hour ago"
            } else {
                Language.now == .pt ? "Visto há \(count) horas" : "Seen \(count) hours ago"
            }
        }
        public static func agoDays(count: Int) -> String {
            if count == 1 {
                Language.now == .pt ? "Visto há \(count) dia" : "Seen \(count) day ago"
            } else {
                Language.now == .pt ? "Visto há \(count) dias" : "Seen \(count) days ago"
            }
        }
        public static var direct: String { Language.now == .pt ? "Ligado direto" : "Linked directly" }
        public static var byInternet: String { Language.now == .pt ? "Ligado pela internet" : "Linked over the internet" }
        public static var bySsh: String { Language.now == .pt ? "Na rede de casa" : "Linked over SSH" }
        public static var noServer: String {
            Language.now == .pt
                ? "Sem ligação com o servidor. Confira a internet. Enquanto isso, os seus computadores continuam se achando, menos o que mudar de rede."
                : "No connection to the server. Check the internet. Meanwhile your computers can still find each other, except one that changes networks."
        }
        public static func clocks(name: String) -> String {
            Language.now == .pt
                ? "A hora deste computador e a de \(name) não batem. Acerte os dois relógios para eles se ligarem."
                : "The time on this computer and on \(name) don't match. Set both clocks right so they can link."
        }
        public static var noAccount: String {
            Language.now == .pt
                ? "Este computador está sem conta. Entre de novo para ligar os seus computadores."
                : "This computer is signed out. Sign in again to link your computers."
        }
        public static var otherAccount: String {
            Language.now == .pt
                ? "As pontes deste computador são de outra conta. Entre nela de novo, ou use “Trocar de conta…” para começar com esta."
                : "This computer's links belong to another account. Sign in to that account again, or use “Switch account…” to start with this one."
        }
        public static func until(day: String) -> String {
            Language.now == .pt
                ? "Entre de novo na sua conta até o dia \(day). Até lá, os seus computadores continuam ligados."
                : "Sign in again by \(day). Until then, your computers stay linked."
        }
        public static var enterAccount: String { Language.now == .pt ? "Entre na conta" : "Sign in" }
        public static var fromOther: String { Language.now == .pt ? "De outra conta" : "From another account" }
        public static var openProfile: String { Language.now == .pt ? "Abrir o Perfil" : "Open Profile" }
        public static var enter: String { Language.now == .pt ? "Entrar" : "Sign in" }
        public static var firstMeeting: String { Language.now == .pt ? "Esperando o primeiro encontro" : "Waiting to meet for the first time" }
        public static var keepBoth: String { Language.now == .pt ? "Deixe os dois ligados e com internet" : "Keep both on and connected to the internet" }
        public static var noLink: String { Language.now == .pt ? "Sem ponte" : "Not linked" }
        public static func tied(names: String) -> String { Language.now == .pt ? "Ligado a \(names)" : "Linked to \(names)" }
        public static func tiedMore(names: String, more: String) -> String {
            Language.now == .pt ? "Ligado a \(names) e mais \(more)" : "Linked to \(names) and \(more) more"
        }
        public static var awayTitle: String { Language.now == .pt ? "O Windows está ligado pela internet" : "Windows is linked over the internet" }
        public static var awayLine: String {
            Language.now == .pt
                ? "Ele não responde pela rede de casa. Os agentes dele aparecem aqui embaixo." : "It isn't answering over SSH. Its agents are shown below."
        }
    }
}

extension Words {
    public enum HomeLink {
        public static var maybeWindows: String {
            Language.now == .pt
                ? "Se este é o Windows de casa, este Mac ainda consegue abrir e parar agentes nele pela rede de casa."
                : "If this is the Windows computer you linked over SSH, this Mac can still start and stop agents there over SSH."
        }
        public static var maybeMac: String {
            Language.now == .pt
                ? "Se este é o Mac de casa, este Windows ainda consegue abrir e parar agentes nele pela rede de casa."
                : "If this is the Mac you linked over SSH, this Windows computer can still start and stop agents there over SSH."
        }
        public static var windowsParked: String {
            Language.now == .pt
                ? "Os agentes do Windows estão estacionados. Religue-os antes, ou no próprio Windows."
                : "The agents on Windows are paused. Resume them first, or on Windows itself."
        }
        public static func stuckNamed(names: String) -> String {
            Language.now == .pt
                ? "Não se sabe em que computador ficou: \(names). O que estava guardado aqui continua guardado."
                : "It's not clear which computer has: \(names). What was kept here stays kept."
        }
        public static var stuckSome: String {
            Language.now == .pt
                ? "Uma mudança parou no meio, e não se sabe em que computador o agente ficou. O que estava guardado continua guardado."
                : "A move stopped halfway, and it's not clear which computer has the agent. What was kept stays kept."
        }
        public static var busyWindows: String {
            Language.now == .pt ? "Espere acabar o que está em andamento com o Windows." : "Wait for what is in progress with Windows to finish."
        }
        public static var busyMac: String {
            Language.now == .pt ? "Espere acabar o que está em andamento com o Mac." : "Wait for what is in progress with your Mac to finish."
        }
        public static func finishNamed(names: String) -> String {
            Language.now == .pt
                ? "Acabe primeiro a mudança de \(names), na aba Ponte: sem a rede de casa, a Bridge não a consegue desfazer."
                : "First finish moving \(names), in the Computers tab: without the SSH link, Bridge can't undo it."
        }
        public static var finishOnMac: String {
            Language.now == .pt
                ? "Acabe primeiro, no Mac, a mudança que parou no meio: sem a rede de casa, a Bridge não a consegue desfazer."
                : "First finish, on your Mac, the move that stopped halfway: without the SSH link, Bridge can't undo it."
        }
        public static var endsWindows: String {
            Language.now == .pt
                ? "A Bridge deixa também de usar a rede de casa com ele: não vai mais trazer, mandar nem liberar o Windows por aqui."
                : "Bridge also stops using the SSH link with it: no more moving agents or pausing Windows from here."
        }
        public static var endsMac: String {
            Language.now == .pt
                ? "A Bridge deixa também de usar a rede de casa com ele: não vai mais trazer, mandar nem desligar os agentes do Mac por aqui."
                : "Bridge also stops using the SSH link with it: no more moving or pausing your Mac's agents from here."
        }
        public static var helloLeaves: String {
            Language.now == .pt
                ? "Se você cadastrou o Windows Hello deste Windows, este Mac deixa de o aceitar."
                : "If you registered this computer's Windows Hello, this Mac stops accepting it."
        }
        public static var helloErased: String {
            Language.now == .pt
                ? "A chave do Windows Hello que aprova os pedidos ao Mac é apagada." : "The Windows Hello key that approves requests to your Mac is deleted."
        }
        public static var sshStays: String {
            Language.now == .pt
                ? "O acesso por ssh que você configurou continua no Windows. A Bridge não o apaga."
                : "The SSH access you set up stays on Windows. Bridge doesn't delete it."
        }
        public static var sshStaysHere: String {
            Language.now == .pt
                ? "O acesso por ssh que você configurou neste Windows continua. A Bridge não o apaga."
                : "The SSH access you set up on this Windows computer stays. Bridge doesn't delete it."
        }
        public static var title: String { Language.now == .pt ? "A Bridge não usa a rede de casa" : "Bridge isn't using the SSH link" }
        public static var windowsAsIs: String {
            Language.now == .pt ? "Os agentes do Windows ficam como estão, no próprio Windows." : "The agents on Windows stay as they are, on Windows itself."
        }
        public static var macAsIs: String {
            Language.now == .pt ? "Os agentes do Mac ficam como estão, no próprio Mac." : "The agents on your Mac stay as they are, on the Mac itself."
        }
        public static var closedMac: String {
            Language.now == .pt ? "A Bridge não usa o acesso de casa ao Mac." : "Bridge isn't using the SSH link to your Mac."
        }
        public static var reason: String { Language.now == .pt ? "voltar a usar a rede de casa com o Windows" : "use the SSH link with Windows again" }
        public static var notConfirmed: String {
            Language.now == .pt
                ? "Não foi confirmado. A Bridge continua sem usar a rede de casa." : "It wasn't confirmed. Bridge is still not using the SSH link."
        }
        public static var notKept: String { Language.now == .pt ? "Não consegui gravar isso. Tente de novo." : "Bridge couldn't save that. Try again." }
        public static var notReopened: String {
            Language.now == .pt ? "Não consegui voltar a usar a rede de casa. Tente de novo." : "Bridge couldn't go back to the SSH link. Try again."
        }
        public static var notClosed: String {
            Language.now == .pt
                ? "Não consegui gravar que a Bridge deixa de usar a rede de casa: ela ainda a usa. Reabra a Bridge para tentar de novo."
                : "Bridge couldn't save that it stops using the SSH link, so it is still using it. Reopen Bridge to try again."
        }
        public static var keyLeftMac: String {
            Language.now == .pt
                ? "A Bridge já não usa a rede de casa, mas não consegui tirar a chave do Windows Hello deste Mac. Ela sai antes de você voltar a usar."
                : "Bridge no longer uses the SSH link, but it couldn't remove the Windows Hello key from this Mac. The key is removed before you use the link again."
        }
        public static var keyLeftWindows: String {
            Language.now == .pt
                ? "A Bridge já não usa a rede de casa, mas não consegui apagar a chave do Windows Hello. Ela sai antes de você voltar a usar."
                : "Bridge no longer uses the SSH link, but it couldn't delete the Windows Hello key. The key is deleted before you use the link again."
        }
        public static var willStop: String {
            Language.now == .pt
                ? "A Bridge deixa de usar a rede de casa com ele assim que acabar o que está em andamento."
                : "Bridge stops using the SSH link with it as soon as what is in progress finishes."
        }
        public static var hasStopped: String {
            Language.now == .pt ? "A Bridge deixou de usar a rede de casa com ele." : "Bridge stopped using the SSH link with it."
        }
        public static var theWindows: String { Language.now == .pt ? "O Windows" : "Windows" }
        public static var theMac: String { Language.now == .pt ? "O Mac" : "Your Mac" }
        public static func forgotHere(who: String, here: String, stops: String) -> String {
            Language.now == .pt ? "\(who) esqueceu \(here). \(stops)" : "\(who) forgot \(here). \(stops)"
        }
        public static func forgottenElsewhere(who: String, stops: String) -> String {
            Language.now == .pt ? "\(who) foi esquecido em outro computador seu. \(stops)" : "\(who) was forgotten on another computer of yours. \(stops)"
        }
        public static var also: String { Language.now == .pt ? "Usar também a rede de casa" : "Use the SSH link too" }
        public static var again: String { Language.now == .pt ? "Voltar a usar" : "Use again" }
    }
}

extension Words {
    public enum Stopped {
        public static var word: String { Language.now == .pt ? "Ponte parada" : "Link stopped" }
        public static var needsUpdate: String { Language.now == .pt ? "Precisa de atualização" : "Needs an update" }
        public static var fullThere: String { Language.now == .pt ? "Disco cheio" : "Disk full" }
        public static var fullHere: String { Language.now == .pt ? "Disco cheio aqui" : "Disk full here" }
        public static var twoOfIt: String {
            Language.now == .pt
                ? "Há duas cópias deste computador, ou ele voltou a uma versão antiga. A Bridge parou de falar com ele. Os agentes que estão lá continuam rodando."
                : "There are two copies of this computer, or it went back to an older version. Bridge stopped talking to it. The agents there keep running."
        }
        public static func oneWentBack(there: String) -> String {
            Language.now == .pt
                ? "Este computador ou “\(there)” voltou a uma versão antiga. A Bridge parou de falar com ele. Os agentes que estão lá continuam rodando."
                : "This computer or “\(there)” went back to an older version. Bridge stopped talking to it. The agents there keep running."
        }
        public static var unreadable: String {
            Language.now == .pt
                ? "Não dá para ler o que os dois guardaram sobre esta ponte. A Bridge parou de falar com ele. Os agentes que estão lá continuam rodando."
                : "What the two kept about this link can't be read. Bridge stopped talking to it. The agents there keep running."
        }
        public static func olderThere(there: String) -> String {
            Language.now == .pt
                ? "A Bridge de “\(there)” está em uma versão antiga. Atualize a Bridge dele para voltar a usar."
                : "Bridge on “\(there)” is out of date. Update it there to use the link again."
        }
        public static func noDiskThere(there: String) -> String {
            Language.now == .pt
                ? "O disco de “\(there)” não deixa gravar. Libere espaço nele." : "The disk on “\(there)” can't be written to. Free some space there."
        }
        public static var noDiskHere: String {
            Language.now == .pt
                ? "O disco deste computador não deixa gravar. Libere espaço nele." : "This computer's disk can't be written to. Free some space on it."
        }
        public static var ifCopied: String {
            Language.now == .pt
                ? "Se você fez uma cópia, desligue a que não quer antes de juntar outra vez. Depois esqueça este computador aqui. Nele, rode `bridge-host start-over` e, em seguida, `bridge-host join`."
                : "If you made a copy, turn off the one you don't want before adding it again. Then forget this computer here. On it, run `bridge-host start-over` and then `bridge-host join`."
        }
        public static var toUseAgain: String {
            Language.now == .pt
                ? "Para voltar a usar: esqueça este computador aqui. Nele, rode `bridge-host start-over` e, em seguida, `bridge-host join`."
                : "To use it again, forget this computer here. On it, run `bridge-host start-over` and then `bridge-host join`."
        }
    }
}

extension Words {
    public enum Panel {
        public static var looking: String { Language.now == .pt ? "Procurando os agentes…" : "Looking for the agents…" }
        public static var onAndEmpty: String { Language.now == .pt ? "Ligada. Nenhum agente aberto." : "Linked. No agents running." }
        public static var empty: String { Language.now == .pt ? "Nenhum agente aberto." : "No agents running." }
        public static var send: String { Language.now == .pt ? "Levar daqui" : "Move from here" }
        public static var noneToSend: String { Language.now == .pt ? "Nenhum agente daqui pode ir agora" : "No agent here can move right now" }
        public static func sendHelp(there: String) -> String {
            Language.now == .pt ? "Leva um agente deste computador para \(there)" : "Move an agent from this computer to \(there)"
        }
        public static var agent: String { Language.now == .pt ? "Agente" : "Agent" }
        public static func openHelp(there: String) -> String { Language.now == .pt ? "Abre um agente em \(there)" : "Start an agent on \(there)" }
        public static var resumeFirst: String { Language.now == .pt ? "Religar antes" : "Resume first" }
        public static var keepTheirs: String { Language.now == .pt ? "Ficar com o de lá" : "Keep the one there" }
        public static var saw: String { Language.now == .pt ? "Já vi" : "Got it" }
        public static var setAside: String { Language.now == .pt ? "Deixar de lado" : "Set aside" }
        public static var turnOn: String { Language.now == .pt ? "Ligar" : "Resume" }
        public static var turnOnAnyway: String { Language.now == .pt ? "Ligar aqui mesmo assim" : "Resume here anyway" }
        public static var cancelMove: String { Language.now == .pt ? "Cancelar a mudança" : "Cancel the move" }
        public static var takeBack: String { Language.now == .pt ? "Ligar aqui" : "Resume here" }
        public static var keepMine: String { Language.now == .pt ? "Ficar com o daqui" : "Keep the one here" }
        public static var opensMac: String { Language.now == .pt ? "Abrir a Bridge quando este Mac ligar?" : "Open Bridge when this Mac starts?" }
        public static var opensHere: String { Language.now == .pt ? "Abrir a Bridge quando este computador ligar?" : "Open Bridge when this computer starts?" }
        public static var opensMacWhy: String {
            Language.now == .pt
                ? "Os seus outros computadores só veem este enquanto a Bridge estiver aberta. Ela abre na barra de menus, sem janela."
                : "Your other computers only see this one while Bridge is open. It opens in the menu bar, without a window."
        }
        public static var opensHereWhy: String {
            Language.now == .pt
                ? "Os seus outros computadores só veem este enquanto a Bridge estiver aberta. Ela abre na bandeja, sem janela."
                : "Your other computers only see this one while Bridge is open. It opens in the system tray, without a window."
        }
        public static var notNow: String { Language.now == .pt ? "Agora não" : "Not now" }
        public static var openSettings: String { Language.now == .pt ? "Abrir os Ajustes do Sistema" : "Open System Settings" }
        public static var openWithMac: String { Language.now == .pt ? "Abrir com o Mac" : "Open at login" }
        public static var openWithWindows: String { Language.now == .pt ? "Abrir com o Windows" : "Open at startup" }
        public static var openFailed: String {
            Language.now == .pt ? "O Windows não deixou mudar isto agora. Tente de novo." : "Windows didn't allow this change. Try again."
        }
        public static var moving: String { Language.now == .pt ? "mudando de computador" : "moving" }
        public static var waiting: String { Language.now == .pt ? "Mensagens esperando ele terminar" : "Messages waiting for it to finish" }
        public static var inTerminal: String { Language.now == .pt ? "num terminal" : "in a terminal" }
        public static var oldLess: String {
            Language.now == .pt ? "Vistos há menos de 1 minuto. Podem ter mudado." : "Seen less than 1 minute ago. They may have changed."
        }
        public static func oldMinutes(count: Int) -> String {
            if count == 1 {
                Language.now == .pt ? "Vistos há \(count) minuto. Podem ter mudado." : "Seen \(count) minute ago. They may have changed."
            } else {
                Language.now == .pt ? "Vistos há \(count) minutos. Podem ter mudado." : "Seen \(count) minutes ago. They may have changed."
            }
        }
        public static func oldHours(count: Int) -> String {
            if count == 1 {
                Language.now == .pt ? "Vistos há \(count) hora. Podem ter mudado." : "Seen \(count) hour ago. They may have changed."
            } else {
                Language.now == .pt ? "Vistos há \(count) horas. Podem ter mudado." : "Seen \(count) hours ago. They may have changed."
            }
        }
        public static func oldDays(count: Int) -> String {
            if count == 1 {
                Language.now == .pt ? "Vistos há \(count) dia. Podem ter mudado." : "Seen \(count) day ago. They may have changed."
            } else {
                Language.now == .pt ? "Vistos há \(count) dias. Podem ter mudado." : "Seen \(count) days ago. They may have changed."
            }
        }
        public static var onlyThere: String {
            Language.now == .pt ? "Só dá pra mexer nele no terminal onde está aberto" : "You can only control it in the terminal where it is open"
        }
        public static func bring(agent: String) -> String { Language.now == .pt ? "Trazer “\(agent)” pra cá" : "Move “\(agent)” here" }
        public static func write(agent: String) -> String { Language.now == .pt ? "Mandar mensagem a “\(agent)”" : "Send “\(agent)” a message" }
        public static func stop(agent: String) -> String { Language.now == .pt ? "Parar “\(agent)”" : "Stop “\(agent)”" }
        public static func askStop(agent: String, there: String) -> String {
            Language.now == .pt ? "Parar “\(agent)” em \(there)?" : "Stop “\(agent)” on \(there)?"
        }
        public static var stopGo: String { Language.now == .pt ? "Parar" : "Stop" }
        public static var stopNote: String { Language.now == .pt ? "Ele para agora. A conversa fica guardada." : "It stops now. The conversation is kept." }
        public static func messageTo(agent: String) -> String { Language.now == .pt ? "Mensagem pra \(agent)" : "Message to \(agent)" }
        public static var message: String { Language.now == .pt ? "Mensagem" : "Message" }
        public static var sendMessage: String { Language.now == .pt ? "Enviar" : "Send" }
        public static var sendKeys: String { Language.now == .pt ? "Envia a mensagem (⌘↩)" : "Send the message (⌘↩)" }
        public static func openTitle(there: String) -> String { Language.now == .pt ? "Novo agente em \(there)" : "New agent on \(there)" }
        public static func sendTitle(agent: String, there: String) -> String {
            Language.now == .pt ? "Levar “\(agent)” para \(there)" : "Move “\(agent)” to \(there)"
        }
        public static func openNote(there: String) -> String {
            Language.now == .pt
                ? "Abre em segundo plano em \(there), com um preset e uma pasta de lá."
                : "Starts in the background on \(there), with a preset and a folder from there."
        }
        public static func bringNote(agent: String, there: String) -> String {
            Language.now == .pt
                ? "“\(agent)” vai parar em \(there) e continuar aqui, na mesma conversa."
                : "“\(agent)” stops on \(there) and continues here, in the same conversation."
        }
        public static func sendNote(agent: String, there: String) -> String {
            Language.now == .pt
                ? "“\(agent)” vai parar aqui e continuar em \(there), na mesma conversa."
                : "“\(agent)” stops here and continues on \(there), in the same conversation."
        }
        public static var openGo: String { Language.now == .pt ? "Abrir" : "Start" }
        public static var seeHere: String { Language.now == .pt ? "Ver aqui" : "See it here" }
        public static var bringGo: String { Language.now == .pt ? "Trazer" : "Move here" }
        public static var sendGo: String { Language.now == .pt ? "Levar" : "Move" }
        public static var preset: String { Language.now == .pt ? "Preset" : "Preset" }
        public static var chooseOne: String { Language.now == .pt ? "Escolha um" : "Choose one" }
        public static var noConfirm: String { Language.now == .pt ? "Age sem pedir confirmação" : "Works without asking for confirmation" }
        public static var folder: String { Language.now == .pt ? "Pasta" : "Folder" }
        public static var standard: String { Language.now == .pt ? "Pasta padrão" : "Default folder" }
        public static var name: String { Language.now == .pt ? "Nome" : "Name" }
        public static var firstMessage: String { Language.now == .pt ? "Mensagem inicial" : "First message" }
        public static var optional: String {
            Language.now == .pt ? "Opcional. Vazia, o agente abre e espera." : "Optional. If empty, the agent starts and waits."
        }
        public static func subtitle(name: String) -> String {
            Language.now == .pt ? "Os agentes de \(name), vistos daqui." : "The agents on \(name), seen from here."
        }
    }
}

extension Words {
    public enum FirstJoin {
        public static var title: String { Language.now == .pt ? "Nenhum outro computador ainda" : "No other computers yet" }
        public static var line: String {
            Language.now == .pt
                ? "Junte outro computador para abrir agentes nele e mudá-los de um para o outro."
                : "Add another computer to start agents on it and move them between the two."
        }
        public static var whenLinked: String {
            Language.now == .pt
                ? "Os agentes dos seus outros computadores aparecem aqui quando eles estiverem ligados."
                : "Agents on your other computers show here once they are linked."
        }
        public static var choose: String { Language.now == .pt ? "Escolha um computador para ver os agentes dele." : "Choose a computer to see its agents." }
        public static var button: String { Language.now == .pt ? "Juntar computador" : "Add computer" }
        public static func onThisMac(agents: String) -> String { Language.now == .pt ? "Este Mac · \(agents)" : "This Mac · \(agents)" }
    }
}
