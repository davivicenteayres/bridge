import { now } from "./language.ts";

export const profilePage = {
  lastTime: ({ site }: { site: string }): string =>
    now() === "pt"
      ? `Da última vez você entrou com ${site}, e o servidor já não o aceita. Entrar de outra forma abre outra conta.`
      : `Last time you signed in with ${site}, and the server no longer accepts it. Signing in another way opens a different account.`,
  thisMac: (): string => (now() === "pt" ? "Este Mac" : "This Mac"),
  thisWindows: (): string => (now() === "pt" ? "Este Windows" : "This Windows computer"),
  another: (): string => (now() === "pt" ? "Outro computador" : "Another computer"),
  saysMac: (): string => (now() === "pt" ? "Diz ser um Mac." : "Says it is a Mac."),
  saysWindows: (): string =>
    now() === "pt" ? "Diz ser um Windows." : "Says it is a Windows computer.",
  saysLinux: (): string => (now() === "pt" ? "Diz ser um Linux." : "Says it is a Linux computer."),
  byCodeToday: ({ clock }: { clock: string }): string =>
    now() === "pt"
      ? `entrou por código, no terminal, hoje, ${clock}`
      : `joined with a code, in the terminal, today, ${clock}`,
  byCodeOn: ({ day }: { day: string }): string =>
    now() === "pt"
      ? `entrou por código, no terminal, em ${day}`
      : `joined with a code, in the terminal, on ${day}`,
  youAreHere: (): string => (now() === "pt" ? "você está aqui" : "you are here"),
  forgotten: (): string => (now() === "pt" ? "esquecido" : "forgotten"),
  linked: (): string => (now() === "pt" ? "com ponte" : "linked"),
  linkedToYours: (): string =>
    now() === "pt" ? "ligado a outro seu" : "linked to another of yours",
  notLinked: (): string => (now() === "pt" ? "sem ponte" : "not linked"),
  forgottenByAnother: (): string =>
    now() === "pt" ? "Esquecido por outro computador" : "Forgotten by another computer",
  ofSite: ({ site }: { site: string }): string => (now() === "pt" ? `do ${site}` : `on ${site}`),
  inSite: ({ site }: { site: string }): string => (now() === "pt" ? `no ${site}` : `on ${site}`),
  opening: ({ site }: { site: string }): string =>
    now() === "pt" ? `Abrindo o ${site}…` : `Opening ${site}…`,
  inBrowser: (): string =>
    now() === "pt"
      ? "Termine de entrar no navegador. Esta tela espera por você."
      : "Finish signing in in the browser. This screen waits for you.",
  leftOld: (): string =>
    now() === "pt" ? "Este computador saiu da conta antiga" : "This computer left the old account",
  stillListed: (): string =>
    now() === "pt"
      ? "O servidor não respondeu, e ele ainda aparece na conta antiga."
      : "The server didn't answer, and it still shows in the old account.",
  forgetFirst: (): string =>
    now() === "pt"
      ? "Nos seus outros computadores ele ainda aparece, sem ligação. Escolha Esquecer nele, em cada um, antes de juntar de novo."
      : "It still shows on your other computers, not linked. Choose Forget on it, on each one, before linking again.",
  sameAccount: (): string =>
    now() === "pt"
      ? "Entre com a mesma conta em todos os seus computadores, e eles se encontram."
      : "Sign in with the same account on all your computers, and they find each other.",
  without: (): string =>
    now() === "pt"
      ? "Sem entrar, a Bridge só chega aos outros computadores pela rede de casa."
      : "Without signing in, Bridge only reaches your other computers over SSH.",
  enterYours: (): string => (now() === "pt" ? "Entre na sua conta" : "Sign in to your account"),
  enterWith: ({ site }: { site: string }): string =>
    now() === "pt" ? `Entrar com ${site}` : `Sign in with ${site}`,
  change: (): string => (now() === "pt" ? "Trocar de conta…" : "Switch account…"),
  openLog: (): string => (now() === "pt" ? "Abrir o log" : "Open the log"),
  yours: (): string => (now() === "pt" ? "A sua conta" : "Your account"),
  you: (): string => (now() === "pt" ? "Você" : "You"),
  noServer: (): string =>
    now() === "pt"
      ? "Sem contato com o servidor. O que é deste computador continua funcionando."
      : "No connection to the server. Everything on this computer keeps working.",
  notOpened: (): string =>
    now() === "pt"
      ? "Não deu para abrir a sua conta agora. A Bridge tenta de novo sozinha."
      : "Your account couldn't be opened right now. Bridge tries again on its own.",
  talking: (): string => (now() === "pt" ? "Falando com o servidor…" : "Contacting the server…"),
  choosePhoto: (): string => (now() === "pt" ? "Trocar foto…" : "Change photo…"),
  accountPhoto: (): string => (now() === "pt" ? "Usar a da conta" : "Use the account's photo"),
  removePhoto: (): string => (now() === "pt" ? "Tirar a foto" : "Remove photo"),
  photoNotOpened: (): string =>
    now() === "pt"
      ? "Não consegui abrir essa imagem. Escolha outra."
      : "Bridge couldn't open that image. Choose another one.",
  photoTooBig: (): string =>
    now() === "pt" ? "Essa imagem é grande demais." : "That image is too large.",
  nickname: (): string => (now() === "pt" ? "Apelido" : "Nickname"),
  nicknameLine: (): string =>
    now() === "pt"
      ? "É assim que os seus computadores mostram você."
      : "This is how your computers show you.",
  signedInWith: ({ site }: { site: string }): string =>
    now() === "pt" ? `Entrou com o ${site}` : `Signed in with ${site}`,
  twoSteps: ({ sites }: { sites: string }): string =>
    now() === "pt"
      ? `Ligue a verificação em duas etapas ${sites}, se ainda não ligou.`
      : `Turn on two-step verification ${sites}, if you haven't yet.`,
  leave: (): string => (now() === "pt" ? "Sair…" : "Sign out…"),
  computers: (): string =>
    now() === "pt" ? "Computadores nesta conta" : "Computers in this account",
  notMe: (): string => (now() === "pt" ? "Não fui eu" : "This wasn't me"),
  deleteAccount: (): string => (now() === "pt" ? "Apagar a conta" : "Delete the account"),
  deleteLine: (): string =>
    now() === "pt"
      ? "Tira do nosso servidor tudo o que ele guarda da sua conta. Fica só um número sem nome, por 30 dias, para avisar os seus computadores."
      : "Removes everything our server keeps about your account. Only a number with no name stays, for 30 days, to tell your computers.",
  delete: (): string => (now() === "pt" ? "Apagar…" : "Delete…"),
  deleteIt: (): string => (now() === "pt" ? "Apagar a conta…" : "Delete the account…"),
  open: ({ site }: { site: string }): string =>
    now() === "pt" ? `Abrir o ${site}` : `Open ${site}`,
  blocked: (): string => (now() === "pt" ? "Esta conta está bloqueada" : "This account is blocked"),
  blockedAsk: ({ sites }: { sites: string }): string =>
    now() === "pt"
      ? `Dois computadores se esqueceram um ao outro. Troque a senha ${sites} e peça para apagar a conta: em 7 dias ela recomeça limpa. Os que não foram esquecidos continuam ligados.`
      : `Two computers forgot each other. Change your password ${sites} and ask to delete the account: in 7 days it starts over clean. The ones that weren't forgotten stay linked.`,
  blockedMarked: ({ sites }: { sites: string }): string =>
    now() === "pt"
      ? `Dois computadores se esqueceram um ao outro. Troque a senha ${sites}. Os que não foram esquecidos continuam ligados.`
      : `Two computers forgot each other. Change your password ${sites}. The ones that weren't forgotten stay linked.`,
};

export const profileMarked = {
  title: ({ day, clock }: { day: string; clock: string }): string =>
    now() === "pt"
      ? `A conta será apagada em ${day}, ${clock}`
      : `The account will be deleted on ${day}, ${clock}`,
  byYou: (): string =>
    now() === "pt" ? "Você pediu neste computador." : "You asked for it on this computer.",
  byNamed: ({ name }: { name: string }): string =>
    now() === "pt" ? `Quem pediu foi “${name}”.` : `“${name}” asked for it.`,
  byEntered: ({ entered }: { entered: string }): string =>
    now() === "pt"
      ? `Quem pediu foi o computador que ${entered}.`
      : `It was asked for by the computer that ${entered}.`,
  byAnother: (): string =>
    now() === "pt" ? "Quem pediu foi outro computador." : "Another computer asked for it.",
  notYou: ({ sites }: { sites: string }): string =>
    now() === "pt"
      ? `Se não foi você, cancele e troque a senha ${sites}.`
      : `If it wasn't you, cancel it and change your password ${sites}.`,
  cancelOn: ({ name }: { name: string }): string =>
    now() === "pt"
      ? `Para cancelar, abra a Bridge em “${name}”.`
      : `To cancel, open Bridge on “${name}”.`,
  cancelEntered: ({ entered }: { entered: string }): string =>
    now() === "pt"
      ? `Para cancelar, abra a Bridge no computador que ${entered}.`
      : `To cancel, open Bridge on the computer that ${entered}.`,
  cannotCancel: (): string =>
    now() === "pt" ? "Daqui não dá para cancelar." : "It can't be canceled from here.",
  keep: (): string => (now() === "pt" ? "Não apagar" : "Don't delete"),
};

export const profileAsks = {
  leave: (): string => (now() === "pt" ? "Sair da conta?" : "Sign out?"),
  leaveSays: (): string =>
    now() === "pt"
      ? "Os seus outros computadores deixam de encontrar este até você entrar de novo. As pontes ficam guardadas, e os agentes abertos continuam."
      : "Your other computers can't find this one until you sign in again. The links are kept, and running agents keep going.",
  leaveYes: (): string => (now() === "pt" ? "Sair" : "Sign out"),
  change: (): string => (now() === "pt" ? "Trocar de conta?" : "Switch account?"),
  changeSays: (): string =>
    now() === "pt"
      ? "As pontes deste computador caem, e você junta os outros de novo com a conta nova. Os agentes continuam."
      : "This computer's links are removed, and you link the others again with the new account. The agents keep running.",
  changeAlone: (): string =>
    now() === "pt"
      ? "Este é o único computador da conta antiga. Ela fica vazia no nosso servidor."
      : "This is the only computer in the old account. The account stays empty on our server.",
  changeYes: (): string => (now() === "pt" ? "Trocar de conta" : "Switch account"),
  deleteOld: (): string => (now() === "pt" ? "Apagar a conta antiga…" : "Delete the old account…"),
  delete: (): string => (now() === "pt" ? "Apagar a conta?" : "Delete the account?"),
  deleteSays: (): string =>
    now() === "pt"
      ? "O servidor apaga o que guarda dela. Sem a conta, os seus computadores deixam de se encontrar, mesmo em casa. As pontes ficam guardadas e voltam quando eles entrarem de novo nela."
      : "The server deletes what it keeps about it. Without the account, your computers stop finding each other, even on the same network. The links are kept and come back when they sign in to it again.",
  notToldOne: ({ who }: { who: string }): string =>
    now() === "pt"
      ? `${who} ainda não soube que foi esquecido. Se apagar agora, só vai saber ao entrar de novo na mesma conta.`
      : `${who} hasn't heard yet that it was forgotten. If you delete now, it only finds out when it signs in to the same account again.`,
  notToldMany: ({ who }: { who: string }): string =>
    now() === "pt"
      ? `${who} ainda não souberam que foram esquecidos. Se apagar agora, só vão saber ao entrar de novo na mesma conta.`
      : `${who} haven't heard yet that they were forgotten. If you delete now, they only find out when they sign in to the same account again.`,
  now: (): string =>
    now() === "pt" ? "Daqui, apaga na hora." : "From here, it is deleted right away.",
  noUndo: (): string => (now() === "pt" ? "Não dá para desfazer." : "This can't be undone."),
  nowYes: (): string => (now() === "pt" ? "Entrar de novo e apagar" : "Sign in again and delete"),
  nowYesWith: ({ site }: { site: string }): string =>
    now() === "pt" ? `Entrar com ${site} e apagar` : `Sign in with ${site} and delete`,
  week: (): string => (now() === "pt" ? "Daqui, leva 7 dias." : "From here, it takes 7 days."),
  startsClean: (): string =>
    now() === "pt" ? "Depois disso, ela recomeça limpa." : "After that, it starts over clean.",
  allTold: (): string =>
    now() === "pt"
      ? "Todos os seus computadores são avisados, e os mais antigos da conta podem cancelar."
      : "All your computers are told, and the oldest ones in the account can cancel it.",
  weekYes: (): string =>
    now() === "pt" ? "Entrar de novo e marcar" : "Sign in again and schedule",
  weekYesWith: ({ site }: { site: string }): string =>
    now() === "pt" ? `Entrar com ${site} e marcar` : `Sign in with ${site} and schedule`,
  removed: (): string =>
    now() === "pt" ? "O computador saiu da sua conta" : "The computer left your account",
  removedSays: (): string =>
    now() === "pt"
      ? "Ele não tem ponte com este computador nem com os que estão ligados a este."
      : "It isn't linked to this computer or to the ones linked to this one.",
  someone: ({ sites }: { sites: string }): string =>
    now() === "pt"
      ? `Alguém entrou na sua conta ${sites}.`
      : `Someone got into your account ${sites}.`,
  someoneAgain: (): string =>
    now() === "pt"
      ? "Se você não trocar a senha, essa pessoa entra de novo."
      : "If you don't change the password, that person gets in again.",
  changePassword: ({ sites }: { sites: string }): string =>
    now() === "pt" ? `Troque a senha ${sites}.` : `Change your password ${sites}.`,
  dropOthers: (): string =>
    now() === "pt"
      ? "Lá, desconecte os aparelhos que não conhece."
      : "There, sign out everything you don't recognize.",
  notNow: (): string => (now() === "pt" ? "Agora não" : "Not now"),
  confirmsMac: (): string =>
    now() === "pt"
      ? "Antes, este Mac confirma que é você, com o Touch ID ou a senha dele."
      : "First, this Mac confirms it's you, with Touch ID or its password.",
  confirmsWindows: (): string =>
    now() === "pt"
      ? "Antes, o Windows Hello confirma que é você."
      : "First, Windows Hello confirms it's you.",
  noLockMac: (): string =>
    now() === "pt"
      ? "Este Mac não tem senha nem Touch ID. Só entrar de novo na conta confirma que é você."
      : "This Mac has no password and no Touch ID. Only signing in again confirms it's you.",
  noLockWindows: (): string =>
    now() === "pt"
      ? "Este Windows não tem o Windows Hello. Só entrar de novo na conta confirma que é você."
      : "Windows Hello isn't set up on this computer. Only signing in again confirms it's you.",
  reasonMac: (): string =>
    now() === "pt" ? "apagar a sua conta da Bridge" : "delete your Bridge account",
  reasonWindows: (): string =>
    now() === "pt" ? "Apagar a sua conta da Bridge" : "Delete your Bridge account",
  waits: (): string =>
    now() === "pt" ? "Esperando você confirmar." : "Waiting for you to confirm.",
  notPresent: (): string =>
    now() === "pt"
      ? "Não deu para confirmar que é você. Nada foi apagado."
      : "Bridge couldn't confirm it's you. Nothing was deleted.",
};

export const profileRefusals = {
  noAccountPhoto: (): string =>
    now() === "pt"
      ? "A foto da sua conta não está mais guardada aqui. Escolha outra."
      : "Your account's photo is no longer saved here. Choose another one.",
  notConfirmed: (): string =>
    now() === "pt"
      ? "Não foi confirmado. Ninguém foi esquecido."
      : "It wasn't confirmed. No computer was forgotten.",
  boxFailed: (): string =>
    now() === "pt"
      ? "Não deu para abrir a confirmação, e ninguém foi esquecido. Tente de novo."
      : "The confirmation couldn't be opened, and no computer was forgotten. Try again.",
  unsure: (): string =>
    now() === "pt"
      ? "Não sei se deu certo. Confira aqui como ficou."
      : "Bridge doesn't know whether it worked. Check here how it ended up.",
  sameGroup: (): string =>
    now() === "pt"
      ? "Ele tem ponte com um computador ligado a este. Para o tirar, esqueça-o na Ponte."
      : "It is linked to a computer that is linked to this one. To remove it, forget it in Computers.",
  notNewer: (): string =>
    now() === "pt"
      ? "Ele está na conta há mais tempo do que este. Tire-o a partir de um computador mais antigo."
      : "It has been in the account longer than this one. Remove it from an older computer.",
  noPower: (): string =>
    now() === "pt"
      ? "Este computador não pode tirar outros: entrou por código, ou ainda não está ligado a um dos seus. Tire-o a partir de outro."
      : "This computer can't remove others: it joined with a code, or isn't linked to one of yours yet. Remove it from another one.",
  notThere: (): string =>
    now() === "pt" ? "Ele não está mais na conta." : "It is no longer in the account.",
  forgotten: (): string => (now() === "pt" ? "Ele já foi esquecido." : "It was already forgotten."),
  needsUpdate: (): string =>
    now() === "pt" ? "Atualize a Bridge e tente de novo." : "Update Bridge and try again.",
  mayNotCancel: (): string =>
    now() === "pt"
      ? "Só um dos computadores mais antigos da conta pode cancelar."
      : "Only one of the oldest computers in the account can cancel it.",
  noServer: (): string =>
    now() === "pt"
      ? "Sem ligação com o servidor. Confira a internet e tente de novo."
      : "No connection to the server. Check the internet and try again.",
  noAnswer: (): string =>
    now() === "pt"
      ? "O servidor não respondeu. Tente de novo."
      : "The server didn't answer. Try again.",
  moving: (): string =>
    now() === "pt"
      ? "Há um agente mudando de computador. Espere ele chegar. Se ele parou, resolva no cartão dele. Se não há cartão, ligue o outro computador, ou esqueça-o aqui se já não o tem, e tente de novo."
      : "An agent is moving between computers. Wait for it to arrive. If it stopped, settle it on its card. If there is no card, turn on the other computer, or forget it here if you no longer have it, and try again.",
  busy: (): string =>
    now() === "pt"
      ? "Outro pedido está em andamento. Espere ele acabar."
      : "Another request is in progress. Wait for it to finish.",
  nothingChanged: (): string =>
    now() === "pt"
      ? "Não deu certo, e nada mudou. Tente de novo."
      : "It didn't work, and nothing changed. Try again.",
};

export const profileLogin = {
  saidNo: ({ site }: { site: string }): string =>
    now() === "pt" ? `O ${site} não autorizou a entrada.` : `${site} didn't authorize the sign-in.`,
  providerBusy: ({ site }: { site: string }): string =>
    now() === "pt"
      ? `O ${site} não respondeu. Tente de novo daqui a pouco.`
      : `${site} didn't answer. Try again in a moment.`,
  providerClosed: ({ site }: { site: string }): string =>
    now() === "pt"
      ? `A entrada com o ${site} ainda não está disponível. Use a outra opção.`
      : `Signing in with ${site} isn't available yet. Use the other option.`,
  notOpenYet: (): string =>
    now() === "pt"
      ? "A Bridge ainda não está aberta a novas contas."
      : "Bridge isn't open to new accounts yet.",
  expired: (): string =>
    now() === "pt"
      ? "O login passou do tempo. Tente de novo."
      : "The sign-in timed out. Try again.",
  inAnotherAccount: (): string =>
    now() === "pt"
      ? "Este computador ainda está ligado a outra conta. Entre com ela, ou troque de conta."
      : "This computer is still tied to another account. Sign in with that one, or switch account.",
  tooManyMachines: (): string =>
    now() === "pt"
      ? "Esta conta já tem computadores demais."
      : "This account already has too many computers.",
  tooManyToday: (): string =>
    now() === "pt"
      ? "Foram muitas tentativas. Tente amanhã."
      : "There were too many attempts. Try tomorrow.",
  notOpened: (): string =>
    now() === "pt"
      ? "A Bridge não conseguiu abrir o login. Tente de novo."
      : "Bridge couldn't open the sign-in page. Try again.",
  reopen: (): string =>
    now() === "pt"
      ? "Se continuar, feche a Bridge e abra de novo."
      : "If it keeps happening, close Bridge and open it again.",
};
