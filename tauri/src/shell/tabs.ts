export const tabs = [
  { id: "agents", title: "Agentes" },
  { id: "bridge", title: "Ponte" },
  { id: "presets", title: "Presets" },
  { id: "requests", title: "Pedidos" },
  { id: "history", title: "Histórico" },
  { id: "settings", title: "Ajustes" },
] as const;

export type TabId = (typeof tabs)[number]["id"];

export const firstTab: TabId = "agents";

export function parseTab(value: unknown): TabId | null {
  return tabs.find((tab) => tab.id === value)?.id ?? null;
}

export type Keys = { key: string; ctrlKey: boolean; metaKey: boolean; altKey: boolean };

export function tabForKeys(keys: Keys, mac: boolean): TabId | null {
  const command = mac ? keys.metaKey && !keys.ctrlKey : keys.ctrlKey && !keys.metaKey;
  if (!command || keys.altKey || !/^[1-6]$/.test(keys.key)) return null;
  return tabs[Number(keys.key) - 1]?.id ?? null;
}

export function nextTab(current: TabId, step: 1 | -1): TabId {
  const index = tabs.findIndex((tab) => tab.id === current);
  const next = tabs[(index + step + tabs.length) % tabs.length];
  return next ? next.id : current;
}
