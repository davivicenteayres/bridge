import type { Demo } from "./shell/places.ts";

export const demo: Demo = {
  places: [
    {
      computer: "windows",
      kind: "torre",
      agents: [
        {
          name: "b1",
          role: "builder",
          project: "side-project",
          task: "Busca nas notas",
          mood: "working",
        },
        {
          name: "b2",
          role: "builder",
          project: "side-project",
          task: "Exportar em PDF",
          mood: "needsYou",
        },
        {
          name: "rev",
          role: "reviewer",
          project: "side-project",
          task: "Revisão do PR #88",
          mood: "working",
          stays: "nunca sai daqui",
        },
      ],
    },
    {
      computer: "mac",
      kind: "notebook",
      agents: [
        { name: "exp", role: "explorer", project: "web-server", task: null, mood: "resting" },
      ],
    },
  ],
  requests: [{ who: "b2", what: "pede pra rodar o build do side-project." }],
  presets: [
    { role: "lead", name: "Lead", model: "Opus · esforço alto", noConfirm: false },
    { role: "builder", name: "Builder", model: "Opus · esforço médio", noConfirm: false },
    { role: "reviewer", name: "Reviewer", model: "Opus · esforço alto", noConfirm: false },
    { role: "bug-hunter", name: "Bug hunter", model: "Sonnet · esforço alto", noConfirm: true },
    { role: "explorer", name: "Explorer", model: "Sonnet · esforço médio", noConfirm: false },
    { role: "releaser", name: "Releaser", model: "Sonnet · esforço baixo", noConfirm: false },
  ],
};
