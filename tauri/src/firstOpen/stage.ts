import type { Role } from "../characters/characters.ts";
import {
  character,
  clamp,
  flat,
  machine,
  rect,
  room,
  text,
  type ColorName,
  type Machine,
  type Matrix,
  type Paint,
  type Point,
  type Shape,
  type Tile,
} from "./shapes.ts";

export type Stage = { turn: number; x: number; y: number; zoom: number; calm: boolean };

export type Span = { from: Point; to: Point; along: Point; length: number };

const TILT = 0.56;
const LIFT = 0.83;

let turned = { turn: 0, c: 1, s: 0 };

function turnOf(stage: Stage): { c: number; s: number } {
  if (turned.turn !== stage.turn)
    turned = { turn: stage.turn, c: Math.cos(stage.turn), s: Math.sin(stage.turn) };
  return turned;
}

function place(out: number[], point: number, stage: Stage, x: number, y: number, z: number): void {
  const { c, s } = turnOf(stage);
  out[2 * point] = stage.x + (x * c - y * s) * stage.zoom;
  out[2 * point + 1] = stage.y + ((x * s + y * c) * TILT - z * LIFT) * stage.zoom;
}

export function project(stage: Stage, x: number, y: number, z = 0): Point {
  const { c, s } = turnOf(stage);
  return [
    stage.x + (x * c - y * s) * stage.zoom,
    stage.y + ((x * s + y * c) * TILT - z * LIFT) * stage.zoom,
  ];
}

export function span(a: Point, b: Point, ra: number, rb: number): Span {
  const dx = b[0] - a[0];
  const dy = b[1] - a[1];
  const whole = Math.hypot(dx, dy);
  const along: Point = [dx / whole, dy / whole];
  return {
    from: [a[0] + along[0] * ra, a[1] + along[1] * ra],
    to: [b[0] - along[0] * rb, b[1] - along[1] * rb],
    along,
    length: whole - ra - rb,
  };
}

const ground = (): number => -15;

const deckHeight = (u: number): number => 13 * 4 * u * (1 - u);

export function onBridge(stage: Stage, over: Span, u: number): Point {
  return project(
    stage,
    over.from[0] + over.along[0] * u * over.length,
    over.from[1] + over.along[1] * u * over.length,
    deckHeight(u),
  );
}

const GRID = 58;
const FAR = 620;

const TILES: readonly Tile[] = Array.from({ length: 23 * 19 }, (_, index) => {
  const x = (Math.floor(index / 19) - 11) * GRID;
  const y = ((index % 19) - 9) * GRID;
  return { x, y, shade: (1 - Math.hypot(x, y) / FAR) * 0.34 };
})
  .filter(({ shade }) => shade > 0)
  .toSorted((a, b) => b.shade - a.shade);

export function floor(stage: Stage, alpha: number): Shape[] {
  if (alpha <= 0) return [];
  const { c, s } = turnOf(stage);
  const { zoom } = stage;
  const [x, y] = project(stage, 0, 0, -16);
  const turn: Matrix = [c * zoom, s * TILT * zoom, -s * zoom, c * TILT * zoom, x, y];
  return [{ kind: "dots", r: 1.5, color: "dot", tiles: TILES, turn, alpha }];
}

export function plate(
  stage: Stage,
  x: number,
  y: number,
  radius: number,
  alpha: number,
  grown: number,
  edge: ColorName,
): Shape[] {
  if (alpha <= 0) return [];
  const [u, v] = project(stage, x, y);
  const rx = radius * grown * stage.zoom;
  const ry = rx * TILT;
  const drop = 13 * stage.zoom;
  return [
    {
      kind: "ellipse",
      x: u,
      y: v + drop * 1.9,
      rx: rx * 1.12,
      ry: ry * 1.12,
      fill: flat(edge, 0.1 * alpha),
    },
    {
      kind: "wall",
      x: u,
      y: v,
      rx,
      ry,
      drop,
      fill: flat("wall", alpha),
      stroke: flat(edge, 0.35 * alpha),
      width: 1.2,
    },
    {
      kind: "ellipse",
      x: u,
      y: v,
      rx,
      ry,
      fill: { kind: "plate", alpha },
      stroke: flat(edge, alpha),
      width: 2.2,
    },
    {
      kind: "ellipse",
      x: u,
      y: v,
      rx: rx * 0.82,
      ry: ry * 0.82,
      stroke: flat(edge, 0.28 * alpha),
      width: 1.2,
    },
  ];
}

export function emptyPlate(
  stage: Stage,
  x: number,
  y: number,
  radius: number,
  alpha: number,
): Shape[] {
  if (alpha <= 0) return [];
  const [u, v] = project(stage, x, y);
  const rx = radius * stage.zoom;
  return [
    {
      kind: "ellipse",
      x: u,
      y: v,
      rx,
      ry: rx * TILT,
      fill: flat("emptyPlate", alpha),
      stroke: flat("faint", alpha),
      width: 2,
      dash: [7, 8],
    },
  ];
}

export function bridge(
  stage: Stage,
  over: Span,
  built: number,
  lights: readonly number[],
  riders: readonly Shape[],
  start: ColorName,
  end: ColorName,
): Shape[] {
  if (built <= 0) return [...riders];
  const { calm, zoom } = stage;
  const half = 15;
  const rise = Math.min(64, over.length * 0.34);
  const deck = calm ? 1 : clamp(built / 0.55);
  const arch = calm ? 1 : clamp((built - 0.22) / 0.62);
  const seen = calm ? built : 1;
  const put = (out: number[], point: number, u: number, side: number, z: number): void =>
    place(
      out,
      point,
      stage,
      over.from[0] + over.along[0] * u * over.length - over.along[1] * side,
      over.from[1] + over.along[1] * u * over.length + over.along[0] * side,
      z,
    );
  const archHeight = (u: number) => deckHeight(u) + rise * 4 * u * (1 - u);
  const from = project(stage, ...over.from);
  const to = project(stage, ...over.to);
  const behind =
    over.along[0] * Math.cos(stage.turn) - over.along[1] * Math.sin(stage.turn) >= 0 ? -1 : 1;
  const paint = (alpha: number): Paint => ({ kind: "line", from, to, start, end, alpha });
  const run = (side: number, height: (u: number) => number, until: number): number[] => {
    const steps = Math.max(1, Math.ceil(26 * until));
    const points = room(steps + 1);
    for (let i = 0; i <= steps; i++) {
      const u = (until * i) / steps;
      put(points, i, u, side, height(u));
    }
    return points;
  };
  const band = (height: (u: number) => number): number[] => {
    const steps = Math.max(1, Math.ceil(26 * deck));
    const points = room(2 * (steps + 1));
    for (let i = 0; i <= steps; i++) {
      const u = (deck * i) / steps;
      put(points, i, u, -half, height(u));
      put(points, 2 * steps + 1 - i, u, half, height(u));
    }
    return points;
  };
  const line = (points: number[], width: number, alpha: number): Shape => ({
    kind: "poly",
    points,
    closed: false,
    stroke: paint(alpha * seen),
    width: width * zoom,
  });
  const lines = (ends: number[], width: number, alpha: number): Shape[] =>
    ends.length === 0
      ? []
      : [{ kind: "lines", ends, stroke: paint(alpha * seen), width: width * zoom }];
  const rail = (side: number, front: boolean): Shape[] => {
    const cables = Math.round(over.length / 17);
    let hung = 0;
    while (hung + 1 < cables && (hung + 1) / cables < arch) hung++;
    const ends = room(2 * hung);
    for (let i = 0; i < hung; i++) {
      const u = (i + 1) / cables;
      const top = archHeight(u);
      put(ends, 2 * i, u, side, top);
      put(ends, 2 * i + 1, u, side, top - (top - deckHeight(u)) * clamp((arch - u) * 8));
    }
    return [
      ...(arch > 0 ? [line(run(side, archHeight, arch), front ? 4.4 : 3, front ? 1 : 0.5)] : []),
      ...lines(ends, front ? 1.7 : 1.2, front ? 0.75 : 0.35),
    ];
  };
  const planks = Math.round(over.length / 9);
  let laid = 0;
  while (laid + 1 < planks && (laid + 1) / planks < deck) laid++;
  const boards = room(2 * laid);
  for (let i = 0; i < laid; i++) {
    const u = (i + 1) / planks;
    put(boards, 2 * i, u, -half, deckHeight(u));
    put(boards, 2 * i + 1, u, half, deckHeight(u));
  }
  const shapes: Shape[] = [
    { kind: "poly", closed: true, points: band(ground), fill: flat("shadow", 0.38 * seen) },
    ...rail(behind * half, false),
    { kind: "poly", closed: true, points: band(deckHeight), fill: paint(0.26 * seen) },
    ...lines(boards, 1, 0.4),
  ];
  for (const u of lights) {
    const a = Math.max(0, u - 0.07);
    const b = Math.min(1, u + 0.07);
    const side = half * 0.55;
    const points = room(4);
    put(points, 0, a, -side, deckHeight(a));
    put(points, 1, b, -side, deckHeight(b));
    put(points, 2, b, side, deckHeight(b));
    put(points, 3, a, side, deckHeight(a));
    shapes.push({
      kind: "poly",
      closed: true,
      points,
      fill: flat("live", 0.85 * Math.sin(u * Math.PI) * seen),
    });
  }
  shapes.push(
    line(run(-half, deckHeight, deck), 2.4, 1),
    line(run(half, deckHeight, deck), 2.4, 1),
    ...riders,
    ...rail(-behind * half, true),
  );
  return shapes;
}

const FOOT: Record<Machine, number> = { note: 38, desk: 42, cloud: 36, server: 40 };
const HEAD: Record<Machine, number> = { note: 38, desk: 42, cloud: 42, server: 42 };

export const blink = (calm: boolean, clock: number): number =>
  calm ? 1 : clock % 3.3 > 3.15 ? 0.1 : 1;

export type Standing = { x: number; y: number; z: number; size: number };

export function standing(
  stage: Stage,
  kind: Machine,
  { x, y, z, size }: Standing,
  alpha: number,
  agent: Role | null,
  guest: Role | null,
  clock: number,
): Shape[] {
  if (alpha <= 0) return [];
  const [u, v] = project(stage, x, y, z);
  const [su, sv] = project(stage, x, y, 0);
  const scale = size * stage.zoom;
  const middle = v + 9 * stage.zoom - FOOT[kind] * scale;
  const top = middle - HEAD[kind] * scale + 3;
  const open = blink(stage.calm, clock + x * 0.01);
  return [
    {
      kind: "ellipse",
      x: su,
      y: sv + 7 * stage.zoom,
      rx: 46 * scale,
      ry: 13 * scale,
      fill: flat("shadow", 0.5 * alpha * (1 - clamp(z / 160))),
    },
    ...machine(kind, u, middle, scale, alpha),
    ...(agent
      ? character(agent, u, top, 0.46 * stage.zoom * clamp(size * 1.05, 0, 1.12), alpha, open)
      : []),
    ...(guest ? character(guest, u + 27 * scale, top, 0.46 * stage.zoom, alpha, open) : []),
  ];
}

export function label(
  stage: Stage,
  x: number,
  y: number,
  radius: number,
  name: string,
  progress: number,
  alpha: number,
): Shape[] {
  if (alpha <= 0) return [];
  const [u, v] = project(stage, x, y);
  const base = v + (radius * TILT + 30) * stage.zoom;
  return [
    text(u, base, 14 * Math.min(1.1, stage.zoom), "ink", name, { weight: 600, alpha }),
    rect(u - 34, base + 8, 68, 4, 2, "track", alpha),
    rect(u - 34, base + 8, 68 * progress, 4, 2, "live", alpha),
  ];
}

export const wrapped = (progress: number): number =>
  progress < 0 ? 0 : progress <= 1 ? progress : progress % 1;
