import { useEffect, useState } from "react";
import { computerName } from "../computer.ts";
import { demo } from "../demo.ts";
import { hereComputer, type Here } from "../here.ts";
import { demoDesk } from "../host/desk.ts";
import { HostPanel, useHost } from "../host/HostPanel.tsx";
import { demoHere, type DemoComputer } from "../host/live.tsx";
import type { AccountMachine, Path, Reach } from "../host/people.ts";
import { HostStore } from "../host/store.ts";
import type { HostListed } from "../host/words.ts";
import type { TrayAsks } from "../shell/trayAsk.ts";
import { LiveBridgeTab } from "../tabs/BridgeTab.tsx";
import { DemoJoin, isJoinWord } from "./DemoJoin.tsx";
import { forgetNotices, Notices } from "./Forget.tsx";
import { HOME, nameOf, reachLines, spokesOf } from "./hub.ts";
import { Hub } from "./Hub.tsx";
import { StartAgain } from "./StartAgain.tsx";

const hubWords = [
  "hub",
  "hubOther",
  "hubFull",
  "hubForget",
  "hubForgot",
  "startAgain",
  "startAgainAll",
] as const;
type HubWord = (typeof hubWords)[number];

export const isHubWord = (word: DemoComputer | null): word is HubWord =>
  hubWords.some((one) => one === word);

const listed = (at: number, rest: Partial<HostListed>): HostListed => ({
  machine: `${at}`.padStart(2, "0").repeat(32),
  name: null,
  system: null,
  controls: false,
  waiting: false,
  ...rest,
});

const server = listed(2, { name: "Servidor", system: "linux" });
const more = [
  listed(3, { name: "Computador da sala de reuniões", system: "windows", waiting: true }),
  listed(4, { system: "mac" }),
  listed(5, { name: "Loja", system: "windows" }),
];

const loose: AccountMachine = {
  number: 3,
  since: Math.floor(Date.now() / 1000) - 600,
  saysItIs: "mac",
  machine: null,
  isYou: false,
  isLinkedToYou: false,
  isLoose: false,
  isForgotten: false,
  enteredByCode: false,
};

const lost = listed(4, {}).machine;
const threeHoursAgo = Math.floor(Date.now() / 1000) - 3 * 3600 - 60;
const paths: Readonly<Record<string, Path>> = {
  [server.machine]: { machine: server.machine, how: "direct", lastSeen: null },
  [lost]: { machine: lost, how: "none", lastSeen: threeHoursAgo },
};
const reach: Reach = { server: "ok", wrongClocks: [lost] };

const laptop = "06".repeat(32);
const forgot = {
  forgotten: [{ machine: server.machine, notTold: [laptop] }],
  names: { [server.machine]: "Servidor", [laptop]: "Mac do trabalho" },
  since: {},
  done: null,
  refused: null,
};

export function DemoHub({ here, asks, word }: { here: Here; asks: TrayAsks; word: DemoComputer }) {
  const [joins, setJoins] = useState(isJoinWord(word) ? word : null);
  const [store] = useState(() => new HostStore(demoDesk()));
  const [chosen, setChosen] = useState(
    word === "hubOther" || word === "hubForget" ? server.machine : HOME,
  );
  const view = useHost(store);
  useEffect(() => {
    store.follow();
    for (const one of [server, ...more.filter(({ waiting }) => !waiting)])
      store.look({ machine: one.machine, name: nameOf(one) });
  }, [store]);
  const [starts, setStarts] = useState(word === "startAgain" || word === "startAgainAll");
  const [forgets, setForgets] = useState(word === "hubForgot");
  const computers = forgets ? [] : word === "hubFull" ? [server, ...more] : [server];
  const mine = hereComputer(here) ?? "windows";
  const inTheAccount =
    word === "hubFull"
      ? [
          loose,
          {
            ...loose,
            number: 4,
            machine: more[1]?.machine ?? null,
            isLinkedToYou: true,
            since: loose.since - 1_500_000,
          },
        ]
      : [];
  const picked = computers.find(({ machine }) => machine === chosen);
  if (starts)
    return (
      <StartAgain
        by={{ machine: server.machine, name: "Servidor" }}
        isAll={word === "startAgainAll"}
        onForget={() => setStarts(false)}
        onStart={() => setStarts(false)}
        onClose={() => setStarts(false)}
      />
    );
  if (joins) return <DemoJoin here={mine} word={joins} onClose={() => setJoins(null)} />;
  const since = Object.fromEntries(
    inTheAccount.flatMap((one) => (one.machine === null ? [] : [[one.machine, one.since]])),
  );
  const notices = [
    ...(forgets ? forgetNotices(forgot) : []),
    ...reachLines(reach, computers, since),
  ];
  return (
    <>
      <Notices lines={notices} />
      <LiveBridgeTab
        here={here}
        demo={demo}
        asks={asks}
        renderHub={(home) => (
          <Hub
            here={{
              name: computerName(mine),
              line: "você está aqui",
              drawn: mine === "mac" ? "note" : "desk",
            }}
            hasNotices={notices.length > 0}
            spokes={spokesOf(home, { ...view, computers, paths }, inTheAccount)}
            chosen={chosen}
            onChoose={setChosen}
            onJoin={() => setJoins("join")}
          />
        )}
        other={
          picked ? (
            <HostPanel
              computer={{ machine: picked.machine, name: nameOf(picked) }}
              store={store}
              here={demoHere}
              asksToForget={word === "hubForget"}
              onForget={() => setForgets(true)}
            />
          ) : null
        }
      />
    </>
  );
}
