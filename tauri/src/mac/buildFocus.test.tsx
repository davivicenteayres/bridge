import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import { Shell } from "../App.tsx";
import { parseRequest } from "./buildFocus.ts";

test("only a non-empty text names the request the alert opened", () => {
  expect(parseRequest("req-1")).toBe("req-1");
  expect(parseRequest("")).toBeNull();
  expect(parseRequest(3)).toBeNull();
  expect(parseRequest(null)).toBeNull();
  expect(parseRequest({ request: "req-1" })).toBeNull();
});

test("a shell opened by the alert starts on Pedidos", () => {
  const here = { state: "known", computer: "windows" } as const;
  const opened = renderToStaticMarkup(
    <Shell here={here} start="agents" focus={{ request: "req-1", at: 1 }} />,
  );
  expect(opened).toContain('aria-label="Pedidos"');
  const plain = renderToStaticMarkup(<Shell here={here} start="agents" />);
  expect(plain).not.toContain('aria-label="Pedidos"');
});
