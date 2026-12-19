import { invoke } from "@tauri-apps/api/core";

export function firstTheme(root: Pick<HTMLElement, "dataset">): string | null {
  return root.dataset["theme"] ?? null;
}

export function sayFirstTheme(theme: string | null): void {
  invoke("page_theme", { theme }).catch(() => false);
}
