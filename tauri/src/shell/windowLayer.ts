import { useSyncExternalStore } from "react";
import { putOutUnder } from "../design/light.ts";

/** The layers that make the rest of the page inert (an open dialog, the app's cover), newest last.
 * The window buttons live in the newest one, or in the tabs row when none is open (T11306): one
 * place decides, so a new sheet cannot forget them. */
export function layerStack<Layer>() {
  let layers: readonly Layer[] = [];
  const listeners = new Set<() => void>();
  const tell = () => {
    for (const listener of listeners) listener();
  };
  return {
    cover(layer: Layer): () => void {
      layers = [...layers, layer];
      tell();
      return () => {
        layers = layers.filter((open) => open !== layer);
        tell();
      };
    },
    top(): Layer | null {
      return layers.at(-1) ?? null;
    },
    subscribe(listener: () => void): () => void {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
  };
}

const pageLayers = layerStack<HTMLElement>();

/** Every element that makes the rest of the page inert registers here while it is open. */
export function coverLayer(layer: HTMLElement): () => void {
  putOutUnder(layer, document.querySelectorAll(".light"));
  return pageLayers.cover(layer);
}

export function useTopLayer(): HTMLElement | null {
  return useSyncExternalStore(pageLayers.subscribe, pageLayers.top, () => null);
}
