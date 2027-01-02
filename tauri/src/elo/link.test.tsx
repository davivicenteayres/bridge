import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import { Shell } from "../App.tsx";
import type { Here } from "../here.ts";
import { footerLine, parseLinkState } from "./link.ts";
import { linkFooter } from "../words/hello.ts";

const windows: Here = { state: "known", computer: "windows" };
const mac: Here = { state: "known", computer: "mac" };

test("only the three states the core sends are read", () => {
  expect(parseLinkState("ligado")).toBe("ligado");
  expect(parseLinkState("nao-ligado")).toBe("nao-ligado");
  expect(parseLinkState("procurando")).toBe("procurando");
  for (const other of ["Ligado", "não-ligado", "", null, 1, { state: "ligado" }]) {
    expect(parseLinkState(other)).toBeNull();
  }
});

test("on Windows the footer says whether the Mac is connected, never more than it knows", () => {
  expect(footerLine(windows, "ligado")).toBe("Mac · conectado");
  expect(footerLine(windows, "procurando")).toBe(linkFooter.greeting());
  expect(footerLine(windows, "nao-ligado")).toBe("O Mac não está ligado ao Windows");
  expect(footerLine(windows, null)).toBe("O Mac não está ligado ao Windows");
});

test("between the Mac leaving and the next relay the footer says it is off", () => {
  const states = ["ligado", "nao-ligado", "procurando", "ligado"] as const;
  expect(states.map((state) => footerLine(windows, state))).toEqual([
    "Mac · conectado",
    linkFooter.off(),
    linkFooter.greeting(),
    "Mac · conectado",
  ]);
});

test("the Mac footer and an unknown computer stay as they were", () => {
  expect(footerLine(mac, null)).toBe("Windows · conectado · visto agora");
  expect(footerLine({ state: "asking" }, "ligado")).toBe(linkFooter.looking());
});

test("the shell shows the link state in its footer", () => {
  const html = renderToStaticMarkup(<Shell here={windows} link="nao-ligado" />);
  expect(html).toContain("O Mac não está ligado ao Windows");
  expect(renderToStaticMarkup(<Shell here={windows} link="ligado" />)).toContain("Mac · conectado");
});
