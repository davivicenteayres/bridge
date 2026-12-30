import { expect, test } from "bun:test";
import { springs } from "./spring.ts";
import { alongTrip, markPieces, slideMark, stops, turnTo, type Trip } from "./slide.ts";

const trip: Trip = { spring: springs.mark, from: 10, to: 210, velocity: 0 };

test("a trip starts where the mark is and ends on the new choice", () => {
  const all = stops(trip);
  expect(all[0]).toBeCloseTo(10, 6);
  expect(all.at(-1)).toBe(210);
});

test("changing the choice midway keeps the place and the velocity", () => {
  for (const at of [0.03, 0.08, 0.15]) {
    const before = alongTrip(trip, at);
    const turned = turnTo(trip, at, 60);
    const after = alongTrip(turned, 0);
    expect(after.position).toBeCloseTo(before.position, 6);
    expect(after.velocity).toBeCloseTo(before.velocity, 6);
    expect(stops(turned).at(-1)).toBe(60);
  }
});

test("going back to where it started also turns without a jump", () => {
  const turned = turnTo(trip, 0.05, 10);
  expect(alongTrip(turned, 0).velocity).toBeGreaterThan(0);
  expect(stops(turned).at(-1)).toBe(10);
});

test("the mark keeps round corners at any width: only the middle piece stretches", () => {
  const [head, middle, tail] = markPieces([10, 100], [70, 220], 13);
  expect(head).toEqual(["translateX(10px)", "translateX(100px)"]);
  expect(middle).toEqual(["translateX(22.5px) scaleX(35)", "translateX(112.5px) scaleX(95)"]);
  expect(tail).toEqual(["translateX(57px)", "translateX(207px)"]);
});

type FakeRun = { currentTime: number; cancelled: boolean; finish: () => void };

const button = (left: number) =>
  ({ offsetLeft: left, offsetTop: 4, offsetWidth: 60, offsetHeight: 26 }) as HTMLElement;

function stage(reduced: boolean) {
  const runs: FakeRun[] = [];
  const element = () => {
    const children: unknown[] = [];
    return {
      children,
      style: { setProperty: () => undefined },
      setAttribute: () => undefined,
      append: (child: Record<string, unknown>) => {
        children.push(child);
        child["remove"] = () => children.splice(children.indexOf(child), 1);
      },
      animate: () => {
        const run = {
          currentTime: 0,
          cancelled: false,
          finish: () => undefined as void,
          cancel: () => {
            run.cancelled = true;
          },
          addEventListener: (_: string, then: () => void) => {
            run.finish = then;
          },
        };
        runs.push(run);
        return run;
      },
    };
  };
  const strip = { ...element(), dataset: {} as Record<string, string> };
  const real = {
    document: globalThis.document,
    window: globalThis.window,
    style: globalThis.getComputedStyle,
  };
  Object.assign(globalThis, {
    document: { documentElement: { dataset: {} }, createElement: element },
    window: { matchMedia: () => ({ matches: reduced }) },
    getComputedStyle: () => ({ borderTopLeftRadius: "999px" }),
  });
  return {
    runs,
    marks: () => strip.children.length,
    sliding: () => "sliding" in strip.dataset,
    slide: (from: number, to: number) =>
      slideMark(strip as unknown as HTMLElement, button(from), button(to)),
    leave: () =>
      Object.assign(globalThis, {
        document: real.document,
        window: real.window,
        getComputedStyle: real.style,
      }),
  };
}

test("the mark lives only during the trip: a turn reuses it, and the end leaves nothing behind", () => {
  const page = stage(false);
  try {
    page.slide(4, 200);
    expect([page.marks(), page.sliding(), page.runs.length]).toEqual([1, true, 3]);
    page.slide(200, 80);
    expect(page.marks()).toBe(1);
    expect(page.runs.map((run) => run.cancelled)).toEqual([true, true, true, false, false, false]);
    page.runs[3]?.finish();
    expect([page.marks(), page.sliding()]).toEqual([0, false]);
  } finally {
    page.leave();
  }
});

test("with reduced motion the mark never appears", () => {
  const page = stage(true);
  try {
    page.slide(4, 200);
    expect([page.marks(), page.sliding(), page.runs.length]).toEqual([0, false, 0]);
  } finally {
    page.leave();
  }
});
