import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import { Shell } from "../App.tsx";
import type { Here } from "../here.ts";
import { footerLine, linkTexts, parseLinkState } from "./link.ts";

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
  expect(footerLine(windows, "ligado", false)).toBe("Mac · conectado");
  expect(footerLine(windows, "procurando", false)).toBe(linkTexts.greeting);
  expect(footerLine(windows, "nao-ligado", false)).toBe("O Mac não está ligado ao Windows");
  expect(footerLine(windows, null, false)).toBe("O Mac não está ligado ao Windows");
});

test("between the Mac leaving and the next relay the footer says it is off", () => {
  const states = ["ligado", "nao-ligado", "procurando", "ligado"] as const;
  expect(states.map((state) => footerLine(windows, state, false))).toEqual([
    "Mac · conectado",
    linkTexts.off,
    linkTexts.greeting,
    "Mac · conectado",
  ]);
});

test("outside the demo the Mac footer never claims a Windows it cannot see", () => {
  for (const link of ["ligado", "nao-ligado", "procurando", null] as const) {
    expect(footerLine(mac, link, false)).toBe("Esta Bridge ainda não fala com o Windows");
    expect(footerLine(mac, link, false)).not.toContain("conectado");
  }
});

test("the demo Mac footer and an unknown computer stay as they were", () => {
  expect(footerLine(mac, null, true)).toBe("Windows · conectado · visto agora");
  expect(footerLine({ state: "asking" }, "ligado", false)).toBe(linkTexts.looking);
  expect(footerLine({ state: "asking" }, "ligado", true)).toBe(linkTexts.looking);
});

test("on Windows the demo flag changes nothing: the link state decides", () => {
  expect(footerLine(windows, "ligado", true)).toBe("Mac · conectado");
  expect(footerLine(windows, "nao-ligado", true)).toBe(linkTexts.off);
});

test("the shell shows the link state in its footer", () => {
  const html = renderToStaticMarkup(<Shell here={windows} link="nao-ligado" />);
  expect(html).toContain("O Mac não está ligado ao Windows");
  expect(renderToStaticMarkup(<Shell here={windows} link="ligado" />)).toContain("Mac · conectado");
});
