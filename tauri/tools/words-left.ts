import { spawnSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";

const root = new URL("../../", import.meta.url);
const list = new URL("words-left.json", import.meta.url);

const portuguese =
  /[ãõáéíóúâêôçàÃÕÁÉÍÓÚÂÊÔÇÀ]|\b(um|uma|para|pra|com|sem|este|esta|agente|agentes|computador|computadores|nenhum|nenhuma|abrir|abra|fechar|deste|pelo|pela|quando|você|dos|das|seu|sua)\b/;
const isSource = (file: string) => /\.(swift|rs|tsx?|html)$/.test(file);
const isAside = (file: string) =>
  /(^|\/)(tests?|Words|words|prova|trace|examples)(\/|\.)|\.test\.|_tests?\.rs$|\/demo|Demo[A-Z]|first-open-reference/.test(
    file,
  );

export function leftIn(code: string, file: string): number {
  const own = file.endsWith(".rs") ? (code.split(/#\[cfg\(test\)\]\s*mod tests/)[0] ?? "") : code;
  const quoted = [...own.matchAll(/"((?:[^"\\\n]|\\.)*)"/g)].map(([, said]) => said ?? "");
  const shown = /\.(tsx|html)$/.test(file)
    ? [...own.matchAll(/>([^<>{}]+)</g)].map(([, said]) => said ?? "")
    : [];
  return [...quoted, ...shown].filter((said) => portuguese.test(said)).length;
}

export function left(): Record<string, number> {
  const listed = spawnSync("git", ["ls-files", "Sources", "tauri"], { cwd: root });
  const files = listed.stdout.toString().split("\n");
  const own = files.filter((file) => isSource(file) && !isAside(file));
  const counts = own.map(
    (file) => [file, leftIn(readFileSync(new URL(file, root), "utf8"), file)] as const,
  );
  return Object.fromEntries(counts.filter(([, count]) => count > 0));
}

export const allowed = (): Record<string, number> =>
  JSON.parse(readFileSync(list, "utf8")) as Record<string, number>;

if (import.meta.main) writeFileSync(list, `${JSON.stringify(left(), null, 2)}\n`);
