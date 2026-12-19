import { invoke } from "@tauri-apps/api/core";

export type FirstText = { scale: number; motion: string | null };

export type TextRoot = {
  dataset: Record<string, string | undefined>;
  style: Pick<CSSStyleDeclaration, "getPropertyValue">;
};

export function firstText(root: TextRoot): FirstText {
  const written = root.style.getPropertyValue("--text-scale").trim();
  const scale = written === "" ? 1 : Number(written);
  return { scale: Number.isFinite(scale) ? scale : 0, motion: root.dataset["motion"] ?? null };
}

export function sayFirstText(text: FirstText): void {
  invoke("page_text", text).catch(() => false);
}
