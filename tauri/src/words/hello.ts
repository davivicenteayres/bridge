import { now } from "./language.ts";

export const helloKey = {
  title: (): string => (now() === "pt" ? "Windows Hello" : "Windows Hello"),
  needed: (): string =>
    now() === "pt"
      ? "Pra este Windows pedir coisas ao Mac, a chave do Windows Hello precisa estar registrada lá. É uma vez só."
      : "For this Windows computer to ask your Mac for things, its Windows Hello key has to be registered there. You only do this once.",
  hasKey: (): string =>
    now() === "pt"
      ? "Este Windows já tem a chave da Bridge. Registre no Mac pra usar a mesma, ou registre de novo com uma chave nova."
      : "This Windows computer already has Bridge's key. Register it on your Mac to use the same one, or register again with a new key.",
  macHasThis: (): string =>
    now() === "pt"
      ? "O Mac já tem a chave deste Windows."
      : "Your Mac already has this Windows computer's key.",
  macHasOther: (): string =>
    now() === "pt"
      ? "O Mac tem a chave de outro Windows."
      : "Your Mac has the key of another Windows computer.",
  noLink: (): string =>
    now() === "pt"
      ? "Ligue o elo nos Ajustes da Bridge do Mac pra registrar."
      : "To register, turn on Link with Windows in Bridge's Settings on your Mac.",
  noHello: (): string =>
    now() === "pt"
      ? "Este Windows não tem o Windows Hello configurado. Configure um PIN ou a biometria nos Ajustes do Windows."
      : "Windows Hello isn't set up on this computer. Set up a PIN or biometrics in Windows Settings.",
  reading: (): string => (now() === "pt" ? "Olhando o Windows Hello…" : "Checking Windows Hello…"),
  unreadable: (): string =>
    now() === "pt"
      ? "A Bridge não conseguiu olhar o Windows Hello. Feche e abra de novo."
      : "Bridge couldn't check Windows Hello. Close Bridge and open it again.",
  working: (): string =>
    now() === "pt"
      ? "Registrando… se o Windows Hello pedir, confirme com o PIN ou a biometria."
      : "Registering… if Windows Hello asks, confirm with your PIN or biometrics.",
  compare: (): string =>
    now() === "pt"
      ? "Confira no Mac: o cartão da Bridge de lá mostra o mesmo código. Se for igual, aceite no Mac com o Touch ID."
      : "Check your Mac: the card in Bridge there shows the same code. If it matches, accept it on your Mac with Touch ID.",
  noAnswer: (): string =>
    now() === "pt"
      ? "O Mac não avisa este Windows: a chave vale a partir do aceite lá."
      : "Your Mac doesn't tell this computer: the key works as soon as you accept it there.",
  register: (): string => (now() === "pt" ? "Registrar no Mac" : "Register on your Mac"),
  again: (): string => (now() === "pt" ? "Registrar de novo" : "Register again"),
  done: (): string => (now() === "pt" ? "Pronto" : "Done"),
  cancel: (): string => (now() === "pt" ? "Cancelar" : "Cancel"),
  confirmAgain: (): string =>
    now() === "pt"
      ? "A chave de agora deixa de valer. Até o Mac aceitar a nova, nada que mude o Mac pode ser aprovado deste Windows."
      : "The current key stops working. Until your Mac accepts the new one, nothing that changes your Mac can be approved from this computer.",
  failed: (): string => (now() === "pt" ? "O registro não deu certo." : "Registering didn't work."),
  remove: (): string => (now() === "pt" ? "Tirar a chave" : "Remove the key"),
  confirmRemove: (): string => (now() === "pt" ? "Tirar" : "Remove"),
  confirmRemoveSays: (): string =>
    now() === "pt"
      ? "A chave sai do Windows Hello deste Windows, e ele deixa de aprovar coisas no Mac até registrar uma chave de novo. O Mac guarda só a parte pública da chave, que sozinha não aprova nada. Pra limpar lá também, tire a chave “windows-hello” nos Ajustes da Bridge do Mac, em Elo com o Windows."
      : "The key is removed from Windows Hello on this computer, and it can't approve anything on your Mac until you register a key again. Your Mac keeps only the public part of the key, which approves nothing by itself. To clear it there too, remove the “windows-hello” key in Bridge's Settings on your Mac, under Link with Windows.",
  removing: (): string =>
    now() === "pt" ? "Tirando a chave do Windows Hello…" : "Removing the key from Windows Hello…",
  removed: (): string =>
    now() === "pt"
      ? "A chave saiu deste Windows. No Mac ela ainda aparece em Elo com o Windows, nos Ajustes da Bridge: tire lá também."
      : "The key is gone from this computer. On your Mac it still shows under Link with Windows, in Bridge's Settings: remove it there too.",
  removeFailed: (): string =>
    now() === "pt"
      ? "A chave não saiu do Windows Hello."
      : "The key wasn't removed from Windows Hello.",
  failedRead: (): string =>
    now() === "pt"
      ? "A chave pode existir, então a Bridge só oferece registrar depois de conseguir ler. Se o Windows Hello estiver bloqueado, desbloqueie com o PIN nos Ajustes do Windows. Tirar a chave funciona mesmo sem ler."
      : "The key may exist, so Bridge only offers to register after it can read it. If Windows Hello is locked, unlock it with your PIN in Windows Settings. Removing the key works even without reading it.",
  retry: (): string => (now() === "pt" ? "Tentar de novo" : "Try again"),
  notRead: ({ why }: { why: string }): string =>
    now() === "pt"
      ? `Não deu pra ler a chave do Windows Hello: ${why}.`
      : `The Windows Hello key couldn't be read: ${why}.`,
};

export const approvalCard = {
  why: (): string =>
    now() === "pt"
      ? "Pedido pelo elo. Aprove só se foi você que pediu."
      : "Asked through the link. Approve only if it was you who asked.",
  confirms: (): string => (now() === "pt" ? "Você também aprova:" : "You also approve:"),
  macSays: (): string =>
    now() === "pt" ? "O que o Mac diz que vai acontecer:" : "What your Mac says will happen:",
  signing: (): string =>
    now() === "pt" ? "Esperando o Windows Hello…" : "Waiting for Windows Hello…",
  approve: (): string =>
    now() === "pt" ? "Aprovar com o Windows Hello" : "Approve with Windows Hello",
  refuse: (): string => (now() === "pt" ? "Recusar" : "Don't approve"),
  expires: ({ left }: { left: string }): string =>
    now() === "pt" ? `Vence em ${left}` : `Expires in ${left}`,
  message: ({ count }: { count: number }): string =>
    count === 1
      ? now() === "pt"
        ? `Mensagem, ${count} caractere:`
        : `Message, ${count} character:`
      : now() === "pt"
        ? `Mensagem, ${count} caracteres:`
        : `Message, ${count} characters:`,
  firstMessage: ({ count }: { count: number }): string =>
    count === 1
      ? now() === "pt"
        ? `Mensagem inicial, ${count} caractere:`
        : `First message, ${count} character:`
      : now() === "pt"
        ? `Mensagem inicial, ${count} caracteres:`
        : `First message, ${count} characters:`,
};

export const linkFooter = {
  off: (): string =>
    now() === "pt" ? "O Mac não está ligado ao Windows" : "Your Mac isn't linked to Windows",
  greeting: (): string => (now() === "pt" ? "Falando com o Mac…" : "Contacting your Mac…"),
  looking: (): string =>
    now() === "pt" ? "Procurando o outro computador…" : "Looking for the other computer…",
  linked: ({ there }: { there: string }): string =>
    now() === "pt" ? `${there} · conectado` : `${there} · linked`,
  seenNow: ({ there }: { there: string }): string =>
    now() === "pt" ? `${there} · conectado · visto agora` : `${there} · linked · seen now`,
};
