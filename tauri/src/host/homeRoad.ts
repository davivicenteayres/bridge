import { invoke } from "@tauri-apps/api/core";
import { useEffect, useSyncExternalStore } from "react";
import type { MacView } from "../mac/macView.ts";
import { clean } from "./words.ts";
import type { AccountStore, AccountView } from "./accountStore.ts";
import { forgetHome, heardAtHome } from "./homeComputer.ts";

export type HomeRoad = {
  isClosed: boolean;
  machine: string | null;
  name: string | null;
  tells: boolean;
};
type By = "us" | "them";
type Gone = { gone: string; home: string | null; name: string | null; by: By };

export type RoadSource = {
  read: () => Promise<HomeRoad>;
  ends: (gone: Gone) => Promise<HomeRoad>;
  joined: (machine: string) => Promise<HomeRoad>;
  reopen: () => Promise<HomeRoad>;
  stopTelling: () => Promise<HomeRoad>;
  isBusy: () => Promise<boolean>;
};

export const coreRoad: RoadSource = {
  read: () => invoke("home_road"),
  ends: (gone) => invoke("home_ends", gone),
  joined: (machine) => invoke("home_joined", { machine }),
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
  notEnded:
    "A Bridge não acabou de deixar a rede de casa: a chave ou o acesso pode ter ficado. Reabra a Bridge para tentar de novo.",
  busy: "Espere acabar o que está em andamento com o Mac.",
  stuck:
    "Acabe primeiro, no Mac, a mudança que parou no meio: sem a rede de casa, a Bridge não a consegue desfazer.",
};

export const toldLine = ({ isClosed, tells, name }: HomeRoad): string | null =>
  isClosed && tells
    ? `${name === null ? "O Mac" : `“${clean(name)}”`} esqueceu este Windows. A Bridge deixou de usar a rede de casa com ele.`
    : null;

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

type Followed = Pick<AccountView, "forgotten" | "forgotYou" | "done" | "joining" | "names">;
export type Happened = { machine: string; by: By | "joined" };

export function happened(before: Followed | null, now: Followed): Happened[] {
  const us = now.forgotten === before?.forgotten ? [] : now.forgotten.map(({ machine }) => machine);
  const them = now.forgotYou === before?.forgotYou ? [] : now.forgotYou;
  const { done, joining } = now;
  if (done !== before?.done && done?.kind === "forgot") us.push(done.machine);
  const isJoined = joining !== before?.joining && joining?.at === "joined";
  return [
    ...[...new Set(us)].map((machine) => ({ machine, by: "us" as const })),
    ...them.map((machine) => ({ machine, by: "them" as const })),
    ...(isJoined ? [{ machine: joining.machine, by: "joined" as const }] : []),
  ];
}

export type RoadView = HomeRoad & { problem: string | null };

const open: RoadView = {
  isClosed: false,
  machine: null,
  name: null,
  tells: false,
  problem: null,
};

export class RoadStore {
  private view = open;
  private last: Followed | null = null;
  private turn: Promise<void> = Promise.resolve();
  private readonly listeners = new Set<() => void>();

  constructor(
    private readonly source: RoadSource,
    private readonly kept: () => Storage | Parameters<typeof forgetHome>[0] = () => localStorage,
  ) {}

  read = (): RoadView => this.view;

  subscribe = (listener: () => void): (() => void) => {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  };

  follow(account: Pick<AccountStore, "read" | "subscribe">): void {
    account.subscribe(() => {
      const now = account.read();
      const all = happened(this.last, now);
      this.last = now;
      for (const one of all) void this.hear(one, now.names[one.machine] ?? null);
    });
  }

  hear({ machine, by }: Happened, name: string | null): Promise<void> {
    if (by === "joined") return this.change(() => this.source.joined(machine), homeTexts.notKept);
    return this.change(async () => {
      const home = heardAtHome(null, this.kept());
      const road = await this.source.ends({ gone: machine, home, name, by });
      if (by === "us" && road.isClosed && road.machine === machine) forgetHome(this.kept());
      return road;
    }, homeTexts.notEnded);
  }

  look = (): Promise<void> => this.change(this.source.read, null);
  reopen = (): Promise<void> => this.change(this.source.reopen, homeTexts.notKept);
  stopTelling = (): Promise<void> => this.change(this.source.stopTelling, homeTexts.notKept);

  mayEnd = async (): Promise<string | null> =>
    (await this.source.isBusy().catch(() => false)) ? homeTexts.busy : null;

  private change(act: () => Promise<HomeRoad>, problem: string | null): Promise<void> {
    this.turn = this.turn.then(async () => {
      const road = await act().catch(() => null);
      if (road !== null) return this.put({ ...road, problem: null });
      const now = await this.source.read().catch(() => this.view);
      this.put({ ...now, problem: problem ?? this.view.problem });
    });
    return this.turn;
  }

  private put(view: RoadView): void {
    this.view = view;
    for (const listener of this.listeners) listener();
  }
}

export const homeRoad = new RoadStore(coreRoad);

export function useHomeRoad(store = homeRoad): RoadView {
  useEffect(() => void store.look(), [store]);
  return useSyncExternalStore(store.subscribe, store.read, store.read);
}
