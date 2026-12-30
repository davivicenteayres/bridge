import { expect, test } from "bun:test";
import { forgottenLines } from "./Forget.tsx";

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
