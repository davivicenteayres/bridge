import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import { readAccountNews, type AccountEnded, type AccountNews, type Met } from "../host/people.ts";
import { lookWhileShown } from "../shell/looking.ts";
import joinEnds from "../../../Tests/shared/join-ends.json" with { type: "json" };
import joinSteps from "../../../Tests/shared/join-steps.json" with { type: "json" };
import { Join } from "./Join.tsx";
import {
  failureOf,
  hear,
  leftOf,
  onlyDigits,
  send,
  stepOf,
  calling,
  waiting,
  type Joining,
} from "./join.ts";

const met: Met = {
  number: "048291",
  secondsLeft: 300,
  with: { number: 3, since: 0, saysItIs: "mac", enteredByCode: false },
};
const told = (joining: Joining, ...all: AccountNews[]) =>
  all.reduce((so, news) => hear(so, news, 0), joining);
const numbers = told(waiting, { met });
const confirming = send(numbers, "730264");
const ends = (ended: AccountEnded) => told(confirming, { ended });
const nothing = () => undefined;
const shown = (joining: Joining, name: string | null = "Torre", renames = true) =>
  renderToStaticMarkup(
    <Join
      joining={joining}
      here="windows"
      name={name}
      acts={{
        onSend: nothing,
        onAgain: nothing,
        onClose: nothing,
        onAccount: nothing,
        onOpenAgent: nothing,
        ...(renames ? { onRename: nothing } : {}),
      }}
    />,
  );

test("joining goes from waiting to joined, one step at a time", () => {
  const theirs = told(confirming, "waitsForTheirYes");
  const joined = told(theirs, { ended: { joined: { machine: "03".repeat(32) } } });
  const all = [waiting, numbers, confirming, theirs, joined];
  expect(all.map(({ at }) => at)).toEqual(["waiting", "numbers", "confirming", "theirs", "joined"]);
  expect(all.map(stepOf)).toEqual([0, 2, 3, 3, 4]);
});

test("it waits for the other only after the server answers", () => {
  expect(shown(calling)).toContain("Falando com o servidor…");
  expect(told(calling, "waitsForOther")).toEqual(waiting);
  expect(told(calling, { met })).toEqual(numbers);
  const failed = told(calling, { ended: { notDone: "noAnswer" } });
  expect(shown(failed)).toContain("Sem ligação com o servidor");
});

test("a number goes only whole, and only once", () => {
  expect(send(numbers, "73026")).toBe(numbers);
  expect(send(numbers, "73026a")).toBe(numbers);
  expect(send(confirming, "111111")).toBe(confirming);
  expect(send(waiting, "730264")).toBe(waiting);
  expect(onlyDigits("730 264-9")).toBe("730264");
});

test("what this computer shows is never offered as what was typed", () => {
  const page = shown(numbers);
  expect(page).toContain("0 4 8 2 9 1");
  expect(page).toContain('value=""');
  expect(page).toContain("disabled");
});

test("the number of this computer is refused as the other one, typed or pasted", () => {
  for (const pasted of [met.number, "048 291", " 048-291\n"]) {
    expect(send(numbers, onlyDigits(pasted))).toBe(numbers);
  }
  expect(send(numbers, "048292").at).toBe("confirming");
});

test("an end nobody is sure about never says that nothing was joined", () => {
  for (const ended of ["unknown", "unsure", { notDone: "incomplete" }] as const) {
    const page = shown(ends(ended));
    expect(page).toContain("Não sei se o outro terminou");
    expect(page).not.toContain("Nada foi ligado");
    expect(page).toContain('class="unsure"');
    expect(page).not.toContain("✕");
  }
});

test("different numbers put closing first and say why to stop", () => {
  const wrong = ends({ notDone: "wrongNumber" });
  expect(stepOf(wrong)).toBe(2);
  const page = shown(wrong);
  expect(page).toContain("alguém pode estar no meio da ligação");
  expect(page).toContain('capsule plain">Fechar');
});

test("every other end has words of its own, and an end is the last word", () => {
  const titles = (
    [
      "otherStopped",
      "expired",
      "notAccepted",
      "twoOthers",
      "tooManyTries",
      "noServer",
      "moving",
      "noKey",
      "forgottenHere",
      "needsAVouch",
    ] as const
  ).map((notDone) => {
    const over = ends({ notDone });
    return over.at === "failed" ? failureOf(over.ended, "windows").title : "";
  });
  expect(new Set(titles).size).toBe(10);
  expect(titles).not.toContain("Não deu para juntar");
  expect(shown(ends({ notDone: "failed" }))).toContain("Não deu para juntar");
  const over = ends("givenUp");
  expect(told(over, { met }, "waitsForOther")).toBe(over);
});

test("the time left counts down to zero and stops there", () => {
  expect(leftOf(300_000, 48_000)).toBe("Acaba em 4:12");
  expect(leftOf(300_000, 295_500)).toBe("Acaba em 0:05");
  expect(leftOf(300_000, 400_000)).toBe("Acaba em 0:00");
});

test("back from the tray, the time left is the real one, not where it stopped", () => {
  let now = 10_000;
  let isHidden = false;
  const changes: (() => void)[] = [];
  const ticks = new Set<() => void>();
  const seen: string[] = [];
  const joining = hear(waiting, { met }, now);
  const endsAt = joining.at === "numbers" ? joining.endsAt : 0;
  const stop = lookWhileShown(
    () => seen.push(leftOf(endsAt, now)),
    {
      hidden: () => isHidden,
      onChange: (then) => {
        changes.push(then);
        return () => undefined;
      },
    },
    1000,
    {
      soon: (then) => {
        then();
        return () => undefined;
      },
      every: (_, then) => {
        ticks.add(then);
        return () => ticks.delete(then);
      },
    },
  );
  const turn = (hidden: boolean) => {
    isHidden = hidden;
    for (const change of changes) change();
  };
  turn(true);
  expect(ticks.size).toBe(0);
  now += 120_000;
  turn(false);
  turn(true);
  now += 600_000;
  turn(false);
  stop();
  expect(seen).toEqual(["Acaba em 5:00", "Acaba em 3:00", "Acaba em 0:00"]);
});

test("both apps say the same at every end", () => {
  expect(joinEnds.length).toBe(38);
  for (const { here, why, ...said } of joinEnds) {
    const computer = here === "mac" ? "mac" : "windows";
    const read = readAccountNews({ ended: { notDone: why } });
    const ended = typeof read === "object" && "ended" in read ? read.ended : "unknown";
    expect(failureOf(ended, computer)).toEqual(said as ReturnType<typeof failureOf>);
  }
});

const marks = (joining: Joining) =>
  [...shown(joining).matchAll(/<li class="(done|now|ahead|bad|unsure)"/g)].map(([, mark]) => mark);

test("whatever fails, the steps stop where it failed, and none after it looks done", () => {
  const vouched = told(confirming, { waitsForAVouch: { secondsLeft: 240, by: [] } });
  const theirs = told(confirming, "waitsForTheirYes");
  const stages = { calling, waiting, numbers, confirming, theirs, vouch: vouched };
  expect(Object.keys(stages)).toEqual(Object.keys(joinSteps.stages));
  for (const [at, joining] of Object.entries(stages)) {
    const reached = joinSteps.stages[at as keyof typeof joinSteps.stages];
    for (const why of new Set(joinEnds.map((end) => end.why))) {
      const news = readAccountNews({ ended: { notDone: why } });
      const step = joinSteps.numbersFailed.includes(why) ? Math.min(2, reached) : reached;
      const wanted = [0, 1, 2, 3].map((one) =>
        one < step ? "done" : one === step ? "bad" : "ahead",
      );
      expect({ at, why, marks: marks(told(joining, news)) }).toEqual({ at, why, marks: wanted });
    }
  }
  expect(marks(ends("unsure"))).toEqual(["done", "done", "done", "unsure"]);
});

test("whoever hears the screen is told where each step stands, once", () => {
  const heard = (joining: Joining) =>
    [...shown(joining).matchAll(/<span class="hidden-text">([^<]+)<\/span><\/li>/g)].map(
      ([, words]) => words,
    );
  expect(heard(ends({ notDone: "wrongNumber" }))).toEqual([
    "Achou o computador, feito",
    "Trocou as chaves, feito",
    "Conferiu os números, falhou",
    "Abriu a ponte, por fazer",
  ]);
  expect(heard(numbers)[2]).toBe("Conferiu os números, agora");
  expect(heard(ends("unsure"))[3]).toBe("Abriu a ponte, não se sabe");
  expect(shown(numbers)).toContain('<span aria-hidden="true">Conferiu os números</span>');
});

test("joined before the other says its name, the screen does not make one up", () => {
  const joined = ends({ joined: { machine: "03".repeat(32) } });
  const page = shown(joined, null);
  expect(page).toContain("ainda não disse como se chama");
  expect(page).toContain('value=""');
  expect(page).not.toContain("null");
  expect(shown(joined)).toContain('value="Torre"');
});

test("another name is offered only where it can be kept", () => {
  const joined: Joining = { at: "joined", machine: "03".repeat(32) };
  expect(shown(joined)).toContain("Você pode dar outro nome");
  for (const name of ["Torre", null]) {
    expect(shown(joined, name, false)).not.toContain("Você pode dar");
    expect(shown(joined, name, false)).not.toContain("<input");
  }
});
