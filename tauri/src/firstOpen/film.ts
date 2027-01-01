import { roles } from "../characters/characters.ts";
import {
  between,
  character,
  clamp,
  flat,
  glyph,
  inOut,
  out,
  ramp,
  rect,
  spring,
  text,
  tick,
  type ColorName,
  type Shape,
} from "./shapes.ts";
import {
  blink,
  bridge,
  emptyPlate,
  floor,
  plate,
  project,
  span,
  standing,
  type Stage,
} from "./stage.ts";
import { firstFilm } from "../words/firstOpen.ts";
import { placeName } from "../words/lists.ts";
import { profilePage } from "../words/profile.ts";
import { tabs } from "../words/shared.ts";

export type Side = "mac" | "windows";

const WORDS = {
  mac: {
    name: "Mac",
    here: profilePage.thisMac,
    confirm: "Touch ID",
    kind: "note",
    number: "482915",
  },
  windows: {
    name: "Windows",
    here: profilePage.thisWindows,
    confirm: "Windows Hello",
    kind: "desk",
    number: "730264",
  },
} as const;

const other = (side: Side): Side => (side === "mac" ? "windows" : "mac");

const PANELS = [90, 690] as const;
const STEPS = [firstFilm.found, firstFilm.keys, firstFilm.numbers, firstFilm.tunnel] as const;
const STEP_TIMES = [1.6, 2.9, 7.7, 11.4] as const;

function boxes(
  x: number,
  y: number,
  digits: string,
  typed: number,
  color: ColorName,
  alpha: number,
): Shape[] {
  return [...digits].flatMap((digit, i) => {
    const left = x + i * 50 + (i > 2 ? 16 : 0);
    const next = i === Math.floor(typed) && typed < 6;
    return [
      rect(left, y, 42, 52, 9, "field", alpha, { color: next ? "link" : "panelEdge", width: 2 }),
      ...(i < typed
        ? [text(left + 21, y + 36, 26, color, digit, { weight: 600, mono: true, alpha })]
        : []),
    ];
  });
}

export function pairing(t: number, calm: boolean, here: Side): Shape[] {
  const sides = [here, other(here)] as const;
  const [a, b] = PANELS;
  const shapes: Shape[] = [text(640, 76, 24, "ink", firstFilm.title(), { weight: 700 })];
  PANELS.forEach((x, i) => {
    const side = sides[i] ?? here;
    shapes.push(
      rect(x, 118, 500, 400, 20, "panel", 1, { color: "panelEdge" }),
      text(x + 28, 156, 17, "soft", WORDS[side].name, { anchor: "start", weight: 600 }),
    );
  });
  const asking = 1 - ramp(t, 2.7, 0.3);
  const typing = ramp(t, 2.9, 0.4);
  const confirming = ramp(t, 8, 0.35);
  const done = ramp(t, 11.6, 0.5);
  if (asking > 0) {
    const look = { alpha: asking };
    shapes.push(
      text(a + 250, 290, 21, "ink", firstFilm.add(), { weight: 600, ...look }),
      text(a + 250, 322, 16, "soft", t > 1.6 ? firstFilm.answered() : firstFilm.waiting(), look),
      text(b + 250, 274, 21, "ink", firstFilm.another(), { weight: 600, ...look }),
      text(b + 250, 304, 18, "soft", firstFilm.pairAsk(), look),
      rect(b + 170, 334, 160, 46, 12, "link", asking),
      text(b + 250, 363, 16, "onLink", firstFilm.pair(), { weight: 600, ...look }),
    );
    if (t > 2.1)
      shapes.push(
        rect(b + 170, 334, 160, 46, 12, null, ramp(t, 2.1, 0.2) * asking, {
          color: "ink",
          width: 3,
        }),
      );
  }
  if (typing > 0) {
    const alpha = typing * (1 - confirming);
    PANELS.forEach((x, i) => {
      const side = sides[i] ?? here;
      const typed = Math.floor(ramp(t, i === 0 ? 4 : 5.8, 1.7) * 6.01);
      const small = { anchor: "start", alpha } as const;
      shapes.push(
        text(x + 92, 212, 15, "soft", firstFilm.numberHere(), small),
        ...boxes(x + 92, 226, WORDS[side].number, 6, "link", alpha),
        text(x + 92, 326, 15, "soft", firstFilm.typeTheirs(), small),
        ...boxes(x + 92, 340, WORDS[other(side)].number, typed, "ink", alpha),
        text(x + 92, 430, 14, "faint", firstFilm.onlySeen(), small),
        text(x + 92, 450, 14, "faint", firstFilm.onYours(), small),
      );
    });
  }
  if (confirming > 0) {
    const alpha = confirming * (1 - ramp(t, 11.2, 0.35));
    PANELS.forEach((x, i) => {
      const side = sides[i] ?? here;
      const pressed = ramp(t, i === 0 ? 8.6 : 9.4, 0.45);
      const r = 44 + (calm ? 0 : 4 * Math.sin(pressed * Math.PI));
      shapes.push(
        {
          kind: "arc",
          x: x + 250,
          y: 270,
          r,
          from: 0,
          sweep: 2 * Math.PI * (pressed > 0 ? pressed : 1),
          stroke: flat(pressed > 0 ? "live" : "ring", alpha),
          width: 5,
        },
        ...(pressed > 0.6 ? tick(x + 250, 270, ramp(pressed, 0.6, 0.4), alpha) : []),
        text(x + 250, 356, 20, "ink", WORDS[side].confirm, { weight: 600, alpha }),
        text(x + 250, 386, 16, "soft", pressed >= 1 ? firstFilm.confirmed() : firstFilm.confirm(), {
          alpha,
        }),
      );
    });
  }
  const stage: Stage = { turn: 0, x: 640, y: 330, zoom: 1.15, calm };
  shapes.push(
    ...bridge(
      stage,
      span([-78, 0], [78, 0], 0, 0),
      calm ? ramp(t, 11.2, 0.4) : inOut(ramp(t, 11.2, 1.2)),
      [],
      [],
      "live",
      "liveEnd",
    ),
  );
  if (done > 0)
    PANELS.forEach((x, i) => {
      const side = sides[i] ?? here;
      shapes.push(
        ...tick(x + 250, 250, ramp(t, 11.7, 0.5), done),
        text(x + 250, 356, 22, "ink", firstFilm.linkedTo({ name: placeName(other(side)) }), {
          weight: 700,
          alpha: done,
        }),
        text(x + 250, 386, 16, "soft", firstFilm.sealed(), { alpha: done }),
      );
    });
  STEPS.forEach((step, i) => {
    const x = 205 + i * 250;
    const k = ramp(t, STEP_TIMES[i] ?? 0, 0.35);
    shapes.push(
      ...(k > 0
        ? tick(x, 706, k)
        : [
            {
              kind: "ellipse",
              x,
              y: 706,
              rx: 10,
              ry: 10,
              stroke: flat("ring"),
              width: 2,
            } satisfies Shape,
          ]),
      text(x + 20, 711, 15, k > 0 ? "ink" : "faint", step(), {
        anchor: "start",
        weight: k > 0 ? 600 : 400,
      }),
    );
  });
  return shapes;
}

export function firstAgent(t: number, calm: boolean, here: Side): Shape[] {
  const stage: Stage = { turn: 0, x: 640, y: 410, zoom: 1.12, calm };
  const far = [285, -250] as const;
  const seen = ramp(t, 0.1, 0.5);
  const near = WORDS[here];
  const away = WORDS[other(here)];
  const shapes: Shape[] = [
    text(640, 70, 24, "ink", tabs.ponte(), { weight: 700 }),
    text(640, 99, 15, "soft", firstFilm.around()),
    ...floor(stage, seen),
  ];
  for (const [x, y] of [
    [-285, -250],
    [-285, 250],
    [285, 250],
  ] as const) {
    const alpha = ramp(t, 0.5, 0.5);
    const [u, v] = project(stage, x, y);
    shapes.push(...emptyPlate(stage, x, y, 66, alpha));
    if (alpha > 0) shapes.push(text(u, v + 5, 15, "soft", firstFilm.addOne(), { alpha }));
  }
  const works = ramp(t, 2.7, 0.9);
  const waits = 1 - ramp(t, 2.5, 0.3);
  shapes.push(
    ...plate(
      stage,
      far[0],
      far[1],
      66,
      ramp(t, 0.8, 0.3),
      calm ? 1 : spring(ramp(t, 0.8, 0.8)),
      "live",
    ),
    ...standing(
      stage,
      away.kind,
      { x: far[0], y: far[1], z: 0, size: 1.05 },
      ramp(t, 0.9, 0.3),
      t > 2.7 ? "builder" : null,
      null,
      t,
    ),
    ...plate(stage, 0, 0, 96, seen, 1, "link"),
    ...standing(stage, near.kind, { x: 0, y: 0, z: 0, size: 1.42 }, seen, null, null, t),
    ...bridge(
      stage,
      span([0, 0], far, 96, 66),
      calm ? ramp(t, 0.3, 0.4) : inOut(ramp(t, 0.3, 1.1)),
      t > 1.6 && !calm ? [(t * 0.5) % 1] : [],
      [],
      "live",
      "liveEnd",
    ),
  );
  const [x, y] = project(stage, ...far);
  const base = y + 66 * 0.56 * stage.zoom + 34;
  const low = stage.y + 96 * 0.56 * stage.zoom;
  const named = ramp(t, 1, 0.35);
  const button = ramp(t, 1.2, 0.35);
  shapes.push(
    text(640, low + 36, 17, "ink", near.here(), { weight: 700 }),
    text(640, low + 58, 14, "soft", firstFilm.empty()),
    text(x, base, 17, "ink", away.name, { weight: 700, alpha: named }),
    text(x, base + 22, 14, "soft", firstFilm.linkedEmpty(), { alpha: waits * named }),
    text(x, base + 22, 14, "live", firstFilm.working(), { alpha: works, weight: 600 }),
    rect(x + 88, y - 20, 112, 38, 12, "control", button, { color: "link" }),
    text(x + 144, y + 4.5, 15, "ink", firstFilm.newAgent(), { weight: 600, alpha: button }),
  );
  if (t > 1.9)
    shapes.push(
      rect(x + 88, y - 20, 112, 38, 12, null, between(t, 1.9, 2.7, 0.2), {
        color: "ink",
        width: 3,
      }),
    );
  shapes.push(
    text(640, 740, 17, "soft", firstFilm.same(), {
      alpha: ramp(t, 3.4, 0.5),
    }),
  );
  return shapes;
}

export function welcome(t: number, calm: boolean): Shape[] {
  return [
    ...glyph(640, 235, 250, calm ? 1 : inOut(ramp(t, 0.2, 1.4))),
    ...roles.flatMap((role, i): Shape[] => {
      const start = 1.9 + i * 0.13;
      const k = ramp(t, start, 0.8);
      const x = 640 + (i - 2.5) * 76;
      const up = clamp((t - start) / 0.55);
      const hop = calm ? 0 : Math.abs(Math.sin(up * Math.PI)) * 26 * (1 - up * 0.3);
      return [
        {
          kind: "ellipse",
          x,
          y: 566,
          rx: 20 * clamp(k * 2),
          ry: 5,
          fill: flat("shadow", 0.45),
        },
        ...character(
          role,
          x,
          566 - hop,
          (calm ? 1 : spring(k)) * 0.62,
          ramp(t, start, 0.2),
          blink(calm, t + i * 0.37),
        ),
      ];
    }),
  ];
}

export type WelcomeWords = { title: number; line: number; button: number; rise: number };

export function welcomeWords(t: number, calm: boolean): WelcomeWords {
  const title = ramp(t, 1.1, 0.6);
  return {
    title,
    line: ramp(t, 1.5, 0.6),
    button: ramp(t, 3, 0.5),
    rise: calm ? 0 : 14 * (1 - out(title)),
  };
}

const FADE = 0.35;
const SCENES = [
  { from: 0, to: 13.6, draw: pairing },
  { from: 13.4, to: 19.2, draw: firstAgent },
] as const;

export const WELCOME_AT = 19;

export type Layer = { alpha: number; shapes: Shape[] };

export function film(t: number, calm: boolean, here: Side): Layer[] {
  const layers: Layer[] = SCENES.filter((scene) => t >= scene.from && t < scene.to).map(
    (scene) => ({
      alpha: ramp(t, scene.from, FADE) * (1 - ramp(t, scene.to - FADE, FADE)),
      shapes: scene.draw(t - scene.from, calm, here),
    }),
  );
  if (t >= WELCOME_AT)
    layers.push({ alpha: ramp(t, WELCOME_AT, FADE), shapes: welcome(t - WELCOME_AT, calm) });
  return layers;
}
