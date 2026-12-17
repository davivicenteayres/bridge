import type { Choices, Preset } from "./presets.ts";

export function preset(over: Partial<Preset> = {}): Preset {
  return {
    builtIn: true,
    channelsRole: "builder",
    contextWindow: 200_000,
    effort: "medium",
    extraInstructions: "",
    id: "builder",
    model: "claude-opus-5-5",
    name: "Builder",
    openFromOutside: false,
    program: "claude",
    shortcut: "b",
    skipPermissions: false,
    tools: "lean",
    ...over,
  };
}

export const choices: Choices = {
  builtIns: [preset()],
  models: [
    { id: "claude-opus-5-5", label: "Opus 5.5" },
    { id: "claude-sonnet-5-5", label: "Sonnet 5.5" },
  ],
  efforts: [
    { id: "medium", label: "médio" },
    { id: "xhigh", label: "extra" },
  ],
  roles: [{ id: "builder", label: "Builder", summary: "Escreve código e roda testes" }],
  leanTools: ["Bash", "Read"],
  windowMin: 50_000,
  windowMax: 1_000_000,
};
