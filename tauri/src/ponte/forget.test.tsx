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

test("the old access at home is said only of the one computer that can be it", () => {
  const mac = one("02", "mac");
  const linux = one("03", "linux");
  expect(homeLine(mac, [mac, linux], "windows", true)).toBe(
    "Na rede de casa, este Windows ainda consegue abrir e parar agentes nele.",
  );
  expect(homeLine(mac, [mac, linux], "windows", false)).toBeNull();
  expect(homeLine(linux, [mac, linux], "windows", true)).toBeNull();
  expect(homeLine(mac, [mac, one("04", "mac")], "windows", true)).toBeNull();
});
