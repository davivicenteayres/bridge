import type { Role } from "../characters/characters.ts";
import { character, inOut, ramp, rect, spring, text, type Machine, type Shape } from "./shapes.ts";
import {
  bridge,
  floor,
  label,
  onBridge,
  plate,
  project,
  span,
  standing,
  wrapped,
  type Stage,
  type Standing,
} from "./stage.ts";
import { firstHub } from "../words/firstOpen.ts";

type Spoke = {
  kind: Machine;
  x: number;
  y: number;
  name: () => string;
  agent: Role;
  start: number;
};

const DESK: Spoke = {
  kind: "desk",
  x: 262,
  y: -318,
  name: firstHub.desktop,
  agent: "builder",
  start: 1.3,
};

const SPOKES: readonly Spoke[] = [
  DESK,
  { kind: "cloud", x: 345, y: 0, name: firstHub.cloud, agent: "reviewer", start: 2.1 },
  { kind: "server", x: 262, y: 318, name: firstHub.server, agent: "bug-hunter", start: 2.9 },
  { kind: "desk", x: -262, y: 318, name: firstHub.otherDesktop, agent: "builder", start: 3.7 },
  { kind: "cloud", x: -345, y: 0, name: firstHub.cloudVm, agent: "releaser", start: 4.5 },
  { kind: "note", x: -262, y: -318, name: firstHub.otherLaptop, agent: "explorer", start: 5.3 },
];

const TRAVELER = 3;
const BACK_TO_FRONT: readonly (number | "centre")[] = [0, 5, 1, 4, "centre", 2, 3];
const CENTRE = 96;
const SPOKE = 62;
const CROSSING = 7.8;
const SWAP = 12.6;
const SWAP_BACK = 17.6;

const SPANS = SPOKES.map(({ x, y }) => span([0, 0], [x, y], CENTRE, SPOKE));

export const LOOP = { from: SWAP, to: 21.5 } as const;

export function hubTime(elapsed: number): number {
  return elapsed < LOOP.to ? elapsed : LOOP.from + ((elapsed - LOOP.from) % (LOOP.to - LOOP.from));
}

export function hub(t: number, clock: number, calm: boolean): Shape[] {
  const stage: Stage = {
    turn: calm ? 0 : 0.05 * Math.sin(clock * 0.42),
    x: 420,
    y: 412,
    zoom: 0.96,
    calm,
  };
  const swap = ramp(t, SWAP, 1.9) - ramp(t, SWAP_BACK, 1.9);
  const eased = inOut(swap);
  const swapped = swap >= 0.5;
  const still = swap === 0 || swap === 1;
  const grown = (start: number) => (calm ? 1 : spring(ramp(t, start, 0.8)));
  const jump = (start: number) => (calm ? 1 : 0.55 + 0.45 * spring(ramp(t, start, 0.9)));
  const shown = (spoke: Spoke) => ramp(t, spoke.start + 0.75, 0.35);

  let note: Standing = { x: 0, y: 0, z: 0, size: 1.42 };
  let desk: Standing = { x: DESK.x, y: DESK.y, z: 0, size: 1 };
  if (swap > 0 && !calm) {
    const far = Math.hypot(DESK.x, DESK.y);
    const wave = Math.sin(eased * Math.PI);
    const nx = (-DESK.y / far) * wave * 105;
    const ny = (DESK.x / far) * wave * 105;
    const back = 1 - eased;
    note = {
      x: DESK.x * eased + nx,
      y: DESK.y * eased + ny,
      z: wave * 58,
      size: 1.42 - 0.42 * eased,
    };
    desk = {
      x: DESK.x * back - nx,
      y: DESK.y * back - ny,
      z: wave * 58 + 18 * wave,
      size: 1 + 0.42 * eased,
    };
  }
  if (calm && swapped) {
    note = { x: DESK.x, y: DESK.y, z: 0, size: 1 };
    desk = { x: 0, y: 0, z: 0, size: 1.42 };
  }

  const fade = calm && swap > 0 && swap < 1 ? Math.abs(1 - swap * 2) : 1;
  const crossed = ramp(t, CROSSING, 2.6);
  const left = t > CROSSING;
  const arrived = calm ? t > CROSSING + 0.8 : crossed >= 1;
  const drawNote = () =>
    standing(
      stage,
      "note",
      { ...note, size: note.size * jump(0.2) },
      ramp(t, 0.2, 0.4) * fade,
      "lead",
      arrived ? "builder" : null,
      clock,
    );
  const drawDesk = () =>
    standing(
      stage,
      "desk",
      { ...desk, size: desk.size * jump(DESK.start + 0.75) },
      shown(DESK) * fade,
      "builder",
      null,
      clock,
    );

  const traveler = (over: ReturnType<typeof span>, spoke: Spoke): Shape[] => {
    const u = inOut(crossed);
    let x: number;
    let y: number;
    if (u < 0.12) {
      const home = project(stage, spoke.x, spoke.y);
      const edge = onBridge(stage, over, 1);
      x = home[0] + ((edge[0] - home[0]) * u) / 0.12;
      y = home[1] - 20 + ((edge[1] - home[1] + 20) * u) / 0.12;
    } else if (u < 0.86) {
      [x, y] = onBridge(stage, over, 1 - (u - 0.12) / 0.74);
    } else {
      const edge = onBridge(stage, over, 0);
      const middle = project(stage, 0, 0);
      const m = (u - 0.86) / 0.14;
      x = edge[0] + (middle[0] + 38 - edge[0]) * m;
      y = edge[1] + (middle[1] - 96 - edge[1]) * m - Math.sin(m * Math.PI) * 34;
    }
    const step = Math.abs(Math.sin(crossed * Math.PI * 9)) * 6;
    return character("builder", x, y + 4 - step, 0.46 * stage.zoom, 1, 1);
  };

  const shapes: Shape[] = floor(stage, ramp(t, 0.1, 0.8));
  for (const place of BACK_TO_FRONT) {
    if (place === "centre") {
      shapes.push(...plate(stage, 0, 0, CENTRE, ramp(t, 0, 0.5), grown(0), "link"));
      if (still) shapes.push(...(swapped ? drawDesk() : drawNote()));
      continue;
    }
    const spoke = SPOKES[place];
    const over = SPANS[place];
    if (!spoke || !over) continue;
    const built = calm ? ramp(t, spoke.start, 0.5) : inOut(ramp(t, spoke.start, 1.05));
    const lights =
      !calm && still && t > spoke.start + 1.5 ? [(clock * 0.5 + place * 0.19) % 1] : [];
    const gone = place === TRAVELER && left;
    const riders = gone && !arrived && !calm ? traveler(over, spoke) : [];
    const home = [
      ...plate(
        stage,
        spoke.x,
        spoke.y,
        SPOKE,
        ramp(t, spoke.start + 0.7, 0.3),
        grown(spoke.start + 0.7),
        "plateEdge",
      ),
      ...(place === 0
        ? still
          ? swapped
            ? drawNote()
            : drawDesk()
          : []
        : standing(
            stage,
            spoke.kind,
            { x: spoke.x, y: spoke.y, z: 0, size: jump(spoke.start + 0.75) },
            shown(spoke),
            gone ? null : spoke.agent,
            null,
            clock,
          )),
    ];
    const way = bridge(stage, over, built, lights, riders, "plateEdge", "bridgeEnd");
    shapes.push(...(spoke.y < 0 ? [...home, ...way] : [...way, ...home]));
  }
  if (!still)
    shapes.push(
      ...(desk.y < note.y ? [...drawDesk(), ...drawNote()] : [...drawNote(), ...drawDesk()]),
    );

  const turnover = Math.abs(1 - swap * 2);
  const noteDone = wrapped(clock / 23 + 0.06);
  const deskDone = wrapped((clock - 1) / 22 + 0.05);
  for (const [index, spoke] of SPOKES.entries()) {
    const seen = shown(spoke);
    shapes.push(
      ...(index === 0
        ? label(
            stage,
            spoke.x,
            spoke.y,
            SPOKE,
            swapped ? firstHub.laptop() : spoke.name(),
            swapped ? noteDone : deskDone,
            seen * turnover,
          )
        : label(
            stage,
            spoke.x,
            spoke.y,
            SPOKE,
            spoke.name(),
            wrapped(((clock - spoke.start) / (20 + index)) * 1.02 + 0.08),
            seen,
          )),
    );
  }
  const here = ramp(t, 0.5, 0.4) * turnover;
  shapes.push(
    ...label(
      stage,
      0,
      0,
      CENTRE,
      swapped ? firstHub.desktop() : firstHub.laptop(),
      swapped ? deskDone : noteDone,
      here,
    ),
  );
  if (here > 0) {
    const [u, v] = project(stage, 0, 0);
    const top = v + (CENTRE * 0.56 + 30) * stage.zoom + 18;
    shapes.push(
      rect(u - 62, top, 124, 24, 12, "live", here),
      text(u, top + 16.5, 13, "onLive", firstHub.youAreHere(), { weight: 700, alpha: here }),
    );
  }
  return shapes;
}
