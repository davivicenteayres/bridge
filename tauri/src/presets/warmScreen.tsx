import { startTransition, useLayoutEffect, type ReactNode } from "react";
import { createRoot } from "react-dom/client";
import { draftKeeper } from "./drafts.ts";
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

export type WarmSpan = { fromMs: number; commitMs: number; toMs: number };

export const browserTimers: WarmTimers = {
  idle: (run) => {
    window.requestIdleCallback(() => run(), { timeout: 2000 });
  },
  frame: (run) => {
    window.requestAnimationFrame(() => run());
  },
  now: () => performance.now(),
};

export type Mount = (presets: PresetsState, onMac: boolean, committed: () => void) => () => void;

function Committed({ children, onCommit }: { children: ReactNode; onCommit: () => void }) {
  useLayoutEffect(() => {
    onCommit();
  }, [onCommit]);
  return <>{children}</>;
}

export function hiddenRender(screen: ReactNode, committed: () => void): () => void {
  const box = document.createElement("div");
  box.className = "warm-screen";
  box.inert = true;
  box.setAttribute("aria-hidden", "true");
  document.body.append(box);
  const root = createRoot(box);
  startTransition(() => {
    root.render(<Committed onCommit={committed}>{screen}</Committed>);
  });
  return () => {
    root.unmount();
    box.remove();
  };
}

export const hiddenMount: Mount = (presets, onMac, committed) =>
  hiddenRender(
    <PresetsScreen
      presets={presets}
      actions={restingActions}
      onMac={onMac}
      channels={true}
      keeper={draftKeeper()}
    />,
    committed,
  );

export function warmOnce(
  mount: (committed: () => void) => () => void,
  timers: WarmTimers,
): Promise<WarmSpan> {
  return new Promise((done) => {
    timers.idle(() => {
      const fromMs = Math.round(timers.now());
      const mounted = { unmount: (): void => undefined, committed: false };
      mounted.unmount = mount(() => {
        if (mounted.committed) return;
        mounted.committed = true;
        const commitMs = Math.round(timers.now());
        timers.frame(() =>
          timers.frame(() => {
            mounted.unmount();
            done({ fromMs, commitMs, toMs: Math.round(timers.now()) });
          }),
        );
      });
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
  return warmOnce((committed) => mount(presets, onMac, committed), timers);
}
