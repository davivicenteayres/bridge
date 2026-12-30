import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import type { AccountEnded, AccountNews, Met } from "../host/people.ts";
import { Join } from "./Join.tsx";
import { hear, leftOf, onlyDigits, send, stepOf, waiting, type Joining } from "./join.ts";

const met: Met = {
  number: "048291",
  secondsLeft: 300,
  with: { number: 3, since: 0, saysItIs: "mac", enteredByCode: false },
};
const told = (joining: Joining, ...all: AccountNews[]) =>
  all.reduce((so, news) => hear(so, news, 0, "windows"), joining);
const numbers = told(waiting, { met });
const confirming = send(numbers, "730264");
const ends = (ended: AccountEnded) => told(confirming, { ended });
const nothing = () => undefined;
const shown = (joining: Joining) =>
  renderToStaticMarkup(
    <Join
      joining={joining}
      here="windows"
      name="Torre"
      acts={{
        onSend: nothing,
        onAgain: nothing,
        onClose: nothing,
        onAccount: nothing,
        onOpenAgent: nothing,
        onRename: nothing,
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

test("an end nobody is sure about never says that nothing was joined", () => {
  for (const ended of ["unknown", "unsure", { notDone: "incomplete" }] as const) {
    const page = shown(ends(ended));
    expect(page).toContain("Não sei se o outro terminou");
    expect(page).not.toContain("Nada foi ligado");
  }
});

test("different numbers put closing first and say why to stop", () => {
  const wrong = ends({ notDone: "wrongNumber" });
  expect(stepOf(wrong)).toBe(2);
  const page = shown(wrong);
  expect(page).toContain("alguém pode estar no meio da ligação");
  expect(page).toContain('capsule primary">Fechar');
});

test("every other end has words of its own, and an end is the last word", () => {
  const titles = (
    ["otherStopped", "expired", "notAccepted", "twoOthers", "tooManyTries", "noServer"] as const
  ).map((notDone) => {
    const over = ends({ notDone });
    return over.at === "failed" ? over.why.title : "";
  });
  expect(new Set(titles).size).toBe(6);
  expect(titles).not.toContain("Não deu para juntar");
  expect(shown(ends({ notDone: "noKey" }))).toContain("Não deu para juntar");
  const over = ends("givenUp");
  expect(told(over, { met }, "waitsForOther")).toBe(over);
});

test("the time left counts down to zero and stops there", () => {
  expect(leftOf(300_000, 48_000)).toBe("Acaba em 4:12");
  expect(leftOf(300_000, 295_500)).toBe("Acaba em 0:05");
  expect(leftOf(300_000, 400_000)).toBe("Acaba em 0:00");
});
