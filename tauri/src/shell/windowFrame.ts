import { invoke } from "@tauri-apps/api/core";

export type WindowWord = "minimizar" | "maximizar" | "fechar";

export const windowTexts = {
  minimize: "Minimizar a janela",
  maximize: "Maximizar a janela",
  restore: "Restaurar a janela",
  close: "Fechar a janela",
};

export type WindowSource = {
  act: (word: WindowWord) => Promise<boolean>;
  maximized: () => Promise<boolean>;
};

function yesNo(value: unknown): boolean {
  if (typeof value !== "boolean") throw new Error("o app não disse se a janela está maximizada");
  return value;
}

export const appWindow: WindowSource = {
  act: async (word) => yesNo(await invoke("window_action", { word })),
  maximized: async () => yesNo(await invoke("window_maximized")),
};

export function drawsOwnFrame(root: { dataset: DOMStringMap }): boolean {
  return root.dataset.frame === "own";
}
