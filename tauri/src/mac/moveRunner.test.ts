import { expect, test } from "bun:test";
import { refresher } from "../shell/refresh.ts";
import { lookAgain, moveRunner, type MoveNote, type MoveSource } from "./moves.ts";

type Gate<T> = { promise: Promise<T>; open: (value: T) => void; fail: (why: unknown) => void };

function gate<T>(): Gate<T> {
  const ends = Promise.withResolvers<T>();
  return { promise: ends.promise, open: ends.resolve, fail: ends.reject };
}

const settle = () => new Promise<void>((resolve) => setTimeout(resolve, 0));

function bench() {
  const answers: Gate<unknown>[] = [];
  const looks: Gate<void>[] = [];
  const state: { running: boolean; note: MoveNote | null } = { running: false, note: null };
  const source: MoveSource = {
    offered: () => Promise.resolve([]),
    run: () => {
      const answer = gate<unknown>();
      answers.push(answer);
      return answer.promise;
    },
  };
  const run = moveRunner(
    source,
    () => {
      const look = gate<void>();
      looks.push(look);
      return look.promise;
    },
    {
      running: (running) => {
        state.running = running;
      },
      step: () => undefined,
      note: (note) => {
        state.note = note;
      },
    },
  );
  return { answers, looks, state, run };
}

test("after a move that worked, the page looks at the Mac at once, and the buttons stay off until the look comes back", async () => {
  const { answers, looks, state, run } = bench();
  void run("approveBuild", ["demo-build-1"]);
  expect(state.running).toBe(true);
  answers[0]?.open([{ outcome: "done" }]);
  await settle();
  expect(looks.length).toBe(1);
  expect(state.note).toEqual({
    text: "Aprovado: o build roda no Mac, e o resultado sai no canal.",
    problem: false,
  });
  expect(state.running).toBe(true);
  void run("approveBuild", ["demo-build-1"]);
  expect(answers.length).toBe(1);
  looks[0]?.open();
  await settle();
  expect(state.running).toBe(false);
  void run("denyBuild", ["demo-build-2"]);
  expect(answers.length).toBe(2);
});

test("two clicks in the same frame send the answer once", () => {
  const { answers, run } = bench();
  void run("denyBuild", ["demo-build-1"]);
  void run("denyBuild", ["demo-build-1"]);
  expect(answers.length).toBe(1);
});

test("a move that failed does not look at the Mac, says why and turns the buttons back on", async () => {
  const { answers, looks, state, run } = bench();
  void run("approveBuild", ["demo-build-1"]);
  answers[0]?.fail("o elo caiu");
  await settle();
  expect(looks.length).toBe(0);
  expect(state.note).toEqual({ text: "o elo caiu", problem: true });
  expect(state.running).toBe(false);
});

test("a look that started before the answer is not enough: the page looks once more after it", async () => {
  const refresh = refresher();
  let looked = 0;
  const first = gate<void>();
  refresh.join(() => {
    looked += 1;
    return looked === 1 ? first.promise : Promise.resolve();
  });
  void refresh.now();
  const after = lookAgain(refresh);
  await settle();
  expect(looked).toBe(1);
  first.open();
  await after;
  expect(looked).toBe(2);
  await lookAgain(refresh);
  expect(looked).toBe(3);
});
