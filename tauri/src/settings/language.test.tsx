import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import { firstLanguage, now, speak, watch } from "../words/language.ts";
import { choiceIn, choose, choices, type LanguageSource } from "./language.ts";
import { LanguageRow } from "./LanguageRow.tsx";

const answering = (told: "pt" | "en"): LanguageSource => ({
  read: async () => null,
  choose: async () => told,
});

test("the page opens in the language the core says, and in Portuguese without one", () => {
  expect(firstLanguage({ bridgeLanguage: "en" })).toBe("en");
  for (const odd of [{}, { bridgeLanguage: "fr" }, { bridgeLanguage: 1 }]) {
    expect(firstLanguage(odd)).toBe("pt");
  }
});

test("only the three choices are read from the settings", () => {
  for (const kept of ["system", "pt", "en"] as const) expect(choiceIn({ lingua: kept })).toBe(kept);
  for (const odd of [null, {}, { lingua: "fr" }, { lingua: 1 }, "pt"]) {
    expect(choiceIn(odd)).toBeNull();
  }
});

test("choosing speaks at once, tells who shows words once, and a refusal changes nothing", async () => {
  let told = 0;
  const stop = watch(() => {
    told += 1;
  });
  await choose(answering("en"), "system");
  await choose(answering("en"), "en");
  expect([now(), told]).toEqual(["en", 1]);
  const refuses = { ...answering("pt"), choose: () => Promise.reject(new Error("x")) };
  expect(await choose(refuses, "pt").catch(() => "refused")).toBe("refused");
  expect(now()).toBe("en");
  speak("pt");
  stop();
  speak("en");
  speak("pt");
  expect(told).toBe(2);
});

test("each language is written in itself, and the chosen one is pressed", () => {
  const page = renderToStaticMarkup(<LanguageRow source={answering("pt")} first="en" />);
  expect(page).toContain('aria-label="Língua"');
  expect(page.match(/aria-pressed="true"[^>]*>([^<]+)</)?.[1]).toBe("English");
  speak("en");
  const labels = choices().map(({ label }) => label);
  speak("pt");
  expect(labels).toEqual(["System", "Português", "English"]);
});
