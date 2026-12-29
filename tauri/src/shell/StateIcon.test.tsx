import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import type { Shown } from "../agents.ts";
import { ReturnIcon, ShownIcon } from "./StateIcon.tsx";

const every: Shown[] = [
  "ready",
  "working",
  "waiting",
  "needsYou",
  "asleep",
  "stopped",
  "failed",
  "unknown",
];

test("each state has its own icon, the SF Symbol the Mac uses, hidden from the screen reader", () => {
  const names = every.map((shown) => {
    const svg = renderToStaticMarkup(<ShownIcon shown={shown} />);
    expect(svg).toContain('aria-hidden="true"');
    return /class="state-icon ([a-z-]+)"/.exec(svg)?.[1];
  });
  expect(names).toEqual([
    "speech",
    "play",
    "hourglass",
    "exclamation",
    "moon",
    "stop",
    "cross",
    "question",
  ]);
});

test("in the history, voltou and sem sinal are a filled circle, and esperando the hourglass", () => {
  const returned = renderToStaticMarkup(<ReturnIcon state="returned" />);
  const notSeen = renderToStaticMarkup(<ReturnIcon state="notSeen" />);
  const pending = renderToStaticMarkup(<ReturnIcon state="pending" />);
  expect(returned).toContain('class="state-icon check-circle"');
  expect(notSeen).toContain('class="state-icon question-circle"');
  expect(pending).toContain('class="state-icon hourglass"');
  for (const svg of [returned, notSeen]) {
    expect(svg).toContain(
      '<circle cx="8" cy="8" r="7.2" fill="currentColor" stroke="none"></circle>',
    );
    expect(svg).toContain("var(--on-badge)");
  }
});
