import type { Computer } from "../computer.ts";
import { nameOf } from "../ponte/hub.ts";
import { calling, hear, send, type Joining } from "../ponte/join.ts";
import { afterAnswer, nextOf, timed, type Asked, type Vouching } from "../ponte/vouch.ts";
import { openOfAccount } from "../profile/photo.ts";
import type { HostDesk, HostEvent } from "./desk.ts";
import type {
  AboutYou,
  Account,
  AccountEnded,
  AccountNews,
  AccountRequest,
  AccountWhy,
  Forgotten,
  ForgotYou,
  ToldNames,
  Provider,
  Standing,
  You,
} from "./people.ts";
import { vouch as words } from "../words/joining.ts";

export type LoginFailure = { why: AccountWhy | "noPage" | "lost"; times: number };

export type Login =
  | { at: "asking"; with: Provider }
  | { at: "browser"; with: Provider }
  | { at: "failed"; with: Provider; failure: LoginFailure };

export type Done =
  | { kind: "left" }
  | { kind: "removed" }
  | { kind: "deleted" }
  | { kind: "deletedLater"; at: number }
  | { kind: "kept" }
  | { kind: "forgot"; machine: string }
  | { kind: "startedAgain" }
  | { kind: "switched"; hasLeft: boolean };

export type Refused = {
  kind: AccountRequest["kind"];
  why: AccountWhy | "unsure" | "notConfirmed" | "boxFailed";
};

export type Present = "confirmed" | "canceled" | "failed" | "missing";

export type Silent = "server" | "here";

export type AccountView = {
  isIn: boolean | null;
  account: Account | null;
  silent: Silent | null;
  isLooking: boolean;
  you: You;
  login: Login | null;
  hasGivenUp: boolean;
  isSilent: boolean;
  joining: Joining | null;
  doing: AccountRequest["kind"] | null;
  isInBrowser: boolean;
  isConfirming: boolean;
  done: Done | null;
  refused: Refused | null;
  forgotten: readonly Forgotten[];
  toldNames: ToldNames;
  forgotYou: readonly ForgotYou[];
  standing: Standing;
  guests: number;
  vouching: Vouching | null;
  names: Readonly<Record<string, string>>;
  since: Readonly<Record<string, number>>;
};

export const nobody: You = {
  machine: null,
  name: "",
  provider: null,
  photo: null,
  hasAccountPhoto: false,
  usesAccountPhoto: false,
};

const nothing: AccountView = {
  isIn: null,
  account: null,
  silent: null,
  isLooking: false,
  you: nobody,
  login: null,
  hasGivenUp: false,
  isSilent: false,
  joining: null,
  doing: null,
  isInBrowser: false,
  isConfirming: false,
  done: null,
  refused: null,
  forgotten: [],
  toldNames: {},
  forgotYou: [],
  standing: "fine",
  guests: 0,
  vouching: null,
  names: {},
  since: {},
};

const whyOf = (ended: AccountEnded): AccountWhy | null =>
  typeof ended === "object" && "notDone" in ended ? ended.notDone : null;

export class AccountStore {
  private view = nothing;
  private told = nobody;
  private readonly listeners = new Set<() => void>();
  private readonly going = new Map<number, AccountRequest>();
  private readonly starting = new Set<AccountRequest>();
  private failures = 0;
  private asked: Asked[] = [];
  private readonly replied = new Set<number>();
  private typing: number | null = null;
  private waiting: ReturnType<typeof setTimeout> | undefined;

  constructor(
    private readonly desk: HostDesk,
    private readonly here: Computer,
    private readonly now: () => number = Date.now,
    private readonly open: typeof openOfAccount = openOfAccount,
    private readonly comeToFront: () => void = () => {},
    private readonly patience = 5000,
    private readonly confirms: () => Promise<Present> = () => Promise.resolve("failed"),
  ) {}

  readonly read = () => this.view;

  readonly subscribe = (listener: () => void) => {
    this.listeners.add(listener);
    return () => {
      this.listeners.delete(listener);
    };
  };

  look(): void {
    if (this.isGoing("account")) return;
    this.put({ isLooking: true });
    void this.ask({ kind: "account" });
  }

  login(provider: Provider): void {
    if (this.isGoing("login")) return;
    this.put({ login: { at: "asking", with: provider }, hasGivenUp: false, isSilent: false });
    clearTimeout(this.waiting);
    this.waiting = setTimeout(() => {
      if (this.view.login?.at === "asking") this.put({ isSilent: true });
    }, this.patience);
    void this.ask({ kind: "login", with: provider });
  }

  join(): void {
    if (this.isGoing("join")) return;
    this.put({ joining: calling });
    void this.ask({ kind: "join" });
  }

  do(
    request: Exclude<
      AccountRequest,
      | { kind: "account" }
      | { kind: "login" }
      | { kind: "join" }
      | { kind: "nameComputer" }
      | { kind: "vouch" }
      | AboutYou
    >,
  ): void {
    if (this.view.doing !== null) return;
    this.put({ doing: request.kind, isInBrowser: false, done: null, refused: null });
    if (request.kind === "deleteAccount") void this.confirmFirst(request);
    else void this.ask(request);
  }

  private async confirmFirst(request: AccountRequest): Promise<void> {
    this.put({ isConfirming: true });
    const said = await this.confirms().catch((): Present => "failed");
    this.put({ isConfirming: false });
    if (said === "confirmed" || said === "missing") return void this.ask(request);
    this.put({
      doing: null,
      refused: said === "failed" ? { kind: request.kind, why: "notConfirmed" } : null,
    });
  }

  type(number: string): void {
    const { joining } = this.view;
    const [errand] = [...this.going].find(([, { kind }]) => kind === "join") ?? [];
    if (joining === null || errand === undefined) return;
    const sent = send(joining, number);
    if (sent === joining) return;
    this.put({ joining: sent });
    void this.desk.typed(errand, number).then((isTyped) => {
      if (!isTyped && this.view.joining === sent) this.put({ joining });
    });
  }

  giveUp(kind: "login" | "join" | "deleteAccount"): void {
    for (const request of this.starting) if (request.kind === kind) this.starting.delete(request);
    for (const [errand, request] of this.going) {
      if (request.kind !== kind) continue;
      this.going.delete(errand);
      this.desk.cancel(errand).catch(() => {});
    }
    if (kind === "login") this.put({ login: null, hasGivenUp: true });
    else if (kind === "join") this.put({ joining: null });
    else if (this.view.doing === kind) this.put({ doing: null });
    if (kind !== "join") this.look();
  }

  closeJoining(): void {
    if (this.isGoing("join")) this.giveUp("join");
    else this.put({ joining: null });
  }

  dismiss(): void {
    this.put({ done: null, refused: null });
  }

  rename(name: string): void {
    this.put({ you: { ...this.view.you, name } });
    this.change({ kind: "renameMe", name });
  }

  nameComputer(machine: string, name: string): void {
    this.put({ refused: null });
    void this.ask({ kind: "nameComputer", machine, name });
  }

  vouch(typed: string | null): void {
    const { vouching } = this.view;
    const isRefusal = vouching?.at === "over" && vouching.mayRetry && typed === null;
    if (!vouching || (vouching.at !== "asking" && !isRefusal)) return;
    const { asked } = vouching;
    this.replied.add(asked.request);
    this.put({ vouching: typed === null ? null : { asked, at: "confirming", typed } });
    void this.ask({ kind: "vouch", request: asked.request, typed });
    this.showAsked();
  }

  retryVouch(): void {
    const { vouching } = this.view;
    if (vouching?.at === "over" && vouching.mayRetry)
      this.put({ vouching: { asked: vouching.asked, at: "asking" } });
  }

  typesVouch(hasTyped: boolean): void {
    const { vouching } = this.view;
    this.typing = hasTyped && vouching?.at === "asking" ? vouching.asked.request : null;
  }

  closeVouch(): void {
    if (this.view.vouching?.at !== "over") return;
    this.put({ vouching: null });
    this.showAsked();
  }

  change(request: AboutYou): void {
    this.put({ refused: null });
    void this.ask(request);
  }

  hear(event: HostEvent): void {
    switch (event.kind) {
      case "computers": {
        const seen = event.all.map((one) => [one.machine, nameOf(one)]);
        return this.put({ names: { ...this.view.names, ...Object.fromEntries(seen) } });
      }
      case "toldNames":
        return this.put({ toldNames: event.names });
      case "forgotten":
        return this.put({ forgotten: event.all });
      case "forgotYou":
        return this.put({ forgotYou: event.by });
      case "standing":
        return this.put({ standing: event.standing });
      case "guests":
        return this.put({ guests: event.count });
      case "vouchAsked":
        this.asked = timed(event.all, this.asked, this.now());
        for (const request of this.replied)
          if (!this.asked.some((one) => one.request === request)) this.replied.delete(request);
        return this.showAsked();
      case "you":
        return this.know(event.you);
      case "accountPhoto": {
        const { number, kind, bytes } = event.photo;
        void this.open(bytes, kind)
          .catch(() => null)
          .then((pixels) => this.desk.openedPhoto(number, pixels))
          .catch(() => {});
        return;
      }
      case "opens":
        return this.opened(event.errand);
      case "pageRefused": {
        const request = this.going.get(event.errand);
        if (!request) return;
        this.desk.cancel(event.errand).catch(() => {});
        return this.lost(event.errand, request, "noPage");
      }
      case "account":
        return this.news(event.errand, event.what);
      case "news":
        if ("ended" in event.what && this.going.has(event.errand)) {
          const { ended } = event.what;
          if (
            ended === "cancelled" ||
            ended === "unsure" ||
            ended === "notConfirmed" ||
            ended === "boxFailed"
          )
            return this.news(event.errand, { ended });
        }
        return;
      case "closed":
        for (const errand of event.left) {
          const request = this.going.get(errand);
          if (request) this.lost(errand, request, "lost");
        }
        return this.put({ guests: 0 });
      default:
        return;
    }
  }

  private isGoing(kind: AccountRequest["kind"]): boolean {
    return [...this.starting, ...this.going.values()].some((one) => one.kind === kind);
  }

  private put(some: Partial<AccountView>): void {
    this.view = { ...this.view, ...some };
    for (const listener of this.listeners) listener();
  }

  private showAsked(): void {
    const { vouching } = this.view;
    const isTyping = vouching !== null && this.typing === vouching.asked.request;
    const next = nextOf(vouching, this.asked, this.replied, isTyping, this.now());
    if (next !== vouching) this.put({ vouching: next });
  }

  private answered(request: number, ended: AccountEnded): void {
    const { vouching } = this.view;
    if (vouching?.at !== "confirming" || vouching.asked.request !== request) return;
    const { asked } = vouching;
    const name = this.view.names[asked.on];
    const on = name === undefined ? words.aComputer() : `“${name}”`;
    const next = afterAnswer(asked, ended, this.asked, this.here, on);
    if (next?.at === "over" && next.mayRetry) this.replied.delete(request);
    this.put({ vouching: next });
    this.showAsked();
  }

  private know(you: You): void {
    this.told = you;
    this.put({ you });
  }

  private unchanged(request: AboutYou, why: Refused["why"]): void {
    this.put({ you: this.told, refused: { kind: request.kind, why } });
  }

  private notNamed(why: Refused["why"]): void {
    this.put({ refused: { kind: "nameComputer", why } });
  }

  private async ask(request: AccountRequest): Promise<void> {
    this.starting.add(request);
    const errand = await this.desk.number().catch(() => null);
    if (!this.starting.delete(request)) return;
    if (errand === null) return this.lost(-1, request, "lost");
    this.going.set(errand, request);
    const unasked = await this.desk.askAccount(request, errand);
    if (!this.going.has(errand)) {
      if (unasked === null) this.desk.cancel(errand).catch(() => {});
      return;
    }
    if (unasked === null) return;
    if (request.kind === "account") {
      this.going.delete(errand);
      return unasked === "nothingKept" ? this.out() : this.silent("here");
    }
    this.lost(errand, request, "lost");
  }

  private found(account: Account): void {
    const { login } = this.view;
    const hasEntered = login?.at === "failed" && login.failure.why === "lost";
    const entered = account.machines.flatMap(({ machine, since }) =>
      machine === null ? [] : [[machine, since] as const],
    );
    const since = { ...this.view.since, ...Object.fromEntries(entered) };
    const seen = { silent: null, isLooking: false };
    this.put({ ...seen, isIn: true, account, since, login: hasEntered ? null : login });
  }

  private out(): void {
    this.put({ isIn: false, account: null, silent: null, isLooking: false });
  }

  private silent(silent: Silent): void {
    this.put({ silent, isLooking: false });
  }

  private opened(errand: number): void {
    const { login } = this.view;
    if (this.going.get(errand)?.kind === "login" && login)
      this.put({ login: { at: "browser", with: login.with } });
    if (this.going.get(errand)?.kind === "deleteAccount") this.put({ isInBrowser: true });
  }

  private news(errand: number, news: AccountNews): void {
    const request = this.going.get(errand);
    if (!request) return;
    if (request.kind === "join") {
      if (this.view.joining) this.put({ joining: hear(this.view.joining, news, this.now()) });
      if (typeof news === "object" && "ended" in news) {
        this.going.delete(errand);
        this.look();
      }
      return;
    }
    if (typeof news !== "object" || !("ended" in news)) return;
    this.going.delete(errand);
    this.end(request, news.ended);
  }

  private end(request: AccountRequest, ended: AccountEnded): void {
    switch (request.kind) {
      case "account":
        if (typeof ended === "object" && "account" in ended) return this.found(ended.account);
        return whyOf(ended) === "notInAnAccount" ? this.out() : this.silent("server");
      case "login":
        return this.entered(request.with, ended);
      case "renameMe":
      case "choosePhoto":
      case "useAccountPhoto":
      case "removePhoto":
        return ended === "youChanged"
          ? undefined
          : this.unchanged(request, whyOf(ended) ?? "unsure");
      case "nameComputer":
        if (ended !== "computerNamed") this.notNamed(whyOf(ended) ?? "unsure");
        return;
      case "vouch":
        return this.answered(request.request, ended);
      default:
        return this.finished(request, ended);
    }
  }

  private entered(provider: Provider, ended: AccountEnded): void {
    if (typeof ended === "object" && "entered" in ended) {
      this.failures = 0;
      const wasAsked = this.view.login !== null;
      this.put({ login: null, isIn: true });
      if (wasAsked) this.comeToFront();
      return this.look();
    }
    if (ended === "cancelled" || ended === "givenUp") {
      this.put({ login: null });
      return this.look();
    }
    this.failed(provider, whyOf(ended) ?? "lost");
  }

  private failed(provider: Provider, why: LoginFailure["why"]): void {
    this.failures += 1;
    const failure = { why, times: this.failures };
    this.put({ login: { at: "failed", with: provider, failure } });
    this.look();
  }

  private finished(request: AccountRequest, ended: AccountEnded): void {
    const done = doneOf(request, ended);
    if (done === null) {
      const isGivenUp = ended === "cancelled" || ended === "givenUp";
      const refused: Refused | null = isGivenUp
        ? null
        : { kind: request.kind, why: unconfirmed(ended) ?? whyOf(ended) ?? "unsure" };
      this.put({ doing: null, isInBrowser: false, refused });
      return this.look();
    }
    this.put({ doing: null, isInBrowser: false, done });
    if (["left", "deleted", "startedAgain", "switched"].includes(done.kind)) {
      if (done.kind === "startedAgain" || done.kind === "switched") {
        this.know(nobody);
        this.put({ forgotYou: [], forgotten: [], joining: null });
      }
      return this.out();
    }
    this.look();
  }

  private lost(errand: number, request: AccountRequest, why: "noPage" | "lost"): void {
    this.going.delete(errand);
    switch (request.kind) {
      case "account":
        return this.silent("here");
      case "login":
        return this.failed(request.with, why);
      case "join": {
        const { joining } = this.view;
        if (!joining) return;
        const mayHaveJoined = ["confirming", "theirs", "vouch"].includes(joining.at);
        const ended: AccountEnded = mayHaveJoined ? "unsure" : { notDone: "failed" };
        this.put({ joining: hear(joining, { ended }, this.now()) });
        return this.look();
      }
      case "renameMe":
      case "choosePhoto":
      case "useAccountPhoto":
      case "removePhoto":
        return this.unchanged(request, "unsure");
      case "nameComputer":
        return this.notNamed("unsure");
      case "vouch":
        return this.answered(request.request, "unsure");
      default:
        this.put({
          doing: null,
          isInBrowser: false,
          refused: { kind: request.kind, why: "unsure" },
        });
        this.look();
    }
  }
}

const unconfirmed = (ended: AccountEnded) =>
  ended === "notConfirmed" || ended === "boxFailed" ? ended : null;

function doneOf(request: AccountRequest, ended: AccountEnded): Done | null {
  if (ended === "leftAccount") return { kind: "left" };
  if (ended === "accountDeleted") return { kind: "deleted" };
  if (ended === "startAgain") return { kind: "startedAgain" };
  if (ended === "accountChanged") {
    if (request.kind === "wasNotMe") return { kind: "removed" };
    if (request.kind === "cancelDeletion") return { kind: "kept" };
    return null;
  }
  if (request.kind === "forget" && (ended === "forgot" || ended === "notForgot"))
    return ended === "forgot" ? { kind: "forgot", machine: request.machine } : null;
  if (typeof ended !== "object") return null;
  if ("accountDeletedLater" in ended)
    return { kind: "deletedLater", at: ended.accountDeletedLater.at };
  if ("switchedAccount" in ended)
    return { kind: "switched", hasLeft: ended.switchedAccount.hasLeft };
  return null;
}
