import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import type { Here } from "../here.ts";
import { SettingsScreen } from "../tabs/SettingsTab.tsx";
import { PairCard } from "./PairCard.tsx";
import {
  formatCode,
  pairCard,
  pairTexts,
  parseCode,
  parseKeyState,
  problemOf,
  type KeyView,
} from "./pairing.ts";

const noKey: KeyView = { state: "read", supported: true, hasKey: false };
const withKey: KeyView = { state: "read", supported: true, hasKey: true };
const windows: Here = { state: "known", computer: "windows" };
const mac: Here = { state: "known", computer: "mac" };

test("the key state and the code are checked before they become types", () => {
  expect(parseKeyState({ supported: true, hasKey: false })).toEqual(noKey);
  expect(parseKeyState({ supported: "yes", hasKey: false })).toEqual({ state: "unreadable" });
  expect(parseKeyState(null)).toEqual({ state: "unreadable" });
  expect(parseKeyState([true, false])).toEqual({ state: "unreadable" });
  expect(parseCode("116619")).toBe("116619");
  for (const bad of ["11661", "1166190", "116 619", "abcdef", 116619, null]) {
    expect(parseCode(bad)).toBeNull();
  }
  expect(formatCode("004213")).toBe("004 213");
});

test("with the link on and no key, one button registers", () => {
  const card = pairCard("ligado", noKey, { state: "idle" });
  expect(card.says).toEqual([pairTexts.needed]);
  expect(card.buttons).toEqual([
    { label: "Registrar no Mac", action: "register", primary: true, enabled: true },
  ]);
});

test("with a key already here, it can be sent again or replaced", () => {
  const card = pairCard("ligado", withKey, { state: "idle" });
  expect(card.says).toEqual([pairTexts.hasKey]);
  expect(card.buttons.map((button) => [button.label, button.enabled])).toEqual([
    ["Registrar no Mac", true],
    ["Registrar de novo", true],
  ]);
});

test("without the link the buttons wait and the card says where to turn it on", () => {
  for (const link of ["nao-ligado", "procurando", null] as const) {
    const card = pairCard(link, withKey, { state: "idle" });
    expect(card.says).toContain(pairTexts.noLink);
    expect(card.buttons.every((button) => !button.enabled)).toBe(true);
  }
});

test("registering again asks first, with the focus on Cancelar", () => {
  const card = pairCard("ligado", withKey, { state: "confirming" });
  expect(card.says).toEqual([
    "A chave de agora deixa de valer. Até o Mac aceitar a nova, nada que mude o Mac pode ser aprovado deste Windows.",
  ]);
  expect(card.buttons).toEqual([
    { label: "Registrar de novo", action: "confirm", primary: false, enabled: true },
    { label: "Cancelar", action: "cancel", primary: true, enabled: true, focus: true },
  ]);
  expect(pairCard("nao-ligado", withKey, { state: "confirming" }).buttons[0]?.enabled).toBe(false);
  const idle = pairCard("ligado", withKey, { state: "idle" });
  expect(idle.buttons.find((button) => button.label === "Registrar de novo")?.action).toBe("again");
});

test("while registering nothing can be pressed twice", () => {
  const card = pairCard("ligado", withKey, { state: "working" });
  expect(card.says).toContain(pairTexts.working);
  expect(card.buttons.every((button) => !button.enabled)).toBe(true);
});

test("the code is shown with what to do on the Mac, and nothing else to press but Pronto", () => {
  const card = pairCard("ligado", noKey, { state: "code", code: "116619" });
  expect(card.code).toBe("116619");
  expect(card.says).toEqual([pairTexts.compare, pairTexts.noAnswer]);
  expect(card.buttons.map((button) => button.label)).toEqual(["Pronto"]);
  const html = renderToStaticMarkup(<PairCard model={card} onAction={() => {}} />);
  expect(html).toContain("116 619");
  expect(html).toContain("Touch ID");
});

test("a failure shows the reason and lets the person try again", () => {
  const card = pairCard("ligado", noKey, { state: "failed", problem: "O Mac recusou." });
  expect(card.problem).toBe("O Mac recusou.");
  expect(card.buttons[0]?.enabled).toBe(true);
  expect(problemOf("O elo caiu no meio do registro. Tente de novo.")).toBe(
    "O elo caiu no meio do registro. Tente de novo.",
  );
  expect(problemOf(new Error("x"))).toBe(pairTexts.failed);
  expect(problemOf("")).toBe(pairTexts.failed);
});

test("a Windows without Hello or a key that can't be read has no button", () => {
  expect(
    pairCard("ligado", { state: "read", supported: false, hasKey: false }, { state: "idle" }),
  ).toEqual({
    says: [pairTexts.noHello],
    problem: null,
    code: null,
    buttons: [],
  });
  expect(pairCard("ligado", { state: "unreadable" }, { state: "idle" }).problem).toBe(
    pairTexts.unreadable,
  );
  expect(pairCard("ligado", { state: "reading" }, { state: "idle" }).buttons).toEqual([]);
});

test("the card sits in the Mac connection group on Windows, and never on the Mac", () => {
  const view = {
    state: "read",
    saved: { acceptsWarnings: true, opensWithWindows: null },
    saving: false,
    problem: null,
  } as const;
  const card = (
    <PairCard model={pairCard("ligado", noKey, { state: "idle" })} onAction={() => {}} />
  );
  const html = renderToStaticMarkup(
    <SettingsScreen
      here={windows}
      view={view}
      log={{ state: "none" }}
      onAccepts={() => {}}
      onOpens={() => {}}
      onOpenLog={() => {}}
      pair={card}
    />,
  );
  const group = html.slice(html.indexOf("Conexão com o Mac"));
  expect(group.slice(0, group.indexOf("No terminal"))).toContain("Registrar no Mac");
  const onMac = renderToStaticMarkup(
    <SettingsScreen
      here={mac}
      view={view}
      log={{ state: "none" }}
      onAccepts={() => {}}
      onOpens={() => {}}
      onOpenLog={() => {}}
    />,
  );
  expect(onMac).not.toContain("Windows Hello");
});
