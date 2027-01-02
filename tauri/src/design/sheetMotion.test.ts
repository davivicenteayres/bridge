import { afterEach, beforeEach, expect, test } from "bun:test";
import { enterSheet as enter, leaveSheet as leave, sheetFrames } from "./sheetMotion.ts";
import { SheetPace, type SheetWord } from "./sheetPace.ts";
import { springs } from "./spring.ts";

type Run = { on: string; currentTime: number; frames: Keyframe[]; end: (how: string) => void };

let runs: Run[] = [];
let inBody: FakeNode[] = [];
let isReduced = false;
let waiting: ((at: number) => void)[] = [];
let said: SheetWord[] = [];
let pace = new SheetPace(() => undefined);

const enterSheet = (one: HTMLElement) => enter(one, pace);
const leaveSheet = (one: HTMLDialogElement) => leave(one, pace);

function draw(gaps: number[]) {
  let at = 0;
  for (const gap of [0, ...gaps]) {
    at += gap;
    for (const run of waiting.splice(0)) run(at);
  }
}
const real = {
  document: globalThis.document,
  window: globalThis.window,
  requestAnimationFrame: globalThis.requestAnimationFrame,
};

class FakeNode {
  children: FakeNode[] = [];
  className = "";
  value = "";
  checked: boolean | undefined = undefined;
  open = true;
  popover = "";
  inert = false;
  isShown = false;
  marks: Record<string, string> = {};
  style = { cssText: "" };
  classList = { contains: (one: string) => this.className.split(" ").includes(one) };
  constructor(
    readonly name: string,
    ...children: FakeNode[]
  ) {
    this.children = children;
  }
  append(...more: FakeNode[]) {
    this.children.push(...more);
  }
  remove() {
    inBody = inBody.filter((one) => one !== this);
  }
  setAttribute(key: string, value: string) {
    this.marks[key] = value;
  }
  removeAttribute(key: string) {
    delete this.marks[key];
  }
  showPopover() {
    this.isShown = true;
  }
  getBoundingClientRect() {
    return { left: 10, top: 20, width: 300, height: 200 };
  }
  querySelectorAll(): FakeNode[] {
    return this.children.flatMap((one) => [
      ...(one.name === "input" ? [one] : []),
      ...one.querySelectorAll(),
    ]);
  }
  cloneNode(): FakeNode {
    const copy = new FakeNode(this.name, ...this.children.map((one) => one.cloneNode()));
    copy.marks = { ...this.marks };
    copy.className = this.className;
    return copy;
  }
  animate(frames: Keyframe[], { pseudoElement }: KeyframeAnimationOptions) {
    const ends: [string, () => void][] = [];
    const run = {
      on: `${this.name}${pseudoElement ?? ""}`,
      currentTime: 0,
      frames,
      end: (how: string) => {
        for (const [when, then] of ends) if (when === how) then();
      },
      addEventListener: (when: string, then: () => void) => ends.push([when, then]),
    };
    runs.push(run);
    return run;
  }
}

beforeEach(() => {
  runs = [];
  inBody = [];
  isReduced = false;
  waiting = [];
  said = [];
  pace = new SheetPace((word) => said.push(word));
  pace.found(true);
  Object.assign(globalThis, {
    document: {
      documentElement: { dataset: {} },
      body: { append: (one: FakeNode) => inBody.push(one) },
      createElement: () => new FakeNode("ghost"),
    },
    requestAnimationFrame: (run: (at: number) => void) => waiting.push(run),
    window: { matchMedia: () => ({ matches: isReduced }) },
  });
});

afterEach(() => {
  for (const run of runs) run.end("finish");
  Object.assign(globalThis, real);
});

function sheet() {
  const buttons = new FakeNode("buttons");
  buttons.className = "window-buttons";
  const field = new FakeNode("input");
  const all = new FakeNode("dialog", new FakeNode("card", field), buttons);
  all.className = "ask-dialog";
  return { all: all as unknown as HTMLDialogElement, fake: all, field };
}

test("a sheet comes up from below, a little smaller and unseen, and rests exactly in place", () => {
  const { card, backdrop } = sheetFrames({ spring: springs.mark, from: 0, to: 1, velocity: 0 });
  expect(card[0]).toEqual({ opacity: 0, transform: "translateY(14.00px) scale(0.9600)" });
  expect(card.at(-1)).toEqual({ opacity: 1, transform: "translateY(0.00px) scale(1.0000)" });
  expect(backdrop.every(({ opacity }) => Number(opacity) >= 0 && Number(opacity) <= 1)).toBe(true);
});

test("only the card and the backdrop move: the sheet and the window buttons in it stay put", () => {
  enterSheet(sheet().all);
  expect(runs.map(({ on }) => on)).toEqual(["dialog::backdrop", "card"]);
});

test("what slides out is a copy nobody can reach, with what was typed, and it goes at the end", () => {
  const { all, field } = sheet();
  field.value = "web-server-b1";
  field.marks = { name: "agent" };
  leaveSheet(all);
  const [ghost] = inBody;
  expect(ghost).toMatchObject({ inert: true, popover: "manual", isShown: true });
  expect(ghost?.marks["aria-hidden"]).toBe("true");
  expect(ghost?.style.cssText).toContain("pointer-events:none");
  expect(ghost?.children.map(({ name }) => name)).toEqual(["card"]);
  expect(ghost?.querySelectorAll()[0]?.value).toBe("web-server-b1");
  expect(ghost?.querySelectorAll()[0]?.marks).toEqual({});
  expect(runs[0]?.frames.at(-1)).toEqual({ opacity: 0 });
  runs[0]?.end("finish");
  expect(inBody).toEqual([]);
});

test("closing midway goes back from where the sheet was", () => {
  const { all } = sheet();
  enterSheet(all);
  const [coming] = runs;
  if (coming) coming.currentTime = 60;
  const at = sheetFrames({ spring: springs.mark, from: 0, to: 1, velocity: 0 }).backdrop[6];
  leaveSheet(all);
  expect(Number(runs[2]?.frames[0]?.opacity)).toBeCloseTo(Number(at?.opacity), 5);
  expect(Number(at?.opacity)).toBeLessThan(0.9);
});

test("opening and closing fast leaves one copy at most, and none once a sheet is open", () => {
  for (let n = 0; n < 5; n += 1) {
    const { all } = sheet();
    enterSheet(all);
    expect(inBody).toEqual([]);
    const coming = runs.at(-2);
    if (coming) coming.currentTime = 100;
    leaveSheet(all);
    expect(inBody.length).toBe(1);
  }
  runs.at(-2)?.end("cancel");
  expect(inBody).toEqual([]);
});

test("an old copy that ends late does not take the new one away", () => {
  leaveSheet(sheet().all);
  const [old] = runs;
  leaveSheet(sheet().all);
  expect(inBody.length).toBe(1);
  old?.end("finish");
  expect(inBody.length).toBe(1);
});

test("with the motion reduced, it opens and closes at once", () => {
  isReduced = true;
  const { all } = sheet();
  enterSheet(all);
  leaveSheet(all);
  expect(runs).toEqual([]);
  expect(inBody).toEqual([]);
});

test("a sheet that never opened leaves nothing behind", () => {
  const { all, fake } = sheet();
  fake.open = false;
  leaveSheet(all);
  expect(inBody).toEqual([]);
});

const slow = [16, 30, 30, 30, 30, 30];
const fine = [16, 30, 30, 30, 30, 16];

function openAndRest(gaps: number[]) {
  const { all } = sheet();
  enterSheet(all);
  draw(gaps);
  for (const run of runs) run.end("finish");
}

test("two slow sheets in a row, and the next ones open at once until the Bridge closes", () => {
  openAndRest(slow);
  expect(pace.moves()).toBe(true);
  openAndRest(slow);
  expect(pace.moves()).toBe(false);
  expect(said).toEqual([
    { how: "first", late: 5, frames: 6 },
    { how: "off", late: [5, 5], most: 4 },
  ]);
  runs = [];
  waiting = [];
  const { all } = sheet();
  enterSheet(all);
  leaveSheet(all);
  expect([runs, inBody, waiting]).toEqual([[], [], []]);
});

test("one slow sheet between good ones changes nothing", () => {
  for (const gaps of [slow, fine, slow, fine]) openAndRest(gaps);
  expect(pace.moves()).toBe(true);
  expect(said).toEqual([{ how: "first", late: 5, frames: 6 }]);
});

test("closing counts too, and a sheet turned midway is not counted twice", () => {
  const { all } = sheet();
  enterSheet(all);
  draw(slow);
  const [coming] = runs;
  if (coming) coming.currentTime = 60;
  leaveSheet(all);
  draw(slow);
  for (const run of runs) run.end("finish");
  expect(said).toEqual([{ how: "first", late: 5, frames: 6 }]);
  expect(pace.moves()).toBe(true);
});

test("at rest, the sheet asks for no frame", () => {
  openAndRest(fine);
  waiting.splice(0).forEach((run) => run(0));
  expect(waiting).toEqual([]);
});
