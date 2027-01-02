import { useEffect, useState } from "react";
import type { Computer } from "../computer.ts";
import type { DemoComputer } from "../host/live.tsx";
import type { AccountNews, Met } from "../host/people.ts";
import { hear, send, waiting, type Joining } from "./join.ts";
import { Join } from "./Join.tsx";
import { whereToVouch } from "./vouch.ts";
import { demoNames } from "../words/demo.ts";

const joinWords = [
  "join",
  "joinNumbers",
  "joinConfirm",
  "joinTheirs",
  "joinDone",
  "joinWrong",
  "joinUnsure",
  "joinVouch",
] as const;
type JoinWord = (typeof joinWords)[number];

export const isJoinWord = (word: DemoComputer | null): word is JoinWord =>
  joinWords.some((one) => one === word);

const vouches = "02".repeat(32);

const metIn = (here: Computer): Met => ({
  number: here === "mac" ? "482915" : "730264",
  secondsLeft: 300,
  with: {
    number: 3,
    since: Math.floor(Date.now() / 1000) - 600,
    saysItIs: here === "mac" ? "windows" : "mac",
    enteredByCode: false,
  },
});

const done: AccountNews = { ended: { joined: { machine: "03".repeat(32) } } };

function opening(word: JoinWord, here: Computer): Joining {
  const now = Date.now();
  const told = (joining: Joining, ...all: AccountNews[]) =>
    all.reduce((so, news) => hear(so, news, now), joining);
  const numbers = told(waiting, { met: metIn(here) });
  const confirming = send(numbers, here === "mac" ? "730264" : "482915");
  switch (word) {
    case "join":
      return waiting;
    case "joinNumbers":
      return numbers;
    case "joinConfirm":
      return confirming;
    case "joinTheirs":
      return told(confirming, "waitsForTheirYes");
    case "joinDone":
      return told(confirming, done);
    case "joinWrong":
      return told(confirming, { ended: { notDone: "wrongNumber" } });
    case "joinVouch":
      return told(confirming, { waitsForAVouch: { secondsLeft: 240, by: [vouches] } });
    case "joinUnsure":
      return told(confirming, { ended: { notDone: "incomplete" } });
  }
}

const next: Partial<Record<Joining["at"], (here: Computer) => AccountNews>> = {
  calling: () => "waitsForOther",
  waiting: (here) => ({ met: metIn(here) }),
  confirming: () => "waitsForTheirYes",
  theirs: () => done,
};

export function DemoJoin({
  here,
  word,
  onClose,
}: {
  here: Computer;
  word: JoinWord;
  onClose: () => void;
}) {
  const [joining, setJoining] = useState(() => opening(word, here));
  const plays = word === "join";
  useEffect(() => {
    const news = plays ? next[joining.at] : undefined;
    if (!news) return;
    const wait = setTimeout(() => {
      setJoining((so) => hear(so, news(here), Date.now()));
    }, 2500);
    return () => clearTimeout(wait);
  }, [joining, plays, here]);
  return (
    <Join
      joining={joining}
      here={here}
      name={here === "mac" ? demoNames.tower() : demoNames.livingRoomMac()}
      askWhere={(by) =>
        whereToVouch(by, {}, [{ machine: vouches, saysItIs: here === "mac" ? "windows" : "mac" }])
      }
      acts={{
        onSend: (typed) => setJoining((so) => send(so, typed)),
        onAgain: () => setJoining(waiting),
        onClose,
        onAccount: onClose,
        onOpenAgent: onClose,
        onRename: () => undefined,
      }}
    />
  );
}
