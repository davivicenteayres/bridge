import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import { MessageBalloon } from "./MessageBalloon.tsx";
import { parseAnswer, sendsNow, unsure } from "./message.ts";

const asked = {
  says: "Não entregue. Ele está esperando uma resposta tua.",
  tone: "waiting",
  keepsText: true,
  needsAnswer: true,
} as const;

test("only a whole answer from the core is shown as it came", () => {
  expect(parseAnswer(asked)).toEqual(asked);
  for (const bad of [null, "Entregue.", {}, { ...asked, tone: "ok" }, { ...asked, says: 1 }])
    expect(parseAnswer(bad)).toBeNull();
});

test("without an answer it never says delivered and keeps the text", () => {
  const answer = unsure("o núcleo não respondeu.");
  expect(answer.says).toStartWith("Não sei se chegou");
  expect(answer.keepsText).toBe(true);
});

test("Ctrl+Enter sends, Enter alone and an accent being typed do not", () => {
  const key = {
    key: "Enter",
    ctrlKey: true,
    metaKey: false,
    isComposing: false,
  };
  expect(sendsNow(key)).toBe(true);
  expect(sendsNow({ ...key, ctrlKey: false })).toBe(false);
  expect(sendsNow({ ...key, isComposing: true })).toBe(false);
});

test("an agent with a question offers the terminal", () => {
  const balloon = (startAnswer: typeof asked | null, open = true) =>
    renderToStaticMarkup(
      <MessageBalloon
        open={open}
        label="side-project-b1"
        sessionId="x"
        send={() => Promise.resolve(asked)}
        onTerminal={() => {}}
        onClose={() => {}}
        startAnswer={startAnswer}
      />,
    );
  expect(balloon(asked)).toContain("Ir pro terminal");
  expect(balloon(null)).not.toContain("Ir pro terminal");
  expect(balloon(null, false)).toContain("hidden");
  expect(balloon(null)).toContain("Mensagem pra side-project-b1");
});
