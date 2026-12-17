import { createContext, use } from "react";

export type Look = () => Promise<unknown>;

export type Refresh = {
  join: (look: Look) => () => void;
  now: () => Promise<void>;
  looking: () => boolean;
  subscribe: (then: () => void) => () => void;
};

export function refresher(): Refresh {
  const looks = new Set<Look>();
  const watchers = new Set<() => void>();
  let round: Promise<void> | null = null;

  function tell() {
    for (const then of watchers) then();
  }

  return {
    join: (look) => {
      looks.add(look);
      return () => {
        looks.delete(look);
      };
    },
    now: () => {
      if (round !== null) return round;
      const started = Promise.allSettled([...looks].map(async (look) => look())).then(() => {
        round = null;
        tell();
      });
      round = started;
      tell();
      return started;
    },
    looking: () => round !== null,
    subscribe: (then) => {
      watchers.add(then);
      return () => {
        watchers.delete(then);
      };
    },
  };
}

export const RefreshContext = createContext<Refresh>(refresher());

export function useRefresh(): Refresh {
  return use(RefreshContext);
}
