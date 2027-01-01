import { invoke } from "@tauri-apps/api/core";
import { useEffect, useSyncExternalStore } from "react";
import type { MacView } from "../mac/macView.ts";
import { clean } from "./words.ts";
import type { HostEvent } from "./desk.ts";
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
  title: "A Bridge não usa a rede de casa",
  line: "Os agentes do Mac ficam como estão, no próprio Mac.",
  closed: "A Bridge não usa o acesso de casa ao Mac.",
  again: "Voltar a usar",
  also: "Usar também a rede de casa",
  notKept: "Não consegui gravar isso. Tente de novo.",
  notReopened: "Não consegui voltar a usar a rede de casa. Tente de novo.",
  notEnded:
    "Não consegui gravar que a Bridge deixa de usar a rede de casa: ela ainda a usa. Reabra a Bridge para tentar de novo.",
  keyLeft:
    "A Bridge já não usa a rede de casa, mas não consegui apagar a chave do Windows Hello. Ela sai antes de você voltar a usar.",
  busy: "Espere acabar o que está em andamento com o Mac.",
  stuck:
    "Acabe primeiro, no Mac, a mudança que parou no meio: sem a rede de casa, a Bridge não a consegue desfazer.",
};

export function toldLine({ isClosed, isWaiting, tells, name, by }: HomeRoad): string | null {
  if (!isWaiting && !(isClosed && tells)) return null;
  const who = name === null ? "O Mac" : `“${clean(name)}”`;
  const stops = isWaiting
    ? "A Bridge deixa de usar a rede de casa com ele assim que acabar o que está em andamento."
    : "A Bridge deixou de usar a rede de casa com ele.";
  if (by === "them") return `${who} esqueceu este Windows. ${stops}`;
  return by === "elsewhere" ? `${who} foi esquecido em outro computador seu. ${stops}` : stops;
}

export type Farewell = {
  first?: string;
  lines: readonly string[];
  details?: readonly string[];
  waits: string | null;
};

export function farewell(mac: Pick<MacView, "link" | "stuck" | "builds"> | null): Farewell {
  const isStuck = (mac?.stuck.length ?? 0) > 0;
  const answers = mac?.link === "live";
  return {
    first:
      "A Bridge deixa também de usar a rede de casa com ele: não vai mais trazer, mandar nem desligar os agentes do Mac por aqui.",
    details: [
      "A chave do Windows Hello que aprova os pedidos ao Mac é apagada.",
      "O acesso por ssh que você configurou neste Windows continua. A Bridge não o apaga.",
    ],
    lines: [
      ...((mac?.builds ?? null) === null
        ? []
        : ["Os builds pedidos por agentes do Windows deixam de funcionar."]),
      ...(isStuck && !answers
        ? [
            "Uma mudança parou no meio, e não se sabe em que computador o agente ficou. O que estava guardado continua guardado.",
          ]
        : []),
    ],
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
