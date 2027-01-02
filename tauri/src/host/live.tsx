import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { Page } from "../shell/Glass.tsx";
import { coreDesk, demoDesk, demoList } from "./desk.ts";
import { HostNotices, HostPanel, type HostForm, type HostHere } from "./HostPanel.tsx";
import { HostStore, type HostComputer } from "./store.ts";
import { shownAs } from "./words.ts";
import { AccountStore, type Present } from "./accountStore.ts";
import { openOfAccount } from "../profile/photo.ts";
import { homeRoad } from "./homeRoad.ts";
import { panel } from "../words/joining.ts";
import { profileAsks } from "../words/profile.ts";
import { tabs } from "../words/shared.ts";
import { demoNames } from "../words/demo.ts";

export const hostStore = new HostStore(coreDesk);
export const accountStore = new AccountStore(
  coreDesk,
  "windows",
  Date.now,
  openOfAccount,
  () => {
    void invoke("come_to_front").catch(() => {});
  },
  undefined,
  () => invoke<Present>("confirm_presence", { reason: profileAsks.reasonWindows() }),
);
hostStore.alsoTell((event) => accountStore.hear(event));
hostStore.alsoTell((event) => homeRoad.hear(event, accountStore.read().names));

const words = [
  "list",
  "moving",
  "orders",
  "silent",
  "open",
  "bring",
  "send",
  "hub",
  "hubOther",
  "hubFull",
  "hubThree",
  "hubFive",
  "hubForget",
  "hubOne",
  "hubAway",
  "hubCut",
  "hubForgot",
  "hubStuck",
  "hubStuckAll",
  "hubBig",
  "hubBox",
  "hubNoClaude",
  "hubNobody",
  "hubOpens",
  "hubHomeForget",
  "hubHomeOff",
  "hubStopped",
  "hubNew",
  "hubAwake",
  "film",
  "hubUsed",
  "startAgain",
  "startAgainAll",
  "startAgainServer",
  "join",
  "joinNumbers",
  "joinConfirm",
  "joinTheirs",
  "joinDone",
  "joinWrong",
  "joinUnsure",
  "joinVouch",
  "vouch",
  "vouchWrong",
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
  "noticesOff",
] as const;
export type DemoComputer = (typeof words)[number];

export const parseDemoComputer = (value: unknown): DemoComputer | null =>
  words.find((word) => word === value) ?? null;

const computer: HostComputer = { machine: "02".repeat(32), name: demoNames.server() };

export const demoHere: HostHere = {
  agents: [{ sessionId: "aa11bb22-0000-4000-8000-00000000b001", name: "side-project-b1" }],
  presets: demoList.presets,
  projects: ["docs", "side-project", "web-server"],
};

function demoForm(word: DemoComputer): HostForm | null {
  const [theirs] = demoList.agents;
  const [mine] = demoHere.agents;
  if (word === "open") return { kind: "open" };
  if (word === "bring" && theirs) return { kind: "bring", agent: theirs };
  if (word === "send" && mine) return { kind: "send", agent: mine };
  return null;
}

export function DemoPonte({ word }: { word: DemoComputer }) {
  const [store] = useState(
    () => new HostStore(demoDesk(undefined, word === "orders" || word === "silent" ? word : null)),
  );
  const [isReady, setReady] = useState(false);
  useEffect(() => {
    store.follow();
    store.look(computer);
    const wait = store.subscribe(() => {
      const { lists, problems, looking } = store.read();
      if (!lists[computer.machine]) return;
      setReady(true);
      const isSilent = problems[computer.machine] !== undefined;
      if (word === "silent" && !isSilent && !looking.includes(computer.machine))
        store.look(computer);
    });
    if (word === "moving" || word === "orders") {
      const landing = {
        kind: "claude" as const,
        name: "web-server-rev",
        preset: "reviewer",
        project: null,
      };
      void store.ask(
        { kind: "bringHere", on: computer.machine, agent: "2", landing },
        shownAs("web-server-rev", computer.name),
      );
    }
    return wait;
  }, [store, word]);
  return (
    <Page title={tabs.ponte()} lines={[{ text: panel.subtitle({ name: computer.name }) }]}>
      <HostNotices store={store} className="host-panel" />
      {isReady ? (
        <HostPanel
          computer={computer}
          store={store}
          here={demoHere}
          startForm={demoForm(word)}
          startsReading={word === "orders"}
          {...(word === "send" ? { chosen: "builder" } : {})}
        />
      ) : null}
    </Page>
  );
}
