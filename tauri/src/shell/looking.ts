export type Page = {
  hidden: () => boolean;
  onChange: (then: () => void) => () => void;
};

export const documentPage: Page = {
  hidden: () => document.visibilityState === "hidden",
  onChange: (then) => {
    document.addEventListener("visibilitychange", then);
    return () => document.removeEventListener("visibilitychange", then);
  },
};

export type Timers = {
  soon: (then: () => void) => () => void;
  every: (ms: number, then: () => void) => () => void;
};

export const windowTimers: Timers = {
  soon: (then) => {
    const id = window.setTimeout(then, 0);
    return () => window.clearTimeout(id);
  },
  every: (ms, then) => {
    const id = window.setInterval(then, ms);
    return () => window.clearInterval(id);
  },
};

export function lookWhileShown(
  look: () => void,
  page: Page,
  every: number,
  timers: Timers = windowTimers,
): () => void {
  let stopLooking: (() => void) | null = null;
  function show() {
    if (stopLooking !== null) return;
    const stopSoon = timers.soon(look);
    const stopEvery = timers.every(every, look);
    stopLooking = () => {
      stopSoon();
      stopEvery();
    };
  }
  function hide() {
    stopLooking?.();
    stopLooking = null;
  }
  function follow() {
    if (page.hidden()) hide();
    else show();
  }
  follow();
  const stopFollowing = page.onChange(follow);
  return () => {
    stopFollowing();
    hide();
  };
}

export function atMost(times: number, look: () => void): () => void {
  let left = times;
  return () => {
    if (left === 0) return;
    left -= 1;
    look();
  };
}
