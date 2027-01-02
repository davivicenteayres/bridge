import { useState } from "react";
import { hereComputer, type Here } from "../here.ts";
import type { DemoComputer } from "../host/live.tsx";
import type { Account, AccountMachine, You } from "../host/people.ts";
import type { HostListed } from "../host/words.ts";
import { demoNames } from "../words/demo.ts";
import { Away, Enter } from "./LiveProfile.tsx";
import { packed, SIDE } from "./photo.ts";
import { Profile, type ProfileAsk } from "./Profile.tsx";

const profileWords = [
  "profile",
  "profileMarked",
  "profileElsewhere",
  "profileBlocked",
  "profileDelete",
  "profileRemoved",
  "profileSwitch",
  "profilePhoto",
  "profileAway",
  "enter",
  "enterOther",
  "enterSwitched",
  "enterGithub",
] as const;
type ProfileWord = (typeof profileWords)[number];

export const isProfileWord = (word: DemoComputer | null): word is ProfileWord =>
  profileWords.some((one) => one === word);

function demoPhoto(): string {
  const dots = new Uint8ClampedArray(SIDE * SIDE * 4);
  for (let at = 0; at < SIDE * SIDE; at += 1) {
    const [x, y] = [at % SIDE, Math.floor(at / SIDE)];
    const isSun = (x - 84) ** 2 + (y - 44) ** 2 < 400;
    const isHill = y > 88 - 18 * Math.sin(x / 26);
    dots.set(
      isSun ? [255, 214, 90, 255] : isHill ? [46, 120, 92, 255] : [120, 170, 235, 255],
      at * 4,
    );
  }
  return packed(dots);
}

export const demoYou = (word: string): You => ({
  machine: null,
  name: word.startsWith("enter") ? "" : "Ana",
  provider: "github",
  photo: word === "profilePhoto" ? demoPhoto() : null,
  hasAccountPhoto: word === "profilePhoto",
  usesAccountPhoto: false,
});

const DAY = 86_400;
const id = (at: number) => `${at}`.padStart(2, "0").repeat(32);

const listed = (at: number, name: string, system: HostListed["system"]): HostListed => ({
  machine: id(at),
  name,
  system,
  controls: system !== "linux",
  waiting: false,
});

function opening(word: ProfileWord, isMac: boolean, now: number) {
  const machine = (number: number, rest: Partial<AccountMachine>): AccountMachine => ({
    number,
    since: now - 18 * DAY,
    saysItIs: "linux",
    machine: id(number),
    isYou: false,
    isLinkedToYou: true,
    isLoose: false,
    isForgotten: false,
    enteredByCode: false,
    ...rest,
  });
  const isBlocked = word === "profileBlocked";
  const isMarked = word === "profileMarked" || word === "profileElsewhere";
  const account: Account = {
    hasNoOwner: isBlocked,
    deletesNow: false,
    mayCancel: word === "profileMarked",
    deletion: isMarked ? { at: now + 7 * DAY, askedBy: 4 } : null,
    notDelivered: word === "profileDelete" ? [2] : [],
    links: [],
    machines: [
      machine(1, { isYou: true, saysItIs: isMac ? "mac" : "windows", since: now - 17 * DAY }),
      machine(2, {
        saysItIs: isMac ? "windows" : "mac",
        isForgotten: isBlocked || word === "profileDelete",
      }),
      machine(3, { since: now - 10 * DAY, enteredByCode: true }),
      machine(4, { since: now - 600, saysItIs: "mac", machine: null, isLinkedToYou: false }),
    ],
  };
  const computers = [
    listed(2, isMac ? demoNames.tower() : demoNames.livingRoomMac(), isMac ? "windows" : "mac"),
    listed(3, demoNames.server(), "linux"),
  ];
  if (word === "profileSwitch") {
    account.deletesNow = true;
    account.machines.length = 1;
  }
  if (word === "profileRemoved") account.machines.pop();
  return { account, computers };
}

const asks: Partial<Record<ProfileWord, ProfileAsk>> = {
  profileDelete: { at: "delete" },
  profileRemoved: { at: "removed" },
  profileSwitch: { at: "switch" },
};

export function DemoProfile({ here, word }: { here: Here; word: ProfileWord }) {
  const mine = hereComputer(here) ?? "windows";
  const [owner, setOwner] = useState(() => demoYou(word));
  const [{ account, computers }] = useState(() =>
    opening(word, mine === "mac", Math.floor(Date.now() / 1000)),
  );
  if (
    word === "enter" ||
    word === "enterOther" ||
    word === "enterSwitched" ||
    word === "enterGithub"
  )
    return (
      <Enter
        login={
          word === "enterOther"
            ? { at: "failed", with: "github", failure: { why: "inAnotherAccount", times: 1 } }
            : null
        }
        logins={word === "enterGithub" ? ["github"] : ["github", "google"]}
        hasLeftOld={word === "enterSwitched" ? true : null}
        onEnter={() => undefined}
        onGiveUp={() => undefined}
        onSwitch={() => undefined}
        onOpenLog={() => undefined}
      />
    );
  if (word === "profileAway")
    return <Away owner={owner} silent="server" isLooking={false} onLook={() => undefined} />;
  return (
    <Profile
      owner={owner}
      account={account}
      computers={computers}
      here={mine}
      start={asks[word] ?? null}
      acts={{
        onRename: (name) => setOwner({ ...owner, name }),
        onLeave: () => undefined,
        onSwitch: () => undefined,
        onRemove: () => undefined,
        onDelete: () => undefined,
        onKeep: () => undefined,
        onOpenProvider: () => undefined,
        photo: {
          onChoose: (photo) => setOwner({ ...owner, photo }),
          onUseAccount: () => setOwner({ ...owner, photo: demoPhoto() }),
          onRemove: () => setOwner({ ...owner, photo: null }),
        },
      }}
    />
  );
}
