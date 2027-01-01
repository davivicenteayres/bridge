import { agentStates, windowsAgentList } from "../words/agents.ts";
import drawings from "./personagens.json";

export const roles = ["lead", "builder", "reviewer", "bug-hunter", "explorer", "releaser"] as const;

export type Role = (typeof roles)[number];

export type Mood = "working" | "needsYou" | "resting" | "crossing";

export type Drawing = {
  character: string;
  body: string;
  eyes: { x: number; y: number; spacing: number; scale: number };
};

export const eyeRadius = { x: 4.3, y: 5.3 };

export function drawingOf(role: Role | null): Drawing {
  const entry = drawings[role ?? "default"];
  return {
    character: entry.personagem,
    body: entry.corpo,
    eyes: {
      x: entry.olhos.x,
      y: entry.olhos.y,
      spacing: entry.olhos.distancia,
      scale: entry.olhos.escala,
    },
  };
}

export function roleTitle(role: Role | null): string {
  switch (role) {
    case "lead":
      return "Lead";
    case "builder":
      return "Builder";
    case "reviewer":
      return "Reviewer";
    case "bug-hunter":
      return "Bug hunter";
    case "explorer":
      return "Explorer";
    case "releaser":
      return "Releaser";
    case null:
      return windowsAgentList.noRole();
  }
}

export function moodWords(mood: Mood): string {
  switch (mood) {
    case "working":
      return agentStates.working();
    case "needsYou":
      return agentStates.needsYou();
    case "resting":
      return windowsAgentList.resting();
    case "crossing":
      return windowsAgentList.crossing();
  }
}
