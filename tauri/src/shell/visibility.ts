import { invoke } from "@tauri-apps/api/core";

export type Page = {
  hidden: boolean;
  addEventListener: (type: "visibilitychange", listener: () => void) => void;
  removeEventListener: (type: "visibilitychange", listener: () => void) => void;
};

export function watchVisibility(page: Page, tell: (hidden: boolean) => void): () => void {
  const say = () => tell(page.hidden);
  say();
  page.addEventListener("visibilitychange", say);
  return () => page.removeEventListener("visibilitychange", say);
}

export function tellCore(hidden: boolean): void {
  invoke("page_visibility", { hidden }).catch(() => false);
}
