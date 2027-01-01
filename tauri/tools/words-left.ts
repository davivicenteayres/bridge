import { spawnSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";

const root = new URL("../../", import.meta.url);
const list = new URL("words-left.json", import.meta.url);

const common = `abra abre abrir aceitar agente agentes agora ainda ajustes alguém ao aos apagar aqui as atualize autorizar cada cancelado cancelar
carregar chegou com como computador computadores conta conversa criar da das de deixar deixou desligado desligar deste deu devolver do dos
ela ele eles em entrar escolha escolher espera esperar esperando essa esse esta este falta fechar fechou ficou fora hoje isso janela juntar levar
liberar ligado ligar livre mandar mas mensagem mesmo mudar muito nada nenhum nenhuma nessa nesse nesta neste no nome nos nova novo ontem outra
outro para parado parar parou pasta pela pelo pode por pra precisa pro procurando projeto qual quando que quem responde responder resposta sair
salvar se sem senha seu seus sua suas tem tentar terminal terminar tirar todos trabalhando trazer trocar tudo um uma usar vai veio vem ver você
voltar voltou`;
const words = new Set(common.split(/\s+/));
const accented = /[ãõáéíóúâêôçàÃÕÁÉÍÓÚÂÊÔÇÀ]/;
const english = new Set(["as", "do", "no", "se", "as", "for", "terminal", "em", "todos", "nos"]);

const same = new Set(
  (JSON.parse(readFileSync(new URL("words-same.json", import.meta.url), "utf8")) as string[]).map(
    (one) => one.toLowerCase(),
  ),
);
const looksSaid = /^[^\p{L}]*\p{Lu}\p{Ll}*(?:[\s.,:;…!?{}()“”]|$)/u;

const isCode = (said: string) =>
  /^\p{L}?$|^"?[A-Z]:|^\.{0,2}\/|:\/\/|^-\w|^O:|^\d{4}-\d\d-|^[\w-]+(::|\.|,|\/)[\w.,:/-]*\w$/u.test(
    said.trim(),
  );

export function isPortuguese(said: string): boolean {
  if (isCode(said)) return false;
  const spoken = said.toLowerCase().match(/\p{L}+/gu) ?? [];
  if (same.has(said.trim().toLowerCase()) || spoken.every((word) => same.has(word))) return false;
  if (accented.test(said)) return true;
  const known = spoken.filter((word) => words.has(word) && !english.has(word));
  return (known.length > 0 && spoken.length > 1) || looksSaid.test(said);
}

type Read = { said: string[]; end: number };

function inside(code: string, from: number, close: string, kind: Kind): Read {
  const said: string[] = [];
  let at = from;
  let depth = 0;
  while (at < code.length) {
    const open = opening(code, at, kind);
    if (open !== null) {
      const read = quoted(code, at, open, kind);
      said.push(...read.said);
      at = read.end;
      continue;
    }
    const here = code[at] ?? "";
    if (here === close && depth === 0) return { said, end: at + 1 };
    if (here === (close === ")" ? "(" : "{")) depth += 1;
    if (here === close) depth -= 1;
    at += 1;
  }
  return { said, end: at };
}

type Kind = "swift" | "rust" | "typed";
type Open = { starts: string; ends: string; isRaw: boolean; isLong: boolean };

function opening(code: string, at: number, kind: Kind): Open | null {
  const rest = code.slice(at, at + 12);
  if (kind === "typed") {
    const mark = rest[0] ?? "";
    if (mark === '"' || mark === "'")
      return { starts: mark, ends: mark, isRaw: false, isLong: false };
    return mark === "`" ? { starts: mark, ends: mark, isRaw: false, isLong: true } : null;
  }
  const [starts = "", hashes = "", quotes = ""] =
    (kind === "rust" ? /^(?:b?r(#*)|b?)(")/ : /^(#*)("""|")/).exec(rest) ?? [];
  if (starts === "") return null;
  const isRaw = kind === "rust" ? /^b?r/.test(starts) : hashes !== "";
  const isLong = kind === "rust" || quotes === '"""';
  return { starts, ends: `${quotes}${hashes}`, isRaw, isLong };
}

function quoted(code: string, from: number, open: Open, kind: Kind): Read {
  const inner: string[] = [];
  let text = "";
  let at = from + open.starts.length;
  while (at < code.length) {
    if (code.startsWith(open.ends, at)) {
      return { said: [text, ...inner], end: at + open.ends.length };
    }
    if (!open.isLong && code[at] === "\n") return { said: [], end: from + 1 };
    const isHole =
      kind === "swift"
        ? !open.isRaw && code.startsWith("\\(", at)
        : open.starts === "`" && code.startsWith("${", at);
    if (isHole) {
      const hole = inside(code, at + 2, kind === "swift" ? ")" : "}", kind);
      inner.push(...hole.said);
      text += "{}";
      at = hole.end;
    } else if (!open.isRaw && code[at] === "\\") {
      text += code[at + 1] === "n" ? "\n" : (code[at + 1] ?? "");
      at += 2;
    } else {
      text += code[at];
      at += 1;
    }
  }
  return { said: [], end: from + 1 };
}

export const kindOf = (file: string): Kind =>
  file.endsWith(".swift") ? "swift" : file.endsWith(".rs") ? "rust" : "typed";

export function phrasesIn(code: string, kind: Kind): string[] {
  const said: string[] = [];
  let at = 0;
  while (at < code.length) {
    const open = opening(code, at, kind);
    const isWord = /\w/.test(code[at - 1] ?? "");
    if (code.startsWith("//", at) && code[at - 1] !== ":") {
      const end = code.indexOf("\n", at);
      at = end < 0 ? code.length : end;
    } else if (kind === "rust" && code.startsWith("'\"'", at)) at += 3;
    else if (open !== null && !(isWord && (kind !== "swift" || open.starts === "'"))) {
      const read = quoted(code, at, open, kind);
      said.push(...read.said);
      at = read.end;
    } else at += 1;
  }
  return said;
}

const shownIn = (code: string): string[] => {
  const bare = code.replace(/"[^"\n]*"|`[^`]*`/g, '""');
  return [...bare.matchAll(/>([^<>]+)(?=<)/g)].map(([, said = ""]) => said.replace(/[{}]/g, " "));
};

const beforeTests = (code: string) =>
  code
    .replace(/#\[cfg\(test\)\]\s*(?:#\[path[^\]]*\]\s*)?mod \w+;/g, "")
    .split(/#\[cfg\(test\)\]\s*mod \w*tests/)[0] ?? "";

export function leftIn(code: string, file: string): number {
  const own = file.endsWith(".rs") ? beforeTests(code) : code;
  const shown = /\.(tsx|html)$/.test(file) ? shownIn(own) : [];
  const typed = file.endsWith(".html") ? [] : phrasesIn(own, kindOf(file));
  return [...typed, ...shown].filter(isPortuguese).length;
}

const isSource = (file: string) => /\.(swift|rs|tsx?|html)$/.test(file);
const isAside = (file: string) =>
  /(^|\/)(tests?|Words|words|prova|trace|examples|sample|tools|fake-accounts)(\/|\.)|\.test\.|_tests?\.rs$/.test(
    file,
  );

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

export const grown = (now: Record<string, number>, before: Record<string, number>): string[] =>
  Object.entries(now)
    .filter(([file, count]) => count > (before[file] ?? 0))
    .map(([file, count]) => `${file}: ${before[file] ?? 0} -> ${count}`);

if (import.meta.main) {
  const now = left();
  const more = grown(now, allowed());
  if (more.length > 0) {
    console.error(`Put the new text in Resources/words, in both languages:\n${more.join("\n")}`);
    process.exit(1);
  }
  writeFileSync(list, `${JSON.stringify(now, null, 2)}\n`);
}
