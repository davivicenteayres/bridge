import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import { failureOf, waiting, wasForgotten } from "./join.ts";
import { StartAgain } from "./StartAgain.tsx";

const nothing = () => undefined;
const shown = (name: string | null, isAll: boolean) =>
  renderToStaticMarkup(
    <StartAgain
      by={{ machine: "02".repeat(32), name }}
      isAll={isAll}
      onForget={nothing}
      onStart={nothing}
      onClose={nothing}
    />,
  );

test("who forgot this computer is named, and the bridges that stay are said", () => {
  const one = shown("Torre", false);
  expect(one).toContain("“Torre” esqueceu este computador");
  expect(one).toContain("Continuam as pontes com quem ainda não esqueceu este computador.");
  expect(shown("Torre", true)).toContain("Todos os seus computadores esqueceram este");
  expect(shown("Torre", true)).not.toContain("Continuam as pontes");
  expect(shown(null, false)).toContain("Outro computador seu esqueceu este");
});

test("neither button stands out, for starting again drops every bridge", () => {
  expect(shown("Torre", false)).not.toContain("primary");
  expect(shown("Torre", true)).not.toContain("primary");
});

const failed = (notDone: "forgottenHere" | "wrongNumber") => ({
  at: "failed" as const,
  why: failureOf({ notDone }, "windows"),
  step: 0,
});

test("only the refusal of a forgotten computer leads to starting again", () => {
  expect(wasForgotten(failed("forgottenHere"))).toBe(true);
  expect(wasForgotten(failed("wrongNumber"))).toBe(false);
  expect(wasForgotten(waiting)).toBe(false);
});
