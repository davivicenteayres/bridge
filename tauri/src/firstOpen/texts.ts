import type { Side } from "./film.ts";

export const firstOpenTexts = {
  name: "Bridge",
  line: ["Todos os seus agentes,", "de onde você estiver."],
  github: "Entrar com GitHub",
  google: "Entrar com Google",
  noLogin: "Entrar ainda não funciona nesta versão.",
  failed: "Não deu pra entrar. Tente de novo.",
  sealed: "Cifrado de ponta a ponta.",
  sealedMore: "Nem nós conseguimos ler o que passa entre as suas máquinas.",
  how: "Como funciona",
  howMore:
    "Ao parear, as duas máquinas trocam chaves, e você digita em cada uma o número que aparece na outra. Depois disso, só elas abrem o que passa pela ponte.",
  skip: "Pular",
  welcome: "Boas-vindas à Bridge",
  linked: "Suas máquinas estão ligadas. Pode começar.",
  notLinked: "Pode começar.",
  start: "Começar",
  filmLabel: "Como parear outra máquina",
} as const;

export const filmTold = (here: Side): string =>
  `Na outra máquina, abra a Bridge e entre com a mesma conta. Digite em cada uma o número que aparece na outra e confirme com ${
    here === "mac"
      ? "o Touch ID no Mac e o Windows Hello no Windows"
      : "o Windows Hello no Windows e o Touch ID no Mac"
  }. Depois, a outra máquina aparece na aba Ponte, e abrir um agente nela é igual a abrir nesta.`;
