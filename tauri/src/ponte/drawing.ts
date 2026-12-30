import type { Layer } from "../firstOpen/film.ts";
import type { Frame } from "../firstOpen/paint.ts";
import type { Machine, Shape } from "../firstOpen/shapes.ts";
import {
  bridge,
  emptyPlate,
  floor,
  plate,
  span,
  standing,
  type Stage,
} from "../firstOpen/stage.ts";
import type { Spoke } from "./hub.ts";

export const VIEW: Frame = { x: 0, y: 0, width: 1180, height: 340 };
const CENTER = { x: 590, y: 178 } as const;
const HERE = 78;
const THERE = 50;
export const PLACES = [
  [-285, -122],
  [285, -122],
  [-285, 122],
  [285, 122],
] as const;

export function hubLayers(
  here: Machine,
  seen: readonly Spoke[],
  places: number,
  chosen: string,
  clock: number,
  calm: boolean,
): Layer[] {
  const stage: Stage = { turn: 0, ...CENTER, zoom: 1, calm };
  const shapes: Shape[] = [...floor(stage, 1)];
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
