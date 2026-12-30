import { expect, test } from "bun:test";
import type { HostListed } from "../host/words.ts";
import { forgottenLines, homeLine } from "./Forget.tsx";

const [tower, server, laptop] = ["02", "03", "04"].map((one) => one.repeat(32)) as [
  string,
  string,
  string,
];
const names = { [tower]: "Torre", [server]: "Servidor" };

test("the notice says who does not know yet, and ends when everybody does", () => {
  expect(forgottenLines([{ machine: tower, notTold: [server] }], names, tower)).toEqual([
    "“Torre” foi esquecido. Ainda não soube: Servidor.",
  ]);
  expect(forgottenLines([{ machine: tower, notTold: [server, laptop] }], names)).toEqual([
    "“Torre” foi esquecido. Ainda não souberam: Servidor e outro computador.",
  ]);
  expect(forgottenLines([{ machine: tower, notTold: [] }], names, tower)).toEqual([
    "“Torre” foi esquecido.",
  ]);
  expect(forgottenLines([], names)).toEqual([]);
});

const one = (at: string, system: HostListed["system"]): HostListed => ({
  machine: at.repeat(32),
  name: null,
  system,
  controls: false,
  waiting: false,
});

test("the old access at home is said of any computer that may be it, when it is set up", () => {
  const mac = one("02", "mac");
  expect(homeLine(mac, "windows", true)).toBe(
    "Se este é o Mac de casa, este Windows ainda consegue abrir e parar agentes nele pela rede de casa.",
  );
  expect(homeLine(mac, "windows", false)).toBeNull();
  expect(homeLine(one("03", "linux"), "windows", true)).toBeNull();
  expect(homeLine(one("04", "windows"), "mac", true)).toContain(
    "Se este é o Windows de casa, este Mac",
  );
});
