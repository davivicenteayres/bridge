import type { TabId } from "./tabs.ts";

export type Opening = { tab: TabId; start: TabId; chosen: boolean };

export function opening(start: TabId, focused: boolean): Opening {
  return focused ? { tab: "requests", start, chosen: true } : { tab: start, start, chosen: false };
}

export function arrived(now: Opening, start: TabId): Opening {
  if (start === now.start) return now;
  return { tab: now.chosen ? now.tab : start, start, chosen: now.chosen };
}

export function chose(now: Opening, tab: TabId): Opening {
  if (now.chosen && now.tab === tab) return now;
  return { ...now, tab, chosen: true };
}
