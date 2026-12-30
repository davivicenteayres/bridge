import type { Owner, OwnerMemory } from "./accountStore.ts";

const KEY = "bridge.owner";

export function parseOwner(kept: string | null): Owner | null {
  if (kept === null) return null;
  try {
    const value: unknown = JSON.parse(kept);
    if (typeof value !== "object" || value === null) return null;
    const name: unknown = Reflect.get(value, "name");
    const provider: unknown = Reflect.get(value, "provider");
    if (typeof name !== "string" || (provider !== "github" && provider !== "google")) return null;
    return { name, provider };
  } catch {
    return null;
  }
}

export const webMemory: OwnerMemory = {
  read: () => (typeof localStorage === "undefined" ? null : parseOwner(localStorage.getItem(KEY))),
  keep: (owner) => {
    if (owner === null) localStorage.removeItem(KEY);
    else localStorage.setItem(KEY, JSON.stringify(owner));
  },
};
