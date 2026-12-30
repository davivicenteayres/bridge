import palette from "../../Resources/first-open.json";
import type { Layer } from "../src/firstOpen/film.ts";
import type { ColorName, Paint, Shape } from "../src/firstOpen/shapes.ts";

export type Row = { kind: string; words: string[]; numbers: number[] };

export type Scene = "hub" | "pairing" | "firstAgent" | "welcome";

export type Moment = { scene: Scene; calm: boolean; t: number };

export const MOMENTS: readonly Moment[] = [
  ...[0.6, 1.9, 3.1, 6, 8.1, 9.2, 10.3, 12.6, 13.4, 14, 18.6, 20.9].map((t) => ({
    scene: "hub" as const,
    calm: false,
    t,
  })),
  ...[1, 2.2, 3.1, 5.2, 7, 8.9, 9.8, 11.9, 12.6].map((t) => ({
    scene: "pairing" as const,
    calm: false,
    t,
  })),
  ...[0.7, 1.7, 2.6, 5].map((t) => ({ scene: "firstAgent" as const, calm: false, t })),
  ...[0.8, 2.2, 4.5].map((t) => ({ scene: "welcome" as const, calm: false, t })),
  ...[1.9, 6, 9, 13.2, 14, 16].map((t) => ({ scene: "hub" as const, calm: true, t })),
  ...[8.9, 11.4].map((t) => ({ scene: "pairing" as const, calm: true, t })),
  { scene: "firstAgent", calm: true, t: 1 },
  { scene: "welcome", calm: true, t: 2.2 },
];

export const nameOf = ({ scene, calm, t }: Moment): string =>
  `${scene} ${calm ? "calm" : "full"} ${t}`;

const hex = (name: ColorName): string => palette.colors[name].dark;

function paintWord(paint: Paint | undefined): [string, number] {
  if (!paint) return ["-", 0];
  if (paint.kind === "plate") return ["plate", paint.alpha];
  if (paint.kind === "flat") return [hex(paint.color), paint.alpha];
  return [`${hex(paint.start)}>${hex(paint.end)}`, paint.alpha];
}

function spread(paint: Paint | undefined): number[] {
  return paint?.kind === "line" ? [...paint.from, ...paint.to] : [];
}

const mean = (values: readonly number[]): number =>
  values.reduce((sum, each) => sum + each, 0) / Math.max(1, values.length);

function geometry(shape: Exclude<Shape, { kind: "dots" | "lines" | "text" }>): number[] {
  switch (shape.kind) {
    case "poly": {
      const xs = shape.points.filter((_, index) => index % 2 === 0);
      const ys = shape.points.filter((_, index) => index % 2 === 1);
      return [
        xs.length,
        xs[0] ?? 0,
        ys[0] ?? 0,
        xs.at(-1) ?? 0,
        ys.at(-1) ?? 0,
        mean(xs),
        mean(ys),
      ];
    }
    case "ellipse":
      return [shape.x, shape.y, shape.rx, shape.ry];
    case "rect":
      return [shape.x, shape.y, shape.w, shape.h, shape.r];
    case "arc":
      return [shape.x, shape.y, shape.r, shape.sweep];
    case "wall":
      return [shape.x, shape.y, shape.rx, shape.ry, shape.drop];
    case "cloud":
    case "body":
      return [shape.x, shape.y, shape.scale];
  }
}

type Single = Exclude<Shape, { kind: "lines" }>;

function oneByOne(shape: Shape): Single[] {
  if (shape.kind !== "lines") return [shape];
  const { ends, stroke, width } = shape;
  return Array.from({ length: ends.length / 4 }, (_, index) => ({
    kind: "poly",
    closed: false,
    points: ends.slice(4 * index, 4 * index + 4),
    stroke,
    width,
  }));
}

export function rowOf(shape: Single): Row | null {
  if (shape.kind === "dots") {
    const { tiles, turn, alpha } = shape;
    const [a, b, c, d, e, f] = turn;
    return {
      kind: "dots",
      words: [hex(shape.color)],
      numbers: [
        tiles.length,
        shape.r,
        mean(tiles.map(({ x, y }) => a * x + c * y + e)),
        mean(tiles.map(({ x, y }) => b * x + d * y + f)),
        mean(tiles.map(({ shade }) => shade)) * alpha,
      ],
    };
  }
  if (shape.kind === "text") {
    const [color, alpha] = paintWord(shape.fill);
    if (alpha < 0.002) return null;
    return {
      kind: "text",
      words: [color, shape.anchor, shape.mono ? "mono" : "plain", shape.text],
      numbers: [shape.x, shape.y, shape.size, shape.weight, alpha],
    };
  }
  const [fill, fillAlpha] = paintWord(shape.fill);
  const [stroke, strokeAlpha] = paintWord(shape.stroke);
  if (Math.max(fillAlpha, strokeAlpha) < 0.002) return null;
  const place = geometry(shape);
  if (shape.kind === "ellipse" && Math.max(shape.rx, shape.ry) < 0.05) return null;
  if (shape.kind === "rect" && Math.min(shape.w, shape.h) < 0.05) return null;
  return {
    kind: shape.kind,
    words: [
      fill,
      stroke,
      ...(shape.kind === "body" ? [shape.role] : []),
      ...(shape.dash ? ["dash"] : []),
    ],
    numbers: [
      ...place,
      fillAlpha,
      strokeAlpha,
      shape.stroke ? (shape.width ?? 1) : 0,
      ...spread(shape.fill ?? shape.stroke),
    ],
  };
}

const isLine = (row: Row): boolean => row.kind === "poly" && row.numbers[0] === 2;

const lookOf = (row: Row): string =>
  [...row.words, ...row.numbers.slice(7, 10).map((value) => value.toFixed(3))].join(" ");

export function joined(rows: readonly Row[]): Row[] {
  const out: Row[] = [];
  let run: Row[] = [];
  const close = () => {
    const first = run[0];
    const last = run.at(-1);
    if (first && last && run.length > 1) {
      const middle = [1, 2, 3, 4].map((at) => mean(run.map((row) => row.numbers[at] ?? 0)));
      out.push({
        kind: "lines",
        words: first.words,
        numbers: [
          run.length,
          ...first.numbers.slice(1, 5),
          ...last.numbers.slice(1, 5),
          ...middle,
          ...first.numbers.slice(7),
        ],
      });
    } else out.push(...run);
    run = [];
  };
  for (const row of rows) {
    const before = run[0];
    if (before && !(isLine(row) && lookOf(row) === lookOf(before))) close();
    if (isLine(row)) run.push(row);
    else out.push(row);
  }
  close();
  return out;
}

export const rowsOf = (shapes: readonly Shape[]): Row[] =>
  joined(
    shapes
      .flatMap(oneByOne)
      .map(rowOf)
      .filter((row) => row !== null),
  );

export const layerRows = (layers: readonly Layer[]): Row[] =>
  layers.flatMap((layer) => rowsOf(layer.shapes));

const short = (value: number): string => String(Number(value.toFixed(2)));

export const lineOf = (row: Row): string =>
  [row.kind, row.numbers.map(short).join(" "), ...row.words].join("\t");

export function parseRows(file: string): Map<string, Row[]> {
  const moments = new Map<string, Row[]>();
  let rows: Row[] = [];
  for (const line of file.replaceAll("\r\n", "\n").split("\n")) {
    if (line === "") continue;
    if (line.startsWith("# ")) {
      rows = [];
      moments.set(line.slice(2), rows);
      continue;
    }
    const [kind = "", numbers = "", ...words] = line.split("\t");
    rows.push({ kind, words, numbers: numbers.split(" ").map(Number) });
  }
  return moments;
}

const LOOSE = 0.12;

export function difference(want: readonly Row[], got: readonly Row[]): string | null {
  for (const [index, row] of want.entries()) {
    const mine = got[index];
    if (!mine) return `falta a forma ${index}: ${lineOf(row)}`;
    const same =
      row.kind === mine.kind &&
      row.words.join("\t") === mine.words.join("\t") &&
      row.numbers.length === mine.numbers.length &&
      row.numbers.every((value, i) => Math.abs(value - (mine.numbers[i] ?? NaN)) <= LOOSE);
    if (!same) return `forma ${index}: esperava ${lineOf(row)}; veio ${lineOf(mine)}`;
  }
  return got.length > want.length ? `${got.length - want.length} formas a mais` : null;
}
