import { now } from "./language.ts";

export const join = {
  title: (): string => (now() === "pt" ? "Juntar computador" : "Add computer"),
  calling: (): string => (now() === "pt" ? "Falando com o servidor…" : "Contacting the server…"),
  openThere: (): string =>
    now() === "pt"
      ? "Abra “Juntar computador” no outro também"
      : "Open “Add computer” on the other one too",
  sameAccount: (): string =>
    now() === "pt"
      ? "Nele, entre na Bridge com a mesma conta e deixe esta tela aberta nos dois."
      : "Sign in to Bridge there with the same account, and keep this screen open on both.",
  onLinux: (): string =>
    now() === "pt"
      ? "Num Linux, escreva bridge-host join no terminal dele."
      : "On Linux, type bridge-host join in its terminal.",
  found: ({ system, entered }: { system: string; entered: string }): string =>
    now() === "pt"
      ? `Achei um computador que diz ser um ${system} e ${entered}.`
      : `Found a computer that says it is ${system} and ${entered}.`,
  saysMac: (): string => (now() === "pt" ? "Mac" : "a Mac"),
  saysWindows: (): string => (now() === "pt" ? "Windows" : "a Windows computer"),
  saysLinux: (): string => (now() === "pt" ? "Linux" : "a Linux computer"),
  saysOther: (): string =>
    now() === "pt" ? "computador de outro tipo" : "another kind of computer",
  yoursToday: ({ clock }: { clock: string }): string =>
    now() === "pt" ? `entrou na sua conta hoje, ${clock}` : `joined your account today, ${clock}`,
  yoursOn: ({ day }: { day: string }): string =>
    now() === "pt" ? `entrou na sua conta em ${day}` : `joined your account on ${day}`,
  numberHere: (): string =>
    now() === "pt" ? "O número deste computador" : "This computer's number",
  numberSpelled: ({ digits }: { digits: string }): string =>
    now() === "pt" ? `O número deste computador: ${digits}` : `This computer's number: ${digits}`,
  typeTheirs: (): string =>
    now() === "pt"
      ? "Digite o número que aparece no outro"
      : "Type the number shown on the other one",
  ownNumber: (): string =>
    now() === "pt"
      ? "Esse é o número daqui. Digite o que aparece no outro."
      : "That is this computer's own number. Type the one shown on the other computer.",
  onlySeen: (): string =>
    now() === "pt"
      ? "Digite só um número que você está vendo num computador seu."
      : "Only type a number you can see on a computer of yours.",
  confirmTouch: (): string =>
    now() === "pt" ? "Confirme no aviso do macOS" : "Confirm in the macOS prompt",
  touchShows: ({ number }: { number: string }): string =>
    now() === "pt"
      ? `O aviso do macOS vai mostrar o número que você digitou: ${number}.`
      : `The macOS prompt will show the number you typed: ${number}.`,
  confirmHello: (): string =>
    now() === "pt" ? "Confirme com o Windows Hello" : "Confirm with Windows Hello",
  helloAsks: ({ twice, number }: { twice: string; number: string }): string =>
    now() === "pt"
      ? `O Windows vai perguntar ${twice}: uma cria a chave deste computador, a outra aprova o número ${number}.`
      : `Windows will ask ${twice}: once to create this computer's key, and once to approve the number ${number}.`,
  twice: (): string => (now() === "pt" ? "duas vezes seguidas" : "twice in a row"),
  nothingWithout: (): string =>
    now() === "pt"
      ? "Sem a confirmação, nada fica ligado."
      : "Nothing is linked until you confirm.",
  confirmThere: (): string =>
    now() === "pt" ? "Falta confirmar no outro computador" : "Now confirm on the other computer",
  readyHere: (): string =>
    now() === "pt"
      ? "Este já está pronto. Digite lá o número daqui e confirme."
      : "This one is ready. Type this number there and confirm.",
  nothingPasses: (): string =>
    now() === "pt"
      ? "Se ele não confirmar, nada passa entre os dois."
      : "Until it confirms, nothing passes between the two.",
  needsYes: (): string =>
    now() === "pt" ? "Falta o sim de um computador seu" : "One of your computers has to approve",
  nothingWithoutYes: (): string =>
    now() === "pt" ? "Sem esse sim, nada fica ligado." : "Nothing is linked without that approval.",
  unsure: (): string =>
    now() === "pt" ? "Não sei se o outro terminou" : "It's not clear if the other one finished",
  joinBoth: (): string => (now() === "pt" ? "Junte os dois de novo." : "Add the two again."),
  joinAgain: (): string => (now() === "pt" ? "Juntar de novo" : "Add again"),
  linked: (): string => (now() === "pt" ? "Os dois estão ligados" : "The two are linked"),
  saysName: ({ name }: { name: string }): string =>
    now() === "pt" ? `O outro diz chamar-se ${name}.` : `The other one says its name is ${name}.`,
  noNameYet: (): string =>
    now() === "pt" ? "Ele ainda não disse como se chama." : "It hasn't said its name yet.",
  mayName: (): string =>
    now() === "pt"
      ? "Você pode dar um nome; ele muda só neste computador."
      : "You can give it a name. It changes only on this computer.",
  mayRename: (): string =>
    now() === "pt"
      ? "Você pode dar outro nome; ele muda só neste computador."
      : "You can give it another name. It changes only on this computer.",
  itsName: (): string =>
    now() === "pt" ? "Nome do outro computador" : "The other computer's name",
  seeIt: (): string => (now() === "pt" ? "Ver na Ponte" : "See it in Computers"),
  openAgent: (): string => (now() === "pt" ? "Abrir um agente nele" : "Start an agent there"),
  seeAccount: (): string => (now() === "pt" ? "Ver a conta" : "See the account"),
  endsIn: ({ left }: { left: string }): string =>
    now() === "pt" ? `Acaba em ${left}` : `Ends in ${left}`,
};

export const joinStep = {
  found: (): string => (now() === "pt" ? "Achou o computador" : "Found the computer"),
  keys: (): string => (now() === "pt" ? "Trocou as chaves" : "Exchanged keys"),
  numbers: (): string => (now() === "pt" ? "Conferiu os números" : "Checked the numbers"),
  linked: (): string => (now() === "pt" ? "Abriu a ponte" : "Linked"),
  isDone: (): string => (now() === "pt" ? "feito" : "done"),
  isBad: (): string => (now() === "pt" ? "falhou" : "failed"),
  isOpen: (): string => (now() === "pt" ? "não se sabe" : "not clear"),
  isNow: (): string => (now() === "pt" ? "agora" : "now"),
  isAhead: (): string => (now() === "pt" ? "por fazer" : "to do"),
};

export const joinEnd = {
  inBoth: (): string => (now() === "pt" ? "Comece de novo nos dois." : "Start again on both."),
  nothing: (): string => (now() === "pt" ? "Nada foi ligado." : "Nothing was linked."),
  notEqual: (): string =>
    now() === "pt"
      ? "Os números não são iguais. Nada foi ligado."
      : "The numbers don't match. Nothing was linked.",
  stopNow: (): string =>
    now() === "pt"
      ? "Se você digitou certo, pare: alguém pode estar no meio da ligação."
      : "If you typed it right, stop: someone may be in the middle of the connection.",
  typedRight: (): string =>
    now() === "pt"
      ? "Se foi digitado certo, pare: alguém pode estar no meio da ligação."
      : "If it was typed right, stop: someone may be in the middle of the connection.",
  byMistake: (): string =>
    now() === "pt"
      ? "Se foi engano, comece de novo nos dois. Os números mudam."
      : "If it was a typo, start again on both. The numbers change.",
  wrongThere: (): string =>
    now() === "pt"
      ? "O número digitado no outro não é este. Nada foi ligado."
      : "The number typed on the other one isn't this one. Nothing was linked.",
  otherStopped: (): string =>
    now() === "pt" ? "O outro computador parou" : "The other computer stopped",
  expired: (): string => (now() === "pt" ? "Passaram os 5 minutos" : "The 5 minutes are up"),
  numbersExpired: (): string =>
    now() === "pt"
      ? "Os números venceram. Comece de novo nos dois."
      : "The numbers expired. Start again on both.",
  notConfirmed: (): string => (now() === "pt" ? "Você não confirmou" : "You didn't confirm"),
  wasCanceled: (): string =>
    now() === "pt"
      ? "A confirmação não foi feita. Comece de novo nos dois."
      : "The confirmation wasn't completed. Start again on both.",
  twoOthers: (): string =>
    now() === "pt"
      ? "Há outros dois se juntando agora"
      : "Two other computers are being added right now",
  oneAtATime: (): string =>
    now() === "pt"
      ? "Só dá um par de cada vez nesta conta. Se não é você, veja os computadores da conta."
      : "This account can add one pair at a time. If this isn't you, check the computers in the account.",
  enough: (): string => (now() === "pt" ? "Chega por hoje" : "Too many tries today"),
  tomorrow: (): string =>
    now() === "pt"
      ? "Foram muitas tentativas neste computador. Tente amanhã."
      : "There were too many tries on this computer. Try again tomorrow.",
  noServer: (): string =>
    now() === "pt" ? "Sem ligação com o servidor" : "No connection to the server",
  stillLinked: (): string =>
    now() === "pt"
      ? "Quem já está ligado continua ligado. Confira a internet."
      : "Computers that are already linked stay linked. Check the internet.",
  moving: (): string =>
    now() === "pt" ? "Há um agente mudando de computador" : "An agent is moving right now",
  waitMove: (): string =>
    now() === "pt"
      ? "Nada foi ligado. Espere ele chegar e junte de novo."
      : "Nothing was linked. Wait for it to arrive and add the computer again.",
  noAnswer: ({ lock }: { lock: string }): string =>
    now() === "pt" ? `O ${lock} não respondeu` : `${lock} didn't respond`,
  checkLock: (): string =>
    now() === "pt"
      ? "Nada foi ligado. Confira se ele está ativo neste computador e comece de novo nos dois."
      : "Nothing was linked. Check that it is on for this computer and start again on both.",
  forgotten: (): string =>
    now() === "pt" ? "Este computador foi esquecido" : "This computer was forgotten",
  forgottenBy: (): string =>
    now() === "pt"
      ? "Outro computador seu esqueceu este. Nada foi ligado."
      : "Another computer of yours forgot this one. Nothing was linked.",
  saidNo: (): string =>
    now() === "pt" ? "Você disse que não no outro computador" : "You said no on the other computer",
  differentLinks: (): string =>
    now() === "pt"
      ? "Os dois já têm pontes diferentes. Nada foi ligado."
      : "Each one already has its own links. Nothing was linked.",
  otherAccount: (): string =>
    now() === "pt"
      ? "As pontes daqui são de outra conta"
      : "The links here belong to another account",
  enterOther: (): string =>
    now() === "pt"
      ? "Entre nela de novo, ou use “Trocar de conta…” para começar com esta. Nada foi ligado."
      : "Sign in to that account again, or use “Switch account…” to start with this one. Nothing was linked.",
  oldHere: (): string =>
    now() === "pt" ? "A Bridge daqui é antiga" : "Bridge here is out of date",
  updateHere: (): string =>
    now() === "pt"
      ? "Nada foi ligado. Atualize a Bridge e tente de novo."
      : "Nothing was linked. Update Bridge and try again.",
  enterFirst: (): string => (now() === "pt" ? "Entre na conta primeiro" : "Sign in first"),
  bothNeed: (): string =>
    now() === "pt"
      ? "Os dois computadores precisam da mesma conta."
      : "Both computers need the same account.",
  failed: (): string => (now() === "pt" ? "Não deu para juntar" : "The computer wasn't added"),
  failedLine: (): string =>
    now() === "pt"
      ? "Nada foi ligado. Comece de novo nos dois."
      : "Nothing was linked. Start again on both.",
};

export const vouch = {
  ask: ({ server }: { server: string }): string =>
    now() === "pt"
      ? `Autorizar mais um computador em “${server}”?`
      : `Approve one more computer on “${server}”?`,
  aComputer: (): string => (now() === "pt" ? "um computador seu" : "one of your computers"),
  known: ({ name, server }: { name: string; server: string }): string =>
    now() === "pt"
      ? `“${name}” vai poder abrir e parar agentes em “${server}”.`
      : `“${name}” will be able to start and stop agents on “${server}”.`,
  unknown: ({ server }: { server: string }): string =>
    now() === "pt"
      ? `O computador novo vai poder abrir e parar agentes em “${server}”.`
      : `The new computer will be able to start and stop agents on “${server}”.`,
  confirmMac: ({ number }: { number: string }): string =>
    now() === "pt"
      ? `Confirme no aviso do macOS o número que você digitou: ${number}.`
      : `In the macOS prompt, confirm the number you typed: ${number}.`,
  confirm: ({ lock, number }: { lock: string; number: string }): string =>
    now() === "pt"
      ? `Confirme com o ${lock} o número que você digitou: ${number}.`
      : `Confirm with ${lock} the number you typed: ${number}.`,
  typeNew: (): string =>
    now() === "pt"
      ? "Digite o número que aparece no computador novo"
      : "Type the number shown on the new computer",
  notYou: (): string =>
    now() === "pt"
      ? "Se não foi você que pediu, escolha Não autorizar."
      : "If you didn't ask for this, choose Don't approve.",
  deny: (): string => (now() === "pt" ? "Não autorizar" : "Don't approve"),
  approve: (): string => (now() === "pt" ? "Autorizar" : "Approve"),
  elsewhere: (): string =>
    now() === "pt"
      ? "Já foi respondido em outro computador."
      : "Already answered on another computer.",
  tooLate: (): string => (now() === "pt" ? "O tempo acabou" : "Time is up"),
  startThere: (): string =>
    now() === "pt"
      ? "Nada foi ligado. Comece de novo no computador novo."
      : "Nothing was linked. Start again on the new computer.",
  gone: (): string => (now() === "pt" ? "Este pedido já acabou" : "This request has ended"),
  nothingHere: (): string =>
    now() === "pt" ? "Daqui, nada foi ligado." : "Nothing was linked from here.",
  notOpened: (): string =>
    now() === "pt" ? "Não deu para abrir a confirmação" : "The confirmation didn't open",
  unsure: (): string =>
    now() === "pt" ? "Não sei se a autorização chegou" : "It's not clear if the approval got there",
  lookThere: (): string =>
    now() === "pt"
      ? "Veja no computador novo se ele ficou ligado. Se não ficou, comece de novo nele."
      : "Check on the new computer if it got linked. If it didn't, start again there.",
  approved: (): string => (now() === "pt" ? "Autorizado" : "Approved"),
  mayOpen: ({ server }: { server: string }): string =>
    now() === "pt"
      ? `O computador novo já pode abrir agentes em ${server}.`
      : `The new computer can now start agents on ${server}.`,
  byMistake: (): string =>
    now() === "pt"
      ? "Se foi engano, comece de novo no computador novo. O número muda."
      : "If it was a typo, start again on the new computer. The number changes.",
  wasCanceled: (): string =>
    now() === "pt"
      ? "A confirmação não foi feita. Nada foi ligado. Comece de novo no computador novo."
      : "The confirmation wasn't completed. Nothing was linked. Start again on the new computer.",
  failed: (): string => (now() === "pt" ? "Não deu para autorizar" : "The approval didn't work"),
  onNamed: ({ name }: { name: string }): string =>
    now() === "pt" ? `em “${name}”` : `on “${name}”`,
  onMac: (): string => (now() === "pt" ? "no Mac" : "on your Mac"),
  onWindows: (): string => (now() === "pt" ? "no Windows" : "on Windows"),
  onLinux: (): string => (now() === "pt" ? "no Linux" : "on Linux"),
  onOther: (): string =>
    now() === "pt" ? "em outro computador seu" : "on another computer of yours",
  openThere: ({ place }: { place: string }): string =>
    now() === "pt"
      ? `Agora abra a Bridge ${place} e digite lá este número.`
      : `Now open Bridge ${place} and type this number there.`,
  takesOut: ({ name }: { name: string }): string =>
    now() === "pt"
      ? `Para o tirar de “${name}”, você confirma a seguir. Saem também os que ele deixou entrar lá.`
      : `To remove it from “${name}”, you confirm next. The ones it let in there leave too.`,
  leavesToo: ({ name, server }: { name: string; server: string }): string =>
    now() === "pt"
      ? `“${name}” também perde a ligação com “${server}”: entrou nele com o sim deste computador.`
      : `“${name}” also loses its link with “${server}”: it got in with this computer's approval.`,
  otherLeavesToo: ({ server }: { server: string }): string =>
    now() === "pt"
      ? `Outro computador seu também perde a ligação com “${server}”: entrou nele com o sim deste computador.`
      : `Another computer of yours also loses its link with “${server}”: it got in with this computer's approval.`,
};

export const startAgain = {
  named: ({ name }: { name: string }): string => (now() === "pt" ? `“${name}”` : `“${name}”`),
  theOther: (): string => (now() === "pt" ? "o outro" : "the other one"),
  anotherYours: (): string =>
    now() === "pt" ? "outro computador seu" : "another computer of yours",
  byAll: (): string =>
    now() === "pt"
      ? "Todos os seus computadores esqueceram este"
      : "All your computers forgot this one",
  tookOut: ({ by, here, from }: { by: string; here: string; from: string }): string =>
    now() === "pt" ? `“${by}” tirou ${here} de ${from}` : `“${by}” removed ${here} from ${from}`,
  byOther: (): string =>
    now() === "pt"
      ? "Outro computador seu esqueceu este"
      : "Another computer of yours forgot this one",
  byNamed: ({ name }: { name: string }): string =>
    now() === "pt" ? `“${name}” esqueceu este computador` : `“${name}” forgot this computer`,
  fromZero: (): string =>
    now() === "pt"
      ? "Para juntar de novo, ele começa do zero: as pontes daqui caem e você entra na conta de novo. Os agentes continuam."
      : "To add it again, it starts over: the links here go away and you sign in again. The agents keep going.",
  notYouAll: ({ it }: { it: string }): string =>
    now() === "pt"
      ? `Se não foi você, esqueça ${it} primeiro. Depois, comece do zero.`
      : `If this wasn't you, forget ${it} first. Then start over.`,
  notYou: ({ it }: { it: string }): string =>
    now() === "pt"
      ? `Se não foi você, esqueça ${it}. Continuam as pontes com quem ainda não esqueceu este computador.`
      : `If this wasn't you, forget ${it}. The links with computers that haven't forgotten this one stay.`,
  receivesOnly: ({ it }: { it: string }): string =>
    now() === "pt"
      ? `Ele só recebe agentes, por isso este computador continua na sua conta. Esqueça ${it} aqui também.`
      : `It is receive-only, so this computer stays in your account. Forget ${it} here too.`,
  runThere: (): string =>
    now() === "pt"
      ? "Para juntar os dois de novo, rode nele `bridge-host start-over` e depois `bridge-host join`."
      : "To add the two again, run `bridge-host start-over` there, and then `bridge-host join`.",
  forget: ({ it }: { it: string }): string => (now() === "pt" ? `Esquecer ${it}` : `Forget ${it}`),
  start: (): string => (now() === "pt" ? "Começar do zero" : "Start over"),
};

export const forgetting = {
  some: (): string => (now() === "pt" ? "Um computador" : "A computer"),
  wasForgotten: ({ name }: { name: string }): string =>
    now() === "pt" ? `${name} foi esquecido.` : `${name} was forgotten.`,
  oneWaits: ({ name, others }: { name: string; others: string }): string =>
    now() === "pt"
      ? `${name} foi esquecido. Ainda não soube: ${others}.`
      : `${name} was forgotten. Hasn't heard yet: ${others}.`,
  manyWait: ({ name, others }: { name: string; others: string }): string =>
    now() === "pt"
      ? `${name} foi esquecido. Ainda não souberam: ${others}.`
      : `${name} was forgotten. Haven't heard yet: ${others}.`,
  ask: ({ name }: { name: string }): string =>
    now() === "pt" ? `Esquecer “${name}”?` : `Forget “${name}”?`,
  begin: (): string => (now() === "pt" ? "Esquecer…" : "Forget…"),
  forget: (): string => (now() === "pt" ? "Esquecer" : "Forget"),
  which: ({ entered }: { entered: string }): string =>
    now() === "pt" ? `É o que ${entered}.` : `It's the one that ${entered}.`,
  dropsNow: (): string =>
    now() === "pt"
      ? "A ligação cai agora, e ele só volta se você juntar os dois de novo."
      : "The link drops now, and it only comes back if you add the two again.",
  agentsStay: (): string =>
    now() === "pt"
      ? "Os agentes já abertos nele continuam lá."
      : "The agents already running there stay there.",
  othersToo: (): string =>
    now() === "pt"
      ? "Os seus outros computadores também o esquecem, assim que souberem."
      : "Your other computers forget it too, as soon as they hear about it.",
  details: (): string => (now() === "pt" ? "Mais detalhes" : "More details"),
  selling: ({ name }: { name: string }): string =>
    now() === "pt"
      ? `Vai vender ou dar “${name}”? Antes, apague tudo o que está nele.`
      : `Selling or giving away “${name}”? Erase everything on it first.`,
  doingWaits: ({ name }: { name: string }): string =>
    now() === "pt"
      ? `Um pedido no ${name} espera a sua resposta.`
      : `A request on ${name} is waiting for your answer.`,
  doingGoes: ({ name }: { name: string }): string =>
    now() === "pt"
      ? `Um pedido no ${name} ainda está em andamento.`
      : `A request on ${name} is still in progress.`,
  doingOver: ({ name }: { name: string }): string =>
    now() === "pt"
      ? `Um pedido no ${name} terminou. Veja o resultado.`
      : `A request on ${name} finished. See the result.`,
  doingDraft: ({ name }: { name: string }): string =>
    now() === "pt"
      ? `Você começou uma mensagem para um agente do ${name}.`
      : `You started a message to an agent on ${name}.`,
  inAccount: ({ name }: { name: string }): string =>
    now() === "pt" ? `${name} na sua conta` : `${name} in your account`,
  isCut: ({ name }: { name: string }): string =>
    now() === "pt"
      ? `A ponte pela internet com o ${name} está parada.`
      : `The link over the internet with ${name} is stopped.`,
  alsoThere: ({ name }: { name: string }): string =>
    now() === "pt"
      ? `O ${name} também está na sua conta: a Bridge chega a ele fora de casa.`
      : `${name} is also in your account: Bridge can reach it on any network.`,
  show: (): string => (now() === "pt" ? "Ver" : "Show"),
};

export const hub = {
  looking: (): string => (now() === "pt" ? "Procurando…" : "Searching…"),
  silent: (): string => (now() === "pt" ? "Não responde agora" : "Not responding now"),
  noClaude: (): string => (now() === "pt" ? "Falta o Claude" : "Claude Code is missing"),
  joinedToday: ({ clock }: { clock: string }): string =>
    now() === "pt" ? `entrou hoje, ${clock}` : `joined today, ${clock}`,
  joinedOn: ({ day }: { day: string }): string =>
    now() === "pt" ? `entrou em ${day}` : `joined on ${day}`,
  aMac: (): string => (now() === "pt" ? "Um Mac" : "A Mac"),
  aWindows: (): string => (now() === "pt" ? "Um Windows" : "A Windows computer"),
  aLinux: (): string => (now() === "pt" ? "Um Linux" : "A Linux computer"),
  other: (): string => (now() === "pt" ? "Outro computador" : "Another computer"),
  agoLess: (): string =>
    now() === "pt" ? "Visto há menos de 1 minuto" : "Seen less than 1 minute ago",
  agoMinutes: ({ count }: { count: number }): string =>
    count === 1
      ? now() === "pt"
        ? `Visto há ${count} minuto`
        : `Seen ${count} minute ago`
      : now() === "pt"
        ? `Visto há ${count} minutos`
        : `Seen ${count} minutes ago`,
  agoHours: ({ count }: { count: number }): string =>
    count === 1
      ? now() === "pt"
        ? `Visto há ${count} hora`
        : `Seen ${count} hour ago`
      : now() === "pt"
        ? `Visto há ${count} horas`
        : `Seen ${count} hours ago`,
  agoDays: ({ count }: { count: number }): string =>
    count === 1
      ? now() === "pt"
        ? `Visto há ${count} dia`
        : `Seen ${count} day ago`
      : now() === "pt"
        ? `Visto há ${count} dias`
        : `Seen ${count} days ago`,
  direct: (): string => (now() === "pt" ? "Ligado direto" : "Linked directly"),
  byInternet: (): string => (now() === "pt" ? "Ligado pela internet" : "Linked over the internet"),
  bySsh: (): string => (now() === "pt" ? "Na rede de casa" : "Linked over SSH"),
  noServer: (): string =>
    now() === "pt"
      ? "Sem ligação com o servidor. Confira a internet. Enquanto isso, os seus computadores continuam se achando, menos o que mudar de rede."
      : "No connection to the server. Check the internet. Meanwhile your computers can still find each other, except one that changes networks.",
  clocks: ({ name }: { name: string }): string =>
    now() === "pt"
      ? `A hora deste computador e a de ${name} não batem. Acerte os dois relógios para eles se ligarem.`
      : `The time on this computer and on ${name} don't match. Set both clocks right so they can link.`,
  noAccount: (): string =>
    now() === "pt"
      ? "Este computador está sem conta. Entre de novo para ligar os seus computadores."
      : "This computer is signed out. Sign in again to link your computers.",
  otherAccount: (): string =>
    now() === "pt"
      ? "As pontes deste computador são de outra conta. Entre nela de novo, ou use “Trocar de conta…” para começar com esta."
      : "This computer's links belong to another account. Sign in to that account again, or use “Switch account…” to start with this one.",
  until: ({ day }: { day: string }): string =>
    now() === "pt"
      ? `Entre de novo na sua conta até o dia ${day}. Até lá, os seus computadores continuam ligados.`
      : `Sign in again by ${day}. Until then, your computers stay linked.`,
  enterAccount: (): string => (now() === "pt" ? "Entre na conta" : "Sign in"),
  fromOther: (): string => (now() === "pt" ? "De outra conta" : "From another account"),
  openProfile: (): string => (now() === "pt" ? "Abrir o Perfil" : "Open Profile"),
  enter: (): string => (now() === "pt" ? "Entrar" : "Sign in"),
  firstMeeting: (): string =>
    now() === "pt" ? "Esperando o primeiro encontro" : "Waiting to meet for the first time",
  keepBoth: (): string =>
    now() === "pt"
      ? "Deixe os dois ligados e com internet"
      : "Keep both on and connected to the internet",
  noLink: (): string => (now() === "pt" ? "Sem ponte" : "Not linked"),
  tied: ({ names }: { names: string }): string =>
    now() === "pt" ? `Ligado a ${names}` : `Linked to ${names}`,
  tiedMore: ({ names, more }: { names: string; more: string }): string =>
    now() === "pt" ? `Ligado a ${names} e mais ${more}` : `Linked to ${names} and ${more} more`,
  awayTitle: (): string =>
    now() === "pt" ? "O Windows está ligado pela internet" : "Windows is linked over the internet",
  awayLine: (): string =>
    now() === "pt"
      ? "Ele não responde pela rede de casa. Os agentes dele aparecem aqui embaixo."
      : "It isn't answering over SSH. Its agents are shown below.",
};

export const homeLink = {
  maybeWindows: (): string =>
    now() === "pt"
      ? "Se este é o Windows de casa, este Mac ainda consegue abrir e parar agentes nele pela rede de casa."
      : "If this is the Windows computer you linked over SSH, this Mac can still start and stop agents there over SSH.",
  maybeMac: (): string =>
    now() === "pt"
      ? "Se este é o Mac de casa, este Windows ainda consegue abrir e parar agentes nele pela rede de casa."
      : "If this is the Mac you linked over SSH, this Windows computer can still start and stop agents there over SSH.",
  windowsParked: (): string =>
    now() === "pt"
      ? "Os agentes do Windows estão estacionados. Religue-os antes, ou no próprio Windows."
      : "The agents on Windows are paused. Resume them first, or on Windows itself.",
  stuckNamed: ({ names }: { names: string }): string =>
    now() === "pt"
      ? `Não se sabe em que computador ficou: ${names}. O que estava guardado aqui continua guardado.`
      : `It's not clear which computer has: ${names}. What was kept here stays kept.`,
  stuckSome: (): string =>
    now() === "pt"
      ? "Uma mudança parou no meio, e não se sabe em que computador o agente ficou. O que estava guardado continua guardado."
      : "A move stopped halfway, and it's not clear which computer has the agent. What was kept stays kept.",
  busyWindows: (): string =>
    now() === "pt"
      ? "Espere acabar o que está em andamento com o Windows."
      : "Wait for what is in progress with Windows to finish.",
  busyMac: (): string =>
    now() === "pt"
      ? "Espere acabar o que está em andamento com o Mac."
      : "Wait for what is in progress with your Mac to finish.",
  finishNamed: ({ names }: { names: string }): string =>
    now() === "pt"
      ? `Acabe primeiro a mudança de ${names}, na aba Ponte: sem a rede de casa, a Bridge não a consegue desfazer.`
      : `First finish moving ${names}, in the Computers tab: without the SSH link, Bridge can't undo it.`,
  finishOnMac: (): string =>
    now() === "pt"
      ? "Acabe primeiro, no Mac, a mudança que parou no meio: sem a rede de casa, a Bridge não a consegue desfazer."
      : "First finish, on your Mac, the move that stopped halfway: without the SSH link, Bridge can't undo it.",
  endsWindows: (): string =>
    now() === "pt"
      ? "A Bridge deixa também de usar a rede de casa com ele: não vai mais trazer, mandar nem liberar o Windows por aqui."
      : "Bridge also stops using the SSH link with it: no more moving agents or pausing Windows from here.",
  endsMac: (): string =>
    now() === "pt"
      ? "A Bridge deixa também de usar a rede de casa com ele: não vai mais trazer, mandar nem desligar os agentes do Mac por aqui."
      : "Bridge also stops using the SSH link with it: no more moving or pausing your Mac's agents from here.",
  helloLeaves: (): string =>
    now() === "pt"
      ? "Se você cadastrou o Windows Hello deste Windows, este Mac deixa de o aceitar."
      : "If you registered this computer's Windows Hello, this Mac stops accepting it.",
  helloErased: (): string =>
    now() === "pt"
      ? "A chave do Windows Hello que aprova os pedidos ao Mac é apagada."
      : "The Windows Hello key that approves requests to your Mac is deleted.",
  sshStays: (): string =>
    now() === "pt"
      ? "O acesso por ssh que você configurou continua no Windows. A Bridge não o apaga."
      : "The SSH access you set up stays on Windows. Bridge doesn't delete it.",
  sshStaysHere: (): string =>
    now() === "pt"
      ? "O acesso por ssh que você configurou neste Windows continua. A Bridge não o apaga."
      : "The SSH access you set up on this Windows computer stays. Bridge doesn't delete it.",
  title: (): string =>
    now() === "pt" ? "A Bridge não usa a rede de casa" : "Bridge isn't using the SSH link",
  windowsAsIs: (): string =>
    now() === "pt"
      ? "Os agentes do Windows ficam como estão, no próprio Windows."
      : "The agents on Windows stay as they are, on Windows itself.",
  macAsIs: (): string =>
    now() === "pt"
      ? "Os agentes do Mac ficam como estão, no próprio Mac."
      : "The agents on your Mac stay as they are, on the Mac itself.",
  closedMac: (): string =>
    now() === "pt"
      ? "A Bridge não usa o acesso de casa ao Mac."
      : "Bridge isn't using the SSH link to your Mac.",
  reason: (): string =>
    now() === "pt"
      ? "voltar a usar a rede de casa com o Windows"
      : "use the SSH link with Windows again",
  notConfirmed: (): string =>
    now() === "pt"
      ? "Não foi confirmado. A Bridge continua sem usar a rede de casa."
      : "It wasn't confirmed. Bridge is still not using the SSH link.",
  notKept: (): string =>
    now() === "pt"
      ? "Não consegui gravar isso. Tente de novo."
      : "Bridge couldn't save that. Try again.",
  notReopened: (): string =>
    now() === "pt"
      ? "Não consegui voltar a usar a rede de casa. Tente de novo."
      : "Bridge couldn't go back to the SSH link. Try again.",
  notClosed: (): string =>
    now() === "pt"
      ? "Não consegui gravar que a Bridge deixa de usar a rede de casa: ela ainda a usa. Reabra a Bridge para tentar de novo."
      : "Bridge couldn't save that it stops using the SSH link, so it is still using it. Reopen Bridge to try again.",
  keyLeftMac: (): string =>
    now() === "pt"
      ? "A Bridge já não usa a rede de casa, mas não consegui tirar a chave do Windows Hello deste Mac. Ela sai antes de você voltar a usar."
      : "Bridge no longer uses the SSH link, but it couldn't remove the Windows Hello key from this Mac. The key is removed before you use the link again.",
  keyLeftWindows: (): string =>
    now() === "pt"
      ? "A Bridge já não usa a rede de casa, mas não consegui apagar a chave do Windows Hello. Ela sai antes de você voltar a usar."
      : "Bridge no longer uses the SSH link, but it couldn't delete the Windows Hello key. The key is deleted before you use the link again.",
  willStop: (): string =>
    now() === "pt"
      ? "A Bridge deixa de usar a rede de casa com ele assim que acabar o que está em andamento."
      : "Bridge stops using the SSH link with it as soon as what is in progress finishes.",
  hasStopped: (): string =>
    now() === "pt"
      ? "A Bridge deixou de usar a rede de casa com ele."
      : "Bridge stopped using the SSH link with it.",
  theWindows: (): string => (now() === "pt" ? "O Windows" : "Windows"),
  theMac: (): string => (now() === "pt" ? "O Mac" : "Your Mac"),
  forgotHere: ({ who, here, stops }: { who: string; here: string; stops: string }): string =>
    now() === "pt" ? `${who} esqueceu ${here}. ${stops}` : `${who} forgot ${here}. ${stops}`,
  forgottenElsewhere: ({ who, stops }: { who: string; stops: string }): string =>
    now() === "pt"
      ? `${who} foi esquecido em outro computador seu. ${stops}`
      : `${who} was forgotten on another computer of yours. ${stops}`,
  also: (): string => (now() === "pt" ? "Usar também a rede de casa" : "Use the SSH link too"),
  again: (): string => (now() === "pt" ? "Voltar a usar" : "Use again"),
};

export const stopped = {
  word: (): string => (now() === "pt" ? "Ponte parada" : "Link stopped"),
  needsUpdate: (): string => (now() === "pt" ? "Precisa de atualização" : "Needs an update"),
  fullThere: (): string => (now() === "pt" ? "Disco cheio" : "Disk full"),
  fullHere: (): string => (now() === "pt" ? "Disco cheio aqui" : "Disk full here"),
  twoOfIt: (): string =>
    now() === "pt"
      ? "Há duas cópias deste computador, ou ele voltou a uma versão antiga. A Bridge parou de falar com ele. Os agentes que estão lá continuam rodando."
      : "There are two copies of this computer, or it went back to an older version. Bridge stopped talking to it. The agents there keep running.",
  oneWentBack: ({ there }: { there: string }): string =>
    now() === "pt"
      ? `Este computador ou “${there}” voltou a uma versão antiga. A Bridge parou de falar com ele. Os agentes que estão lá continuam rodando.`
      : `This computer or “${there}” went back to an older version. Bridge stopped talking to it. The agents there keep running.`,
  unreadable: (): string =>
    now() === "pt"
      ? "Não dá para ler o que os dois guardaram sobre esta ponte. A Bridge parou de falar com ele. Os agentes que estão lá continuam rodando."
      : "What the two kept about this link can't be read. Bridge stopped talking to it. The agents there keep running.",
  olderThere: ({ there }: { there: string }): string =>
    now() === "pt"
      ? `A Bridge de “${there}” está em uma versão antiga. Atualize a Bridge dele para voltar a usar.`
      : `Bridge on “${there}” is out of date. Update it there to use the link again.`,
  noDiskThere: ({ there }: { there: string }): string =>
    now() === "pt"
      ? `O disco de “${there}” não deixa gravar. Libere espaço nele.`
      : `The disk on “${there}” can't be written to. Free some space there.`,
  noDiskHere: (): string =>
    now() === "pt"
      ? "O disco deste computador não deixa gravar. Libere espaço nele."
      : "This computer's disk can't be written to. Free some space on it.",
  ifCopied: (): string =>
    now() === "pt"
      ? "Se você fez uma cópia, desligue a que não quer antes de juntar outra vez. Depois esqueça este computador aqui. Nele, rode `bridge-host start-over` e, em seguida, `bridge-host join`."
      : "If you made a copy, turn off the one you don't want before adding it again. Then forget this computer here. On it, run `bridge-host start-over` and then `bridge-host join`.",
  toUseAgain: (): string =>
    now() === "pt"
      ? "Para voltar a usar: esqueça este computador aqui. Nele, rode `bridge-host start-over` e, em seguida, `bridge-host join`."
      : "To use it again, forget this computer here. On it, run `bridge-host start-over` and then `bridge-host join`.",
};

export const panel = {
  looking: (): string => (now() === "pt" ? "Procurando os agentes…" : "Looking for the agents…"),
  onAndEmpty: (): string =>
    now() === "pt" ? "Ligada. Nenhum agente aberto." : "Linked. No agents running.",
  empty: (): string => (now() === "pt" ? "Nenhum agente aberto." : "No agents running."),
  send: (): string => (now() === "pt" ? "Levar daqui" : "Move from here"),
  noneToSend: (): string =>
    now() === "pt" ? "Nenhum agente daqui pode ir agora" : "No agent here can move right now",
  sendHelp: ({ there }: { there: string }): string =>
    now() === "pt"
      ? `Leva um agente deste computador para ${there}`
      : `Move an agent from this computer to ${there}`,
  agent: (): string => (now() === "pt" ? "Agente" : "Agent"),
  openHelp: ({ there }: { there: string }): string =>
    now() === "pt" ? `Abre um agente em ${there}` : `Start an agent on ${there}`,
  resumeFirst: (): string => (now() === "pt" ? "Religar antes" : "Resume first"),
  keepTheirs: (): string => (now() === "pt" ? "Ficar com o de lá" : "Keep the one there"),
  saw: (): string => (now() === "pt" ? "Já vi" : "Got it"),
  setAside: (): string => (now() === "pt" ? "Deixar de lado" : "Set aside"),
  turnOn: (): string => (now() === "pt" ? "Ligar" : "Resume"),
  turnOnAnyway: (): string => (now() === "pt" ? "Ligar aqui mesmo assim" : "Resume here anyway"),
  cancelMove: (): string => (now() === "pt" ? "Cancelar a mudança" : "Cancel the move"),
  takeBack: (): string => (now() === "pt" ? "Ligar aqui" : "Resume here"),
  keepMine: (): string => (now() === "pt" ? "Ficar com o daqui" : "Keep the one here"),
  opensMac: (): string =>
    now() === "pt" ? "Abrir a Bridge quando este Mac ligar?" : "Open Bridge when this Mac starts?",
  opensHere: (): string =>
    now() === "pt"
      ? "Abrir a Bridge quando este computador ligar?"
      : "Open Bridge when this computer starts?",
  opensMacWhy: (): string =>
    now() === "pt"
      ? "Os seus outros computadores só veem este enquanto a Bridge estiver aberta. Ela abre na barra de menus, sem janela."
      : "Your other computers only see this one while Bridge is open. It opens in the menu bar, without a window.",
  opensHereWhy: (): string =>
    now() === "pt"
      ? "Os seus outros computadores só veem este enquanto a Bridge estiver aberta. Ela abre na bandeja, sem janela."
      : "Your other computers only see this one while Bridge is open. It opens in the system tray, without a window.",
  notNow: (): string => (now() === "pt" ? "Agora não" : "Not now"),
  openSettings: (): string =>
    now() === "pt" ? "Abrir os Ajustes do Sistema" : "Open System Settings",
  openWithMac: (): string => (now() === "pt" ? "Abrir com o Mac" : "Open at login"),
  openWithWindows: (): string => (now() === "pt" ? "Abrir com o Windows" : "Open at startup"),
  openFailed: (): string =>
    now() === "pt"
      ? "O Windows não deixou mudar isto agora. Tente de novo."
      : "Windows didn't allow this change. Try again.",
  moving: (): string => (now() === "pt" ? "mudando de computador" : "moving"),
  waiting: (): string =>
    now() === "pt" ? "Mensagens esperando ele terminar" : "Messages waiting for it to finish",
  inTerminal: (): string => (now() === "pt" ? "num terminal" : "in a terminal"),
  oldLess: (): string =>
    now() === "pt"
      ? "Vistos há menos de 1 minuto. Podem ter mudado."
      : "Seen less than 1 minute ago. They may have changed.",
  oldMinutes: ({ count }: { count: number }): string =>
    count === 1
      ? now() === "pt"
        ? `Vistos há ${count} minuto. Podem ter mudado.`
        : `Seen ${count} minute ago. They may have changed.`
      : now() === "pt"
        ? `Vistos há ${count} minutos. Podem ter mudado.`
        : `Seen ${count} minutes ago. They may have changed.`,
  oldHours: ({ count }: { count: number }): string =>
    count === 1
      ? now() === "pt"
        ? `Vistos há ${count} hora. Podem ter mudado.`
        : `Seen ${count} hour ago. They may have changed.`
      : now() === "pt"
        ? `Vistos há ${count} horas. Podem ter mudado.`
        : `Seen ${count} hours ago. They may have changed.`,
  oldDays: ({ count }: { count: number }): string =>
    count === 1
      ? now() === "pt"
        ? `Vistos há ${count} dia. Podem ter mudado.`
        : `Seen ${count} day ago. They may have changed.`
      : now() === "pt"
        ? `Vistos há ${count} dias. Podem ter mudado.`
        : `Seen ${count} days ago. They may have changed.`,
  onlyThere: (): string =>
    now() === "pt"
      ? "Só dá pra mexer nele no terminal onde está aberto"
      : "You can only control it in the terminal where it is open",
  bring: ({ agent }: { agent: string }): string =>
    now() === "pt" ? `Trazer “${agent}” pra cá` : `Move “${agent}” here`,
  write: ({ agent }: { agent: string }): string =>
    now() === "pt" ? `Mandar mensagem a “${agent}”` : `Send “${agent}” a message`,
  stop: ({ agent }: { agent: string }): string =>
    now() === "pt" ? `Parar “${agent}”` : `Stop “${agent}”`,
  askStop: ({ agent, there }: { agent: string; there: string }): string =>
    now() === "pt" ? `Parar “${agent}” em ${there}?` : `Stop “${agent}” on ${there}?`,
  stopGo: (): string => (now() === "pt" ? "Parar" : "Stop"),
  stopNote: (): string =>
    now() === "pt"
      ? "Ele para agora. A conversa fica guardada."
      : "It stops now. The conversation is kept.",
  messageTo: ({ agent }: { agent: string }): string =>
    now() === "pt" ? `Mensagem pra ${agent}` : `Message to ${agent}`,
  message: (): string => (now() === "pt" ? "Mensagem" : "Message"),
  sendMessage: (): string => (now() === "pt" ? "Enviar" : "Send"),
  sendKeys: (): string => (now() === "pt" ? "Envia a mensagem (⌘↩)" : "Send the message (⌘↩)"),
  openTitle: ({ there }: { there: string }): string =>
    now() === "pt" ? `Novo agente em ${there}` : `New agent on ${there}`,
  sendTitle: ({ agent, there }: { agent: string; there: string }): string =>
    now() === "pt" ? `Levar “${agent}” para ${there}` : `Move “${agent}” to ${there}`,
  openNote: ({ there }: { there: string }): string =>
    now() === "pt"
      ? `Abre em segundo plano em ${there}, com um preset e uma pasta de lá.`
      : `Starts in the background on ${there}, with a preset and a folder from there.`,
  bringNote: ({ agent, there }: { agent: string; there: string }): string =>
    now() === "pt"
      ? `“${agent}” vai parar em ${there} e continuar aqui, na mesma conversa.`
      : `“${agent}” stops on ${there} and continues here, in the same conversation.`,
  sendNote: ({ agent, there }: { agent: string; there: string }): string =>
    now() === "pt"
      ? `“${agent}” vai parar aqui e continuar em ${there}, na mesma conversa.`
      : `“${agent}” stops here and continues on ${there}, in the same conversation.`,
  openGo: (): string => (now() === "pt" ? "Abrir" : "Start"),
  seeHere: (): string => (now() === "pt" ? "Ver aqui" : "See it here"),
  bringGo: (): string => (now() === "pt" ? "Trazer" : "Move here"),
  sendGo: (): string => (now() === "pt" ? "Levar" : "Move"),
  preset: (): string => (now() === "pt" ? "Preset" : "Preset"),
  chooseOne: (): string => (now() === "pt" ? "Escolha um" : "Choose one"),
  noConfirm: (): string =>
    now() === "pt" ? "Age sem pedir confirmação" : "Works without asking for confirmation",
  folder: (): string => (now() === "pt" ? "Pasta" : "Folder"),
  standard: (): string => (now() === "pt" ? "Pasta padrão" : "Default folder"),
  name: (): string => (now() === "pt" ? "Nome" : "Name"),
  firstMessage: (): string => (now() === "pt" ? "Mensagem inicial" : "First message"),
  optional: (): string =>
    now() === "pt"
      ? "Opcional. Vazia, o agente abre e espera."
      : "Optional. If empty, the agent starts and waits.",
  subtitle: ({ name }: { name: string }): string =>
    now() === "pt"
      ? `Os agentes de ${name}, vistos daqui.`
      : `The agents on ${name}, seen from here.`,
};

export const firstJoin = {
  title: (): string =>
    now() === "pt" ? "Nenhum outro computador ainda" : "No other computers yet",
  line: (): string =>
    now() === "pt"
      ? "Junte outro computador para abrir agentes nele e mudá-los de um para o outro."
      : "Add another computer to start agents on it and move them between the two.",
  whenLinked: (): string =>
    now() === "pt"
      ? "Os agentes dos seus outros computadores aparecem aqui quando eles estiverem ligados."
      : "Agents on your other computers show here once they are linked.",
  choose: (): string =>
    now() === "pt"
      ? "Escolha um computador para ver os agentes dele."
      : "Choose a computer to see its agents.",
  button: (): string => (now() === "pt" ? "Juntar computador" : "Add computer"),
  onThisMac: ({ agents }: { agents: string }): string =>
    now() === "pt" ? `Este Mac · ${agents}` : `This Mac · ${agents}`,
};
