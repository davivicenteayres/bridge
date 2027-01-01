import { expect, test } from "bun:test";
import shared from "../../../Tests/shared/moved-together.json";
import { togetherWords } from "./movedTogether.ts";
import { noteOf, type MoveResult } from "./moves.ts";

const resultOf = (agent: { outcome: string; why?: string }): MoveResult => {
  if (agent.outcome === "done") return { outcome: "done" };
  return agent.why === undefined ? { outcome: "notTried" } : { outcome: "failed", why: agent.why };
};

test.each(shared.cases)("both apps say who came with the same words: $title", (one) => {
  const agents = one.agents.map((agent) => ({ name: agent.name, result: resultOf(agent) }));
  const words = togetherWords(agents, one.to, one.from, (result) =>
    result.outcome === "failed" ? result.why : "",
  );
  expect(words).toEqual({ title: one.title, lines: one.lines });
});

test("the screen names who came, who failed and who did not leave", () => {
  const answer = [
    { outcome: "done" },
    { outcome: "failed", why: "A travessia foi cancelada." },
    { outcome: "notTried" },
  ];
  expect(noteOf("toWindows", 3, answer, ["b1", "b2", "rev"])).toEqual({
    text: "Chegou 1 de 3 no Windows. Já no Windows: b1. O b2 não chegou: A travessia foi cancelada. O rev não saiu do Mac.",
    problem: true,
  });
  expect(noteOf("toWindows", 2, [{ outcome: "done" }, { outcome: "done" }], ["b1", "b2"])).toEqual({
    text: "Os 2 vieram pra cá.",
    problem: false,
  });
});
