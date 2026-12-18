import { Channel, invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";

export type BuildFocus = { request: string; at: number };

export type FocusSource = {
  watch: (on: (request: string) => void) => Promise<string | null>;
};

export function parseRequest(value: unknown): string | null {
  return typeof value === "string" && value !== "" ? value : null;
}

export const coreFocus: FocusSource = {
  watch: async (on) => {
    const onFocus = new Channel<unknown>((message) => {
      const request = parseRequest(message);
      if (request) on(request);
    });
    return parseRequest(await invoke("watch_build_focus", { onFocus }));
  },
};

export function useBuildFocus(source: FocusSource = coreFocus): BuildFocus | null {
  const [focus, setFocus] = useState<BuildFocus | null>(null);
  useEffect(() => {
    let current = true;
    let count = 0;
    const go = (request: string) => {
      if (!current) return;
      count += 1;
      setFocus({ request, at: count });
    };
    source.watch(go).then(
      (waiting) => {
        if (waiting) go(waiting);
      },
      () => {
        // Sem o núcleo (a tela no teste), nenhum aviso chega: a aba fica onde está.
      },
    );
    return () => {
      current = false;
    };
  }, [source]);
  return focus;
}
