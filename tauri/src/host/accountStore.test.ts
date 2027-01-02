import { expect, test } from "bun:test";
import link from "../../../Tests/shared/host-link.json";
import { AccountStore, type Present } from "./accountStore.ts";
import { refusalLine } from "../profile/profile.ts";
import { readEvent, type HostDesk } from "./desk.ts";
import type { Account, AccountEnded, AccountRequest, Met, You } from "./people.ts";
import type { Unasked } from "./words.ts";

const account: Account = {
  hasNoOwner: false,
  deletesNow: true,
  mayCancel: false,
  deletion: null,
  notDelivered: [],
  links: [],
  machines: [],
};
const met: Met = {
  number: "482915",
  secondsLeft: 300,
  with: { number: 2, since: 5, saysItIs: "mac", enteredByCode: false },
};
const ana: You = {
  machine: "07".repeat(32),
  name: "Ana",
  provider: "github",
  photo: null,
  hasAccountPhoto: true,
  usesAccountPhoto: false,
};
const late = () => new Promise<void>((done) => void setTimeout(done, 60));
const settle = () => new Promise<void>((done) => void setTimeout(done, 0));

function fake(
  unasked: (request: AccountRequest) => Unasked | null = () => null,
  types = true,
  present: () => Promise<Present> = () => Promise.resolve("failed"),
) {
  const asked: AccountRequest[] = [];
  const typed: [number, string][] = [];
  const cancelled: number[] = [];
  const opened: [number, string | null][] = [];
  const desk: HostDesk = {
    watch: () => Promise.resolve(),
    number: () => Promise.resolve(asked.length + 1),
    ask: () => Promise.resolve("notOpen"),
    askAccount: (request) => {
      asked.push(request);
      return Promise.resolve(unasked(request));
    },
    cancel: (errand) => {
      cancelled.push(errand);
      return Promise.resolve();
    },
    goesOn: () => Promise.resolve(),
    typed: (errand, number) => {
      typed.push([errand, number]);
      return Promise.resolve(types);
    },
    watched: () => Promise.resolve(),
    inSight: () => Promise.resolve(),
    openedPhoto: (number, pixels) => {
      opened.push([number, pixels]);
      return Promise.resolve();
    },
  };
  const fronts: number[] = [];
  const confirmed: number[] = [];
  const store = new AccountStore(
    desk,
    "windows",
    () => 0,
    (bytes, kind) => {
      if (bytes.length === 0) return Promise.reject(new Error("broken"));
      return Promise.resolve(kind === "jpeg" ? "dots" : null);
    },
    () => fronts.push(asked.length),
    20,
    () => {
      confirmed.push(asked.length);
      return present();
    },
  );
  store.hear({ kind: "you", you: ana });
  const end = async (ended: AccountEnded) => {
    store.hear({ kind: "account", errand: asked.length, what: { ended } });
    await settle();
  };
  return { store, asked, typed, cancelled, opened, fronts, confirmed, end };
}

test("entering goes by the browser, and then reads the account", async () => {
  const { store, asked, fronts, end } = fake();
  store.login("github");
  expect(store.read().login).toEqual({ at: "asking", with: "github" });
  await settle();
  store.hear({ kind: "opens", errand: 1 });
  expect(store.read().login?.at).toBe("browser");
  await end({ entered: { name: "Ana" } });
  expect(asked.map(({ kind }) => kind)).toEqual(["login", "account"]);
  expect(fronts).toHaveLength(1);
  await end({ account });
  expect(store.read()).toMatchObject({ isIn: true, login: null, account });
  expect(fronts).toHaveLength(1);
});

test("the window comes forward only for a login still wanted here", async () => {
  const refused = fake();
  refused.store.login("github");
  await settle();
  await refused.end({ notDone: "saidNo" });
  expect(refused.fronts).toHaveLength(0);

  const { store, fronts } = fake();
  store.login("github");
  await settle();
  store.giveUp("login");
  store.hear({ kind: "account", errand: 1, what: { ended: { entered: { name: "Ana" } } } });
  await settle();
  expect(fronts).toHaveLength(0);
});

test("a login that fails says why, counts, and asks the account before anything else", async () => {
  const { store, asked } = fake();
  for (const times of [1, 2]) {
    store.login("google");
    await settle();
    const errand = asked.length;
    store.hear({ kind: "closed", left: [errand] });
    await settle();
    expect(store.read().login).toEqual({
      at: "failed",
      with: "google",
      failure: { why: "lost", times },
    });
    expect(asked.at(-1)?.kind).toBe("account");
    store.hear({ kind: "closed", left: [asked.length] });
  }
});

test("a login with no answer says so, goes on trying, and stops for good when given up", async () => {
  const { store, asked, cancelled, fronts, end } = fake();
  store.login("github");
  expect(store.read()).toMatchObject({ isSilent: false, hasGivenUp: false });
  await late();
  expect(store.read()).toMatchObject({ isSilent: true, login: { at: "asking" } });
  expect(cancelled).toEqual([]);
  store.giveUp("login");
  expect(store.read()).toMatchObject({ login: null, hasGivenUp: true });
  expect(cancelled).toEqual([1]);
  store.hear({ kind: "opens", errand: 1 });
  expect(store.read().login).toBeNull();
  expect(fronts).toEqual([]);
  await settle();
  store.login("github");
  expect(store.read()).toMatchObject({ isSilent: false, hasGivenUp: false });
  await settle();
  const errand = asked.length;
  store.hear({ kind: "opens", errand });
  await late();
  expect(store.read()).toMatchObject({ isSilent: false, login: { at: "browser" } });
  await end({ entered: { name: "Ana" } });
  expect(store.read()).toMatchObject({ isIn: true, login: null });
});

test("giving up right after asking asks nothing", async () => {
  const { store, asked } = fake();
  store.login("github");
  store.login("github");
  store.giveUp("login");
  await settle();
  expect(asked.map(({ kind }) => kind)).toEqual(["account"]);
  expect(store.read().login).toBeNull();
});

test("a page that is not ours stops the login", async () => {
  const { store, cancelled } = fake();
  store.login("github");
  await settle();
  store.hear({ kind: "pageRefused", errand: 1 });
  expect(cancelled).toEqual([1]);
  expect(store.read().login).toMatchObject({ at: "failed", failure: { why: "noPage" } });
});

test("without a list of computers nobody has entered yet; a silent server changes nothing", async () => {
  const closed = fake(() => "nothingKept");
  closed.store.look();
  await settle();
  expect(closed.store.read()).toMatchObject({ isIn: false, account: null });

  const { store, end } = fake();
  store.look();
  await settle();
  await end({ account });
  store.look();
  await settle();
  await end({ notDone: "noAnswer" });
  expect(store.read()).toMatchObject({ isIn: true, account });
});

test("opening with a silent server never asks to enter, and the account comes back when it answers", async () => {
  const { store, end } = fake();
  for (const why of ["noAnswer", "failed"] as const) {
    store.look();
    await settle();
    expect(store.read().isLooking).toBe(true);
    await end({ notDone: why });
    expect(store.read()).toMatchObject({
      isIn: null,
      account: null,
      silent: "server",
      isLooking: false,
    });
  }
  store.look();
  await settle();
  expect(store.read()).toMatchObject({ silent: "server", isLooking: true });
  await end({ account });
  expect(store.read()).toMatchObject({ isIn: true, account, silent: null, isLooking: false });

  const out = fake();
  out.store.look();
  await settle();
  await out.end({ notDone: "notInAnAccount" });
  expect(out.store.read()).toMatchObject({ isIn: false, silent: null });
});

test("joining waits for the server, then for the other, and types the number once", async () => {
  const { store, typed, end } = fake();
  store.join();
  expect(store.read().joining).toEqual({ at: "calling" });
  await settle();
  store.hear({ kind: "account", errand: 1, what: "waitsForOther" });
  expect(store.read().joining?.at).toBe("waiting");
  store.hear({ kind: "account", errand: 1, what: { met } });
  store.type("730264");
  store.type("730264");
  await settle();
  expect(typed).toEqual([[1, "730264"]]);
  expect(store.read().joining?.at).toBe("confirming");
  await end({ joined: { machine: "03".repeat(32) } });
  expect(store.read().joining?.at).toBe("joined");
});

test("a number that did not reach the program goes back to the box", async () => {
  const { store } = fake(() => null, false);
  store.join();
  await settle();
  store.hear({ kind: "account", errand: 1, what: { met } });
  store.type("730264");
  await settle();
  expect(store.read().joining?.at).toBe("numbers");
});

test("a program that closes while joining is unsure only after the number was sent", async () => {
  for (const [isSent, at] of [
    [false, "failed"],
    [true, "unsure"],
  ] as const) {
    const { store } = fake();
    store.join();
    await settle();
    store.hear({ kind: "account", errand: 1, what: { met } });
    if (isSent) store.type("730264");
    store.hear({ kind: "closed", left: [1] });
    expect(store.read().joining?.at).toBe(at);
  }
});

test("forgetting without the yes, or with a box that did not open, ends and forgets nobody", async () => {
  const machine = "02".repeat(32);
  for (const [ended, line] of [
    ["notConfirmed", "Não foi confirmado. Ninguém foi esquecido."],
    ["boxFailed", "Não deu para abrir a confirmação, e ninguém foi esquecido. Tente de novo."],
  ] as const) {
    const { store, asked } = fake();
    store.do({ kind: "forget", machine });
    await settle();
    const event = readEvent({ news: { errand: asked.length, what: { ended } } });
    if (event) store.hear(event);
    const { doing, refused, done } = store.read();
    expect([doing, done, refused && refusalLine(refused)]).toEqual([null, null, line]);
  }
});

test("only starting over forgets the person here; a refusal keeps everything", async () => {
  for (const ended of [
    { switchedAccount: { hasLeft: false } },
    "leftAccount",
    "accountDeleted",
    "startAgain",
  ] as const) {
    const { store, end } = fake();
    store.login("github");
    await settle();
    await end({ entered: { name: "Ana" } });
    await end({ account });
    store.do({ kind: "switchAccount" });
    await settle();
    await end({ notDone: "moving" });
    expect(store.read().refused).toEqual({ kind: "switchAccount", why: "moving" });
    expect(store.read().you).toEqual(ana);
    await end({ account });
    store.do({ kind: "switchAccount" });
    await settle();
    await end(ended);
    expect(store.read()).toMatchObject({ isIn: false, account: null, doing: null });
    const isOver = ended === "startAgain" || typeof ended === "object";
    expect(store.read().you.name).toBe(isOver ? "" : "Ana");
  }
});

test("taking a computer out is done only when the server says so", async () => {
  const { store, asked, end } = fake();
  store.do({ kind: "wasNotMe", number: 4 });
  expect(store.read()).toMatchObject({ doing: "wasNotMe", done: null });
  await settle();
  await end("accountChanged");
  expect(store.read()).toMatchObject({ doing: null, done: { kind: "removed" } });
  expect(asked.at(-1)?.kind).toBe("account");
});

test("the news of the account come through the same line as the others", () => {
  const read = [
    ...link.news.map(({ news }) => ({ news })),
    ...link.others.filter(
      (one) => "forgotten" in one || "forgotYou" in one || "gone" in one || "toldNames" in one,
    ),
  ].map(readEvent);
  const kinds = new Set(read.map((event) => event?.kind));
  for (const kind of ["news", "account", "forgotten", "forgotYou", "gone", "toldNames"] as const)
    expect(kinds.has(kind)).toBe(true);
  expect(readEvent({ opens: { errand: 3, url: "https://ours.example/go/1" } })).toEqual({
    kind: "opens",
    errand: 3,
  });
});

test("how this computer stands with its account is heard, and what is not known changes nothing", () => {
  const { store } = fake();
  const heard = link.others.flatMap((one) => ("standing" in one ? [readEvent(one)] : []));
  expect(heard.map((event) => event?.kind === "standing" && event.standing)).toEqual([
    "fine",
    { loosensAt: 1_798_000_000 },
    "cut",
    "anotherAccount",
  ]);
  for (const event of heard) if (event) store.hear(event);
  expect(store.read().standing).toBe("anotherAccount");
  for (const wrong of ["other", null, { loosensAt: "soon" }, {}])
    expect(readEvent({ standing: wrong })).toBeNull();
});

test("a new name shows at once, and the old one is back if it was not kept", async () => {
  const { store, asked, end } = fake();
  store.rename("Bia");
  expect(store.read().you.name).toBe("Bia");
  await settle();
  expect(asked).toEqual([{ kind: "renameMe", name: "Bia" }]);
  await end({ notDone: "failed" });
  expect(store.read()).toMatchObject({ you: ana, refused: { kind: "renameMe", why: "failed" } });
  store.rename("Bia");
  await settle();
  store.hear({ kind: "you", you: { ...ana, name: "Bia" } });
  await end("youChanged");
  expect(store.read()).toMatchObject({ you: { name: "Bia" }, refused: null });
  expect(asked).toHaveLength(2);
});

test("changing the photo does not end what else is going on", async () => {
  const { store, asked } = fake();
  store.do({ kind: "logout" });
  await settle();
  store.change({ kind: "removePhoto" });
  await settle();
  store.hear({ kind: "account", errand: asked.length, what: { ended: "youChanged" } });
  expect(store.read()).toMatchObject({ doing: "logout", refused: null });
});

test("the photo of the account is opened here, and an answer always goes back", async () => {
  const { store, opened } = fake();
  const hear = (accountPhoto: unknown) => {
    const event = readEvent({ accountPhoto });
    if (event) store.hear(event);
  };
  const [shared] = link.others.flatMap((line) =>
    "accountPhoto" in line ? [line.accountPhoto] : [],
  );
  hear(shared);
  hear({ number: 4, kind: "png", bytes: "AAAA" });
  hear({ number: 5, kind: "png", bytes: "not base64!" });
  hear({ number: 6, kind: "svg", bytes: "AAAA" });
  await settle();
  expect(opened).toEqual([
    [3, "dots"],
    [4, null],
    [5, null],
  ]);
  expect(store.read().you).toEqual(ana);
});

test("a computer gets a name only here, and a name that was not kept says so", async () => {
  const { store, asked, end } = fake();
  store.nameComputer("02".repeat(32), "Sala");
  await settle();
  expect(asked).toEqual([{ kind: "nameComputer", machine: "02".repeat(32), name: "Sala" }]);
  await end("computerNamed");
  expect(store.read().refused).toBeNull();
  store.nameComputer("02".repeat(32), "Sala");
  await settle();
  await end({ notDone: "failed" });
  expect(store.read()).toMatchObject({
    you: ana,
    refused: { kind: "nameComputer", why: "failed" },
  });
});

test("what is kept here and does not open is no reason to ask to enter", async () => {
  let why: Unasked | null = "notOpen";
  const { store, end } = fake(() => why);
  store.look();
  await settle();
  expect(store.read()).toMatchObject({ isIn: null, silent: "here", isLooking: false });
  why = null;
  store.look();
  await settle();
  await end({ account });
  expect(store.read()).toMatchObject({ isIn: true, account, silent: null });
});

test("only a yes, or a Windows with no Hello, asks for the account to be deleted", async () => {
  const last: Present[] = ["confirmed", "missing", "canceled", "failed"];
  for (const said of last) {
    const { store, asked, confirmed } = fake(undefined, true, () => Promise.resolve(said));
    store.do({ kind: "deleteAccount", with: "github" });
    expect(store.read()).toMatchObject({ doing: "deleteAccount", isConfirming: true });
    expect(asked).toEqual([]);
    await settle();
    const goes = said === "confirmed" || said === "missing";
    expect(confirmed).toEqual([0]);
    expect(asked).toEqual(goes ? [{ kind: "deleteAccount", with: "github" }] : []);
    expect(store.read().isConfirming).toBe(false);
    expect(store.read().doing).toBe(goes ? "deleteAccount" : null);
    const { refused } = store.read();
    expect(refused && refusalLine(refused)).toBe(
      said === "failed" ? "Não deu para confirmar que é você. Nada foi apagado." : null,
    );
  }
});

test("a box that breaks deletes nothing, and nothing else asks who is there", async () => {
  const broken = fake(undefined, true, () => Promise.reject(new Error("closed")));
  broken.store.do({ kind: "deleteAccount", with: "google" });
  await settle();
  expect(broken.asked).toEqual([]);
  expect(broken.store.read()).toMatchObject({ doing: null, refused: { why: "notConfirmed" } });
  for (const kind of ["cancelDeletion", "logout", "switchAccount"] as const) {
    const { store, asked, confirmed } = fake();
    store.do({ kind });
    await settle();
    expect(asked).toEqual([{ kind }]);
    expect(confirmed).toEqual([]);
  }
});
