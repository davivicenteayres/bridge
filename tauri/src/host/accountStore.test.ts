import { expect, test } from "bun:test";
import link from "../../../Tests/shared/host-link.json";
import { AccountStore, type Owner } from "./accountStore.ts";
import { readEvent, type HostDesk } from "./desk.ts";
import type { Account, AccountEnded, AccountRequest, Met } from "./people.ts";
import type { Unasked } from "./words.ts";

const account: Account = {
  hasNoOwner: false,
  deletesNow: true,
  mayCancel: false,
  deletion: null,
  notDelivered: [],
  machines: [],
};
const met: Met = {
  number: "482915",
  secondsLeft: 300,
  with: { number: 2, since: 5, saysItIs: "mac", enteredByCode: false },
};
const settle = () => new Promise<void>((done) => void setTimeout(done, 0));

function fake(unasked: (request: AccountRequest) => Unasked | null = () => null, types = true) {
  const asked: AccountRequest[] = [];
  const typed: [number, string][] = [];
  const cancelled: number[] = [];
  let kept: Owner | null = null;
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
    typed: (errand, number) => {
      typed.push([errand, number]);
      return Promise.resolve(types);
    },
    watched: () => Promise.resolve(),
  };
  const memory = {
    read: () => kept,
    keep: (owner: Owner | null) => {
      kept = owner;
    },
  };
  const store = new AccountStore(desk, memory, "windows", () => 0);
  const end = async (ended: AccountEnded) => {
    store.hear({ kind: "account", errand: asked.length, what: { ended } });
    await settle();
  };
  return { store, asked, typed, cancelled, end, owner: () => kept };
}

test("entering goes by the browser, keeps the name and then reads the account", async () => {
  const { store, asked, end, owner } = fake();
  store.login("github");
  expect(store.read().login).toEqual({ at: "asking", with: "github" });
  await settle();
  store.hear({ kind: "opens", errand: 1 });
  expect(store.read().login?.at).toBe("browser");
  await end({ entered: { name: "Ana" } });
  expect(owner()).toEqual({ name: "Ana", provider: "github" });
  expect(asked.map(({ kind }) => kind)).toEqual(["login", "account"]);
  await end({ account });
  expect(store.read()).toMatchObject({ isIn: true, login: null, account });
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
  const closed = fake(() => "notOpen");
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

test("switching, leaving and deleting forget the owner; a refusal keeps everything", async () => {
  for (const ended of [
    { switchedAccount: { hasLeft: false } },
    "leftAccount",
    "accountDeleted",
    "startAgain",
  ] as const) {
    const { store, end, owner } = fake();
    store.login("github");
    await settle();
    await end({ entered: { name: "Ana" } });
    await end({ account });
    store.do({ kind: "switchAccount" });
    await settle();
    await end({ notDone: "moving" });
    expect(store.read().refused).toEqual({ kind: "switchAccount", why: "moving" });
    expect(owner()).not.toBeNull();
    await end({ account });
    store.do({ kind: "switchAccount" });
    await settle();
    await end(ended);
    expect(store.read()).toMatchObject({ isIn: false, account: null, doing: null, owner: null });
    expect(owner()).toBeNull();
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
    ...link.others.filter((one) => "forgotten" in one || "forgotYou" in one),
  ].map(readEvent);
  const kinds = new Set(read.map((event) => event?.kind));
  for (const kind of ["news", "account", "forgotten", "forgotYou"] as const)
    expect(kinds.has(kind)).toBe(true);
  expect(readEvent({ opens: { errand: 3, url: "https://ours.example/go/1" } })).toEqual({
    kind: "opens",
    errand: 3,
  });
});
