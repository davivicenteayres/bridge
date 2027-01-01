import type { Computer } from "../computer.ts";
import { lists, places } from "./shared.ts";

export function list(names: readonly string[]): string {
  const last = names.at(-1) ?? "";
  return names.length < 2 ? last : lists.and({ head: names.slice(0, -1).join(", "), last });
}

export const subject = (names: readonly string[]): string =>
  list(names.map((name, at) => (at === 0 ? lists.theFirst({ name }) : lists.the({ name }))));

export const owners = (names: readonly string[]): string =>
  list(names.map((name) => lists.ofThe({ name })));

export const placeName = (computer: Computer): string => places[computer]();

export const placeOf = (name: string): string => (name === "Mac" ? places.mac() : name);

export function either(names: readonly string[]): string {
  const last = names.at(-1) ?? "";
  return names.length < 2 ? last : lists.or({ head: names.slice(0, -1).join(", "), last });
}

export const strong = (said: string): string => `\ue000${said}\ue001`;

export const thisPlace = (computer: Computer): string =>
  computer === "mac" ? places.thisMac() : places.thisWindows();
