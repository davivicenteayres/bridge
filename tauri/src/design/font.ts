import { invoke } from "@tauri-apps/api/core";

export type PageFont = "variable" | "classic" | "system";

export type Width = (family: string) => number | null;

const SAMPLE = "Bridge agentes 0123456789 aãgjqy";
const BASE = "monospace";

export function pageFont(width: Width): PageFont {
  const base = width(BASE);
  if (base === null) return "system";
  const differs = (family: string) => {
    const measured = width(`"${family}", ${BASE}`);
    return measured !== null && measured !== base;
  };
  if (differs("Segoe UI Variable Text")) return "variable";
  if (differs("Segoe UI")) return "classic";
  return "system";
}

export function canvasWidth(page: Document): Width {
  const context = page.createElement("canvas").getContext("2d");
  return (family) => {
    if (context === null) return null;
    context.font = `48px ${family}`;
    return context.measureText(SAMPLE).width;
  };
}

export function tellFont(page: Document): void {
  invoke("page_font", { font: pageFont(canvasWidth(page)) }).catch(() => false);
}
