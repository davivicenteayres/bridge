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

const HALF = 15;

type Rail = { arch: number[]; cables: number[] };

type Built = {
  deck: number;
  arch: number;
  shadow: number[];
  floor: number[];
  boards: number[];
  edges: readonly [number[], number[]];
  rails: readonly [Rail, Rail];
};

function build(over: Span, deck: number, arch: number): Built {
  const rise = Math.min(64, over.length * 0.34);
  const archHeight = (u: number) => deckHeight(u) + rise * 4 * u * (1 - u);
  const put = (out: number[], u: number, side: number, z: number): number =>
    out.push(
      over.from[0] + over.along[0] * u * over.length - over.along[1] * side,
      over.from[1] + over.along[1] * u * over.length + over.along[0] * side,
      z,
    );
  const run = (
    side: number,
    height: (u: number) => number,
    until: number,
    points: number[] = [],
  ): number[] => {
    const steps = Math.max(1, Math.ceil(26 * until));
    for (let i = 0; i <= steps; i++)
      put(points, (until * i) / steps, side, height((until * i) / steps));
    return points;
  };
  const band = (height: (u: number) => number): number[] => {
    const steps = Math.max(1, Math.ceil(26 * deck));
    const points = run(-HALF, height, deck);
    for (let i = steps; i >= 0; i--)
      put(points, (deck * i) / steps, HALF, height((deck * i) / steps));
    return points;
  };
  const rail = (side: number): Rail => {
    const cables: number[] = [];
    const count = Math.round(over.length / 17);
    for (let i = 1; i < count && i / count < arch; i++) {
      const u = i / count;
      const top = archHeight(u);
      put(cables, u, side, top);
      put(cables, u, side, top - (top - deckHeight(u)) * clamp((arch - u) * 8));
    }
    return { arch: arch > 0 ? run(side, archHeight, arch) : [], cables };
  };
  const boards: number[] = [];
  const planks = Math.round(over.length / 9);
  for (let i = 1; i < planks && i / planks < deck; i++) {
    put(boards, i / planks, -HALF, deckHeight(i / planks));
    put(boards, i / planks, HALF, deckHeight(i / planks));
  }
  return {
    deck,
    arch,
    shadow: band(ground),
    floor: band(deckHeight),
    boards,
    edges: [run(-HALF, deckHeight, deck), run(HALF, deckHeight, deck)],
    rails: [rail(-HALF), rail(HALF)],
  };
}

const standingBridges = new WeakMap<Span, Built>();

function builtOf(over: Span, deck: number, arch: number): Built {
  const known = standingBridges.get(over);
  if (known?.deck === deck && known.arch === arch) return known;
  const made = build(over, deck, arch);
  standingBridges.set(over, made);
  return made;
}

function seenFrom(stage: Stage, places: readonly number[]): number[] {
  const { c, s } = turnOf(stage);
  const { x, y, zoom } = stage;
  const count = places.length / 3;
  const points = room(count);
  for (let i = 0; i < count; i++) {
    const px = places[3 * i] ?? 0;
    const py = places[3 * i + 1] ?? 0;
    const pz = places[3 * i + 2] ?? 0;
    points[2 * i] = x + (px * c - py * s) * zoom;
    points[2 * i + 1] = y + ((px * s + py * c) * TILT - pz * LIFT) * zoom;
  }
  return points;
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
  const deck = calm ? 1 : clamp(built / 0.55);
  const arch = calm ? 1 : clamp((built - 0.22) / 0.62);
  const seen = calm ? built : 1;
  const stands = builtOf(over, deck, arch);
  const from = project(stage, ...over.from);
  const to = project(stage, ...over.to);
  const { c, s } = turnOf(stage);
  const back = over.along[0] * c - over.along[1] * s >= 0 ? 0 : 1;
  const paint = (alpha: number): Paint => ({ kind: "line", from, to, start, end, alpha });
  const line = (places: number[], width: number, alpha: number): Shape => ({
    kind: "poly",
    points: seenFrom(stage, places),
    closed: false,
    stroke: paint(alpha * seen),
    width: width * zoom,
  });
  const lines = (places: number[], width: number, alpha: number): Shape[] =>
    places.length === 0
      ? []
      : [
          {
            kind: "lines",
            ends: seenFrom(stage, places),
            stroke: paint(alpha * seen),
            width: width * zoom,
          },
        ];
  const rail = (each: Rail, front: boolean): Shape[] => [
    ...(each.arch.length > 0 ? [line(each.arch, front ? 4.4 : 3, front ? 1 : 0.5)] : []),
    ...lines(each.cables, front ? 1.7 : 1.2, front ? 0.75 : 0.35),
  ];
  const shapes: Shape[] = [
    {
      kind: "poly",
      closed: true,
      points: seenFrom(stage, stands.shadow),
      fill: flat("shadow", 0.38 * seen),
    },
    ...rail(stands.rails[back], false),
    {
      kind: "poly",
      closed: true,
      points: seenFrom(stage, stands.floor),
      fill: paint(0.26 * seen),
    },
    ...lines(stands.boards, 1, 0.4),
  ];
  for (const u of lights) {
    const a = Math.max(0, u - 0.07);
    const b = Math.min(1, u + 0.07);
    const side = HALF * 0.55;
    const corner = (at: number, across: number): Point =>
      project(
        stage,
        over.from[0] + over.along[0] * at * over.length - over.along[1] * across,
        over.from[1] + over.along[1] * at * over.length + over.along[0] * across,
        deckHeight(at),
      );
    shapes.push({
      kind: "poly",
      closed: true,
      points: [...corner(a, -side), ...corner(b, -side), ...corner(b, side), ...corner(a, side)],
      fill: flat("live", 0.85 * Math.sin(u * Math.PI) * seen),
    });
  }
  shapes.push(
    line(stands.edges[0], 2.4, 1),
    line(stands.edges[1], 2.4, 1),
    ...riders,
    ...rail(stands.rails[back === 0 ? 1 : 0], true),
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
