import { computerName, type Computer } from "./computer.ts";
import { hereNow } from "./words/speaking.ts";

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
      return { text: hereNow.youAreOn({ computer: computerName(here.computer) }) };
    case "unknown":
      return {
        text: hereNow.unknown(),
        problem: true,
      };
  }
}
