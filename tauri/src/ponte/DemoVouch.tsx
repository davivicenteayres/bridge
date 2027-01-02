import { useState } from "react";
import type { Computer } from "../computer.ts";
import type { DemoComputer } from "../host/live.tsx";
import { saidOf, type Vouching } from "./vouch.ts";
import { Vouch } from "./Vouch.tsx";
import { demoNames } from "../words/demo.ts";

const vouchWords = ["vouch", "vouchWrong"] as const;
type VouchWord = (typeof vouchWords)[number];

export const isVouchWord = (word: DemoComputer | null): word is VouchWord =>
  vouchWords.some((one) => one === word);

const server = "02".repeat(32);

function opening(word: VouchWord, here: Computer): Vouching {
  const asked = {
    request: 1,
    on: server,
    secondsLeft: 240,
    joins: null,
    answered: false,
    endsAt: Date.now() + 240_000,
  };
  const said = saidOf({ notDone: "wrongNumber" }, here, `“${demoNames.server()}”`);
  return word === "vouchWrong" && said ? { asked, at: "over", said } : { asked, at: "asking" };
}

export function DemoVouch({ word, here }: { word: VouchWord; here: Computer }) {
  const [vouching, setVouching] = useState<Vouching | null>(() => opening(word, here));
  return vouching ? (
    <Vouch
      vouching={vouching}
      here={here}
      names={{ [server]: demoNames.server() }}
      acts={{
        onAnswer: (typed) =>
          setVouching(typed === null ? null : { asked: vouching.asked, at: "confirming", typed }),
        onType: () => undefined,
        onRetry: () => undefined,
        onClose: () => setVouching(null),
      }}
    />
  ) : null;
}
