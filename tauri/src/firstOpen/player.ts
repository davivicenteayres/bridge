export type Screen = {
  now: () => number;
  request: (step: (stamp: number) => void) => number;
  cancel: (id: number) => void;
  inFront: () => boolean;
  watch: (changed: () => void) => () => void;
};

export const pageScreen: Screen = {
  now: () => performance.now(),
  request: (step) => requestAnimationFrame(step),
  cancel: (id) => cancelAnimationFrame(id),
  inFront: () => !document.hidden && document.hasFocus(),
  watch: (changed) => {
    document.addEventListener("visibilitychange", changed);
    window.addEventListener("focus", changed);
    window.addEventListener("blur", changed);
    return () => {
      document.removeEventListener("visibilitychange", changed);
      window.removeEventListener("focus", changed);
      window.removeEventListener("blur", changed);
    };
  },
};

export const FRAMES_PER_SECOND = 30;

export type Playing = {
  draw: (seconds: number) => void;
  still: number;
  until?: number;
  framesPerSecond?: number;
};

export function play(
  screen: Screen,
  { draw, still, until = Infinity, framesPerSecond = FRAMES_PER_SECOND }: Playing,
): () => void {
  const gap = 1000 / framesPerSecond - 4;
  let elapsed = 0;
  let last: number | null = null;
  let waiting: number | null = null;
  const step = (stamp: number) => {
    waiting = null;
    const since = last === null ? 0 : stamp - last;
    if (last === null || since >= gap) {
      elapsed = Math.min(until, elapsed + Math.max(0, since) / 1000);
      last = stamp;
      draw(elapsed);
    }
    if (elapsed < until) waiting = screen.request(step);
  };
  const follow = () => {
    if (screen.inFront()) {
      if (waiting === null && elapsed < until) {
        last = null;
        waiting = screen.request(step);
      }
      return;
    }
    if (waiting !== null) screen.cancel(waiting);
    waiting = null;
    if (elapsed === 0) draw(still);
  };
  const stop = screen.watch(follow);
  follow();
  return () => {
    stop();
    if (waiting !== null) screen.cancel(waiting);
  };
}
