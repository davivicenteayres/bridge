import type { Role } from "../characters/characters.ts";
import {
  character,
  clamp,
  flat,
  machine,
  rect,
  text,
  type ColorName,
  type Machine,
  type Paint,
  type Point,
  type Shape,
} from "./shapes.ts";

export type Stage = { turn: number; x: number; y: number; zoom: number; calm: boolean };

export type Span = { from: Point; to: Point; along: Point; length: number };

const TILT = 0.56;
const LIFT = 0.83;

let turned = { turn: 0, c: 1, s: 0 };

export function project(stage: Stage, x: number, y: number, z = 0): Point {
  if (turned.turn !== stage.turn)
    turned = { turn: stage.turn, c: Math.cos(stage.turn), s: Math.sin(stage.turn) };
  const { c, s } = turned;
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

export function floor(stage: Stage, alpha: number): Shape[] {
  const dots: { x: number; y: number; alpha: number }[] = [];
  for (let a = -11; a <= 11; a++) {
    for (let b = -9; b <= 9; b++) {
      const far = Math.hypot(a * 58, b * 58) / 620;
      if (far >= 1) continue;
      const [x, y] = project(stage, a * 58, b * 58, -16);
      dots.push({ x, y, alpha: (1 - far) * 0.34 * alpha });
    }
  }
  return alpha > 0 ? [{ kind: "dots", r: 1.5, color: "dot", dots }] : [];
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
  const at = (u: number, side: number, z: number): Point =>
    project(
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
  const run = (side: number, height: (u: number) => number, until: number): Point[] => {
    const steps = Math.max(1, Math.ceil(26 * until));
    return Array.from({ length: steps + 1 }, (_, i) => {
      const u = (until * i) / steps;
      return at(u, side, height(u));
    });
  };
  const line = (points: Point[], width: number, alpha: number): Shape => ({
    kind: "poly",
    points,
    closed: false,
    stroke: paint(alpha * seen),
    width: width * zoom,
  });
  const rail = (side: number, front: boolean): Shape[] => {
    const shapes: Shape[] = [];
    if (arch > 0) shapes.push(line(run(side, archHeight, arch), front ? 4.4 : 3, front ? 1 : 0.5));
    const cables = Math.round(over.length / 17);
    for (let i = 1; i < cables; i++) {
      const u = i / cables;
      const down = clamp((arch - u) * 8);
      if (down <= 0) continue;
      const top = archHeight(u);
      const low = top - (top - deckHeight(u)) * down;
      shapes.push(
        line([at(u, side, top), at(u, side, low)], front ? 1.7 : 1.2, front ? 0.75 : 0.35),
      );
    }
    return shapes;
  };
  const left = run(-half, deckHeight, deck);
  const right = run(half, deckHeight, deck);
  const shapes: Shape[] = [
    {
      kind: "poly",
      closed: true,
      points: [...run(-half, ground, deck), ...run(half, ground, deck).toReversed()],
      fill: flat("shadow", 0.38 * seen),
    },
    ...rail(behind * half, false),
    {
      kind: "poly",
      closed: true,
      points: [...left, ...right.toReversed()],
      fill: paint(0.26 * seen),
    },
  ];
  const planks = Math.round(over.length / 9);
  for (let i = 1; i < planks; i++) {
    const u = i / planks;
    if (u < deck)
      shapes.push(line([at(u, -half, deckHeight(u)), at(u, half, deckHeight(u))], 1, 0.4));
  }
  for (const u of lights) {
    const a = Math.max(0, u - 0.07);
    const b = Math.min(1, u + 0.07);
    const side = half * 0.55;
    shapes.push({
      kind: "poly",
      closed: true,
      points: [
        at(a, -side, deckHeight(a)),
        at(b, -side, deckHeight(b)),
        at(b, side, deckHeight(b)),
        at(a, side, deckHeight(a)),
      ],
      fill: flat("live", 0.85 * Math.sin(u * Math.PI) * seen),
    });
  }
  shapes.push(line(left, 2.4, 1), line(right, 2.4, 1), ...riders, ...rail(-behind * half, true));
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
