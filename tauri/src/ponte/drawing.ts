import type { Layer } from "../firstOpen/film.ts";
import type { Frame } from "../firstOpen/paint.ts";
import type { Machine, Shape } from "../firstOpen/shapes.ts";
import {
  bridge,
  emptyPlate,
  floor,
  plate,
  project,
  span,
  standing,
  type Stage,
} from "../firstOpen/stage.ts";
import type { Spoke } from "./hub.ts";

export const VIEW: Frame = { x: 0, y: 0, width: 1180, height: 340 };
const CENTER = { x: 590, y: 178 } as const;
const HERE = 78;
const THERE = 50;
const AROUND = 230;
const IN_FRONT = 70;
export const PLACES = [
  [-285, -122],
  [285, -122],
  [-285, 122],
  [285, 122],
] as const;

const STEPS = 40;
const CLEAR = THERE + 6;

function tie(stage: Stage, from: readonly [number, number], to: readonly [number, number]): Shape {
  const [x, y] = [to[0] - from[0], to[1] - from[1]];
  const isBeside = y === 0;
  const isAcross = x !== 0 && !isBeside;
  const out = isAcross ? AROUND : isBeside ? (from[1] < 0 ? -AROUND : IN_FRONT) : 0;
  const bend = { x: (from[0] + to[0]) / 2, y: (from[1] + to[1]) / 2 + out };
  const points: number[] = [];
  for (let step = 0; step <= STEPS; step += 1) {
    const u = step / STEPS;
    const at = (a: number, b: number, c: number) =>
      (1 - u) * (1 - u) * a + 2 * u * (1 - u) * b + u * u * c;
    const [here, there] = [at(from[0], bend.x, to[0]), at(from[1], bend.y, to[1])];
    const isClear = [from, to].every(([a, b]) => Math.hypot(here - a, there - b) >= CLEAR);
    if (isClear) points.push(...project(stage, here, there));
  }
  return {
    kind: "poly",
    points,
    closed: false,
    stroke: { kind: "flat", color: "link", alpha: 0.9 },
    width: 2.5,
    dash: [1, 7],
  };
}

const ties = (stage: Stage, seen: readonly Spoke[]): Shape[] =>
  seen.flatMap((spoke, from) =>
    seen.flatMap((other, to) => {
      const [a, b] = [PLACES[from], PLACES[to]];
      return from < to && a && b && spoke.tiedTo?.includes(other.key) ? [tie(stage, a, b)] : [];
    }),
  );

export function hubLayers(
  here: Machine,
  seen: readonly Spoke[],
  places: number,
  chosen: string,
  clock: number,
  calm: boolean,
): Layer[] {
  const stage: Stage = { turn: 0, ...CENTER, zoom: 1, calm };
  const shapes: Shape[] = [...floor(stage, 1), ...ties(stage, seen)];
  const faded: Shape[] = [];
  PLACES.slice(0, places).forEach(([x, y], at) => {
    const spoke = seen[at];
    if (!spoke) {
      shapes.push(...emptyPlate(stage, x, y, THERE, 1));
      return;
    }
    const edge = spoke.key === chosen ? "ink" : spoke.isLinked ? "live" : "ring";
    const into = spoke.isLinked ? shapes : faded;
    into.push(
      ...plate(stage, x, y, THERE, 1, 1, edge),
      ...standing(stage, spoke.drawn, { x, y, z: 0, size: 0.82 }, 1, null, null, clock),
    );
  });
  const middle: Shape[] = [
    ...plate(stage, 0, 0, HERE, 1, 1, "link"),
    ...standing(stage, here, { x: 0, y: 0, z: 0, size: 1.15 }, 1, null, null, clock),
  ];
  const bridges = (isLit: boolean) =>
    PLACES.slice(0, places).flatMap((place, at) => {
      const spoke = seen[at];
      if (!spoke || spoke.opens === "join" || spoke.isLinked !== isLit) return [];
      const color = isLit ? "live" : "ring";
      return bridge(stage, span([0, 0], place, HERE, THERE), 1, [], [], color, color);
    });
  return [
    { alpha: 1, shapes },
    { alpha: 0.5, shapes: [...faded, ...bridges(false)] },
    { alpha: 1, shapes: [...middle, ...bridges(true)] },
  ];
}
