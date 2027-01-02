import type { Demo } from "./shell/places.ts";
import { demoSays } from "./words/demo.ts";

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
          mood: "working",
        },
        {
          name: "b2",
          role: "builder",
          project: "side-project",
          mood: "needsYou",
        },
        {
          name: "rev",
          role: "reviewer",
          project: "side-project",
          mood: "working",
          get stays() {
            return demoSays.neverLeaves();
          },
        },
      ],
    },
    {
      computer: "mac",
      kind: "notebook",
      agents: [{ name: "exp", role: "explorer", project: "web-server", mood: "resting" }],
    },
  ],
  presets: [
    { role: "lead", name: "Lead", model: demoSays.high({ model: "Opus" }), noConfirm: false },
    {
      role: "builder",
      name: "Builder",
      model: demoSays.medium({ model: "Opus" }),
      noConfirm: false,
    },
    {
      role: "reviewer",
      name: "Reviewer",
      model: demoSays.high({ model: "Opus" }),
      noConfirm: false,
    },
    {
      role: "bug-hunter",
      name: "Bug hunter",
      model: demoSays.high({ model: "Sonnet" }),
      noConfirm: true,
    },
    {
      role: "explorer",
      name: "Explorer",
      model: demoSays.medium({ model: "Sonnet" }),
      noConfirm: false,
    },
    {
      role: "releaser",
      name: "Releaser",
      model: demoSays.low({ model: "Sonnet" }),
      noConfirm: false,
    },
  ],
};
