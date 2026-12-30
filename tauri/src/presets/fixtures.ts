import type { Choices, Preset } from "./presets.ts";

export function preset(over: Partial<Preset> = {}): Preset {
  return {
    builtIn: true,
    channelsRole: "builder",
    contextWindow: 200_000,
    effort: "medium",
    extraInstructions: "",
    id: "builder",
    model: "opus",
    name: "Builder",
    openFromOthers: false,
    openFromOutside: false,
    program: "claude",
    readOutside: false,
    shortcut: "b",
    skipPermissions: false,
    tools: "lean",
    ...over,
  };
}

export const choices: Choices = {
  builtIns: [preset()],
  models: [
    { id: "opus", label: "Opus 5.6", efforts: ["medium", "xhigh"] },
    { id: "sonnet", label: "Sonnet 5.6", efforts: ["medium"] },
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
