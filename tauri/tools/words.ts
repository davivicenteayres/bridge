import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { kindOf, phrasesIn } from "./words-left.ts";

export type Pair = { pt: string; en: string };
export type Counted = { one: Pair; other: Pair };
export type Phrase = Pair | Counted;
export type Section = Record<string, Phrase>;
export type Area = Record<string, Section>;
type Target = "swift" | "rust" | "typed";
type Writer = { file: (area: string) => string; write: (words: Area) => string };

const root = new URL("../../", import.meta.url);

export const targets: Record<string, Target[]> = {
  agents: ["swift", "rust", "typed"],
  asking: ["rust"],
  computers: ["swift", "typed"],
  crossing: ["swift"],
  erasing: ["swift", "rust", "typed"],
  firstOpen: ["swift", "typed"],
  hello: ["typed"],
  demo: ["swift", "rust", "typed"],
  history: ["swift", "rust", "typed"],
  joining: ["swift", "typed"],
  link: ["swift"],
  linux: ["rust"],
  login: ["rust"],
  notices: ["swift", "rust"],
  opening: ["swift", "rust", "typed"],
  pausing: ["swift", "rust", "typed"],
  presets: ["swift", "rust", "typed"],
  profile: ["swift", "typed"],
  settings: ["swift", "rust", "typed"],
  shared: ["swift", "typed"],
  speaking: ["swift", "rust", "typed"],
  terminal: ["swift", "rust"],
  uses: ["swift", "rust", "typed"],
};

export const text = (path: string): string => readFileSync(new URL(path, root), "utf8");
export const read = (area: string): Area =>
  JSON.parse(text(`Resources/words/${area}.json`)) as Area;

export const isPair = (phrase: Phrase): phrase is Pair => "pt" in phrase;
export const pairs = (phrase: Phrase): Pair[] =>
  isPair(phrase) ? [phrase] : [phrase.one, phrase.other];
export const names = (said: string): string[] => [
  ...new Set([...said.matchAll(/\{(\w+)\}/g)].map(([, name]) => name ?? "")),
];

function asks(phrase: Phrase): string[] {
  const told = pairs(phrase).flatMap(({ pt }) => names(pt));
  return [...new Set(isPair(phrase) ? told : ["count", ...told])];
}

export const swiftName = (name: string) => name.charAt(0).toUpperCase() + name.slice(1);
export const snake = (name: string) =>
  name.replace(/[A-Z]/g, (letter) => `_${letter.toLowerCase()}`);
const lines = (section: Section, write: (key: string, phrase: Phrase) => string) =>
  Object.entries(section)
    .map(([key, phrase]) => write(key, phrase))
    .join("\n");
const each = (words: Area, write: (name: string, section: Section) => string) =>
  Object.entries(words)
    .map(([name, section]) => write(name, section))
    .join("\n\n");

const swiftText = (one: string) => JSON.stringify(one).replace(/\{(\w+)\}/g, "\\($1)");

const swiftPair = ({ pt, en }: Pair) => `Language.now == .pt ? ${swiftText(pt)} : ${swiftText(en)}`;

function swiftPhrase(key: string, phrase: Phrase): string {
  const needs = asks(phrase);
  const body = isPair(phrase)
    ? swiftPair(phrase)
    : `if count == 1 { ${swiftPair(phrase.one)} } else { ${swiftPair(phrase.other)} }`;
  if (needs.length === 0) return `public static var ${key}: String { ${body} }`;
  const takes = needs.map((name) => `${name}: ${name === "count" ? "Int" : "String"}`);
  return `public static func ${key}(${takes.join(", ")}) -> String { ${body} }`;
}

function rustPhrase(key: string, phrase: Phrase): string {
  const needs = asks(phrase);
  const said = (one: string) => {
    const told = JSON.stringify(one).replace(/\{(\w+)\}/g, (_, name: string) => `{${snake(name)}}`);
    if (needs.length === 0) return told;
    return names(one).length === 0 ? `${told}.to_owned()` : `format!(${told})`;
  };
  const pick = ({ pt, en }: Pair) =>
    `match language::now() { Language::Pt => ${said(pt)}, Language::En => ${said(en)}, }`;
  const body = isPair(phrase)
    ? pick(phrase)
    : `if count == 1 { ${pick(phrase.one)} } else { ${pick(phrase.other)} }`;
  const takes = needs.map((name) => `${snake(name)}: ${name === "count" ? "usize" : "&str"}`);
  const gives = needs.length === 0 ? "&'static str" : "String";
  return `#[must_use] pub fn ${snake(key)}(${takes.join(", ")}) -> ${gives} { ${body} }`;
}

function typedPhrase(key: string, phrase: Phrase): string {
  const needs = asks(phrase);
  const said = (one: string) =>
    needs.length === 0
      ? JSON.stringify(one)
      : `\`${one.replace(/[\\`]/g, "\\$&").replace(/\{(\w+)\}/g, "$${$1}")}\``;
  const pick = ({ pt, en }: Pair) => `now() === "pt" ? ${said(pt)} : ${said(en)}`;
  const body = isPair(phrase)
    ? pick(phrase)
    : `count === 1 ? (${pick(phrase.one)}) : (${pick(phrase.other)})`;
  const types = needs.map((name) => `${name}: ${name === "count" ? "number" : "string"}`);
  return needs.length === 0
    ? `${key}: (): string => ${body},`
    : `${key}: ({ ${needs.join(", ")} }: { ${types.join("; ")} }): string => ${body},`;
}

const writers: Record<Target, Writer> = {
  swift: {
    file: (area) => `Sources/BridgeCore/Words/Words+${swiftName(area)}.swift`,
    write: (words) =>
      each(
        words,
        (name, section) =>
          `extension Words {\npublic enum ${swiftName(name)} {\n${lines(section, swiftPhrase)}\n}\n}`,
      ),
  },
  rust: {
    file: (area) => `tauri/core/src/words/${snake(area)}.rs`,
    write: (words) =>
      each(
        words,
        (name, section) =>
          `pub mod ${snake(name)} {\nuse crate::language::{self, Language};\n\n${lines(section, rustPhrase)}\n}`,
      ),
  },
  typed: {
    file: (area) => `tauri/src/words/${area}.ts`,
    write: (words) =>
      `import { now } from "./language.ts";\n\n${each(words, (name, section) => `export const ${name} = {\n${lines(section, typedPhrase)}\n};`)}`,
  },
};

export const made = (): { file: string; code: string }[] =>
  Object.entries(targets).flatMap(([area, all]) =>
    all.map((target) => ({
      file: writers[target].file(area),
      code: `${writers[target].write(read(area))}\n`,
    })),
  );

export const apart = (code: string, file: string): { said: string[]; rest: string } => ({
  said: phrasesIn(code, kindOf(file)),
  rest: code.replace(/"(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*'|`[^`]*`/g, "").replace(/[\s,;{}()]/g, ""),
});

if (import.meta.main) {
  for (const { file, code } of made()) {
    const at = new URL(file, root);
    mkdirSync(new URL(".", at), { recursive: true });
    writeFileSync(at, code);
    console.log(file);
  }
}
