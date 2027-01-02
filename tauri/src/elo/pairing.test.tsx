import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import type { Here } from "../here.ts";
import { SettingsScreen } from "../tabs/SettingsTab.tsx";
import { PairCard } from "./PairCard.tsx";
import {
  formatCode,
  macKeyOf,
  pairCard,
  parseCode,
  parseKeyState,
  problemOf,
  readProblem,
  removeProblemOf,
  type KeyView,
} from "./pairing.ts";
import { helloKey } from "../words/hello.ts";

const noKey: KeyView = { state: "read", supported: true, hasKey: false, sha256: null };
const withKey: KeyView = { state: "read", supported: true, hasKey: true, sha256: null };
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
  expect(card.says).toEqual([helloKey.needed()]);
  expect(card.buttons).toEqual([
    { label: "Registrar no Mac", action: "register", primary: true, enabled: true },
  ]);
});

test("with a key already here, it can be sent again, replaced or removed", () => {
  const card = pairCard("ligado", withKey, { state: "idle" });
  expect(card.says).toEqual([helloKey.hasKey()]);
  expect(card.buttons.map((button) => [button.label, button.enabled])).toEqual([
    ["Registrar no Mac", true],
    ["Registrar de novo", true],
    ["Tirar a chave", true],
  ]);
});

test("without the link the Mac buttons wait, and removing the key from this Windows still works", () => {
  for (const link of ["nao-ligado", "procurando", null] as const) {
    const card = pairCard(link, withKey, { state: "idle" });
    expect(card.says).toContain(helloKey.noLink());
    expect(card.buttons.map((button) => [button.action, button.enabled])).toEqual([
      ["register", false],
      ["again", false],
      ["remove", true],
    ]);
  }
});

test("removing the key asks first, says the Mac copy approves nothing and where to remove it there", () => {
  const card = pairCard("nao-ligado", withKey, { state: "confirmingRemove" });
  expect(card.says).toEqual([helloKey.confirmRemoveSays()]);
  expect(card.says[0]).toContain("sozinha não aprova nada");
  expect(card.says[0]).toContain(
    "“windows-hello” nos Ajustes da Bridge do Mac, em Elo com o Windows",
  );
  expect(card.buttons).toEqual([
    { label: "Tirar", action: "confirmRemove", primary: false, enabled: true },
    { label: "Cancelar", action: "cancel", primary: true, enabled: true, focus: true },
  ]);
});

test("while the key is removed nothing can be pressed, and afterwards the card says to remove it on the Mac", () => {
  const removing = pairCard("ligado", withKey, { state: "removing" });
  expect(removing.says).toEqual([helloKey.hasKey(), helloKey.removing()]);
  expect(removing.buttons.every((button) => !button.enabled)).toBe(true);
  const removed = pairCard("ligado", noKey, { state: "removed" });
  expect(removed.says).toEqual([helloKey.removed(), helloKey.needed()]);
  expect(removed.problem).toBeNull();
  expect(removed.buttons.map((button) => button.action)).toEqual(["register"]);
});

test("without a key there is nothing to remove", () => {
  for (const link of ["ligado", "nao-ligado"] as const) {
    const actions = pairCard(link, noKey, { state: "idle" }).buttons.map((button) => button.action);
    expect(actions).not.toContain("remove");
  }
});

test("a key that will not leave says why, in the core's words or a plain one", () => {
  expect(removeProblemOf("Não deu pra usar o Windows Hello: negado.")).toBe(
    "Não deu pra usar o Windows Hello: negado.",
  );
  for (const odd of ["", null, 3, new Error("x")]) {
    expect(removeProblemOf(odd)).toBe(helloKey.removeFailed());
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
  expect(card.says).toContain(helloKey.working());
  expect(card.buttons.every((button) => !button.enabled)).toBe(true);
});

test("the code is shown with what to do on the Mac, and nothing else to press but Pronto", () => {
  const card = pairCard("ligado", noKey, { state: "code", code: "116619" });
  expect(card.code).toBe("116619");
  expect(card.says).toEqual([helloKey.compare(), helloKey.noAnswer()]);
  expect(card.buttons.map((button) => button.label)).toEqual(["Pronto"]);
  const html = renderToStaticMarkup(<PairCard model={card} onAction={() => {}} />);
  expect(html).toContain("116 619");
  expect(html).toContain("aceite no Mac.");
});

test("a failure shows the reason and lets the person try again", () => {
  const card = pairCard("ligado", noKey, { state: "failed", problem: "O Mac recusou." });
  expect(card.problem).toBe("O Mac recusou.");
  expect(card.buttons[0]?.enabled).toBe(true);
  expect(problemOf("O elo caiu no meio do registro. Tente de novo.")).toBe(
    "O elo caiu no meio do registro. Tente de novo.",
  );
  expect(problemOf(new Error("x"))).toBe(helloKey.failed());
  expect(problemOf("")).toBe(helloKey.failed());
});

test("a Windows without Hello or a key that can't be read has no button", () => {
  expect(
    pairCard(
      "ligado",
      { state: "read", supported: false, hasKey: false, sha256: null },
      { state: "idle" },
    ),
  ).toEqual({
    says: [helloKey.noHello()],
    problem: null,
    code: null,
    buttons: [],
  });
  expect(pairCard("ligado", { state: "unreadable" }, { state: "idle" }).problem).toBe(
    helloKey.unreadable(),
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

test("a key the Hello could not read is its own state, with the reason, never no key", () => {
  const locked = "o Windows Hello está bloqueado por tentativas erradas";
  expect(parseKeyState({ supported: true, hasKey: false, problem: locked })).toEqual({
    state: "failedRead",
    problem: locked,
  });
  expect(parseKeyState({ supported: true, hasKey: true, problem: null })).toEqual(withKey);
  expect(parseKeyState({ supported: true, hasKey: false, problem: 3 })).toEqual({
    state: "unreadable",
  });
  expect(parseKeyState({ supported: true, hasKey: false, problem: "" })).toEqual({
    state: "unreadable",
  });
});

test("when the key could not be read, the card says why and offers to try again or remove it, never to register", () => {
  for (const link of ["ligado", "nao-ligado", null] as const) {
    const card = pairCard(
      link,
      { state: "failedRead", problem: "o Windows Hello está bloqueado por tentativas erradas" },
      { state: "idle" },
    );
    expect(card.says).toEqual([helloKey.failedRead()]);
    expect(card.problem).toBe(
      "Não deu pra ler a chave do Windows Hello: o Windows Hello está bloqueado por tentativas erradas.",
    );
    expect(card.buttons).toEqual([
      { label: "Tentar de novo", action: "retry", primary: true, enabled: true },
      { label: "Tirar a chave", action: "remove", primary: false, enabled: true },
    ]);
  }
  const removing = pairCard(
    "ligado",
    { state: "failedRead", problem: "bloqueado" },
    { state: "removing" },
  );
  expect(removing.says).toEqual([helloKey.failedRead(), helloKey.removing()]);
  expect(removing.buttons.every((button) => !button.enabled)).toBe(true);
  const asking = pairCard(
    "ligado",
    { state: "failedRead", problem: "bloqueado" },
    { state: "confirmingRemove" },
  );
  expect(asking.buttons.map((button) => button.action)).toEqual(["confirmRemove", "cancel"]);
  expect(readProblem("x")).toBe("Não deu pra ler a chave do Windows Hello: x.");
});

const digest = "105f39bc253e0ecdf8d2e4e46fe9efc9e707203069112301538c0a446cf5ecd2";
const other = "ab".repeat(32);
const mine: KeyView = { state: "read", supported: true, hasKey: true, sha256: digest };

test("the key state keeps only a lowercase sha256 of this Windows key", () => {
  expect(parseKeyState({ supported: true, hasKey: true, sha256: digest })).toEqual(mine);
  expect(parseKeyState({ supported: true, hasKey: true, sha256: digest.toUpperCase() })).toEqual({
    ...mine,
    sha256: null,
  });
});

test("what the Mac says about the key: an old Mac, no key, this key or another", () => {
  expect(macKeyOf(mine, null)).toBe("unknown");
  expect(macKeyOf(mine, { registered: false, sha256: null })).toBe("none");
  expect(macKeyOf(mine, { registered: true, sha256: digest })).toBe("same");
  expect(macKeyOf(mine, { registered: true, sha256: other })).toBe("other");
  expect(macKeyOf(mine, { registered: true, sha256: null })).toBe("unknown");
  expect(macKeyOf(noKey, { registered: true, sha256: digest })).toBe("unknown");
  expect(macKeyOf({ state: "reading" }, { registered: true, sha256: digest })).toBe("unknown");
});

test("when the Mac has this key the card says so and Registrar no Mac is gone", () => {
  const card = pairCard("ligado", mine, { state: "idle" }, "same");
  expect(card.says).toEqual([helloKey.macHasThis()]);
  expect(card.says.join(" ")).not.toContain("Registre no Mac");
  expect(card.buttons.map((button) => button.action)).toEqual(["again", "remove"]);
});

test("when the Mac has another key the card says so and keeps Registrar no Mac", () => {
  const card = pairCard("ligado", mine, { state: "idle" }, "other");
  expect(card.says).toEqual([helloKey.macHasOther(), helloKey.hasKey()]);
  expect(card.buttons.map((button) => button.action)).toEqual(["register", "again", "remove"]);
  const fresh = pairCard("ligado", noKey, { state: "idle" }, "other");
  expect(fresh.says).toEqual([helloKey.macHasOther(), helloKey.needed()]);
});

test("an old Mac or a Mac without the key keeps today's words", () => {
  for (const onMac of ["unknown", "none"] as const) {
    expect(pairCard("ligado", mine, { state: "idle" }, onMac).says).toEqual([helloKey.hasKey()]);
  }
});
