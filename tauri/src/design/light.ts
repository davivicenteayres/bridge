import { motionIsReduced, type Media } from "./motion.ts";

export const PRESSABLE = [
  ".capsule",
  ".tab",
  ".refresh",
  ".segmented button",
  ".preset-card",
  ".preset-new",
  ".theme-choice",
  '[role="menuitem"]',
] as const;

export type Box = { left: number; top: number; width: number; height: number };

export type Spot = { left: number; top: number; size: number };

export function spotAt(box: Box, x: number, y: number): Spot {
  const across = x - box.left;
  const down = y - box.top;
  const reach = Math.hypot(Math.max(across, box.width - across), Math.max(down, box.height - down));
  return { left: across - reach, top: down - reach, size: reach * 2 };
}

export type Press = { button: number; isPrimary: boolean };

export function lights(press: Press, disabled: boolean, reduced: boolean): boolean {
  return press.button === 0 && press.isPrimary && !disabled && !reduced;
}

export function lightFrom(event: PointerEvent, root: HTMLElement, media: Media): void {
  const pressed =
    event.target instanceof Element ? event.target.closest(PRESSABLE.join(", ")) : null;
  if (!(pressed instanceof HTMLButtonElement)) return;
  if (!lights(event, pressed.disabled, motionIsReduced(root, media))) return;
  const spot = spotAt(pressed.getBoundingClientRect(), event.clientX, event.clientY);
  const layer = document.createElement("i");
  layer.className = "light";
  layer.setAttribute("aria-hidden", "true");
  const glow = document.createElement("span");
  glow.style.left = `${spot.left}px`;
  glow.style.top = `${spot.top}px`;
  glow.style.width = `${spot.size}px`;
  glow.style.height = `${spot.size}px`;
  const gone = () => layer.remove();
  glow.addEventListener("animationend", gone);
  glow.addEventListener("animationcancel", gone);
  layer.append(glow);
  pressed.append(layer);
}

type Lit = { remove: () => void };

export function putOutUnder<Light extends Lit>(
  layer: { contains: (light: Light) => boolean },
  lit: Iterable<Light>,
): void {
  for (const light of lit) if (!layer.contains(light)) light.remove();
}

export function startLight(page: Document): void {
  page.addEventListener(
    "pointerdown",
    (event) => lightFrom(event, page.documentElement, (query) => window.matchMedia(query)),
    { passive: true },
  );
}
