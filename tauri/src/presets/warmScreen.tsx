import type { ReactNode } from "react";
import { flushSync } from "react-dom";
import { createRoot } from "react-dom/client";
import { PresetsScreen } from "./PresetsScreen.tsx";
import type { PresetActions, PresetsState } from "./presets.ts";

const nothing = (): Promise<string | null> => Promise.resolve(null);
const refused = (): Promise<string> => Promise.resolve("aquecimento");

export const restingActions: PresetActions = {
  save: nothing,
  create: refused,
  duplicate: refused,
  reset: nothing,
  remove: nothing,
};

export type WarmTimers = {
  idle: (run: () => void) => void;
  frame: (run: () => void) => void;
  now: () => number;
};

export type WarmSpan = { fromMs: number; toMs: number };

export const browserTimers: WarmTimers = {
  idle: (run) => {
    window.requestIdleCallback(() => run(), { timeout: 2000 });
  },
  frame: (run) => {
    window.requestAnimationFrame(() => run());
  },
  now: () => performance.now(),
};

export type Mount = (presets: PresetsState, onMac: boolean) => () => void;

export function hiddenRender(screen: ReactNode): () => void {
  const box = document.createElement("div");
  box.className = "warm-screen";
  box.inert = true;
  box.setAttribute("aria-hidden", "true");
  document.body.append(box);
  const root = createRoot(box);
  flushSync(() => {
    root.render(screen);
  });
  return () => {
    root.unmount();
    box.remove();
  };
}

export const hiddenMount: Mount = (presets, onMac) =>
  hiddenRender(<PresetsScreen presets={presets} actions={restingActions} onMac={onMac} />);

export function warmOnce(mount: () => () => void, timers: WarmTimers): Promise<WarmSpan> {
  return new Promise((done) => {
    timers.idle(() => {
      const fromMs = Math.round(timers.now());
      const unmount = mount();
      timers.frame(() =>
        timers.frame(() => {
          unmount();
          done({ fromMs, toMs: Math.round(timers.now()) });
        }),
      );
    });
  });
}

export function warmPresetsScreen(
  presets: PresetsState,
  onMac: boolean,
  timers: WarmTimers = browserTimers,
  mount: Mount = hiddenMount,
): Promise<WarmSpan | null> {
  if (presets.state !== "seen") return Promise.resolve(null);
  return warmOnce(() => mount(presets, onMac), timers);
}
