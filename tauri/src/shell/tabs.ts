import { tabs as words } from "../words/shared.ts";

export const tabs = [
  {
    id: "agents",
    get title() {
      return words.agents();
    },
  },
  {
    id: "bridge",
    get title() {
      return words.ponte();
    },
  },
  {
    id: "presets",
    get title() {
      return words.presets();
    },
  },
  {
    id: "history",
    get title() {
      return words.history();
    },
  },
  {
    id: "settings",
    get title() {
      return words.settings();
    },
  },
  {
    id: "profile",
    get title() {
      return words.profile();
    },
  },
] as const;

export type TabId = (typeof tabs)[number]["id"];

const inTheStrip = tabs.filter(({ id }) => id !== "profile");

export const tabsShown = (hasProfile: boolean): readonly (typeof tabs)[number][] =>
  hasProfile ? tabs : inTheStrip;

export const firstTab: TabId = "agents";

export function parseTab(value: unknown): TabId | null {
  return inTheStrip.find((tab) => tab.id === value)?.id ?? null;
}

export type Keys = { key: string; ctrlKey: boolean; metaKey: boolean; altKey: boolean };

export function tabForKeys(keys: Keys, mac: boolean, hasProfile = false): TabId | null {
  const command = mac ? keys.metaKey && !keys.ctrlKey : keys.ctrlKey && !keys.metaKey;
  if (!command || keys.altKey || !/^[1-7]$/.test(keys.key)) return null;
  return tabsShown(hasProfile)[Number(keys.key) - 1]?.id ?? null;
}

export function nextTab(current: TabId, step: 1 | -1, hasProfile = false): TabId {
  const shown = tabsShown(hasProfile);
  const index = shown.findIndex((tab) => tab.id === current);
  const next = shown[(index + step + shown.length) % shown.length];
  return next ? next.id : current;
}
