import { now } from "./language.ts";

export const firstPage = {
  lineOne: (): string => (now() === "pt" ? "Todos os seus agentes," : "All your agents,"),
  lineTwo: (): string =>
    now() === "pt" ? "em todos os seus computadores." : "on all your computers.",
  noLogin: (): string =>
    now() === "pt"
      ? "Entrar ainda não funciona nesta versão."
      : "Signing in doesn't work in this version yet.",
  failed: (): string =>
    now() === "pt"
      ? "Não deu pra entrar. Tente de novo."
      : "Bridge couldn't sign you in. Try again.",
  sealed: (): string => (now() === "pt" ? "Cifrado de ponta a ponta." : "End-to-end encrypted."),
  sealedMore: (): string =>
    now() === "pt"
      ? "Nem nós conseguimos ler o que passa entre as suas máquinas."
      : "Not even we can read what passes between your computers.",
  how: (): string => (now() === "pt" ? "Como funciona" : "How it works"),
  howMore: (): string =>
    now() === "pt"
      ? "Ao parear, as duas máquinas trocam chaves, e você digita em cada uma o número que aparece na outra. Depois disso, só elas abrem o que passa pela ponte."
      : "When you link two computers, they exchange keys, and you type on each one the number shown on the other. From then on, only they can open what passes between them.",
  skip: (): string => (now() === "pt" ? "Pular" : "Skip"),
  welcome: (): string => (now() === "pt" ? "Boas-vindas à Bridge" : "Welcome to Bridge"),
  linked: (): string =>
    now() === "pt"
      ? "Suas máquinas estão ligadas. Pode começar."
      : "Your computers are linked. You're ready to start.",
  notLinked: (): string => (now() === "pt" ? "Pode começar." : "You're ready to start."),
  start: (): string => (now() === "pt" ? "Começar" : "Start"),
  later: (): string => (now() === "pt" ? "Entrar depois" : "Sign in later"),
  stillTrying: (): string =>
    now() === "pt" ? "Sem resposta até agora. Ainda tentando…" : "No response yet. Still trying…",
  filmTold: ({ locks }: { locks: string }): string =>
    now() === "pt"
      ? `Na outra máquina, abra a Bridge e entre com a mesma conta. Digite em cada uma o número que aparece na outra e confirme com ${locks}. Depois, a outra máquina aparece na aba Ponte, e abrir um agente nela é igual a abrir nesta.`
      : `On the other computer, open Bridge and sign in with the same account. On each one, type the number shown on the other and confirm with ${locks}. Then the other computer appears in the Computers tab, and starting an agent there is just like starting one here.`,
  macFirst: (): string =>
    now() === "pt"
      ? "o Touch ID no Mac e o Windows Hello no Windows"
      : "Touch ID on your Mac and Windows Hello on Windows",
  windowsFirst: (): string =>
    now() === "pt"
      ? "o Windows Hello no Windows e o Touch ID no Mac"
      : "Windows Hello on Windows and Touch ID on your Mac",
};

export const firstFilm = {
  title: (): string =>
    now() === "pt" ? "Como parear outra máquina" : "How to link another computer",
  found: (): string => (now() === "pt" ? "Achou a máquina" : "Found the computer"),
  keys: (): string => (now() === "pt" ? "Trocou as chaves" : "Exchanged keys"),
  numbers: (): string => (now() === "pt" ? "Conferiu os números" : "Checked the numbers"),
  tunnel: (): string => (now() === "pt" ? "Abriu o túnel" : "Opened the tunnel"),
  add: (): string => (now() === "pt" ? "Juntar computador" : "Add computer"),
  answered: (): string => (now() === "pt" ? "Uma máquina respondeu." : "A computer answered."),
  waiting: (): string =>
    now() === "pt" ? "Esperando a outra máquina…" : "Waiting for the other computer…",
  another: (): string =>
    now() === "pt" ? "Há outra máquina na sua conta." : "Another computer is in your account.",
  pairAsk: (): string => (now() === "pt" ? "Quer parear?" : "Link the two?"),
  pair: (): string => (now() === "pt" ? "Parear" : "Link"),
  numberHere: (): string =>
    now() === "pt" ? "O número deste computador" : "This computer's number",
  typeTheirs: (): string =>
    now() === "pt"
      ? "Digite o que aparece na outra máquina"
      : "Type the number shown on the other one",
  onlySeen: (): string =>
    now() === "pt" ? "Digite só um número que você está vendo" : "Only type a number you can see",
  onYours: (): string => (now() === "pt" ? "numa máquina sua." : "on a computer of yours."),
  confirmed: (): string => (now() === "pt" ? "Confirmado" : "Confirmed"),
  confirm: (): string => (now() === "pt" ? "Confirme que é você" : "Confirm it's you"),
  linkedTo: ({ name }: { name: string }): string =>
    now() === "pt" ? `Ligado ao ${name}` : `Linked to ${name}`,
  sealed: (): string =>
    now() === "pt"
      ? "Pela internet, cifrado de ponta a ponta"
      : "Over the internet, end-to-end encrypted",
  around: (): string =>
    now() === "pt"
      ? "Esta máquina no centro. As outras em volta."
      : "This computer in the center. The others around it.",
  addOne: (): string => (now() === "pt" ? "+ Computador" : "+ Computer"),
  empty: (): string => (now() === "pt" ? "Nenhum agente aberto." : "No agents running."),
  linkedEmpty: (): string =>
    now() === "pt" ? "Ligada. Nenhum agente aberto." : "Linked. No agents running.",
  working: (): string => (now() === "pt" ? "b1 trabalhando" : "b1 working"),
  newAgent: (): string => (now() === "pt" ? "+ Agente" : "+ Agent"),
  same: (): string =>
    now() === "pt"
      ? "Abrir um agente na outra máquina é igual a abrir nesta."
      : "Starting an agent on the other computer is just like starting one here.",
};

export const firstHub = {
  desktop: (): string => (now() === "pt" ? "Desktop" : "Desktop"),
  laptop: (): string => (now() === "pt" ? "Notebook" : "Laptop"),
  cloud: (): string => (now() === "pt" ? "Nuvem" : "Cloud"),
  server: (): string => (now() === "pt" ? "Servidor" : "Server"),
  otherDesktop: (): string => (now() === "pt" ? "Outro desktop" : "Another desktop"),
  cloudVm: (): string => (now() === "pt" ? "VM na nuvem" : "Cloud VM"),
  otherLaptop: (): string => (now() === "pt" ? "Outro notebook" : "Another laptop"),
  youAreHere: (): string => (now() === "pt" ? "Você está aqui" : "You are here"),
};
