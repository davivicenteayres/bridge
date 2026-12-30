import { motionIsReduced } from "./motion.ts";
import { springAt, springs, type Moment, type Spring } from "./spring.ts";

export type Trip = { spring: Spring; from: number; to: number; velocity: number };

export function alongTrip(trip: Trip, seconds: number): Moment {
  const way = trip.to - trip.from;
  if (way === 0 || seconds * 1000 >= trip.spring.ms) return { position: trip.to, velocity: 0 };
  const moment = springAt(trip.spring, seconds, trip.velocity / way);
  return { position: trip.from + way * moment.position, velocity: way * moment.velocity };
}

export function turnTo(trip: Trip, seconds: number, to: number): Trip {
  const now = alongTrip(trip, seconds);
  return { spring: trip.spring, from: now.position, to, velocity: now.velocity };
}

const FRAMES = 30;

export function stops(trip: Trip): number[] {
  return Array.from(
    { length: FRAMES + 1 },
    (_, index) => alongTrip(trip, (index / FRAMES) * (trip.spring.ms / 1000)).position,
  );
}

const OVERLAP = 0.5;

export function markPieces(lefts: number[], rights: number[], cap: number): string[][] {
  return [
    lefts.map((left) => `translateX(${left}px)`),
    lefts.map((left, index) => {
      const wide = Math.max(0, (rights[index] ?? left) - left - 2 * (cap - OVERLAP));
      return `translateX(${left + cap - OVERLAP}px) scaleX(${wide})`;
    }),
    rights.map((right) => `translateX(${right - cap}px)`),
  ];
}

type Sliding = { left: Trip; right: Trip; mark: HTMLElement; runs: Animation[] };

const slidingNow = new WeakMap<HTMLElement, Sliding>();

function rest(strip: HTMLElement): void {
  const was = slidingNow.get(strip);
  if (!was) return;
  slidingNow.delete(strip);
  for (const run of was.runs) run.cancel();
  was.mark.remove();
  delete strip.dataset["sliding"];
}

function newMark(): HTMLElement {
  const mark = document.createElement("i");
  mark.className = "mark";
  mark.setAttribute("aria-hidden", "true");
  for (let piece = 0; piece < 3; piece++) mark.append(document.createElement("i"));
  return mark;
}

export function slideMark(
  strip: HTMLElement,
  from: HTMLElement,
  to: HTMLElement,
  spring: Spring = springs.mark,
): void {
  if (motionIsReduced(document.documentElement, (query) => window.matchMedia(query))) {
    rest(strip);
    return;
  }
  const was = slidingNow.get(strip);
  const seconds = Number(was?.runs[0]?.currentTime ?? 0) / 1000;
  const still = (edge: number): Trip => ({ spring, from: edge, to: edge, velocity: 0 });
  const turned = (trip: Trip, edge: number): Trip => ({ ...turnTo(trip, seconds, edge), spring });
  const fromLeft = from.offsetLeft;
  const toLeft = to.offsetLeft;
  const left = turned(was?.left ?? still(fromLeft), toLeft);
  const right = turned(was?.right ?? still(fromLeft + from.offsetWidth), toLeft + to.offsetWidth);
  const top = to.offsetTop;
  const height = to.offsetHeight;
  const corner = Number.parseFloat(getComputedStyle(to).borderTopLeftRadius) || 0;
  const cap = Math.max(1, Math.min(corner, height / 2));
  const mark = was?.mark ?? newMark();
  mark.style.top = `${top}px`;
  mark.style.height = `${height}px`;
  mark.style.setProperty("--cap", `${cap}px`);
  for (const run of was?.runs ?? []) run.cancel();
  if (!was) strip.append(mark);
  strip.dataset["sliding"] = "";
  const paths = markPieces(stops(left), stops(right), cap);
  const runs = [...mark.children].map((piece, index) =>
    piece.animate(
      { transform: paths[index] ?? [] },
      { duration: spring.ms, easing: "linear", fill: "forwards" },
    ),
  );
  slidingNow.set(strip, { left, right, mark, runs });
  runs[0]?.addEventListener("finish", () => rest(strip));
}
