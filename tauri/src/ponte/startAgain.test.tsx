import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import { failureOf, waiting, wasForgotten } from "./join.ts";
import { StartAgain } from "./StartAgain.tsx";

const nothing = () => undefined;
const shown = (name: string | null, isAll: boolean, mayStart = true) =>
  renderToStaticMarkup(
    <StartAgain
      by={{ machine: "02".repeat(32), name }}
      isAll={isAll}
      mayStart={mayStart}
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

test("one taken out of a server reads who asked for that, by the name it has for them", () => {
  const page = renderToStaticMarkup(
    <StartAgain
      by={{ machine: "02".repeat(32), name: "Servidor", asked: "Torre" }}
      isAll={false}
      mayStart={false}
      confirms={["Você confirma a seguir."]}
      onForget={nothing}
      onStart={nothing}
      onClose={nothing}
    />,
  );
  expect(page).toContain("“Torre” tirou este Windows de “Servidor”");
  expect(page).toContain("Você confirma a seguir.");
});

test("one that only receives never makes this computer start again", () => {
  const page = shown("Servidor", false, false);
  expect(page).toContain("“Servidor” esqueceu este computador");
  expect(page).toContain("este computador continua na sua conta");
  expect(page).toContain("Esquecer “Servidor”");
  expect(page).toContain("bridge-host start-over");
  expect(page).not.toContain("do zero");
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
