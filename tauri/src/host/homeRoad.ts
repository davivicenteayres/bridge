import { invoke } from "@tauri-apps/api/core";
import { useEffect, useSyncExternalStore } from "react";
import type { MacView } from "../mac/macView.ts";
import { clean } from "./words.ts";
import type { HostEvent } from "./desk.ts";
import { homeLink } from "../words/joining.ts";
import { places } from "../words/shared.ts";
import { forgetHome, heardAtHome, type Kept } from "./homeComputer.ts";

type By = "us" | "them" | "elsewhere";
export type HomeRoad = {
  isClosed: boolean;
  isWaiting: boolean;
  machine: string | null;
  name: string | null;
  by: By | null;
  tells: boolean;
};
type Gone = { gone: string; home: string | null; name: string | null; by: By };

export type RoadSource = {
  read: () => Promise<HomeRoad>;
  ends: (gone: Gone) => Promise<HomeRoad>;
  settles: () => Promise<HomeRoad>;
  joined: (machines: string[]) => Promise<HomeRoad>;
  reopen: () => Promise<HomeRoad>;
  stopTelling: () => Promise<HomeRoad>;
  isBusy: () => Promise<boolean>;
};

export const coreRoad: RoadSource = {
  read: () => invoke("home_road"),
  ends: (gone) => invoke("home_ends", gone),
  settles: () => invoke("home_settles"),
  joined: (machines) => invoke("home_joined", { machines }),
  reopen: () => invoke("home_reopen"),
  stopTelling: () => invoke("home_stop_telling"),
  isBusy: () => invoke("home_is_busy"),
};

export const homeTexts = {
  get title() {
    return homeLink.title();
  },
  get line() {
    return homeLink.macAsIs();
  },
  get closed() {
    return homeLink.closedMac();
  },
  get again() {
    return homeLink.again();
  },
  get also() {
    return homeLink.also();
  },
  get notKept() {
    return homeLink.notKept();
  },
  get notReopened() {
    return homeLink.notReopened();
  },
  get notEnded() {
    return homeLink.notClosed();
  },
  get keyLeft() {
    return homeLink.keyLeftWindows();
  },
  get busy() {
    return homeLink.busyMac();
  },
  get stuck() {
    return homeLink.finishOnMac();
  },
};

export function toldLine({ isClosed, isWaiting, tells, name, by }: HomeRoad): string | null {
  if (!isWaiting && !(isClosed && tells)) return null;
  const who = name === null ? homeLink.theMac() : `“${clean(name)}”`;
  const stops = isWaiting ? homeLink.willStop() : homeLink.hasStopped();
  if (by === "them") return homeLink.forgotHere({ who, here: places.thisWindows(), stops });
  return by === "elsewhere" ? homeLink.forgottenElsewhere({ who, stops }) : stops;
}

export type Farewell = {
  first?: string;
  lines: readonly string[];
  details?: readonly string[];
  waits: string | null;
};

export function farewell(mac: Pick<MacView, "link" | "stuck"> | null): Farewell {
  const isStuck = (mac?.stuck.length ?? 0) > 0;
  const answers = mac?.link === "live";
  return {
    first: homeLink.endsMac(),
    details: [homeLink.helloErased(), homeLink.sshStaysHere()],
    lines: isStuck && !answers ? [homeLink.stuckSome()] : [],
    waits: isStuck && answers ? homeTexts.stuck : null,
  };
}

export type RoadView = HomeRoad & { problem: string | null };

const open: RoadView = {
  isClosed: false,
  isWaiting: false,
  machine: null,
  name: null,
  by: null,
  tells: false,
  problem: null,
};

export class RoadStore {
  private view = open;
  private isSettling = false;
  private turn: Promise<void> = Promise.resolve();
  private readonly listeners = new Set<() => void>();

  constructor(
    private readonly source: RoadSource,
    private readonly kept: () => Kept = () => localStorage,
  ) {}

  read = (): RoadView => this.view;

  subscribe = (listener: () => void): (() => void) => {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  };

  hear(event: HostEvent, names: Readonly<Record<string, string>> = {}): Promise<void> {
    switch (event.kind) {
      case "computers": {
        const machines = event.all.flatMap((one) => (one.waiting ? [] : [one.machine]));
        return this.change(() => this.source.joined(machines), homeTexts.notKept);
      }
      case "gone":
        for (const { machine, isFromHere } of event.all)
          void this.ends(machine, isFromHere ? "us" : "elsewhere", names[machine] ?? null);
        return this.turn;
      case "forgotYou":
        for (const { machine } of event.by) void this.ends(machine, "them", names[machine] ?? null);
        return this.turn;
      default:
        return this.turn;
    }
  }

  private ends(gone: string, by: By, name: string | null): Promise<void> {
    return this.change(
      () => this.source.ends({ gone, home: heardAtHome(null, this.kept()), name, by }),
      homeTexts.notEnded,
    );
  }

  private settle(): void {
    if (this.isSettling) return;
    this.isSettling = true;
    const settled = this.source.settles();
    void settled
      .catch(() => null)
      .then(() => this.change(() => settled, homeTexts.notEnded))
      .then(() => {
        this.isSettling = false;
      });
  }

  look = (): Promise<void> => this.change(this.source.read, null);
  reopen = (): Promise<void> => this.change(this.source.reopen, homeTexts.notReopened);
  stopTelling = (): Promise<void> => this.change(this.source.stopTelling, homeTexts.notKept);

  mayEnd = async (): Promise<string | null> =>
    (await this.source.isBusy().catch(() => false)) ? homeTexts.busy : null;

  private change(act: () => Promise<HomeRoad>, problem: string | null): Promise<void> {
    this.turn = this.turn.then(async () => {
      const road = await act().catch(() => null);
      if (road !== null) return this.put({ ...road, problem: null });
      const now = await this.source.read().catch(() => this.view);
      const isLeft = problem === homeTexts.notEnded && now.isClosed;
      this.put({ ...now, problem: isLeft ? homeTexts.keyLeft : (problem ?? this.view.problem) });
    });
    return this.turn;
  }

  private put(view: RoadView): void {
    const isNew = !this.view.isClosed && view.isClosed;
    if (isNew && view.by === "us") forgetHome(this.kept());
    this.view = view;
    for (const listener of this.listeners) listener();
    if (view.isWaiting) this.settle();
  }
}

export const homeRoad = new RoadStore(coreRoad);

export function useHomeRoad(store = homeRoad): RoadView {
  useEffect(() => void store.look(), [store]);
  return useSyncExternalStore(store.subscribe, store.read, store.read);
}
