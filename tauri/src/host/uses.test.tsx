import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import link from "../../../Tests/shared/host-link.json";
import { demoDesk, readEvent } from "./desk.ts";
import { HostPanel } from "./HostPanel.tsx";
import { HostStore, usedByGone } from "./store.ts";
import { UsedByGone, UsedList } from "./UsedHere.tsx";
import { ago, calledOf, holesOf, howOf, usedLine, whatOf, type Times, type Used } from "./uses.ts";

const now = new Date(1_798_003_600_000);
const at = now.getTime() / 1000;
const machine = "02".repeat(32);
const once = (what: Times["what"], went: Times["went"], last: number): Times => ({
  what,
  went,
  road: "direct",
  first: last,
  last,
  count: 1,
});
const used = (times: Times[], rest: Partial<Used> = {}): Used => ({
  machine,
  name: "Sala",
  times,
  cut: null,
  lost: null,
  unread: null,
  ...rest,
});

test("what the host says of a use is read whole, and a broken one is left out", () => {
  const read = link.others.flatMap((line) => ("used" in line ? [readEvent(line)] : []));
  expect(read).toEqual([
    {
      kind: "used",
      used: {
        machine,
        name: "Some Computer",
        times: [
          {
            what: "brought",
            road: "internet",
            went: "unknown",
            first: 1_798_000_060,
            last: 1_798_000_060,
            count: 1,
          },
          {
            what: "wrote",
            road: "direct",
            went: "done",
            first: 1_798_000_000,
            last: 1_798_000_030,
            count: 2,
          },
        ],
        cut: 1_797_000_000,
        lost: 1_797_000_001,
        unread: 1_797_000_002,
      },
    },
    { kind: "used", used: used([], { machine: "01".repeat(32), name: null }) },
  ]);
  expect(readEvent({ used: { machine } })).toBeNull();
  expect(readEvent({ showsUse: { machine } })).toEqual({ kind: "showsUse", machine });
});

test("the line says when it was used, and a refused request is no use", () => {
  const refused = once("opened", "refused", at - 60);
  expect(usedLine(used([refused, once("wrote", "done", at - 3600)]), now)).toBe(
    "Usou este computador há 1 h",
  );
  expect(usedLine(used([refused]), now)).toBe("Tentou usar este computador há 1 min");
  const cut = used([], { cut: at });
  expect(usedLine(cut, now)).toBe(holesOf(cut, now)[0] ?? "");
  expect(usedLine(used([]), now)).toBeNull();
  expect([ago(at - 2, now), ago(at - 30, now)]).toEqual(["agora", "há 30 s"]);
});

test("the list says what was done, how it went and what is missing", () => {
  const many = { ...once("wrote", "done", at - 3600), count: 3 };
  expect([whatOf(many), howOf(many)]).toEqual(["Enviou uma mensagem · 3 vezes", "direto · feito"]);
  const list = renderToStaticMarkup(
    <UsedList used={used([many], { lost: at - 60 })} name="Sala" now={now} onClose={() => {}} />,
  );
  for (const words of [
    "O que Sala fez neste computador",
    "Enviou uma mensagem · 3 vezes",
    "não conseguiu gravar há 1 min",
    "por 90 dias",
  ])
    expect(list).toContain(words);
});

test("the panel of a computer has its line, and a forgotten one is kept apart", () => {
  const store = new HostStore(demoDesk());
  const one = { machine, name: "Servidor" };
  const here = { agents: [], presets: [], projects: [] };
  const panel = () => renderToStaticMarkup(<HostPanel computer={one} store={store} here={here} />);
  expect(panel()).not.toContain("used-line");
  const today = Math.floor(Date.now() / 1000);
  const seen = used([once("wrote", "done", today - 7200)]);
  store.hear({ kind: "used", used: seen });
  expect(panel()).toContain("Usou este computador há 2 h");
  expect(usedByGone(store.read())).toEqual([seen]);
  const gone = renderToStaticMarkup(<UsedByGone used={seen} name={calledOf(seen, null, "x")} />);
  expect(gone).toContain("Não está mais na sua lista");
  const listed = readEvent(link.others.find((line) => "computers" in line));
  if (listed) store.hear(listed);
  expect(usedByGone(store.read())).toEqual([]);
  expect(usedByGone({ computers: [], uses: { [machine]: used([]) } })).toEqual([]);
  store.hear({ kind: "showsUse", machine });
  expect(store.read().asksToShow).toBe(machine);
  store.showedUse();
  expect(store.read().asksToShow).toBeNull();
});
