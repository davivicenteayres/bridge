import { stopped as said } from "../words/joining.ts";
import type { Stopped } from "./words.ts";

export type Stop = {
  word: string;
  line: string;
  next: string | null;
  tries: boolean;
};

export function stopOf(stopped: Stopped, there: string): Stop {
  const over = { word: said.word(), tries: false };
  const waits = { next: null, tries: true };
  switch (stopped) {
    case "twoOfIt":
      return { ...over, line: said.twoOfIt(), next: said.ifCopied() };
    case "oneWentBack":
      return { ...over, line: said.oneWentBack({ there }), next: said.ifCopied() };
    case "unreadable":
      return { ...over, line: said.unreadable(), next: said.toUseAgain() };
    case "olderThere":
      return { ...waits, word: said.needsUpdate(), line: said.olderThere({ there }) };
    case "noDiskThere":
      return { ...waits, word: said.fullThere(), line: said.noDiskThere({ there }) };
    case "noDiskHere":
      return { ...waits, word: said.fullHere(), line: said.noDiskHere() };
  }
}
