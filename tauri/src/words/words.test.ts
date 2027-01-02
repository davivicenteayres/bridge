import { afterEach, expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import { readdirSync } from "node:fs";
import cases from "../../../Tests/shared/language.json";
import {
  apart,
  isPair,
  made,
  swiftName,
  snake,
  names,
  read,
  targets,
  text,
  type Area,
  type Pair,
  type Phrase,
} from "../../tools/words.ts";
import { allowed, apartFrom, left, leftIn, reasons } from "../../tools/words-left.ts";
import { clock, day, now, speak, speaks, spokenOf } from "./language.ts";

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
    expect(apart(text(file), file), `${file}: run bun run words`).toEqual(apart(code, file));
  }
});

const counted = (area: Area): [string, Phrase][] =>
  Object.values(area).flatMap((section) => Object.entries(section));

test("a phrase that counts has one and many, and many says the number", () => {
  for (const [key, phrase] of Object.keys(targets).flatMap((area) => counted(read(area)))) {
    if (isPair(phrase)) expect(names(phrase.pt), key).not.toContain("count");
    else expect(phrase.other.pt, key).toContain("{count}");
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
  const kept = [":!*.test.ts*", ...made().map(({ file }) => `:!${file}`)];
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
  const packed = sources("scripts/build-app.sh");
  for (const [area, all] of Object.entries(targets)) {
    for (const [section, phrases] of Object.entries(read(area))) {
      for (const key of Object.keys(phrases)) {
        const said = all.some((target) => {
          if (target === "swift") return code.swift.includes(`${swiftName(section)}.${key}`);
          return code[target].includes(target === "rust" ? `::${snake(key)}(` : `.${key}`);
        });
        const isPacked = packed.includes(`"${section}.${key}.$1"`);
        expect(said || isPacked, `${area}.${section}.${key}`).toBe(true);
      }
    }
  }
});

test("text in Portuguese outside Resources/words is only what nobody sees, each with its reason", () => {
  expect(apartFrom(left(), allowed())).toEqual({ added: [], gone: [] });
  const known = Object.values(allowed()).flatMap((kept) =>
    Object.entries(kept).flatMap(([file, texts]) => texts.map((one) => `${file}: ${one}`)),
  );
  expect(Object.keys(allowed())).toEqual([...reasons]);
  expect(new Set(known).size).toBe(known.length);
});

test("a text swapped for another is told by name, even when the count stays", () => {
  const kept = { log: { "a.rs": ["Fechou."] }, inside: {}, code: {}, terminal: {} };
  expect(apartFrom({ "a.rs": ["4 parados"] }, kept)).toEqual({
    added: ["a.rs: 4 parados"],
    gone: ["a.rs: Fechou."],
  });
  expect(apartFrom({ "b.rs": ["Fechou."] }, kept).added).toEqual(["b.rs: Fechou."]);
});

test("the search sees every way of writing a phrase, and nothing else", () => {
  const seen: [string, string, number][] = [
    ["a.ts", 'const a = "Não há agente";', 1],
    ["a.ts", "const a = `Chegou ${name} aqui`;", 1],
    ["a.ts", 'const a = `${isOne ? "um agente" : "dois agentes"}`;', 2],
    ["a.ts", "const a = 'Sair';", 1],
    ["a.tsx", "return <p>Não há agente em {place}</p>;", 1],
    ["a.tsx", "return <p>{place} não responde</p>;", 1],
    ["a.tsx", "return <p>\n  Sair\n</p>;", 1],
    ["a.swift", 'let a = """\n    Não há agente\n    """', 1],
    ["a.swift", 'let a = #"Não "há" agente"#', 1],
    ["a.swift", 'let a = "Parou \\(isOne ? "um agente" : "nada mais") aqui"', 3],
    ["a.rs", 'let a = r#"Não "há" agente"#;', 1],
    ["a.rs", 'let a = \'"\'; let b = "Não há";', 1],
    ["a.rs", 'fn a<\'a>() {}\nlet b = "two words";\n#[cfg(test)]\nmod tests { "Não há" }', 0],
    ["a.ts", 'const a = "no agents here"; // não há', 0],
    ["a.ts", 'const a = "computador";', 1],
    ["a.ts", 'const a = "Esquecer…";', 1],
    ["a.ts", 'const a = "Escuro";', 1],
    ["a.ts", 'const a = "Entregue.";', 1],
    ["a.ts", 'const a = "Achei o Claude em {}.";', 1],
    ["a.ts", 'const a = "5 de 5";', 1],
    ["a.rs", 'let a = "4 parados";', 1],
    ["a.swift", 'let a = "4 rodando, 1 dormindo"', 1],
    ["a.swift", 'let a = "-o"', 0],
    ["a.ts", 'invoke("elo_state");', 0],
    ["a.ts", 'const a = "Touch ID";', 0],
    ["a.ts", 'const a = "ArrowLeft";', 0],
    ["a.ts", 'const a = "./Forget.tsx";', 0],
    ["a.rs", '#[cfg(test)]\nmod tests;\nlet a = "Digite 1 ou 2.";', 1],
  ];
  for (const [file, code, count] of seen) expect(leftIn(code, file), code).toHaveLength(count);
});

const holding = (said: string) => apart(`const a = "${said}";`, "a.ts");

test("code made from older words is told apart by a comma", () => {
  expect(holding("Abra a Bridge, agora (já).")).not.toEqual(holding("Abra a Bridge agora já."));
});

test("the clock has 24 hours in both languages, and only the day changes", () => {
  const evening = new Date(2026, 2, 1, 20, 55);
  expect([clock(evening), day(evening)]).toEqual(["20:55", "1 de março"]);
  speak("en");
  expect([clock(evening), day(evening)]).toEqual(["20:55", "March 1"]);
  expect(clock(new Date(2026, 2, 1, 0, 5))).toBe("00:05");
});
