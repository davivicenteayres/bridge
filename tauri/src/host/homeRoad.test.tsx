import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import { ForgetAsk } from "../ponte/Forget.tsx";
import { HomeClosedCard } from "../ponte/HomeClosed.tsx";
import type { HostEvent } from "./desk.ts";
import { keepHome } from "./homeComputer.ts";
import {
  farewell,
  homeTexts,
  RoadStore,
  toldLine,
  type HomeRoad,
  type RoadSource,
} from "./homeRoad.ts";

const mac = "07".repeat(32);
const server = "02".repeat(32);
const open: HomeRoad = {
  isClosed: false,
  isWaiting: false,
  machine: null,
  name: null,
  by: null,
  tells: false,
};
const names = { [mac]: "Mac" };
const goneHere = (machine: string): HostEvent => ({
  kind: "gone",
  all: [{ machine, isFromHere: true }],
});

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

function core({ fails = false, isLeft = false, waits = false } = {}) {
  const asked: unknown[] = [];
  const { promise: over, resolve: finish } = Promise.withResolvers<void>();
  let road = open;
  const source: RoadSource = {
    read: async () => road,
    ends: async (gone) => {
      asked.push(gone);
      if (gone.home === gone.gone && !fails)
        road = {
          isClosed: !waits,
          isWaiting: waits,
          machine: gone.gone,
          name: gone.name,
          by: gone.by,
          tells: gone.by !== "us",
        };
      if (fails || isLeft) throw new Error("no disk");
      return road;
    },
    settles: async () => {
      await over;
      return (road = { ...road, isClosed: true, isWaiting: false });
    },
    joined: async (machines) => {
      asked.push(machines);
      return road;
    },
    reopen: async () => (road = { ...road, isClosed: false, tells: false }),
    stopTelling: async () => (road = { ...road, tells: false }),
    isBusy: async () => true,
  };
  return { asked, source, finish };
}

test("forgetting the home Mac closes the road and forgets who it was", async () => {
  const { all, kept } = storage();
  const { asked, source } = core();
  const store = new RoadStore(source, () => kept);
  await store.hear(goneHere(server));
  expect(store.read().isClosed).toBe(false);
  expect(all.size).toBe(1);
  await store.hear(goneHere(mac), names);
  expect(asked.at(-1)).toEqual({ gone: mac, home: mac, name: "Mac", by: "us" });
  expect(store.read().isClosed).toBe(true);
  expect(all.size).toBe(0);
  await store.reopen();
  expect(store.read().isClosed).toBe(false);
});

test("only a computer that is really joined counts as back", async () => {
  const { asked, source } = core();
  const one = { name: null, system: null, controls: false } as const;
  await new RoadStore(source, () => storage().kept).hear({
    kind: "computers",
    all: [
      { ...one, machine: mac, waiting: false },
      { ...one, machine: server, waiting: true },
    ],
  });
  expect(asked).toEqual([[mac]]);
});

test("without a yes from here the screen says who, until it is closed", async () => {
  const told: [HostEvent, string][] = [
    [{ kind: "forgotYou", by: [{ machine: mac, controls: true }] }, "“Mac” esqueceu este Windows."],
    [
      { kind: "gone", all: [{ machine: mac, isFromHere: false }] },
      "“Mac” foi esquecido em outro computador seu.",
    ],
  ];
  for (const [event, who] of told) {
    const { all, kept } = storage();
    const store = new RoadStore(core().source, () => kept);
    await store.hear(event, names);
    expect(toldLine(store.read())).toBe(`${who} A Bridge deixou de usar a rede de casa com ele.`);
    expect(all.size).toBe(1);
    await store.stopTelling();
    expect(toldLine(store.read())).toBeNull();
    const html = renderToStaticMarkup(
      <HomeClosedCard road={store.read()} onAgain={() => {}} onOk={() => {}} />,
    );
    expect(html).toContain(homeTexts.closed);
    expect(html).toContain(homeTexts.again);
  }
});

test("while something is going it says it will stop, and stops when that ends", async () => {
  const { all, kept } = storage();
  const { source, finish } = core({ waits: true });
  const store = new RoadStore(source, () => kept);
  await store.hear(goneHere(mac), names);
  expect(store.read().isClosed).toBe(false);
  const html = renderToStaticMarkup(
    <HomeClosedCard road={store.read()} onAgain={() => {}} onOk={() => {}} />,
  );
  expect(html).toContain("assim que acabar");
  expect(html).not.toContain("<button");
  const closes = new Promise<void>((done) => {
    store.subscribe(() => {
      if (store.read().isClosed) done();
    });
  });
  finish();
  await closes;
  expect(all.size).toBe(0);
});

test("what could not be ended is said, and a key left behind is another thing", async () => {
  const still = new RoadStore(core({ fails: true }).source, () => storage().kept);
  await still.hear(goneHere(mac));
  expect(still.read()).toMatchObject({ isClosed: false, problem: homeTexts.notEnded });
  const left = new RoadStore(core({ isLeft: true }).source, () => storage().kept);
  await left.hear(goneHere(mac));
  expect(left.read()).toMatchObject({ isClosed: true, problem: homeTexts.keyLeft });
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
