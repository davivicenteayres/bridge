import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import shared from "../../../Tests/shared/still-working.json";
import { MoveNoteLine } from "../mac/MoveNoteLine.tsx";
import { noMoves, noteOf } from "../mac/moves.ts";
import { answerOf, parseDayEnd } from "../tabs/dayEnd.ts";
import { StillWorkingButtons, stillWorkingTexts } from "./StillWorking.tsx";
import { advance, parseEvent, startProgress } from "./windowsMode.ts";

test("both apps ask with the same words", () => {
  const { wait, stop, keep, cost } = shared;
  expect(stillWorkingTexts).toEqual({ wait, stop, keep, cost });
  const html = renderToStaticMarkup(<StillWorkingButtons onAnswer={() => {}} />);
  for (const text of [wait, stop, keep]) expect(html).toContain(text);
});

test("the question from the core keeps who was named, and a new run forgets it", () => {
  const event = parseEvent({ kind: "stillWorking", text: "b1", sessionIds: ["a"] });
  expect(event).toEqual({ kind: "stillWorking", text: "b1", sessionIds: ["a"] });
  expect(parseEvent({ kind: "stillWorking", text: "b1", sessionIds: [1] })).toBeNull();
  if (!event) return;
  const asked = advance(startProgress, event);
  expect(asked.knowing).toEqual(["a"]);
  expect(advance(asked, { kind: "plan", steps: [] }).knowing).toBeNull();
});

test("the answer goes only to the computer that asked", () => {
  const parsed = parseDayEnd({ windows: true, message: "m", asks: { mac: true, windows: null } });
  expect(parsed?.asks).toEqual({ mac: true, windows: null });
  expect(answerOf({ mac: true, windows: null }, "wait")).toEqual([
    "park",
    true,
    { withWindows: false },
  ]);
  expect(answerOf({ mac: false, windows: ["a"] }, "stop")).toEqual([
    { stopAnyway: { knowing: ["a"] } },
    false,
    { withWindows: true },
  ]);
  expect(parseDayEnd({ windows: true, message: "m" })?.asks).toBeNull();
});

test("a Mac that still works never reads as turned off", () => {
  const text = shared.cases.find((one) => one.on === "mac")?.text ?? "";
  const note = noteOf("park", 1, [{ outcome: "asks", text }]);
  expect(note).toEqual({ text, problem: true, asks: true });
  const html = renderToStaticMarkup(<MoveNoteLine moves={{ ...noMoves, note }} />);
  expect(html).toContain("O Mac ainda não desligou");
  expect(html).toContain(stillWorkingTexts.stop);
  const quiet = { ...noMoves, note: { text: "O Mac desligou tudo.", problem: false } };
  expect(renderToStaticMarkup(<MoveNoteLine moves={quiet} />)).not.toContain("<button");
});
