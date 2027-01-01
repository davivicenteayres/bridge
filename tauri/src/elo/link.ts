import { Channel, invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { computerName } from "../computer.ts";
import type { Here } from "../here.ts";
import { other } from "../shell/places.ts";
import { linkFooter } from "../words/hello.ts";

export type EloLinkState = "ligado" | "nao-ligado" | "procurando";

export function parseLinkState(value: unknown): EloLinkState | null {
  return value === "ligado" || value === "nao-ligado" || value === "procurando" ? value : null;
}

export function footerLine(here: Here, link: EloLinkState | null): string {
  if (here.state !== "known") return linkFooter.looking();
  const there = computerName(other(here.computer));
  if (here.computer === "mac") return linkFooter.seenNow({ there });
  switch (link) {
    case "ligado":
      return linkFooter.linked({ there });
    case "procurando":
      return linkFooter.greeting();
    case "nao-ligado":
    case null:
      return linkFooter.off();
  }
}

export type LinkSource = {
  watch: (on: (state: EloLinkState) => void) => Promise<void>;
};

export const coreLink: LinkSource = {
  watch: async (on) => {
    const onState = new Channel<unknown>((message) => {
      const state = parseLinkState(message);
      if (state) on(state);
    });
    await invoke("elo_state", { onState });
  },
};

export function useLink(source: LinkSource = coreLink): EloLinkState | null {
  const [link, setLink] = useState<EloLinkState | null>(null);
  useEffect(() => {
    let current = true;
    source
      .watch((state) => {
        if (current) setLink(state);
      })
      .catch(() => {
        // Sem o canal, o rodapé fica com o último estado que chegou; sem nenhum, diz que o Mac não está ligado.
      });
    return () => {
      current = false;
    };
  }, [source]);
  return link;
}
