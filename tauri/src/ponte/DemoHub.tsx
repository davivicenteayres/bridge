import { useEffect, useState } from "react";
import { computerName } from "../computer.ts";
import { demo } from "../demo.ts";
import { hereComputer, type Here } from "../here.ts";
import { demoDesk } from "../host/desk.ts";
import { HostPanel, useHost } from "../host/HostPanel.tsx";
import { demoHere, type DemoComputer } from "../host/live.tsx";
import type { AccountMachine } from "../host/people.ts";
import { HostStore } from "../host/store.ts";
import type { HostListed } from "../host/words.ts";
import { agentCount, other } from "../shell/places.ts";
import type { TrayAsks } from "../shell/trayAsk.ts";
import { LiveBridgeTab } from "../tabs/BridgeTab.tsx";
import { HOME, nameOf, spokesOf } from "./hub.ts";
import { Hub } from "./Hub.tsx";

const hubWords = ["hub", "hubOther", "hubFull"] as const;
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
  since: 0,
  saysItIs: "mac",
  machine: null,
  isYou: false,
  isLinkedToYou: false,
  isLoose: false,
  isForgotten: false,
  enteredByCode: false,
};

export function DemoHub({ here, asks, word }: { here: Here; asks: TrayAsks; word: HubWord }) {
  const [store] = useState(() => new HostStore(demoDesk()));
  const [chosen, setChosen] = useState(word === "hubOther" ? server.machine : HOME);
  const view = useHost(store);
  useEffect(() => {
    store.follow();
    store.look({ machine: server.machine, name: nameOf(server) });
  }, [store]);
  const computers = word === "hubFull" ? [server, ...more] : [server];
  const mine = hereComputer(here) ?? "windows";
  const theirs = other(mine);
  const home = demo.places.find(({ computer }) => computer === theirs);
  const spokes = spokesOf(
    {
      name: computerName(theirs),
      drawn: theirs === "mac" ? "note" : "desk",
      line: agentCount(home?.agents.length ?? 0),
      isLinked: true,
    },
    { ...view, computers },
    word === "hubFull" ? [loose] : [],
  );
  const picked = computers.find(({ machine }) => machine === chosen);
  return (
    <LiveBridgeTab
      here={here}
      demo={demo}
      asks={asks}
      hub={
        <Hub
          here={{
            name: computerName(mine),
            line: "você está aqui",
            drawn: mine === "mac" ? "note" : "desk",
          }}
          spokes={spokes}
          chosen={chosen}
          onChoose={setChosen}
          onJoin={() => undefined}
        />
      }
      other={
        picked ? (
          <HostPanel
            computer={{ machine: picked.machine, name: nameOf(picked) }}
            store={store}
            here={demoHere}
          />
        ) : null
      }
    />
  );
}
