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

/** Dragging a border fires dozens of resize events a second: this lets at most one through per
 * frame, so the window size never costs more than one call to the app per frame (#11410). */
export function oncePerFrame(
  run: () => void,
  schedule: (step: () => void) => unknown = (step) => requestAnimationFrame(step),
): () => void {
  let waiting = false;
  return () => {
    if (waiting) return;
    waiting = true;
    schedule(() => {
      waiting = false;
      run();
    });
  };
}

export function drawsOwnFrame(root: { dataset: DOMStringMap }): boolean {
  return root.dataset.frame === "own";
}
