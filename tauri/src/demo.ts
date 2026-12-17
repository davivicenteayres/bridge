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
  history: [
    { what: "Trouxe 3 agentes do Windows.", when: "há 2 h", tint: "green" },
    { what: "O Windows voltou ao trabalho: agentes retomados.", when: "ontem", tint: "green" },
    { what: "O Windows está livre · 26,6 GB livres de 31,8 GB.", when: "ontem" },
  ],
  presets: [
    { role: "lead", name: "Lead", model: "Opus · esforço alto", noConfirm: false },
    { role: "builder", name: "Builder", model: "Opus · esforço médio", noConfirm: false },
    { role: "reviewer", name: "Reviewer", model: "Opus · esforço alto", noConfirm: false },
    { role: "bug-hunter", name: "Bug hunter", model: "Sonnet · esforço alto", noConfirm: true },
    { role: "explorer", name: "Explorer", model: "Sonnet · esforço médio", noConfirm: false },
    { role: "releaser", name: "Releaser", model: "Sonnet · esforço baixo", noConfirm: false },
  ],
};
