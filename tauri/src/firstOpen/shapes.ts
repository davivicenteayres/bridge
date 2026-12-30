import type { Role } from "../characters/characters.ts";
import { drawingOf } from "../characters/characters.ts";
import palette from "../../../Resources/first-open.json";

export type ColorName = keyof typeof palette.colors;

export type Point = readonly [number, number];

export type Paint =
  | { kind: "flat"; color: ColorName; alpha: number }
  | { kind: "plate"; alpha: number }
  | { kind: "line"; from: Point; to: Point; start: ColorName; end: ColorName; alpha: number };

type Look = { fill?: Paint; stroke?: Paint; width?: number; dash?: readonly [number, number] };

export type Shape =
  | ({ kind: "poly"; points: number[]; closed: boolean } & Look)
  | { kind: "lines"; ends: number[]; stroke: Paint; width: number }
  | ({ kind: "ellipse"; x: number; y: number; rx: number; ry: number } & Look)
  | ({ kind: "rect"; x: number; y: number; w: number; h: number; r: number } & Look)
  | ({ kind: "arc"; x: number; y: number; r: number; from: number; sweep: number } & Look)
  | ({ kind: "wall"; x: number; y: number; rx: number; ry: number; drop: number } & Look)
  | ({ kind: "cloud"; x: number; y: number; scale: number } & Look)
  | ({ kind: "body"; role: Role; x: number; y: number; scale: number } & Look)
  | {
      kind: "dots";
      r: number;
      color: ColorName;
      tiles: readonly Tile[];
      turn: Matrix;
      alpha: number;
    }
  | {
      kind: "text";
      text: string;
      x: number;
      y: number;
      size: number;
      weight: number;
      anchor: "start" | "middle";
      mono: boolean;
      fill: Paint;
    };

export type Tile = { x: number; y: number; shade: number };

export type Matrix = readonly [number, number, number, number, number, number];

export type Machine = "note" | "desk" | "cloud" | "server";

const spare = new Map<number, number[][]>();
const lent = new WeakSet<number[]>();

export function room(points: number): number[] {
  const list = spare.get(2 * points)?.pop() ?? Array.from({ length: 2 * points }, () => 0.5);
  lent.add(list);
  return list;
}

export function giveBack(shapes: readonly Shape[]): void {
  for (const shape of shapes) {
    const used = shape.kind === "poly" ? shape.points : shape.kind === "lines" ? shape.ends : null;
    if (used === null || !lent.delete(used)) continue;
    const same = spare.get(used.length);
    if (same) same.push(used);
    else spare.set(used.length, [used]);
  }
}

export const flat = (color: ColorName, alpha = 1): Paint => ({ kind: "flat", color, alpha });

export const clamp = (x: number, low = 0, high = 1): number => Math.min(high, Math.max(low, x));

export const ramp = (t: number, start: number, length: number): number =>
  clamp((t - start) / length);

export const inOut = (x: number): number =>
  x < 0.5 ? 4 * x * x * x : 1 - Math.pow(-2 * x + 2, 3) / 2;

export const out = (x: number): number => 1 - Math.pow(1 - x, 3);

export const spring = (x: number): number => (x >= 1 ? 1 : 1 - Math.exp(-6 * x) * Math.cos(9 * x));

export const between = (t: number, start: number, end: number, fade: number): number =>
  ramp(t, start, fade) * (1 - ramp(t, end - fade, fade));

export type TextLook = {
  weight?: number;
  anchor?: "start" | "middle";
  alpha?: number;
  mono?: boolean;
};

export function text(
  x: number,
  y: number,
  size: number,
  color: ColorName,
  words: string,
  look: TextLook = {},
): Shape {
  return {
    kind: "text",
    text: words,
    x,
    y,
    size,
    weight: look.weight ?? 400,
    anchor: look.anchor ?? "middle",
    mono: look.mono ?? false,
    fill: flat(color, look.alpha ?? 1),
  };
}

export function rect(
  x: number,
  y: number,
  w: number,
  h: number,
  r: number,
  fill: ColorName | null,
  alpha = 1,
  edge?: { color: ColorName; width?: number },
): Shape {
  return {
    kind: "rect",
    x,
    y,
    w,
    h,
    r,
    ...(fill ? { fill: flat(fill, alpha) } : {}),
    ...(edge ? { stroke: flat(edge.color, alpha), width: edge.width ?? 1.5 } : {}),
  };
}

export function partOf(points: readonly Point[], share: number): number[] {
  const first = points[0];
  if (!first || share <= 0) return [];
  if (share >= 1) return points.flat();
  const lengths = points.slice(1).map((point, index) => {
    const before = points[index] ?? point;
    return Math.hypot(point[0] - before[0], point[1] - before[1]);
  });
  let left = lengths.reduce((sum, each) => sum + each, 0) * share;
  const kept: number[] = [...first];
  for (const [index, length] of lengths.entries()) {
    const from = points[index];
    const to = points[index + 1];
    if (!from || !to) break;
    if (length >= left) {
      const u = length === 0 ? 0 : left / length;
      kept.push(from[0] + (to[0] - from[0]) * u, from[1] + (to[1] - from[1]) * u);
      break;
    }
    kept.push(...to);
    left -= length;
  }
  return kept;
}

export function character(
  role: Role,
  x: number,
  y: number,
  scale: number,
  alpha: number,
  open: number,
): Shape[] {
  if (alpha <= 0 || scale <= 0) return [];
  const { eyes } = drawingOf(role);
  const half = eyes.spacing / 2;
  return [
    { kind: "body", role, x, y, scale, fill: flat(role, alpha) },
    ...[-half, half].map((side): Shape => ({
      kind: "ellipse",
      x: x + (eyes.x + side - 50) * scale,
      y: y + (eyes.y - 88) * scale,
      rx: 4.6 * eyes.scale * scale,
      ry: (6.4 * eyes.scale * open + 0.6) * scale,
      fill: flat("eye", alpha),
    })),
  ];
}

export function machine(
  kind: Machine,
  x: number,
  y: number,
  scale: number,
  alpha: number,
): Shape[] {
  const look = {
    fill: flat("machineFill", alpha),
    stroke: flat("machineLine", alpha),
    width: 5 * scale,
  };
  const box = (left: number, top: number, w: number, h: number, r: number): Shape => ({
    kind: "rect",
    x: x + left * scale,
    y: y + top * scale,
    w: w * scale,
    h: h * scale,
    r: r * scale,
    ...look,
  });
  const line = (from: number, to: number, at: number): Shape => ({
    kind: "poly",
    closed: false,
    points: [x + from * scale, y + at * scale, x + to * scale, y + at * scale],
    stroke: look.stroke,
    width: look.width,
  });
  switch (kind) {
    case "note":
      return [box(-40, -36, 80, 55, 8), box(-53, 27, 106, 11, 5.5)];
    case "desk":
      return [
        box(-28, -40, 56, 80, 9),
        line(-13, 13, -23),
        line(-13, 13, -8),
        { kind: "ellipse", x, y: y + 20 * scale, rx: 6 * scale, ry: 6 * scale, ...look },
      ];
    case "cloud":
      return [{ kind: "cloud", x, y, scale, ...look }];
    case "server":
      return [0, 1, 2].flatMap((row): Shape[] => [
        box(-40, -40 + row * 28, 80, 22, 6),
        line(-26, 0, -29 + row * 28),
        {
          kind: "ellipse",
          x: x + 25 * scale,
          y: y + (-29 + row * 28) * scale,
          rx: 3.6 * scale,
          ry: 3.6 * scale,
          fill: flat("live", alpha),
        },
      ]);
  }
}

export function tick(x: number, y: number, drawn: number, alpha = 1): Shape[] {
  if (drawn <= 0 || alpha <= 0) return [];
  const seen = clamp(drawn * 2) * alpha;
  return [
    { kind: "ellipse", x, y, rx: 11, ry: 11, fill: flat("live", seen) },
    {
      kind: "poly",
      closed: false,
      points: partOf(
        [
          [x - 5, y],
          [x - 1.5, y + 4],
          [x + 5, y - 4],
        ],
        drawn,
      ),
      stroke: flat("onLive", seen),
      width: 2.6,
    },
  ];
}

export function glyph(x: number, y: number, size: number, drawn: number): Shape[] {
  if (drawn <= 0) return [];
  const z = size / 140;
  const share = (start: number) => clamp((drawn - start) / 0.3);
  const paint = (alpha: number): Paint => ({
    kind: "line",
    from: [x - 70 * z, y - 110 * z],
    to: [x + 70 * z, y - 110 * z],
    start: "glyphStart",
    end: "glyphEnd",
    alpha,
  });
  const at = (px: number, py: number): Point => [x + (px - 100) * z, y + (py - 110) * z];
  const line = (a: Point, b: Point, width: number, part: number): Shape[] =>
    part <= 0
      ? []
      : [
          { alpha: 0.16, wide: width + 9 },
          { alpha: 1, wide: width },
        ].map(({ alpha, wide }) => ({
          kind: "poly",
          closed: false,
          points: partOf([a, b], part),
          stroke: paint(alpha),
          width: wide * z,
        }));
  const ring = (radius: number, part: number): Shape[] => {
    if (part <= 0) return [];
    const [cx, cy] = at(100, 128);
    return [
      { alpha: 0.16, wide: 16 },
      { alpha: 1, wide: 7 },
    ].map(({ alpha, wide }) => ({
      kind: "arc",
      x: cx,
      y: cy,
      r: radius * z,
      from: Math.PI,
      sweep: Math.PI * part,
      stroke: paint(alpha),
      width: wide * z,
    }));
  };
  return [
    ...line(at(30, 130), at(170, 130), 9, share(0)),
    ...line(at(52, 134), at(52, 152), 7, share(0.12)),
    ...line(at(148, 134), at(148, 152), 7, share(0.12)),
    ...[12, 28, 44, 60].flatMap((radius, index) => ring(radius, share(0.22 + index * 0.16))),
  ];
}
