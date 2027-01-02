import { motionIsReduced } from "./motion.ts";
import { alongTrip, stops, turnTo, type Trip } from "./slide.ts";
import { springs } from "./spring.ts";

type Moving = { trip: Trip; runs: Animation[] };

const RISE = 14;
const SMALL = 0.96;
const shut: Trip = { spring: springs.mark, from: 0, to: 0, velocity: 0 };
const open: Trip = { spring: springs.mark, from: 1, to: 1, velocity: 0 };

const entering = new WeakMap<HTMLElement, Moving>();
let leaving: (Moving & { ghost: HTMLElement }) | null = null;

const seen = (at: number) => Math.min(1, Math.max(0, at));

export function sheetFrames(trip: Trip): { card: Keyframe[]; backdrop: Keyframe[] } {
  const all = stops(trip);
  return {
    card: all.map((at) => ({
      opacity: seen(at),
      transform: `translateY(${((1 - at) * RISE).toFixed(2)}px) scale(${(SMALL + (1 - SMALL) * at).toFixed(4)})`,
    })),
    backdrop: all.map((at) => ({ opacity: seen(at) })),
  };
}

const isReduced = () =>
  motionIsReduced(document.documentElement, (query) => window.matchMedia(query));

const cards = (sheet: HTMLElement) =>
  [...sheet.children].filter((child) => !child.classList.contains("window-buttons"));

function turned({ trip, runs }: Moving, to: number): Trip {
  return turnTo(trip, Number(runs[0]?.currentTime ?? trip.spring.ms) / 1000, to);
}

function play(sheet: HTMLElement, trip: Trip): Animation[] {
  const frames = sheetFrames(trip);
  const timing: KeyframeAnimationOptions = {
    duration: trip.spring.ms,
    easing: "linear",
    fill: trip.to === 0 ? "forwards" : "none",
  };
  return [
    sheet.animate(frames.backdrop, { ...timing, pseudoElement: "::backdrop" }),
    ...cards(sheet).map((card) => card.animate(frames.card, timing)),
  ];
}

function dropGhost(): void {
  const was = leaving;
  leaving = null;
  was?.ghost.remove();
}

export function enterSheet(sheet: HTMLElement): void {
  const from = leaving ? turned(leaving, 1) : turnTo(shut, 0, 1);
  dropGhost();
  if (isReduced()) return;
  const moving = { trip: from, runs: play(sheet, from) };
  entering.set(sheet, moving);
  moving.runs[0]?.addEventListener("finish", () => entering.delete(sheet));
}

const FIELDS = "input, textarea, select";

function ghostOf(sheet: HTMLElement): HTMLElement {
  const ghost = document.createElement("div");
  const { left, top, width, height } = sheet.getBoundingClientRect();
  ghost.className = sheet.className;
  ghost.popover = "manual";
  ghost.inert = true;
  ghost.setAttribute("aria-hidden", "true");
  ghost.style.cssText = `inset:auto;margin:0;left:${left}px;top:${top}px;width:${width}px;height:${height}px;max-height:none;pointer-events:none`;
  ghost.append(...cards(sheet).map((card) => card.cloneNode(true)));
  const fields = sheet.querySelectorAll<HTMLInputElement>(FIELDS);
  ghost.querySelectorAll<HTMLInputElement>(FIELDS).forEach((copy, index) => {
    const field = fields[index];
    copy.removeAttribute("name");
    copy.removeAttribute("autofocus");
    if (!field) return;
    copy.value = field.value;
    if (field.checked !== undefined) copy.checked = field.checked;
  });
  return ghost;
}

export function leaveSheet(sheet: HTMLDialogElement): void {
  const was = entering.get(sheet);
  entering.delete(sheet);
  if (!sheet.open || isReduced()) return;
  const trip = was ? turned(was, 0) : turnTo(open, 0, 0);
  if (alongTrip(trip, 0).position <= 0) return;
  dropGhost();
  const ghost = ghostOf(sheet);
  document.body.append(ghost);
  ghost.showPopover();
  const moving = { ghost, trip, runs: play(ghost, trip) };
  leaving = moving;
  for (const end of ["finish", "cancel"])
    moving.runs[0]?.addEventListener(end, () => {
      if (leaving === moving) dropGhost();
    });
}
