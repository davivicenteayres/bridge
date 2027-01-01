import { now } from "./language.ts";

export const people = {
  nameless: (): string => (now() === "pt" ? "sem nome" : "unnamed"),
  someAgent: (): string => (now() === "pt" ? "um agente" : "an agent"),
  another: (): string => (now() === "pt" ? "outro computador" : "another computer"),
};
