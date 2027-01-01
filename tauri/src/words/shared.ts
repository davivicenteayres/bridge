import { now } from "./language.ts";

export const people = {
  nameless: (): string => (now() === "pt" ? "sem nome" : "unnamed"),
  someAgent: (): string => (now() === "pt" ? "um agente" : "an agent"),
  another: (): string => (now() === "pt" ? "outro computador" : "another computer"),
};

export const places = {
  mac: (): string => (now() === "pt" ? "Mac" : "your Mac"),
  windows: (): string => (now() === "pt" ? "Windows" : "Windows"),
};

export const lists = {
  and: ({ head, last }: { head: string; last: string }): string =>
    now() === "pt" ? `${head} e ${last}` : `${head} and ${last}`,
  theFirst: ({ name }: { name: string }): string => (now() === "pt" ? `O ${name}` : `${name}`),
  the: ({ name }: { name: string }): string => (now() === "pt" ? `o ${name}` : `${name}`),
  ofThe: ({ name }: { name: string }): string => (now() === "pt" ? `do ${name}` : `${name}`),
};
