import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import { ForgetAsk } from "../ponte/Forget.tsx";
import { HomeClosedCard } from "../ponte/HomeClosed.tsx";
import { keepHome } from "./homeComputer.ts";
import {
  farewell,
  happened,
  homeTexts,
  RoadStore,
  toldLine,
  type HomeRoad,
  type RoadSource,
} from "./homeRoad.ts";

const mac = "07".repeat(32);
const server = "02".repeat(32);
const open: HomeRoad = { isClosed: false, machine: null, name: null, tells: false };
const quiet = { forgotten: [], forgotYou: [], done: null, joining: null, names: {} };

function storage() {
  const all = new Map<string, string>();
  const kept = {
    getItem: (key: string) => all.get(key) ?? null,
    setItem: (key: string, value: string) => void all.set(key, value),
    removeItem: (key: string) => void all.delete(key),
  };
  keepHome({ link: "live", computer: mac }, kept);
  return { all, kept };
}

function core(fails = false) {
  const asked: unknown[] = [];
  let road = open;
  const source: RoadSource = {
    read: async () => road,
    ends: async (gone) => {
      asked.push(gone);
      if (fails) throw new Error("no disk");
      if (gone.home !== gone.gone) return road;
      road = { isClosed: true, machine: gone.gone, name: gone.name, tells: gone.by === "them" };
      return road;
    },
    joined: async () => road,
    reopen: async () => (road = { ...road, isClosed: false, tells: false }),
    stopTelling: async () => (road = { ...road, tells: false }),
    isBusy: async () => true,
  };
  return { asked, source };
}

test("each change in the account is told once", () => {
  const forgot = { ...quiet, forgotten: [{ machine: server, notTold: [] }] };
  const done = { ...forgot, done: { kind: "forgot", machine: mac } as const };
  expect(happened(null, quiet)).toEqual([]);
  expect(happened(quiet, forgot)).toEqual([{ machine: server, by: "us" }]);
  expect(happened(forgot, done)).toEqual([{ machine: mac, by: "us" }]);
  expect(happened(done, { ...done })).toEqual([]);
  expect(happened(done, { ...done, forgotYou: [mac] })).toEqual([{ machine: mac, by: "them" }]);
  const joining = { at: "joined", machine: mac } as const;
  expect(happened(quiet, { ...quiet, joining })).toEqual([{ machine: mac, by: "joined" }]);
});

test("forgetting the home Mac closes the road and forgets who it was", async () => {
  const { all, kept } = storage();
  const { asked, source } = core();
  const store = new RoadStore(source, () => kept);
  await store.hear({ machine: server, by: "us" }, null);
  expect(store.read().isClosed).toBe(false);
  expect(all.size).toBe(1);
  await store.hear({ machine: mac, by: "us" }, "Mac");
  expect(asked.at(-1)).toEqual({ gone: mac, home: mac, name: "Mac", by: "us" });
  expect(store.read().isClosed).toBe(true);
  expect(all.size).toBe(0);
  await store.reopen();
  expect(store.read().isClosed).toBe(false);
});

test("when the Mac forgets this Windows the screen says who, until it is closed", async () => {
  const { all, kept } = storage();
  const store = new RoadStore(core().source, () => kept);
  await store.hear({ machine: mac, by: "them" }, "Mac");
  expect(toldLine(store.read())).toBe(
    "“Mac” esqueceu este Windows. A Bridge deixou de usar a rede de casa com ele.",
  );
  expect(all.size).toBe(1);
  await store.stopTelling();
  expect(toldLine(store.read())).toBeNull();
  const html = renderToStaticMarkup(
    <HomeClosedCard road={store.read()} onAgain={() => {}} onOk={() => {}} />,
  );
  expect(html).toContain(homeTexts.closed);
  expect(html).toContain(homeTexts.again);
});

test("what could not be ended is said", async () => {
  const store = new RoadStore(core(true).source, () => storage().kept);
  await store.hear({ machine: mac, by: "us" }, null);
  expect(store.read().problem).toBe(homeTexts.notEnded);
});

test("the sheet waits only for a change the Mac can still finish", async () => {
  const card = { session: "s", title: "t", reached: "r", since: "x", note: "n" };
  expect(farewell({ link: "live", stuck: [], builds: null }).waits).toBeNull();
  expect(farewell({ link: "stale", stuck: [card], builds: null }).waits).toBeNull();
  expect(farewell({ link: "stale", stuck: [card], builds: null }).lines.at(-1)).toContain(
    "parou no meio",
  );
  const held = farewell({ link: "live", stuck: [card], builds: null });
  expect(held.waits).toBe(homeTexts.stuck);
  expect(farewell({ link: "live", stuck: [], builds: null }).lines).toEqual([]);
  expect(farewell({ link: "live", stuck: [], builds: [] }).lines).toEqual([
    "Os builds pedidos por agentes do Windows deixam de funcionar.",
  ]);
  const html = renderToStaticMarkup(
    <ForgetAsk name="Mac" home={held} onDone={() => {}} onForget={() => {}} />,
  );
  expect(html).toContain("disabled");
  expect(html.indexOf("rede de casa com ele")).toBeLessThan(html.indexOf("continuam lá"));
  expect(html.indexOf("Windows Hello")).toBeGreaterThan(html.indexOf("<details"));
  expect(await new RoadStore(core().source).mayEnd()).toBe(homeTexts.busy);
});
