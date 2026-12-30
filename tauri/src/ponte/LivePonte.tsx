import { useEffect, useState } from "react";
import { useAgents } from "../agents.ts";
import { computerName } from "../computer.ts";
import { demo } from "../demo.ts";
import { hereComputer, type Here } from "../here.ts";
import type { AccountStore } from "../host/accountStore.ts";
import { HostNotices, HostPanel, useHost, type HostHere } from "../host/HostPanel.tsx";
import type { HostStore } from "../host/store.ts";
import { useSharedMacView } from "../mac/MacViewProvider.tsx";
import { usePresets } from "../presets/presets.ts";
import { useAccount } from "../profile/LiveProfile.tsx";
import { refusalLine } from "../profile/profile.ts";
import type { TrayAsks } from "../shell/trayAsk.ts";
import { LiveBridgeTab } from "../tabs/BridgeTab.tsx";
import { forgetNotices, homeLine, Notices } from "./Forget.tsx";
import { drawnAs, enteredOf, HOME, nameOf, reachLines, spokesOf } from "./hub.ts";
import { Hub } from "./Hub.tsx";
import { Join } from "./Join.tsx";
import { wasForgotten } from "./join.ts";
import { StartAgain } from "./StartAgain.tsx";

function useMine(): HostHere {
  const { agents } = useAgents();
  const { presets } = usePresets();
  const seen = agents.state === "seen" ? agents.view.background : [];
  return {
    agents: seen.flatMap(({ sessionId, label }) =>
      sessionId === null ? [] : [{ sessionId, name: label }],
    ),
    presets:
      presets.state === "seen"
        ? presets.presets.map(({ id, name, skipPermissions }) => ({
            id,
            name,
            skipsPermissions: skipPermissions,
          }))
        : [],
    projects: [],
  };
}

export function LivePonte({
  here,
  asks,
  hosts,
  accounts,
  onProfile,
}: {
  here: Here;
  asks: TrayAsks;
  hosts: HostStore;
  accounts: AccountStore;
  onProfile: () => void;
}) {
  const view = useHost(hosts);
  const people = useAccount(accounts);
  const { account, joining, isIn } = people;
  const [chosen, setChosen] = useState(HOME);
  const [isAsking, setAsking] = useState(false);
  const mine = hereComputer(here) ?? "windows";
  const ours = useMine();
  const mac = useSharedMacView();
  const hasHome = mac !== null && mac.link !== "notLinked";
  const known = view.computers.filter(({ waiting }) => !waiting);
  const names = known.map((one) => `${one.machine} ${nameOf(one)}`).join("\n");
  useEffect(() => accounts.look(), [accounts]);
  useEffect(() => hosts.watchAll(), [hosts]);
  useEffect(() => {
    for (const line of names.split("\n").filter((one) => one !== "")) {
      const at = line.indexOf(" ");
      hosts.look({ machine: line.slice(0, at), name: line.slice(at + 1) });
    }
  }, [hosts, names]);
  const picked = known.find(({ machine }) => machine === chosen);
  const close = () => accounts.closeJoining();
  const [by] = people.forgotYou;
  const isForgotten = isAsking || (joining !== null && wasForgotten(joining));
  if (by !== undefined && isForgotten) {
    const isAll = view.computers.every(({ machine }) => people.forgotYou.includes(machine));
    const leave = () => {
      setAsking(false);
      close();
    };
    return (
      <StartAgain
        by={{ machine: by, name: people.names[by] ?? null }}
        isAll={isAll}
        problem={people.refused ? refusalLine(people.refused.why) : null}
        isBusy={people.doing !== null}
        onForget={() => {
          accounts.do({ kind: "forget", machine: by });
          if (!isAll) leave();
        }}
        onStart={() => accounts.do({ kind: "startAgain" })}
        onClose={leave}
      />
    );
  }
  if (joining !== null) {
    const machine = joining.at === "joined" ? joining.machine : null;
    const other = view.computers.find((one) => one.machine === machine);
    return (
      <Join
        joining={joining}
        here={mine}
        name={other ? nameOf(other) : null}
        acts={{
          onSend: (typed) => accounts.type(typed),
          onAgain: () => {
            close();
            accounts.join();
          },
          onClose: close,
          onAccount: () => {
            close();
            onProfile();
          },
          onOpenAgent: () => {
            if (machine !== null) setChosen(machine);
            close();
          },
          onRename: () => undefined,
        }}
      />
    );
  }
  const notices = [
    ...forgetNotices(people),
    ...reachLines(view.reach, view.computers, people.since),
  ];
  return (
    <>
      <HostNotices store={hosts} className="host-notices" />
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
              drawn: drawnAs(mine),
            }}
            spokes={spokesOf(home, view, account?.machines ?? [])}
            chosen={picked ? chosen : HOME}
            hasNotices={notices.length > 0}
            onChoose={setChosen}
            onJoin={() => {
              if (by !== undefined) setAsking(true);
              else if (isIn) accounts.join();
              else onProfile();
            }}
          />
        )}
        other={
          picked ? (
            <HostPanel
              computer={{ machine: picked.machine, name: nameOf(picked) }}
              store={hosts}
              here={ours}
              entered={enteredOf(nameOf(picked), people.since[picked.machine])}
              homeAccess={homeLine(picked, mine, hasHome)}
              onForget={() => accounts.do({ kind: "forget", machine: picked.machine })}
            />
          ) : null
        }
      />
    </>
  );
}
