import { Channel, invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { computerName } from "../computer.ts";
import type { Here } from "../here.ts";
import { other } from "../shell/places.ts";

export type EloLinkState = "ligado" | "nao-ligado" | "procurando";

export const linkTexts = {
  off: "O Mac não está ligado ao Windows",
  greeting: "Falando com o Mac…",
  looking: "Procurando o outro computador…",
  macAlone: "Esta Bridge ainda não fala com o Windows",
} as const;

export function parseLinkState(value: unknown): EloLinkState | null {
  return value === "ligado" || value === "nao-ligado" || value === "procurando" ? value : null;
}

export function footerLine(here: Here, link: EloLinkState | null, demo: boolean): string {
  if (here.state !== "known") return linkTexts.looking;
  const there = computerName(other(here.computer));
  if (here.computer === "mac")
    return demo ? `${there} · conectado · visto agora` : linkTexts.macAlone;
  switch (link) {
    case "ligado":
      return `${there} · conectado`;
    case "procurando":
      return linkTexts.greeting;
    case "nao-ligado":
    case null:
      return linkTexts.off;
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
