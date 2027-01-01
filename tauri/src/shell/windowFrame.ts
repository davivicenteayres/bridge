import { Channel, invoke } from "@tauri-apps/api/core";
import { frame } from "../words/pausing.ts";

export type WindowWord = "minimizar" | "maximizar" | "fechar" | "arrastar" | "menu";

export type RowPress = {
  kind: "press" | "menu";
  button: number;
  clicks: number;
  pointer: string;
  onEmptyRow: boolean;
};

export function rowWord(press: RowPress): WindowWord | null {
  if (!press.onEmptyRow) return null;
  if (press.kind === "menu") return "menu";
  if (press.button !== 0) return null;
  if (press.clicks === 2) return "maximizar";
  return press.clicks === 1 && press.pointer !== "touch" ? "arrastar" : null;
}

export const windowTexts = {
  get minimize() {
    return frame.minimize();
  },
  get maximize() {
    return frame.maximize();
  },
  get restore() {
    return frame.restore();
  },
  get close() {
    return frame.close();
  },
};

export type WindowSource = {
  act: (word: WindowWord) => Promise<boolean>;
  maximized: () => Promise<boolean>;
  watchSnap: (heard: (hovering: boolean) => void) => () => void;
};

export function snapHovering(word: unknown): boolean | null {
  if (word === "entrar") return true;
  if (word === "sair") return false;
  return null;
}

function yesNo(value: unknown): boolean {
  if (typeof value !== "boolean") throw new Error("o app não disse se a janela está maximizada");
  return value;
}

export function snapHub(
  register: (onWord: (word: unknown) => void) => void,
): WindowSource["watchSnap"] {
  const listening = new Set<(hovering: boolean) => void>();
  let joined = false;
  let hovering = false;
  return (heard) => {
    listening.add(heard);
    if (hovering) heard(true);
    if (!joined) {
      joined = true;
      register((word) => {
        const now = snapHovering(word);
        if (now === null) return;
        hovering = now;
        for (const each of listening) each(now);
      });
    }
    return () => {
      listening.delete(heard);
    };
  };
}

export const appWindow: WindowSource = {
  act: async (word) => yesNo(await invoke("window_action", { word })),
  maximized: async () => yesNo(await invoke("window_maximized")),
  watchSnap: snapHub((onWord) => {
    const onEvent = new Channel<unknown>(onWord);
    invoke("window_snap_watch", { onEvent }).catch(() => {});
  }),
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
