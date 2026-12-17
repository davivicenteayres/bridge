import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useEffect, useState } from "react";
import { computerName } from "../computer.ts";
import type { Here } from "../here.ts";
import { other } from "../shell/places.ts";

export type EloLinkState = "ligado" | "nao-ligado" | "procurando";

export const linkTexts = {
  off: "O Mac não está ligado ao Windows",
  greeting: "Falando com o Mac…",
  looking: "Procurando o outro computador…",
} as const;

export function parseLinkState(value: unknown): EloLinkState | null {
  return value === "ligado" || value === "nao-ligado" || value === "procurando" ? value : null;
}

export function footerLine(here: Here, link: EloLinkState | null): string {
  if (here.state !== "known") return linkTexts.looking;
  const there = computerName(other(here.computer));
  if (here.computer === "mac") return `${there} · conectado · visto agora`;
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
  read: () => Promise<EloLinkState | null>;
  watch: (on: (state: EloLinkState) => void) => Promise<() => void>;
};

export const coreLink: LinkSource = {
  read: async () => parseLinkState(await invoke("elo_state")),
  watch: (on) =>
    listen<unknown>("elo-state", (event) => {
      const state = parseLinkState(event.payload);
      if (state) on(state);
    }),
};

export function useLink(source: LinkSource = coreLink): EloLinkState | null {
  const [link, setLink] = useState<EloLinkState | null>(null);
  useEffect(() => {
    let current = true;
    let stop: (() => void) | null = null;
    source.read().then(
      (state) => {
        if (current) setLink(state);
      },
      () => {
        if (current) setLink(null);
      },
    );
    source
      .watch((state) => {
        if (current) setLink(state);
      })
      .then(
        (unlisten) => {
          if (current) stop = unlisten;
          else unlisten();
        },
        () => {
          if (current) setLink(null);
        },
      );
    return () => {
      current = false;
      stop?.();
    };
  }, [source]);
  return link;
}
