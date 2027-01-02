import { expect, test } from "bun:test";
import shared from "../../../Tests/shared/where-agents-are.json";
import { spokesOf } from "../ponte/hub.ts";
import { otherPlaces, whereAgentsAre } from "./whereAgentsAre.ts";

const listed = (machine: string, name: string, waiting = false) => ({
  machine,
  name,
  system: "linux" as const,
  controls: false,
  waiting,
});

test("the title counts only the computers that have agents, the same in both apps", () => {
  for (const one of shared.cases)
    expect(
      whereAgentsAre(
        { name: one.here, has: one.hasHere },
        { name: one.there, has: one.hasThere },
        one.others,
      ),
    ).toBe(one.title);
});

test("who is silent, waiting or the computer at home is not counted twice", () => {
  const computers = [
    listed("aa", "Servidor"),
    listed("bb", "Mudo"),
    listed("cc", "Novo", true),
    listed("dd", "Mac"),
  ];
  const lists = Object.fromEntries(
    computers.map(({ machine }) => [machine, { agents: [{}, {}] }]),
  ) as never;
  const spokes = spokesOf(null, { computers, lists, problems: { bb: "silent" } as never });
  expect(otherPlaces(spokes, lists, "dd")).toEqual([
    { name: "Servidor", agents: 2 },
    { name: "Mudo", agents: 0 },
    { name: "Novo", agents: 0 },
  ]);
});
