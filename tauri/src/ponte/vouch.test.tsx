import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import link from "../../../Tests/shared/host-link.json" with { type: "json" };
import vouchEnds from "../../../Tests/shared/vouch-ends.json" with { type: "json" };
import { AccountStore } from "../host/accountStore.ts";
import { demoDesk, readEvent } from "../host/desk.ts";
import { readAccountNews, type AccountEnded, type AccountRequest } from "../host/people.ts";
import { hear, send, waiting } from "./join.ts";
import { confirms, leavesToo, saidOf, whereToVouch } from "./vouch.ts";
import { Vouch } from "./Vouch.tsx";

const server = "02".repeat(32);
const tower = "01".repeat(32);
const one = (request: number, rest = {}) => ({
  request,
  on: server,
  secondsLeft: 240,
  joins: null,
  answered: false,
  ...rest,
});
const says = (where: string) => `Agora abra a Bridge ${where} e digite lá este número.`;
const nothing = () => undefined;
const acts = { onAnswer: nothing, onType: nothing, onRetry: nothing, onClose: nothing };
const settle = () => new Promise<void>((done) => void setTimeout(done, 0));

function open(clock = { now: 1000 }) {
  const asked: AccountRequest[] = [];
  const desk = {
    ...demoDesk(),
    askAccount: (request: AccountRequest) => {
      asked.push(request);
      return Promise.resolve(null);
    },
  };
  const store = new AccountStore(desk, "windows", () => clock.now);
  const tell = (...all: ReturnType<typeof one>[]) => store.hear({ kind: "vouchAsked", all });
  const end = async (ended: AccountEnded) => {
    await settle();
    store.hear({ kind: "account", errand: asked.length, what: { ended } });
  };
  return { store, asked, tell, end };
}

test("the list of who asks is read as the host sends it", () => {
  const read = link.others.flatMap((line) => ("vouchAsked" in line ? [readEvent(line)] : []));
  expect(read).toEqual([
    {
      kind: "vouchAsked",
      all: [one(4, { joins: tower }), one(5, { on: tower, secondsLeft: 9, answered: true })],
    },
    { kind: "vouchAsked", all: [] },
  ]);
});

test("each end says the same in both apps", () => {
  for (const { ended, ...said } of vouchEnds) {
    const read = readAccountNews({ ended });
    if (typeof read !== "object" || !("ended" in read)) throw new Error("no end");
    const shown = saidOf(read.ended, "windows", "“Servidor”");
    expect(shown).toEqual(said.title === null ? null : { ...said, title: said.title });
  }
});

test("the time runs from when the request came, and the same request does not start it again", () => {
  const { store, tell } = open();
  tell(one(1));
  expect(store.read().vouching).toMatchObject({ at: "asking", asked: { endsAt: 241_000 } });
  tell(one(1, { secondsLeft: 200 }));
  expect(store.read().vouching).toMatchObject({ asked: { endsAt: 241_000 } });
});

test("a number goes out once, and its end stays until the person closes it", async () => {
  const { store, asked, tell, end } = open();
  tell(one(1), one(2));
  store.vouch("730264");
  store.vouch("730264");
  expect(store.read().vouching).toMatchObject({ at: "confirming", typed: "730264" });
  await end({ notDone: "wrongNumber" });
  expect(asked).toEqual([{ kind: "vouch", request: 1, typed: "730264" }]);
  tell(one(2));
  expect(store.read().vouching).toMatchObject({ at: "over", asked: { request: 1 } });
  store.closeVouch();
  expect(store.read().vouching).toMatchObject({ at: "asking", asked: { request: 2 } });
});

test("a no closes the box at once, and the same request never opens it again", async () => {
  const { store, asked, tell, end } = open();
  tell(one(1));
  store.vouch(null);
  expect(store.read().vouching).toBeNull();
  tell(one(1));
  await end("givenUp");
  expect(store.read().vouching).toBeNull();
  expect(asked).toEqual([{ kind: "vouch", request: 1, typed: null }]);
  tell(one(1, { answered: true }), one(2));
  expect(store.read().vouching).toMatchObject({ asked: { request: 2 } });
});

test("answered elsewhere is said; a request that only ended closes the box in silence", () => {
  const { store, tell } = open();
  tell(one(1));
  tell(one(1, { answered: true }));
  expect(store.read().vouching).toMatchObject({
    at: "over",
    said: { title: "Já foi respondido em outro computador." },
  });
  store.closeVouch();
  expect(store.read().vouching).toBeNull();
  tell(one(3));
  tell();
  expect(store.read().vouching).toBeNull();
});

test("the box that opens by itself does not take the keyboard", () => {
  const page = renderToStaticMarkup(
    <Vouch
      vouching={{ asked: { ...one(1), endsAt: 0 }, at: "asking" }}
      here="windows"
      names={{ [server]: "Servidor" }}
      acts={acts}
    />,
  );
  expect(page).toContain("Autorizar mais um computador em “Servidor”?");
  expect(page.toLowerCase()).not.toContain("autofocus");
  expect(page).toContain("Se não foi você que pediu, escolha Não autorizar.");
  expect(page).not.toContain("aria-modal");
});

test("the new computer shows its number and where to type it, until the time given", () => {
  const met = {
    number: "730264",
    secondsLeft: 300,
    with: { number: 2, since: 0, saysItIs: "linux" as const, enteredByCode: false },
  };
  const confirming = send(hear(waiting, { met }, 0, "windows"), "482915");
  const asks = { waitsForAVouch: { secondsLeft: 60, by: [server] } };
  expect(hear(waiting, asks, 0, "windows")).toBe(waiting);
  const waits = hear(confirming, asks, 5000, "windows");
  expect(waits).toEqual({ at: "vouch", met, endsAt: 65_000, by: [server] });
  expect(hear(waits, { ended: { notDone: "notVouched" } }, 0, "windows").at).toBe("failed");
});

test("where to type it is named when this computer knows, and never made up", () => {
  const mac = [{ machine: server, saysItIs: "mac" as const }];
  expect(whereToVouch([server], {}, mac)).toBe(says("no Mac"));
  expect(whereToVouch([server], { [server]: "Um Mac" }, mac)).toBe(says("no Mac"));
  expect(whereToVouch([server, tower], { [tower]: "Torre" }, mac)).toBe(
    says("no Mac ou em “Torre”"),
  );
  for (const by of [[], [server], [server, tower]])
    expect(whereToVouch(by, {}, [])).toBe(says("em outro computador seu"));
});

test("forgetting says who else leaves with it", () => {
  expect(leavesToo([], {}, "Servidor")).toEqual([]);
  expect(leavesToo([tower, server], { [tower]: "Torre" }, "Servidor")).toEqual([
    "“Torre” também perde a ligação com “Servidor”: entrou nele com o sim deste computador.",
    "Outro computador seu também perde a ligação com “Servidor”: entrou nele com o sim deste computador.",
  ]);
});

test("a request that ends under half a number says why, and says nothing when nothing was typed", () => {
  for (const [at, title] of [
    [1000, "Este pedido já acabou"],
    [240_500, "O tempo acabou"],
  ] as const) {
    const clock = { now: 1000 };
    const { store, tell } = open(clock);
    tell(one(1));
    store.typesVouch(true);
    clock.now = at;
    tell();
    expect(store.read().vouching).toMatchObject({ at: "over", said: { title } });
    store.closeVouch();
    tell(one(2));
    store.typesVouch(true);
    store.typesVouch(false);
    tell();
    expect(store.read().vouching).toBeNull();
  }
});

test("a box that failed lets the person try the same request again, or say no", async () => {
  const { store, asked, tell, end } = open();
  tell(one(1));
  store.vouch("730264");
  await end({ notDone: "failed" });
  const failed = store.read().vouching;
  expect(failed).toMatchObject({
    at: "over",
    mayRetry: true,
    said: { title: "Não deu para abrir a confirmação", lines: ["Nada foi ligado."] },
  });
  if (failed === null) throw new Error("no box");
  const page = renderToStaticMarkup(
    <Vouch vouching={failed} here="windows" names={{}} acts={acts} />,
  );
  expect(page).toContain("Tentar de novo");
  expect(page).not.toContain("Fechar");
  store.retryVouch();
  expect(store.read().vouching).toMatchObject({ at: "asking", asked: { request: 1 } });
  store.vouch("730264");
  await end({ notDone: "failed" });
  store.vouch(null);
  await settle();
  expect(store.read().vouching).toBeNull();
  expect(asked.map((ask) => (ask.kind === "vouch" ? ask.typed : ask))).toEqual([
    "730264",
    "730264",
    null,
  ]);
});

test("once the failed request is gone, the box can only be closed", async () => {
  const { store, tell, end } = open();
  tell(one(1));
  store.vouch("730264");
  await end({ notDone: "failed" });
  tell();
  const over = store.read().vouching;
  expect(over).toMatchObject({ at: "over" });
  expect(over).not.toHaveProperty("mayRetry");
  store.retryVouch();
  expect(store.read().vouching).toBe(over);
});

const listed = (at: string, name: string, controls: boolean, isWaiting = false) => ({
  machine: at.repeat(32),
  name,
  system: null,
  controls,
  waiting: isWaiting,
});

test("forgetting one that controls says, for each that only receives, that a yes comes next", () => {
  const torre = listed("05", "Torre", true);
  const all = [
    torre,
    listed("02", "Servidor", false),
    listed("04", "Novo", false, true),
    listed("06", "Mac", true),
  ];
  const line =
    "Para o tirar de “Servidor”, você confirma a seguir. Saem também os que ele deixou entrar lá.";
  expect(confirms(torre, all)).toEqual([line]);
  expect(confirms({ machine: "05".repeat(32), controls: false }, all)).toEqual([]);
});
