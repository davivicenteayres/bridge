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
};

export const browserTimers: WarmTimers = {
  idle: (run) => {
    window.requestIdleCallback(() => run(), { timeout: 2000 });
  },
  frame: (run) => {
    window.requestAnimationFrame(() => run());
  },
};

export type Mount = (presets: PresetsState, onMac: boolean) => () => void;

export const hiddenMount: Mount = (presets, onMac) => {
  const box = document.createElement("div");
  box.className = "warm-screen";
  box.inert = true;
  box.setAttribute("aria-hidden", "true");
  document.body.append(box);
  const root = createRoot(box);
  flushSync(() => {
    root.render(<PresetsScreen presets={presets} actions={restingActions} onMac={onMac} />);
  });
  return () => {
    root.unmount();
    box.remove();
  };
};

export function warmPresetsScreen(
  presets: PresetsState,
  onMac: boolean,
  timers: WarmTimers = browserTimers,
  mount: Mount = hiddenMount,
): Promise<boolean> {
  return new Promise((done) => {
    if (presets.state !== "seen") {
      done(false);
      return;
    }
    timers.idle(() => {
      const unmount = mount(presets, onMac);
      timers.frame(() =>
        timers.frame(() => {
          unmount();
          done(true);
        }),
      );
    });
  });
}
