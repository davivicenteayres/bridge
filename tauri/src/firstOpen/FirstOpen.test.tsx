import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import palette from "../../../Resources/first-open.json";
import { themeBook } from "../settings/appearance.ts";
import { parseAsked } from "./asked.ts";
import { colorsOf, cssColors } from "./colors.ts";
import { nobody, type AccountView, type LoginFailure } from "../host/accountStore.ts";
import { askLogins } from "../host/logins.ts";
import type { Provider } from "../host/people.ts";
import { loginDoor } from "./door.ts";
import { liveLogin, offersLogins, oweFilm, owesFilm } from "./FirstAccount.tsx";
import { DoorLogin, Film, Login, Welcome } from "./FirstOpen.tsx";
import { firstPage } from "../words/firstOpen.ts";
import { filmTold } from "./texts.ts";

const nothing = () => {};
const shown = { title: 1, line: 1, button: 1, rise: 0 };

const welcomePage = (linked: boolean) =>
  renderToStaticMarkup(<Welcome linked={linked} shown={shown} onStart={nothing} />);

test("the login reads on its own: a named region that takes the focus, then the two buttons", () => {
  const page = renderToStaticMarkup(<DoorLogin door={null} onEntered={nothing} />);
  expect(page).toContain('aria-labelledby="first-name" tabindex="-1"');
  const order = ["Bridge", "Entrar com GitHub", "Entrar com Google"].map((words) =>
    page.indexOf(words),
  );
  expect(order.every((at) => at > 0)).toBe(true);
  expect(order).toEqual(order.toSorted((a, b) => a - b));
  expect(page).toContain('role="status"');
});

test("the welcome only says the computers are linked when one is", () => {
  expect(welcomePage(true)).toContain("Seus computadores estão ligados.");
  expect(welcomePage(false)).not.toContain("ligadas");
  expect(welcomePage(false)).toContain(firstPage.notLinked());
});

const filmPage = (framesPerSecond?: number) =>
  renderToStaticMarkup(
    <Film
      here="windows"
      linked
      calm={false}
      colors={colorsOf("dark", null)}
      at={null}
      framesPerSecond={framesPerSecond}
      onStart={nothing}
    />,
  );

test("the film draws at the pace it was asked for, and the region takes the focus", () => {
  expect(filmPage(60)).toContain('data-pace="60"');
  expect(filmPage()).toContain('data-pace="30"');
  expect(filmPage()).toContain('tabindex="-1"');
});

test("the start button cannot be pressed before it shows", () => {
  const page = renderToStaticMarkup(
    <Welcome linked={false} shown={{ ...shown, button: 0 }} onStart={nothing} />,
  );
  expect(page).toContain("disabled");
});

test("a version built to ship has no login door", async () => {
  expect(import.meta.env.DEV ?? false).toBe(false);
  expect(await loginDoor()).toBeNull();
});

test("the film is also told in words, from the side of this computer", () => {
  expect(filmTold("mac").indexOf("Touch ID")).toBeLessThan(filmTold("mac").indexOf("Hello"));
  expect(filmTold("windows").indexOf("Hello")).toBeLessThan(
    filmTold("windows").indexOf("Touch ID"),
  );
});

test("only what the core can say opens the first opening", () => {
  const asked = { part: "film", at: 2.5, framesPerSecond: 60 };
  expect(parseAsked(asked)).toEqual({
    part: "film",
    at: 2.5,
    framesPerSecond: 60,
    measured: false,
  });
  expect(parseAsked({ ...asked, at: null })?.at).toBeNull();
  for (const odd of [
    null,
    "login",
    { ...asked, part: "other" },
    { ...asked, at: -1 },
    { ...asked, at: "2" },
    { ...asked, framesPerSecond: 24 },
  ])
    expect(parseAsked(odd)).toBeNull();
});

function light(color: string): number {
  const channel = (at: number) => {
    const value = Number.parseInt(color.slice(at, at + 2), 16) / 255;
    return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * channel(1) + 0.7152 * channel(3) + 0.0722 * channel(5);
}

function contrast(a: string, b: string): number {
  const [low = 0, high = 0] = [light(a), light(b)].toSorted((x, y) => x - y);
  return (high + 0.05) / (low + 0.05);
}

test("the words can be read on the Bridge's own colors, dark and light", () => {
  for (const side of ["dark", "light"] as const) {
    const colors = colorsOf(side, null);
    for (const [words, behind] of [
      ["ink", "backdropTop"],
      ["ink", "backdropBottom"],
      ["soft", "backdropTop"],
      ["soft", "backdropBottom"],
      ["soft", "panel"],
      ["link", "backdropTop"],
      ["link", "backdropBottom"],
      ["link", "field"],
      ["onButton", "button"],
      ["onLive", "live"],
      ["onLink", "link"],
    ] as const)
      expect({ side, words, behind, ok: contrast(colors[words], colors[behind]) >= 4.5 }).toEqual({
        side,
        words,
        behind,
        ok: true,
      });
  }
});

test("every theme colors the screen, and every token asked for exists", () => {
  for (const entry of Object.values(palette.colors))
    if ("theme" in entry) expect(themeBook.tokens).toContain(entry.theme);
  for (const theme of themeBook.themes) {
    const colors = colorsOf(theme.appearance, theme);
    expect(colors.ink).toBe(theme.colors["ink"] ?? "");
    expect(colors.lead).toBe(palette.colors.lead[theme.appearance]);
  }
  expect(cssColors(colorsOf("dark", null))).toMatchObject({ "--first-on-button": "#15122a" });
});

const loginOf = (
  login: AccountView["login"],
  isIn: boolean | null = false,
  logins: readonly Provider[] | null = ["github", "google"],
  entered: Provider | null = null,
  hasGivenUp = false,
  isSilent = false,
) => {
  const did: string[] = [];
  const note = (what: string) => () => void did.push(what);
  const live = liveLogin(
    { isIn, login, hasGivenUp, isSilent, you: { ...nobody, provider: entered } },
    logins,
    { login: note("login"), giveUp: note("giveUp") },
    note("profile"),
    note("log"),
    note("later"),
  );
  for (const { act } of live.page.acts) act();
  return { did, live, page: renderToStaticMarkup(<Login {...live.page} />) };
};

test("the login of the first opening says where it is, and always has a way on", () => {
  expect(loginOf(null).page).not.toContain("disabled");
  expect(loginOf(null, null).live.hasEntered).toBe(false);
  expect(loginOf(null, true).live.hasEntered).toBe(true);
  const browser = loginOf({ at: "browser", with: "github" });
  expect(browser.page).toContain("Termine de entrar no navegador.");
  expect(browser.page.match(/disabled=""/g)).toHaveLength(2);
  expect(browser.did).toEqual(["giveUp"]);
  expect(loginOf(null).did).toEqual([]);
  expect(loginOf(null, false, null, null, true).did).toEqual(["later"]);
  expect(loginOf({ at: "asking", with: "github" }, false, null, null, true).did).toEqual([
    "giveUp",
  ]);
  expect(loginOf(null, true, null, null, true).did).toEqual([]);
  const silent = loginOf({ at: "asking", with: "github" }, false, null, null, false, true);
  expect(silent.page).toContain("Sem resposta até agora. Ainda tentando…");
  expect(silent.did).toEqual(["giveUp", "giveUp", "later"]);
  const answered = loginOf({ at: "browser", with: "github" }, false, null, null, false, true);
  expect(answered.did).toEqual(["giveUp"]);
  expect(answered.page).not.toContain("Ainda tentando");
  const failed = (why: LoginFailure["why"], times = 1) =>
    loginOf({ at: "failed", with: "google", failure: { why, times } });
  expect(failed("noServer").page).toContain("Confira a internet e tente de novo.");
  expect(failed("noServer").page).not.toContain("disabled");
  for (const why of [
    "noServer",
    "noAnswer",
    "notOpenYet",
    "providerBusy",
    "providerNoAnswer",
  ] as const)
    expect(failed(why).did).toEqual(["later"]);
  expect(failed("providerClosed").page).toContain("A entrada com o Google ainda não está");
  for (const why of ["saidNo", "notAllowed", "expired", "providerClosed"] as const)
    expect(failed(why).did).toEqual([]);
  expect(failed("inAnotherAccount").did).toEqual(["profile"]);
  expect(failed("lost").did).toEqual([]);
  expect(failed("lost", 2).did).toEqual(["log", "later"]);
});

test("who enters later is owed the film, until it is seen", () => {
  const kept = new Map<string, string>();
  const shelf = {
    getItem: (key: string) => kept.get(key) ?? null,
    setItem: (key: string, value: string) => void kept.set(key, value),
    removeItem: (key: string) => void kept.delete(key),
  };
  expect(owesFilm(shelf)).toBe(false);
  oweFilm(shelf, true);
  expect(owesFilm(shelf)).toBe(true);
  oweFilm(shelf, false);
  expect(owesFilm(shelf)).toBe(false);
});

test("only the logins the server has are offered, and GitHub until it answers", () => {
  expect(loginOf(null, false, null).page).toContain("GitHub");
  expect(loginOf(null, false, null).page).not.toContain("Google");
  expect(loginOf(null, false, ["github", "google"]).page).toContain("Google");
  const closed = loginOf(null, false, ["github"], "google").page;
  expect(closed).toContain("Da última vez você entrou com Google, e o servidor já não o aceita.");
  expect(loginOf(null, false, null, "google").page).not.toContain("já não o aceita");
});

test("whoever is already in the account, and only owes the film, asks the server nothing", () => {
  const asked: (boolean | null)[] = [];
  for (const isIn of [true, false, null])
    askLogins(
      offersLogins({ isIn }),
      () => Promise.resolve(asked.push(isIn)),
      () => {},
    );
  expect(asked).toEqual([false, null]);
});
