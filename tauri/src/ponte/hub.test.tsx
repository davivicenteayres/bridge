import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import type { AccountMachine } from "../host/people.ts";
import type { HostListed } from "../host/words.ts";
import { demoList } from "../host/desk.ts";
import { hubLayers } from "./drawing.ts";
import { around, HOME, nameOf, spokesOf, type Home } from "./hub.ts";
import { Hub } from "./Hub.tsx";

const home: Home = { name: "Mac", drawn: "note", line: "1 agente", isLinked: true };
const one = (at: number, rest: Partial<HostListed> = {}): HostListed => ({
  machine: `0${at}`.repeat(32),
  name: `Um ${at}`,
  system: "linux",
  controls: false,
  waiting: false,
  ...rest,
});
const inAccount = (number: number, rest: Partial<AccountMachine> = {}): AccountMachine => ({
  number,
  since: 0,
  saysItIs: "windows",
  machine: null,
  isYou: false,
  isLinkedToYou: false,
  isLoose: false,
  isForgotten: false,
  enteredByCode: false,
  ...rest,
});
const quiet = { lists: {}, problems: {} };
const spokesFor = (many: number) =>
  spokesOf(null, { ...quiet, computers: Array.from({ length: many }, (_, at) => one(at)) });
const decks = (computers: HostListed[]) =>
  hubLayers("desk", spokesOf(home, { ...quiet, computers }), 4, HOME, 0, true)
    .flatMap(({ shapes }) => shapes)
    .filter((shape) => shape.kind === "poly" && shape.closed).length;

test("the home computer comes first and opens today's bridge", () => {
  const spokes = spokesOf(home, { ...quiet, computers: [one(1)] });
  expect(spokes.map(({ key, opens }) => [key, opens])).toEqual([
    [HOME, "home"],
    [one(1).machine, "panel"],
  ]);
});

test("a bridge is drawn only where there is one to use", () => {
  const { machine } = one(1);
  const seen = (rest: Partial<HostListed>, view = {}) =>
    spokesOf(null, { ...quiet, ...view, computers: [one(1, rest)] })[0];
  expect(seen({})).toMatchObject({ line: "Com ponte", isLinked: true });
  expect(seen({}, { lists: { [machine]: demoList } })).toMatchObject({
    line: "4 agentes",
    isLinked: true,
  });
  expect(seen({ waiting: true })).toMatchObject({
    line: "Esperando o primeiro encontro",
    isLinked: false,
  });
  expect(seen({}, { lists: { [machine]: demoList }, problems: { [machine]: "x" } })).toMatchObject({
    line: "Não responde agora",
    isLinked: false,
  });
});

test("a computer without a name says what it is", () => {
  expect(nameOf({ name: null, system: "mac" })).toBe("Um Mac");
  expect(nameOf({ name: null, system: null })).toBe("Outro computador");
  expect(nameOf({ name: "\u202e", system: "windows" })).toBe("Um Windows");
  expect(nameOf({ name: "Torre", system: null })).toBe("Torre");
});

test("only the account's computers that still have no bridge offer to join", () => {
  const spokes = spokesOf(null, { ...quiet, computers: [] }, [
    inAccount(1, { isYou: true }),
    inAccount(2, { isLinkedToYou: true }),
    inAccount(3, { isForgotten: true }),
    inAccount(4),
  ]);
  expect(spokes.map(({ key, opens }) => [key, opens])).toEqual([["account:4", "join"]]);
});

test("four computers go around and the others under them, always with room to join", () => {
  expect([0, 1, 3, 4, 6].map((many) => around(spokesFor(many)).places)).toEqual([1, 2, 4, 4, 4]);
  expect(around(spokesFor(6)).rest.length).toBe(2);
  for (const many of [0, 1, 3, 4, 6]) {
    const drawn = renderToStaticMarkup(
      <Hub
        here={{ name: "Windows", line: "você está aqui", drawn: "desk" }}
        spokes={spokesFor(many)}
        chosen={one(0).machine}
        onChoose={() => undefined}
        onJoin={() => undefined}
      />,
    );
    expect(drawn.split("Juntar computador").length).toBe(2);
    expect(drawn.split('aria-pressed="true"').length).toBe(many === 0 ? 1 : 2);
  }
});

test("the drawing builds as many bridges as there are", () => {
  const [none, linked, waiting] = [[], [one(1)], [one(1, { waiting: true })]].map(decks);
  expect(linked).toBeGreaterThan(none ?? 0);
  expect(waiting).toBe(none);
});
