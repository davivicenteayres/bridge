import { now } from "./language.ts";

export const people = {
  nameless: (): string => (now() === "pt" ? "sem nome" : "unnamed"),
  someAgent: (): string => (now() === "pt" ? "um agente" : "an agent"),
  another: (): string => (now() === "pt" ? "outro computador" : "another computer"),
  yours: (): string => (now() === "pt" ? "um computador seu" : "one of your computers"),
};

export const places = {
  mac: (): string => (now() === "pt" ? "Mac" : "your Mac"),
  windows: (): string => (now() === "pt" ? "Windows" : "Windows"),
  thisMac: (): string => (now() === "pt" ? "este Mac" : "this Mac"),
  thisWindows: (): string => (now() === "pt" ? "este Windows" : "this Windows computer"),
};

export const lists = {
  and: ({ head, last }: { head: string; last: string }): string =>
    now() === "pt" ? `${head} e ${last}` : `${head} and ${last}`,
  theFirst: ({ name }: { name: string }): string => (now() === "pt" ? `O ${name}` : `${name}`),
  the: ({ name }: { name: string }): string => (now() === "pt" ? `o ${name}` : `${name}`),
  ofThe: ({ name }: { name: string }): string => (now() === "pt" ? `do ${name}` : `${name}`),
  or: ({ head, last }: { head: string; last: string }): string =>
    now() === "pt" ? `${head} ou ${last}` : `${head} or ${last}`,
};

export const buttons = {
  cancel: (): string => (now() === "pt" ? "Cancelar" : "Cancel"),
  ok: (): string => (now() === "pt" ? "Ok" : "OK"),
  again: (): string => (now() === "pt" ? "Tentar de novo" : "Try again"),
  close: (): string => (now() === "pt" ? "Fechar" : "Close"),
  goOn: (): string => (now() === "pt" ? "Continuar" : "Continue"),
  copy: (): string => (now() === "pt" ? "Copiar" : "Copy"),
  copied: (): string => (now() === "pt" ? "Copiado" : "Copied"),
  notCopied: (): string => (now() === "pt" ? "Não consegui copiar" : "Bridge couldn't copy it"),
  copyThis: ({ command }: { command: string }): string =>
    now() === "pt" ? `Copiar ${command}` : `Copy ${command}`,
};

export const tabs = {
  ponte: (): string => (now() === "pt" ? "Ponte" : "Computers"),
  agents: (): string => (now() === "pt" ? "Agentes" : "Agents"),
  presets: (): string => (now() === "pt" ? "Presets" : "Presets"),
  history: (): string => (now() === "pt" ? "Histórico" : "History"),
  settings: (): string => (now() === "pt" ? "Ajustes" : "Settings"),
  profile: (): string => (now() === "pt" ? "Perfil" : "Profile"),
};
