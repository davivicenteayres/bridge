import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import type { KeyView } from "../elo/pairing.ts";
import type { AgentsState } from "../agents.ts";
import { AgentsTab } from "../tabs/AgentsTab.tsx";
import { ponteHeading } from "../tabs/ponteHeading.ts";
import { firstJoin } from "../words/joining.ts";
import { unlinked } from "./macView.ts";
import { MAC_WAS_HERE, neverHadMac, rememberMac } from "./newMac.ts";

const none: KeyView = { state: "read", supported: true, hasKey: false, sha256: null };
const box = (kept: Record<string, string> = {}) => ({
  getItem: (name: string) => kept[name] ?? null,
  setItem: (name: string, value: string) => void (kept[name] = value),
  removeItem: (name: string) => void delete kept[name],
});

test("só é novo quem nunca teve um Mac: nem ligado, nem lembrado, nem com chave", () => {
  expect(neverHadMac(unlinked, box(), none)).toBe(true);
  expect(neverHadMac(null, box(), none)).toBe(false);
  expect(neverHadMac({ ...unlinked, link: "stale" }, box(), none)).toBe(false);
  expect(neverHadMac({ ...unlinked, problem: "caiu" }, box(), none)).toBe(false);
  expect(neverHadMac(unlinked, box({ "bridge.homeComputer": "07".repeat(32) }), none)).toBe(false);
  expect(neverHadMac(unlinked, box(), { ...none, hasKey: true })).toBe(false);
  for (const key of [{ state: "reading" }, { state: "unreadable" }] as const)
    expect(neverHadMac(unlinked, box(), key)).toBe(false);
});

test("o Mac que respondeu uma vez fica lembrado, e desligado não volta a ser novo", () => {
  const kept = box();
  rememberMac(unlinked, kept);
  expect(kept.getItem(MAC_WAS_HERE)).toBeNull();
  rememberMac({ ...unlinked, link: "live" }, kept);
  expect(neverHadMac(unlinked, kept, none)).toBe(false);
});

const linux = (agents: number) => [{ name: "Servidor", agents }];

const shown = (hasOthers: boolean, onJoin: (() => void) | null) =>
  renderToStaticMarkup(
    <AgentsTab
      here={{ state: "known", computer: "windows" } as never}
      agents={{ state: "looking" } as unknown as AgentsState}
      actions={{} as never}
      mac={unlinked}
      isAlone
      hasOthers={hasOthers}
      onJoin={onJoin}
    />,
  );

test("o convite toma o lugar do cartão do Mac, e some quando há outro computador", () => {
  expect(shown(false, () => {})).toContain(firstJoin.button());
  expect(shown(false, null)).toContain(firstJoin.whenLinked());
  expect(shown(false, null)).not.toContain(firstJoin.button());
  expect(shown(true, () => {})).not.toContain("first-join");
});

test("a aba Ponte convida em vez de procurar o Mac", () => {
  const state = {
    mac: unlinked,
    isAlone: true,
    free: false,
    bringing: null,
    coming: 0,
    here: 0,
    there: 0,
  };
  expect(ponteHeading(state).title).toBe(firstJoin.title());
  const with0 = ponteHeading({ ...state, others: linux(0) });
  expect(with0).toEqual({ title: "Nenhum agente rodando", line: firstJoin.choose() });
  for (const [here, agents] of [
    [0, 1],
    [1, 0],
    [1, 1],
  ] as const) {
    const { title } = ponteHeading({ ...state, here, others: linux(agents) });
    expect(title).not.toMatch(/Mac|Nenhum/);
  }
  expect(ponteHeading({ ...state, isAlone: false }).title).not.toBe(firstJoin.title());
});
