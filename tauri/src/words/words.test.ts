import { afterEach, expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import { readdirSync } from "node:fs";
import cases from "../../../Tests/shared/language.json";
import {
  bare,
  isPair,
  made,
  swiftName,
  snake,
  names,
  pairs,
  read,
  targets,
  text,
  type Area,
  type Pair,
  type Phrase,
} from "../../tools/words.ts";
import { allowed, left } from "../../tools/words-left.ts";
import { now, speak, speaks, spokenOf } from "./language.ts";

afterEach(() => speak("pt"));

const folder = new URL("../../../Resources/words/", import.meta.url);
const files = readdirSync(folder).map((file) => file.replace(/\.json$/, ""));

type Tree = { [key: string]: Tree | string };
const isLeaf = (tree: Tree): tree is Pair => typeof tree["pt"] === "string";
const leaves = (tree: Tree, at: string): [string, Pair][] =>
  isLeaf(tree)
    ? [[at, tree]]
    : Object.entries(tree).flatMap(([key, one]) =>
        typeof one === "string" ? [] : leaves(one, `${at}.${key}`),
      );

test("every phrase has both languages, with the same values to fill in", () => {
  let seen = 0;
  for (const file of files) {
    for (const [at, pair] of leaves(JSON.parse(text(`Resources/words/${file}.json`)), file)) {
      seen += 1;
      expect(Object.keys(pair), at).toEqual(["pt", "en"]);
      for (const said of [pair.pt, pair.en]) {
        expect(said.trim(), at).not.toBe("");
        expect(said, at).not.toContain("  ");
      }
      expect(names(pair.en).toSorted(), at).toEqual(names(pair.pt).toSorted());
    }
  }
  expect(seen).toBeGreaterThan(200);
});

test("the three apps have the words as the files have them", () => {
  expect(files.toSorted()).toEqual([...Object.keys(targets), "host"].toSorted());
  for (const { file, code } of made()) {
    expect(bare(text(file)), `${file}: run bun run words`).toBe(bare(code));
  }
});

const counted = (area: Area): [string, Phrase][] =>
  Object.values(area).flatMap((section) => Object.entries(section));

test("a phrase that counts has one and many, and both say the number", () => {
  for (const [key, phrase] of Object.keys(targets).flatMap((area) => counted(read(area)))) {
    if (isPair(phrase)) expect(names(phrase.pt), key).not.toContain("count");
    else for (const { pt } of pairs(phrase)) expect(pt, key).toContain("{count}");
  }
});

test("the language is the one the person chose, or the one the system speaks", () => {
  for (const { why, saved, hadBridge, preferred, speaks: wanted } of cases.cases)
    expect<string>(speaks(saved, hadBridge, preferred), why).toBe(wanted);
});

test("changing the language changes what is already in hand", () => {
  const words = spokenOf({ box: { open: { pt: "abrir", en: "open" } } });
  const { box } = words;
  expect([now(), box.open]).toEqual(["pt", "abrir"]);
  speak("en");
  expect([now(), box.open]).toEqual(["en", "open"]);
  expect(Object.keys(words.box)).toEqual(["open"]);
});

const sources = (...paths: string[]) => {
  const kept = [":!*/words/*", ":!*/Words/*", ":!*.test.ts*"];
  const cwd = new URL("../../../", import.meta.url);
  return spawnSync("git", ["grep", "-hE", "::|\\.", "--", ...paths, ...kept], {
    cwd,
    maxBuffer: 2 ** 28,
  }).stdout.toString();
};

test("nobody keeps a phrase that no screen says", () => {
  const code = {
    swift: sources("Sources"),
    rust: sources("tauri/core", "tauri/src-tauri", "tauri/host"),
    typed: sources("tauri/src"),
  };
  for (const [area, all] of Object.entries(targets)) {
    for (const [section, phrases] of Object.entries(read(area))) {
      for (const key of Object.keys(phrases)) {
        const said = all.some((target) => {
          if (target === "swift") return code.swift.includes(`Words.${swiftName(section)}.${key}`);
          return code[target].includes(target === "rust" ? `::${snake(key)}(` : `.${key}`);
        });
        expect(said, `${area}.${section}.${key}`).toBe(true);
      }
    }
  }
});

test("text in Portuguese outside Resources/words only gets less", () => {
  const before = allowed();
  for (const [file, count] of Object.entries(left())) {
    const why = `${file}: put the new text in Resources/words`;
    expect(count, why).toBeLessThanOrEqual(before[file] ?? 0);
  }
});
