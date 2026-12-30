import { readFileSync, writeFileSync } from "node:fs";
import drawings from "../../docs/design/bridge2/personagens.json";
import { joined, lineOf, MOMENTS, nameOf, type Moment, type Row } from "./first-open-rows.ts";

type Matrix = { x: number; y: number; sx: number; sy: number };
type Point = [number, number];
type Context = { at: Matrix; alpha: number; paint: Record<string, string> };

const root = new URL("../../", import.meta.url);
const page = readFileSync(new URL("docs/design/primeira-abertura/cena.html", root), "utf8");
const script = page
  .slice(page.indexOf("<script>") + 8, page.indexOf("</script>"))
  .replace("quadro(+new", "window.quadro(+new");
const CLOUD = "M-32 34A21 21 0 0 1 -33 -8A32 32 0 0 1 28 -9A21.500 21.500 0 0 1 34 34Z";
const LONG = new Map([
  ["#fff", "#ffffff"],
  ["#ffffff06", "rgb(255 255 255 / 0.0235)"],
]);
const ROLES = new Map(Object.entries(drawings).map(([role, drawing]) => [drawing.corpo, role]));

function prototypeDrawing({ scene, calm, t }: Moment): string {
  const calls = {
    hub: "(LEG=0,ZO=.96,OY=412,hub(t))",
    pairing: "parear(t).replace(pular(),'')",
    firstAgent: "aba(t).replace(pular(),'')",
    welcome: "fim(t).replace(/<text[^]*?<\\/text>/g,'').replace(/<rect[^>]*>/g,'')",
  };
  const run = new Function(
    "location",
    "document",
    "window",
    "t",
    `${script};nc=0;return ${calls[scene]}`,
  );
  const answer: unknown = run(
    { search: calm ? "?calmo" : "" },
    { getElementById: () => ({ innerHTML: "" }) },
    {},
    t,
  );
  if (typeof answer !== "string") throw new Error("o protótipo não devolveu um desenho");
  return answer;
}

function attributes(source: string): Record<string, string> {
  return Object.fromEntries(
    [...source.matchAll(/([\w-]+)="([^"]*)"/g)].map((match) => [match[1] ?? "", match[2] ?? ""]),
  );
}

function transformed(at: Matrix, source: string | undefined): Matrix {
  let { x, y, sx, sy } = at;
  for (const [, name, body = ""] of (source ?? "").matchAll(/(\w+)\(([^)]*)\)/g)) {
    const [a = 0, b] = body.split(/[ ,]+/).map(Number);
    if (name === "translate") {
      x += a * sx;
      y += (b ?? 0) * sy;
    } else if (name === "scale") {
      sx *= a;
      sy *= b ?? a;
    } else throw new Error(`transformação que não conheço: ${name}`);
  }
  return { x, y, sx, sy };
}

function pathPoints(d: string): { points: Point[]; closed: boolean } {
  const points: Point[] = [];
  let x = 0;
  let y = 0;
  let closed = false;
  for (const [, letter = "", body = ""] of d.matchAll(/([MLHVZlv])([^MLHVZlv]*)/g)) {
    const n = (body.match(/-?[\d.]+(?:e-?\d+)?/g) ?? []).map(Number);
    if (letter === "Z") closed = true;
    else if (letter === "H") points.push([(x = n[0] ?? 0), y]);
    else if (letter === "V") points.push([x, (y = n[0] ?? 0)]);
    else
      for (let i = 0; i < n.length; i += 2) {
        const relative = letter === "l";
        x = (relative ? x : 0) + (n[i] ?? 0);
        y = (relative ? y : 0) + (n[i + 1] ?? 0);
        points.push([x, y]);
      }
  }
  return { points, closed };
}

function cut(points: Point[], share: number): Point[] {
  const steps = points
    .slice(1)
    .map((to, i) => Math.hypot(to[0] - (points[i]?.[0] ?? 0), to[1] - (points[i]?.[1] ?? 0)));
  let left = steps.reduce((sum, each) => sum + each, 0) * share;
  const kept: Point[] = points.slice(0, 1);
  for (const [i, step] of steps.entries()) {
    const from = points[i] ?? [0, 0];
    const to = points[i + 1] ?? [0, 0];
    if (step >= left - 1e-9) {
      const u = left / step;
      kept.push([from[0] + (to[0] - from[0]) * u, from[1] + (to[1] - from[1]) * u]);
      break;
    }
    kept.push(to);
    left -= step;
  }
  return kept;
}

function rows(moment: Moment): Row[] {
  const svg = prototypeDrawing(moment);
  const gradients = new Map<string, { word: string; ends: number[] }>();
  const stack: Context[] = [{ at: { x: 0, y: 0, sx: 1, sy: 1 }, alpha: 1, paint: {} }];
  const found: Row[] = [];
  const dots: { x: number; y: number; alpha: number }[] = [];
  let gradient: { id: string; word: string; ends: number[] } | null = null;

  for (const match of svg.matchAll(/<(\/?)([a-zA-Z]+)((?:\s[^>]*?)?)(\/?)>([^<]*)/g)) {
    const [, closing, tag = "", source = "", alone, inside = ""] = match;
    const here = stack.at(-1);
    if (!here) throw new Error("grupo a mais");
    if (closing) {
      if (tag === "g") stack.pop();
      if (gradient && tag.endsWith("Gradient")) {
        gradients.set(gradient.id, gradient);
        gradient = null;
      }
      continue;
    }
    const own = attributes(source);
    if (tag.endsWith("Gradient")) {
      const ends = [own["x1"], own["y1"], own["x2"], own["y2"]].map(Number);
      gradient = { id: own["id"] ?? "", word: tag === "radialGradient" ? "plate" : "", ends };
      continue;
    }
    if (tag === "stop") {
      if (gradient && gradient.word !== "plate")
        gradient.word += (gradient.word ? ">" : "") + (own["stop-color"] ?? "");
      continue;
    }
    const alpha = here.alpha * Number(own["opacity"] ?? 1);
    const paint = { ...here.paint, ...own };
    const at = transformed(here.at, own["transform"]);
    if (tag === "g") {
      if (!alone) stack.push({ at, alpha, paint });
      continue;
    }
    const dotted = tag === "circle" && own["fill"] === "#a99be0";
    if (dotted) {
      dots.push({ x: Number(own["cx"]), y: Number(own["cy"]), alpha });
      continue;
    }
    if (dots.length > 0) {
      const mean = (key: "x" | "y" | "alpha") =>
        dots.reduce((sum, dot) => sum + dot[key], 0) / dots.length;
      found.push({
        kind: "dots",
        words: ["#a99be0"],
        numbers: [dots.length, 1.5, mean("x"), mean("y"), mean("alpha")],
      });
      dots.length = 0;
    }
    const px = (value: number) => at.x + value * at.sx;
    const py = (value: number) => at.y + value * at.sy;
    const n = (name: string) => Number(own[name] ?? 0);
    const color = (value: string | undefined): { word: string; ends: number[] } => {
      if (!value || value === "none") return { word: "-", ends: [] };
      const id = value.match(/^url\(#(.*)\)$/)?.[1];
      if (id === undefined) return { word: LONG.get(value) ?? value, ends: [] };
      const known = gradients.get(id);
      if (!known) throw new Error(`gradiente sem dono: ${id}`);
      if (known.word === "plate") return { word: "plate", ends: [] };
      const [x1 = 0, y1 = 0, x2 = 0, y2 = 0] = known.ends;
      return { word: known.word, ends: [px(x1), py(y1), px(x2), py(y2)] };
    };
    if (tag === "text") {
      if (alpha < 0.002) continue;
      found.push({
        kind: "text",
        words: [
          color(paint["fill"]).word,
          own["text-anchor"] ?? "",
          source.includes("monospace") ? "mono" : "plain",
          inside,
        ],
        numbers: [n("x"), n("y"), n("font-size"), n("font-weight"), alpha],
      });
      continue;
    }
    const fill = color(paint["fill"] ?? "#000000");
    const stroke = color(paint["stroke"]);
    const fillAlpha = fill.word === "-" ? 0 : alpha * Number(paint["fill-opacity"] ?? 1);
    const strokeAlpha = stroke.word === "-" ? 0 : alpha * Number(paint["stroke-opacity"] ?? 1);
    if (Math.max(fillAlpha, strokeAlpha) < 0.002) continue;
    const drawn = 1 - Number(own["stroke-dashoffset"] ?? 0);
    const dashed = own["stroke-dasharray"] === "7 8" ? ["dash"] : [];
    const tail = [
      fillAlpha,
      strokeAlpha,
      stroke.word === "-" ? 0 : Number(paint["stroke-width"] ?? 1) * at.sx,
      ...(fill.word === "-" ? stroke.ends : fill.ends),
    ];
    const push = (kind: string, place: number[], extra: string[] = []) =>
      found.push({
        kind,
        words: [fill.word, stroke.word, ...extra, ...dashed],
        numbers: [...place, ...tail],
      });
    const d = own["d"] ?? "";
    const role = ROLES.get(d);
    const half = d.match(/^M([\d.]+) 128A([\d.]+) [\d.]+ 0 0 1 [\d.]+ 128$/);
    const wall = d.match(/^M\S+ (\S+)A(\S+) (\S+) 0 0 0 (\S+) \S+V(\S+)A\S+ \S+ 0 0 1 \S+ \S+Z$/);
    if (tag === "circle" && own["pathLength"])
      push("arc", [px(n("cx")), py(n("cy")), n("r") * at.sx, 2 * Math.PI * drawn]);
    else if (tag === "circle" || tag === "ellipse") {
      const rx = (own["r"] === undefined ? n("rx") : n("r")) * at.sx;
      const ry = (own["r"] === undefined ? n("ry") : n("r")) * at.sy;
      if (Math.max(rx, ry) >= 0.05) push("ellipse", [px(n("cx")), py(n("cy")), rx, ry]);
    } else if (tag === "rect") {
      if (Math.min(n("width"), n("height")) * at.sx >= 0.05)
        push("rect", [
          px(n("x")),
          py(n("y")),
          n("width") * at.sx,
          n("height") * at.sy,
          n("rx") * at.sx,
        ]);
    } else if (tag !== "path") throw new Error(`etiqueta que não conheço: ${tag}`);
    else if (role !== undefined)
      push("body", [at.x + 50 * at.sx, at.y + 88 * at.sy, at.sx], [role]);
    else if (d === CLOUD) push("cloud", [at.x, at.y, at.sx]);
    else if (half) push("arc", [px(100), py(128), Number(half[2]) * at.sx, Math.PI * drawn]);
    else if (wall) {
      const [y = 0, rx = 0, ry = 0, right = 0, low = 0] = wall.slice(1).map(Number);
      push("wall", [right - rx, y, rx, ry, low - y]);
    } else {
      for (const piece of d.match(/M[^M]*/g) ?? []) {
        const { points, closed } = pathPoints(piece);
        const kept = closed || drawn >= 1 ? points : cut(points, drawn);
        const placed = kept.map(([x, y]): Point => [px(x), py(y)]);
        const first = placed[0] ?? [0, 0];
        const last = placed.at(-1) ?? [0, 0];
        const count = Math.max(1, placed.length);
        const straight = !closed && placed.length === 2;
        found.push({
          kind: "poly",
          words: [straight ? "-" : fill.word, stroke.word],
          numbers: [
            placed.length,
            ...first,
            ...last,
            placed.reduce((sum, point) => sum + point[0], 0) / count,
            placed.reduce((sum, point) => sum + point[1], 0) / count,
            straight ? 0 : fillAlpha,
            ...tail.slice(1),
          ],
        });
      }
    }
  }
  return joined(found);
}

export const reference = (): string =>
  MOMENTS.map((moment) => `# ${nameOf(moment)}\n${rows(moment).map(lineOf).join("\n")}\n`).join("");

if (import.meta.main) writeFileSync(new URL("Tests/shared/first-open.tsv", root), reference());
