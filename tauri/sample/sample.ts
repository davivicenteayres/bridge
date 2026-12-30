import { startLight } from "../src/design/light.ts";
import { curveOf, springs, type Spring } from "../src/design/spring.ts";
import { stops, turnTo, type Trip } from "./slide.ts";

const root = document.documentElement;
startLight(document);

type Feel = "menos" | "proposto" | "mais";

const presses: Record<Feel, Spring> = {
  menos: { speed: 25, damping: 0.8, ms: 350 },
  proposto: springs.press,
  mais: { speed: 25, damping: 0.45, ms: 480 },
};
const marks: Record<Feel, Spring> = {
  menos: { speed: 22, damping: 1, ms: 350 },
  proposto: springs.mark,
  mais: { speed: 22, damping: 0.65, ms: 400 },
};
const lights: Record<Feel, string> = { menos: "0.5", proposto: "1", mais: "1.8" };

let mark: Spring = marks.proposto;

function reduced(): boolean {
  return (
    root.dataset["motion"] === "reduzido" ||
    window.matchMedia("(prefers-reduced-motion: reduce)").matches
  );
}

function slide(strip: HTMLElement): void {
  const pieces = [...strip.querySelectorAll<HTMLElement>(".sample-mark > i")];
  const buttons = [...strip.querySelectorAll<HTMLButtonElement>("button")];
  let started = 0;
  let left: Trip = { spring: mark, from: 0, to: 0, velocity: 0 };
  let right: Trip = left;

  const place = (lefts: number[], rights: number[], ms: number) => {
    const cap = strip.querySelector("button")?.offsetHeight ?? 0;
    const [head, middle, tail] = pieces;
    if (!head || !middle || !tail) return;
    const frames: [HTMLElement, string[]][] = [
      [head, lefts.map((x) => `translateX(${x}px)`)],
      [
        middle,
        lefts.map((x, index) => {
          const end = rights[index] ?? x;
          return `translateX(${x + cap / 2}px) scaleX(${Math.max(0, end - x - cap)})`;
        }),
      ],
      [tail, rights.map((x) => `translateX(${x - cap}px)`)],
    ];
    for (const [piece, transform] of frames) {
      piece.style.setProperty("--cap", `${cap}px`);
      for (const old of piece.getAnimations()) old.cancel();
      piece.style.transform = transform.at(-1) ?? "";
      if (ms > 0) piece.animate({ transform }, { duration: ms, easing: "linear" });
    }
  };

  const go = (button: HTMLButtonElement, still: boolean) => {
    const seconds = (performance.now() - started) / 1000;
    const edges: [number, number] = [button.offsetLeft, button.offsetLeft + button.offsetWidth];
    left = { ...turnTo(left, seconds, edges[0]), spring: mark };
    right = { ...turnTo(right, seconds, edges[1]), spring: mark };
    started = performance.now();
    for (const each of buttons) each.setAttribute("aria-pressed", String(each === button));
    if (still || reduced()) {
      left = { spring: mark, from: edges[0], to: edges[0], velocity: 0 };
      right = { spring: mark, from: edges[1], to: edges[1], velocity: 0 };
      place([edges[0]], [edges[1]], 0);
    } else {
      place(stops(left), stops(right), mark.ms);
    }
  };

  for (const each of buttons) each.addEventListener("click", () => go(each, false));
  const again = () => {
    const on = buttons.find((each) => each.getAttribute("aria-pressed") === "true");
    if (on) go(on, true);
  };
  window.addEventListener("resize", again);
  void document.fonts.ready.then(again);
}

for (const strip of document.querySelectorAll<HTMLElement>("[data-slide]")) slide(strip);

function choices(name: string, pick: (value: string) => void): void {
  const buttons = [
    ...document.querySelectorAll<HTMLButtonElement>(`[data-choice="${name}"] button`),
  ];
  for (const button of buttons) {
    button.addEventListener("click", () => {
      for (const each of buttons) each.setAttribute("aria-pressed", String(each === button));
      pick(button.value);
    });
  }
}

const feel = (value: string): Feel => (value === "menos" || value === "mais" ? value : "proposto");

choices("quique", (value) => {
  const press = presses[feel(value)];
  mark = marks[feel(value)];
  root.style.setProperty("--spring-press", `linear(${curveOf(press).join(", ")})`);
  root.style.setProperty("--spring-press-time", `${press.ms / 1000}s`);
});
choices("luz", (value) => root.style.setProperty("--sample-light", lights[feel(value)]));
const asked = document.querySelector<HTMLButtonElement>(
  '[data-choice="modo"] [aria-pressed="true"]',
);
if (asked) root.style.setProperty("color-scheme", asked.value);
choices("modo", (value) => root.style.setProperty("color-scheme", value));
choices("movimento", (value) => {
  root.dataset["motion"] = value;
});
