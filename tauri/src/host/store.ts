import type { Used } from "./uses.ts";
import { people } from "../words/shared.ts";
import {
  documentPage,
  lookWhileShown,
  windowTimers,
  type Page,
  type Timers,
} from "../shell/looking.ts";
import type { HostDesk, HostEvent } from "./desk.ts";
import type { Path, Reach } from "./people.ts";
import {
  another,
  endLine,
  isLook,
  changesCrossings,
  isMove,
  stuckLine,
  unreadableLine,
  unstick,
  machineOf,
  notAskedLine,
  shownAs,
  stepLine,
  twoAwakeLine,
  type Ended,
  type HereNow,
  type HostList,
  type HostListed,
  type HostShown,
  isWithoutClaude,
  type HostSystem,
  type LeftOut,
  type Moved,
  type Request,
  type Step,
  type Stuck,
  type Unasked,
  isSilence,
  noCodeLine,
  type HostCode,
  type KeptAside,
} from "./words.ts";

export type HostComputer = {
  machine: string;
  name: string;
  system?: HostSystem | null;
  controls?: boolean;
};

export type Errand = {
  number: number;
  request: Request;
  shown: HostShown;
  step: Step;
  leftOut: LeftOut | null;
  crossing: string | null;
  ended: Ended | null;
  notAsked: Unasked | null;
};

type Who = { shown: HostShown; machine: string | null };

export type HostView = {
  computers: readonly HostListed[];
  errands: readonly Errand[];
  lists: Readonly<Record<string, HostList>>;
  listedAt: Readonly<Record<string, number>>;
  problems: Readonly<Record<string, string>>;
  silent: readonly string[];
  withoutClaude: readonly string[];
  looking: readonly string[];
  twoAwake: readonly string[];
  names: Readonly<Record<string, Who>>;
  drafts: Readonly<Record<string, string>>;
  paths: Readonly<Record<string, Path>>;
  uses: Readonly<Record<string, Used>>;
  asksToShow: string | null;
  reach: Reach | null;
  codes: Readonly<Record<string, CodeSeen>>;
  stuck: readonly Stuck[];
  unreadable: number;
  kept: readonly KeptAside[];
};

export type CodeSeen = "looking" | HostCode | { not: string };
export const codeKey = (on: string | null, agent: string) => `${on ?? ""} ${agent}`;

export const isOver = (errand: Errand) => errand.ended !== null || errand.notAsked !== null;

function movedOf(ended: Ended | null): Moved | null {
  return typeof ended === "object" && ended !== null && "moved" in ended ? ended.moved : null;
}

function saysTwoAwake(ended: Ended | null): boolean {
  const moved = movedOf(ended);
  if (moved === null || "arrived" in moved || "arrivedStillListed" in moved) return false;
  return ("stayed" in moved ? moved.stayed : moved.unsettled) === "twoAwake";
}

function mayStillChange(ended: Ended | null): boolean {
  const moved = movedOf(ended);
  return (moved !== null && "unsettled" in moved) || saysTwoAwake(ended);
}

const isHere = (here: HereNow) =>
  typeof here === "object"
    ? here.arrived === "awake"
    : ["back", "thePersonTurnedItOn", "neverArrives"].includes(here);

export function isGood({ ended }: Errand): boolean {
  if (ended === null || typeof ended === "string") return false;
  if ("moved" in ended) return "arrived" in ended.moved && ended.moved.arrived === "awake";
  if ("stopped" in ended) return !ended.stopped.stillListed;
  if ("opened" in ended) return !ended.opened.withoutReading && ended.opened.seen === "running";
  if ("here" in ended) return isHere(ended.here);
  if ("said" in ended) return ended.said !== "queuedBehindPermission";
  return "setAside" in ended;
}

export function surelyNotSent({ ended, notAsked }: Errand): boolean {
  if (notAsked !== null) return true;
  if (typeof ended === "object" && ended !== null)
    return "refused" in ended && ended.refused !== "unsure";
  return (
    ended === "noRoad" || ended === "notSent" || ended === "boxFailed" || ended === "cancelled"
  );
}

export function mayTryAgain({ ended, request }: Errand): boolean {
  if (request.kind === "say") return false;
  const moved = movedOf(ended);
  return (
    ended === "boxFailed" || (moved !== null && "stayed" in moved && moved.stayed === "boxFailed")
  );
}

export const asksToGoOn = (step: Step): boolean =>
  typeof step === "object" && ("big" in step || "claude" in step);

export function lineOf(errand: Errand): string {
  if (errand.notAsked !== null) return notAskedLine(errand.notAsked, errand.shown);
  if (errand.ended !== null) return endLine(errand.ended, errand.request, errand.shown);
  return stepLine(errand.step, errand.request, errand.shown);
}

function whoOf(view: HostView, who: Who | undefined): HostShown {
  if (who === undefined) return shownAs(people.someAgent(), another());
  const there = view.computers.find((one) => one.machine === who.machine)?.name;
  return shownAs(who.shown.agent, there ?? who.shown.there);
}

const isGoing = (view: HostView, request: Request) =>
  view.errands.some(
    (one) => !isOver(one) && JSON.stringify(one.request) === JSON.stringify(request),
  );

export const stuckOf = (view: HostView): { stuck: Stuck; line: string }[] =>
  view.stuck
    .filter((one) => !isGoing(view, unstick(one)) && !isGoing(view, unstick(one, "there")))
    .map((stuck) => ({ stuck, line: stuckLine(stuck, shownOf(view, stuck)) }));

export const unreadableOf = (view: HostView): string | null =>
  view.unreadable === 0 || isGoing(view, { kind: "setUnreadableAside" })
    ? null
    : unreadableLine(view.unreadable);

export const shownOf = (view: HostView, { name, machine }: Stuck): HostShown =>
  whoOf(view, { shown: shownAs(name ?? people.someAgent(), another()), machine });

export function warningsOf(view: HostView): { crossing: string; line: string }[] {
  const seen = view.errands.filter((one) => saysTwoAwake(one.ended)).map((one) => one.crossing);
  const asked = view.stuck.filter(({ may }) => may === "choose").map(({ crossing }) => crossing);
  return view.twoAwake
    .filter((crossing) => !seen.includes(crossing) && !asked.includes(crossing))
    .map((crossing) => ({
      crossing,
      line: twoAwakeLine(whoOf(view, view.names[crossing])),
    }));
}

export const nameOf = (view: HostView, machine: string) =>
  view.computers.find((one) => one.machine === machine)?.name ?? another();

export const usedByGone = (view: Pick<HostView, "uses" | "computers">): Used[] =>
  Object.values(view.uses)
    .filter(
      (used) =>
        (used.times.length > 0 ||
          used.cut !== null ||
          used.lost !== null ||
          used.unread !== null) &&
        !view.computers.some(({ machine }) => machine === used.machine),
    )
    .toSorted((one, other) => (other.times[0]?.last ?? 0) - (one.times[0]?.last ?? 0));

const draftKey = (machine: string, agent: string) => `${machine} ${agent}`;

export const draftOf = (view: HostView, machine: string, agent: string) =>
  view.drafts[draftKey(machine, agent)] ?? "";

export type Doing = "waits" | "going" | "over" | "draft";

export function doingWith(
  view: Pick<HostView, "errands" | "drafts">,
  machine: string | null,
): Doing | null {
  if (machine === null) return null;
  const errands = view.errands.filter(
    ({ request }) => machineOf(request) === machine && !isLook(request),
  );
  const going = errands.filter((one) => !isOver(one));
  if (going.some(({ step }) => step === "confirming" || asksToGoOn(step))) return "waits";
  if (going.length > 0) return "going";
  if (errands.length > 0) return "over";
  const hasDraft = Object.entries(view.drafts).some(
    ([key, text]) => text !== "" && key.startsWith(draftKey(machine, "")),
  );
  return hasDraft ? "draft" : null;
}

const listEvery = 20_000;
const crossingsEvery = 60_000;

const nothing: HostView = {
  computers: [],
  errands: [],
  lists: {},
  listedAt: {},
  problems: {},
  silent: [],
  withoutClaude: [],
  looking: [],
  twoAwake: [],
  paths: {},
  uses: {},
  asksToShow: null,
  reach: null,
  codes: {},
  stuck: [],
  unreadable: 0,
  kept: [],
  names: {},
  drafts: {},
};

export class HostStore {
  private view = nothing;
  private readonly listeners = new Set<() => void>();
  private watched: HostComputer | null = null;
  private isAsking = false;
  private asksAgain = false;
  private readonly lookAgain = new Set<string>();
  private isDown = false;
  private isFollowing = false;
  private readonly others = new Set<(event: HostEvent) => void>();

  constructor(readonly desk: HostDesk) {}

  alsoTell(hears: (event: HostEvent) => void): void {
    this.others.add(hears);
  }

  readonly read = () => this.view;

  readonly subscribe = (listener: () => void) => {
    this.listeners.add(listener);
    return () => {
      this.listeners.delete(listener);
    };
  };

  follow(): void {
    if (this.isFollowing) return;
    this.isFollowing = true;
    this.desk
      .watch((event) => {
        this.hear(event);
        for (const hears of this.others) hears(event);
      })
      .catch(() => {
        this.isFollowing = false;
      });
  }

  watch(
    computer: HostComputer,
    page: Page = documentPage,
    timers: Timers = windowTimers,
  ): () => void {
    this.watched = computer;
    let isFirst = true;
    const look = () => {
      if (isFirst || !this.isDown) this.look(computer);
      isFirst = false;
    };
    const stop = lookWhileShown(look, page, listEvery, timers);
    return () => {
      stop();
      if (this.watched === computer) this.watched = null;
    };
  }

  look(computer: HostComputer): void {
    if (this.view.looking.includes(computer.machine)) return;
    this.put({ looking: [...this.view.looking, computer.machine] });
    void this.ask({ kind: "agents", on: computer.machine }, shownAs("", computer.name));
  }

  lookAtCode(on: string | null, agent: string, there: string): void {
    const key = codeKey(on, agent);
    if (this.view.codes[key] === "looking") return;
    this.put({ codes: { ...this.view.codes, [key]: "looking" } });
    void this.ask({ kind: "code", on, agent }, shownAs("", there));
  }

  async ask(request: Request, shown: HostShown): Promise<void> {
    let number: number;
    try {
      number = await this.desk.number();
    } catch {
      number = -1 - this.view.errands.length;
    }
    const errand: Errand = {
      number,
      request,
      shown,
      step: "asking",
      leftOut: null,
      crossing: null,
      ended: null,
      notAsked: null,
    };
    this.put({ errands: [...this.view.errands, errand] });
    const unasked = number < 0 ? "notOpen" : await this.desk.ask(request, number);
    if (unasked === null) return;
    this.change(number, () => ({ notAsked: unasked }));
    this.giveBack(number);
    this.closeLooks();
  }

  goesOn(number: number): void {
    this.change(number, ({ step }) => (asksToGoOn(step) ? { step: "asking" } : {}));
    this.desk.goesOn(number).catch(() => {});
  }

  cancel(number: number): void {
    this.desk.cancel(number).catch(() => {});
  }

  dismiss(number: number): void {
    this.put({
      errands: this.view.errands.filter((one) => one.number !== number || !isOver(one)),
    });
  }

  tryAgain({ number, request, shown }: Errand): Promise<void> {
    this.dismiss(number);
    return this.ask(request, shown);
  }

  watchAll(page: Page = documentPage, timers: Timers = windowTimers): () => void {
    const stop = this.sees((isWatched) => this.desk.watched(isWatched), page);
    const ask = () => {
      if (!this.isDown && !this.isAsking && this.view.computers.length > 0) this.askCrossings();
    };
    const stopAsking = lookWhileShown(ask, page, crossingsEvery, timers);
    return () => {
      stopAsking();
      stop();
    };
  }

  seeAll(page: Page = documentPage): () => void {
    return this.sees((isInSight) => this.desk.inSight(isInSight), page);
  }

  private sees(says: (isSeen: boolean) => Promise<void>, page: Page): () => void {
    const tell = (isSeen: boolean) => void says(isSeen).catch(() => {});
    const follow = () => tell(!page.hidden());
    follow();
    const stop = page.onChange(follow);
    return () => {
      stop();
      tell(false);
    };
  }

  showedUse(): void {
    if (this.view.asksToShow !== null) this.put({ asksToShow: null });
  }

  keepDraft(machine: string, agent: string, text: string): void {
    this.put({ drafts: { ...this.view.drafts, [draftKey(machine, agent)]: text } });
  }

  hear(event: HostEvent): void {
    switch (event.kind) {
      case "ready":
        this.isDown = false;
        if (this.watched) this.look(this.watched);
        return this.askCrossings();
      case "computers":
        return this.put({ computers: event.all });
      case "path":
        return this.put({ paths: { ...this.view.paths, [event.path.machine]: event.path } });
      case "reach":
        return this.put({ reach: event.reach });
      case "used":
        return this.put({ uses: { ...this.view.uses, [event.used.machine]: event.used } });
      case "showsUse":
        return this.put({ asksToShow: event.machine });
      case "crosses":
        return this.crosses(event.errand, event.crossing);
      case "confirming":
        return this.change(event.errand, ({ step }) =>
          event.isOpen ? { step: "confirming" } : step === "confirming" ? { step: "asking" } : {},
        );
      case "settled":
        return this.settle(event.crossing, event.how);
      case "closed":
        this.isDown = true;
        this.put({ paths: {}, reach: null });
        for (const number of event.left) {
          this.change(number, ({ request }) => ({
            ended: isMove(request) ? { moved: { unsettled: "lineLost" } } : "unsure",
          }));
        }
        return this.closeLooks();
      case "news":
        if ("goes" in event.what) {
          const step = event.what.goes;
          return this.change(event.errand, () => ({ step }));
        }
        if ("isBig" in event.what) {
          const step = { big: event.what.isBig };
          return this.change(event.errand, () => ({ step }));
        }
        if ("ordersClaude" in event.what) {
          const step = { claude: event.what.ordersClaude, since: Date.now() };
          return this.change(event.errand, () => ({ step }));
        }
        if ("opensWithout" in event.what) {
          const leftOut = event.what.opensWithout;
          return this.change(event.errand, () => ({ leftOut }));
        }
        return this.end(event.errand, event.what.ended);
      default:
        return;
    }
  }

  private put(some: Partial<HostView>): void {
    this.view = { ...this.view, ...some };
    for (const listener of this.listeners) listener();
  }

  private change(number: number, how: (errand: Errand) => Partial<Errand>): void {
    this.put({
      errands: this.view.errands.map((one) =>
        one.number === number && !isOver(one) ? { ...one, ...how(one) } : one,
      ),
    });
  }

  private find(number: number): Errand | undefined {
    return this.view.errands.find((one) => one.number === number);
  }

  private crosses(number: number, crossing: string): void {
    this.change(number, () => ({ crossing }));
    const errand = this.find(number);
    if (!errand) return;
    const who = { shown: errand.shown, machine: machineOf(errand.request) };
    this.put({ names: { ...this.view.names, [crossing]: who } });
  }

  private end(number: number, ended: Ended): void {
    this.change(number, () => ({ ended }));
    this.giveBack(number);
    this.closeLooks();
    const errand = this.find(number);
    const crossing = errand?.crossing;
    if (crossing && saysTwoAwake(ended) && !this.view.twoAwake.includes(crossing))
      this.put({ twoAwake: [...this.view.twoAwake, crossing] });
    if (errand && changesCrossings(errand.request)) this.askCrossings();
    if (errand && this.watched && this.watched.machine === machineOf(errand.request))
      this.lookAnew(this.watched);
  }

  private settle(crossing: string, how: Moved): void {
    const others = this.view.twoAwake.filter((one) => one !== crossing);
    const isTwice = "unsettled" in how && how.unsettled === "twoAwake";
    this.put({
      twoAwake: isTwice ? [...others, crossing] : others,
      errands: this.view.errands.map((one) =>
        one.crossing === crossing && mayStillChange(one.ended)
          ? { ...one, ended: { moved: how } }
          : one,
      ),
    });
    if (this.watched) this.lookAnew(this.watched);
    this.askCrossings();
  }

  private askCrossings(): void {
    this.asksAgain = this.isAsking;
    if (this.isAsking) return;
    this.isAsking = true;
    void this.ask({ kind: "crossings" }, shownAs("", another()));
  }

  private lookAnew(computer: HostComputer): void {
    if (this.view.looking.includes(computer.machine)) this.lookAgain.add(computer.machine);
    else this.look(computer);
  }

  private giveBack(number: number): void {
    const errand = this.find(number);
    if (!errand || errand.request.kind !== "say" || !surelyNotSent(errand)) return;
    const { on, agent, text } = errand.request;
    if (draftOf(this.view, on, agent) === "") this.keepDraft(on, agent, text);
  }

  private closeLooks(): void {
    for (const errand of this.view.errands) {
      if (!isLook(errand.request) || !isOver(errand)) continue;
      this.dismiss(errand.number);
      const { ended } = errand;
      const read = typeof ended === "object" ? ended : null;
      if (errand.request.kind === "code") {
        const seen =
          read && "code" in read
            ? read.code
            : { not: noCodeLine(ended, errand.request.on !== null, errand.shown) };
        const key = codeKey(errand.request.on, errand.request.agent);
        this.put({ codes: { ...this.view.codes, [key]: seen } });
        continue;
      }
      if (read && "crossings" in read) {
        const names = read.crossings.map(({ id, machine, name }) => [
          id,
          this.view.names[id] ?? { shown: shownAs(name ?? people.someAgent(), another()), machine },
        ]);
        const { stuck, unreadable, kept } = read;
        this.put({
          names: { ...this.view.names, ...Object.fromEntries(names) },
          stuck,
          unreadable,
          kept,
        });
      }
      if (errand.request.kind === "crossings") {
        this.isAsking = false;
        if (this.asksAgain && !this.isDown) this.askCrossings();
      }
      const machine = machineOf(errand.request);
      if (machine !== null)
        this.looked(machine, errand, read && "agents" in read ? read.agents : null);
    }
  }

  private looked(machine: string, errand: Errand, list: HostList | null): void {
    const { [machine]: _, ...problems } = this.view.problems;
    this.put({
      looking: this.view.looking.filter((one) => one !== machine),
      ...(list
        ? {
            lists: { ...this.view.lists, [machine]: list },
            listedAt: { ...this.view.listedAt, [machine]: Date.now() / 1000 },
            problems,
          }
        : { problems: { ...problems, [machine]: lineOf(errand) } }),
      silent: [
        ...this.view.silent.filter((one) => one !== machine),
        ...(isSilence(errand.ended) ? [machine] : []),
      ],
      withoutClaude: [
        ...this.view.withoutClaude.filter((one) => one !== machine),
        ...(isWithoutClaude(errand.ended) ? [machine] : []),
      ],
    });
    const isAgain = this.lookAgain.delete(machine);
    if (isAgain && !this.isDown && this.watched?.machine === machine) this.look(this.watched);
  }
}
