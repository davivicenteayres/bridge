import { writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import {
  contrastProblems,
  derivedOf,
  parseThemeBook,
  type BundledTheme,
  type LeftOut,
} from "../src/design/themes.ts";

const source = "app/ui/src/styles/themes.ts";
const target = resolve(import.meta.dir, "../../Resources/themes.json");

function fail(message: string): never {
  console.error(`themes-from-kiwinotes: ${message}`);
  process.exit(1);
}

const folder = process.argv[2];
if (folder === undefined)
  fail("diga a pasta do Kiwi Notes: bun tools/themes-from-kiwinotes.ts PASTA");

const read: unknown = await import(join(resolve(folder), source));
if (typeof read !== "object" || read === null) fail(`${source} não exporta nada`);
const book = parseThemeBook({
  tokens: Reflect.get(read, "THEME_TOKENS"),
  themes: Reflect.get(read, "THEMES"),
});
if (book === null) fail(`${source} não tem a forma esperada (THEME_TOKENS e THEMES)`);

const themes: BundledTheme[] = [];
const left: LeftOut[] = [];
for (const theme of book.themes) {
  const problems = contrastProblems(theme);
  const derived = derivedOf(theme);
  if (problems.length === 0 && derived !== null) themes.push({ ...theme, derived });
  else left.push({ id: theme.id, name: theme.name, why: problems.join("; ") });
}

writeFileSync(target, `${JSON.stringify({ tokens: book.tokens, themes, left }, null, 2)}\n`);
console.log(`themes-from-kiwinotes: ${themes.length} temas em ${target}, ${left.length} de fora`);
for (const out of left) console.log(`  de fora: ${out.name} (${out.why})`);
