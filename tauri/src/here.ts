import { computerName, type Computer } from "./computer.ts";

export type Here =
  | { state: "asking" }
  | { state: "known"; computer: Computer }
  | { state: "unknown" };

export function hereComputer(here: Here): Computer | null {
  return here.state === "known" ? here.computer : null;
}

export function hereLine(here: Here): { text: string; problem?: boolean } | null {
  switch (here.state) {
    case "asking":
      return null;
    case "known":
      return { text: `Você está no ${computerName(here.computer)}.` };
    case "unknown":
      return {
        text: "A Bridge não conseguiu saber em que computador está. Feche e abra de novo.",
        problem: true,
      };
  }
}
