import { useAwakeNote } from "../host/awake.ts";
import { useEffect, useState } from "react";
import { useAgents } from "../agents.ts";
import { computerName } from "../computer.ts";
import { demo } from "../demo.ts";
import { hereComputer, type Here } from "../here.ts";
import type { AccountStore } from "../host/accountStore.ts";
import { OpensAtLogin } from "../host/OpensAtLogin.tsx";
import { coreSettings } from "../settings/settings.ts";
import { HostNotices, HostPanel, useHost, type HostHere } from "../host/HostPanel.tsx";
import { useNeverHadMac } from "../mac/newMac.ts";
import { useAway, useHeld, useHomeComputer } from "../host/homeComputer.ts";
import { doingWith, usedByGone, type HostStore } from "../host/store.ts";
import { UsedByGone } from "../host/UsedHere.tsx";
import { calledOf } from "../host/uses.ts";
import { another } from "../host/words.ts";
import { other as otherOf } from "../shell/places.ts";
import { useSharedMacView } from "../mac/MacViewProvider.tsx";
import { usePresets } from "../presets/presets.ts";
import { useAccount } from "../profile/LiveProfile.tsx";
import { refusalLine } from "../profile/profile.ts";
import type { HostListed } from "../host/words.ts";
import type { TrayAsks } from "../shell/trayAsk.ts";
import { LiveBridgeTab } from "../tabs/BridgeTab.tsx";
import { otherPlaces } from "../tabs/whereAgentsAre.ts";
import { farewell, homeRoad, useHomeRoad } from "../host/homeRoad.ts";
import { AlsoInTheAccount, forgetNotices, maybeHome, Notices, type Leaving } from "./Forget.tsx";
import { HomeClosedCard } from "./HomeClosed.tsx";
import {
  asOne,
  cutWord,
  enterWord,
  drawnAs,
  enteredOf,
  HOME,
  macState,
  nameOf,
  opensInstead,
  placeOf,
  pontesLines,
  spokesOf,
  twinOf,
  withTies,
  type Home,
} from "./hub.ts";
import { Hub } from "./Hub.tsx";
import { Join } from "./Join.tsx";
import { wasForgotten } from "./join.ts";
import { StartAgain } from "./StartAgain.tsx";
import { confirms, leavesToo, whereToVouch } from "./vouch.ts";
import { card } from "../words/computers.ts";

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
            kind: "claude",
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
  onAway,
}: {
  here: Here;
  asks: TrayAsks;
  hosts: HostStore;
  accounts: AccountStore;
  onProfile: () => void;
  onAway: (isAway: boolean) => void;
}) {
  const view = useHost(hosts);
  const people = useAccount(accounts);
  const awake = useAwakeNote(people.guests);
  const { account, joining, isIn } = people;
  const [chosen, setChosen] = useState(HOME);
  const [shown, setShown] = useState<string | null>(null);
  const [isAsking, setAsking] = useState(false);
  const mine = hereComputer(here) ?? "windows";
  const ours = useMine();
  const mac = useSharedMacView();
  const road = useHomeRoad();
  const isAlone = useNeverHadMac(mac) && mine === "windows" && !road.isClosed;
  const hasHome = !road.isClosed && mac !== null && mac.link !== "notLinked";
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
  const { asksToShow } = view;
  if (asksToShow !== null && asksToShow !== shown) {
    setShown(asksToShow);
    const isGone = usedByGone(view).some(({ machine }) => machine === asksToShow);
    setChosen(isGone ? HOME : asksToShow);
  }
  if (asksToShow === null && shown !== null) setShown(null);
  useEffect(() => {
    if (asksToShow !== null) hosts.showedUse();
  }, [hosts, asksToShow]);
  const heard = useHomeComputer(mac);
  const twin = road.isClosed
    ? null
    : twinOf(heard, people.you.machine, view.computers, otherOf(mine));
  const leaving = (one: HostListed): Leaving | null =>
    one.machine === twin
      ? { ...farewell(mac), check: homeRoad.mayEnd }
      : maybeHome(one, mine, hasHome);
  const spokes = (home: Home | null) =>
    spokesOf(
      home,
      { ...view, standing: people.standing },
      account?.machines ?? [],
      undefined,
      people.toldNames,
    );
  const isAway = opensInstead(
    macState(mac, 0),
    spokes(null).find(({ key }) => key === twin),
  );
  const at = placeOf(chosen, twin, isAway);
  const showsAway = isAway && at === twin;
  useAway(showsAway, onAway);
  const doing = doingWith(view, twin);
  const { isHeld, letGo, showAgain, onAsk } = useHeld(showsAway, doing !== null);
  const isSame = showsAway || isHeld;
  const picked = known.find(({ machine }) => machine === (isHeld ? twin : at));
  const same = isAway ? undefined : known.find(({ machine }) => machine === twin);
  const cut = cutWord(people.standing);
  const close = () => accounts.closeJoining();
  const by = people.forgotYou.find(({ controls }) => controls) ?? people.forgotYou[0];
  const isForgotten = isAsking || (joining !== null && wasForgotten(joining));
  if (by !== undefined && isForgotten) {
    const forgot = people.forgotYou.map(({ machine }) => machine);
    const isAll = by.controls && view.computers.every(({ machine }) => forgot.includes(machine));
    const leave = () => {
      setAsking(false);
      close();
    };
    return (
      <StartAgain
        by={{
          machine: by.machine,
          name: people.names[by.machine] ?? null,
          asked: by.by === null ? null : (people.names[by.by] ?? null),
        }}
        here={mine}
        confirms={confirms(by, view.computers)}
        mayStart={by.controls}
        isAll={isAll}
        problem={people.refused ? refusalLine(people.refused) : null}
        isBusy={people.doing !== null}
        onForget={() => {
          accounts.do({ kind: "forget", machine: by.machine });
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
        askWhere={(who) => whereToVouch(who, people.names, account?.machines ?? [])}
        acts={{
          onSend: (typed) => accounts.type(typed),
          onAgain: () => {
            close();
            accounts.join();
          },
          onClose: close,
          onRename: (given) => {
            if (machine !== null) accounts.nameComputer(machine, given);
          },
          onAccount: () => {
            close();
            onProfile();
          },
          onOpenAgent: () => {
            if (machine !== null) setChosen(machine);
            close();
          },
        }}
      />
    );
  }
  const leaves = (one: HostListed) => [
    ...leavesToo(one.vouched ?? [], people.names, nameOf(one)),
    ...confirms(one, view.computers),
  ];
  const notices = [
    ...forgetNotices(people),
    ...pontesLines(people.standing, view.reach, view.computers, people.since),
  ];
  const join = () => {
    if (by !== undefined) setAsking(true);
    else if (isIn) accounts.join();
    else onProfile();
  };
  return (
    <>
      {demo || hereComputer(here) !== "windows" ? null : (
        <OpensAtLogin hosts={hosts} source={coreSettings} />
      )}
      <HostNotices store={hosts} className="host-notices" />
      <Notices
        lines={notices}
        enter={enterWord(people.standing, view.computers)}
        onEnter={onProfile}
      />
      <LiveBridgeTab
        here={here}
        demo={demo}
        asks={asks}
        isAway={showsAway}
        isHomeClosed={road.isClosed || isAlone}
        isAlone={isAlone}
        onJoin={join}
        keepsMine={isSame}
        awake={awake}
        others={otherPlaces(spokes(null), view.lists, twin)}
        renderHub={(home) => (
          <>
            {road.isClosed || road.isWaiting || road.problem ? (
              <HomeClosedCard
                road={road}
                isJoined={known.some(({ machine }) => machine === road.machine)}
                onAgain={homeRoad.reopen}
                onOk={homeRoad.stopTelling}
              />
            ) : null}
            <Hub
              here={{
                name: computerName(mine),
                line: card.youAreHere(),
                drawn: drawnAs(mine),
              }}
              spokes={withTies(
                asOne(spokes(road.isClosed || isAlone ? null : home), twin, isAway),
                account,
                twin,
              )}
              chosen={known.some(({ machine }) => machine === at) ? at : HOME}
              hasNotices={notices.length > 0}
              onChoose={(key) => {
                letGo();
                setChosen(key);
              }}
              onJoin={join}
            />
          </>
        )}
        other={
          picked ? (
            <HostPanel
              computer={{
                machine: picked.machine,
                name: nameOf(picked),
                system: picked.system,
              }}
              store={hosts}
              here={ours}
              entered={enteredOf(nameOf(picked), people.since[picked.machine])}
              home={leaving(picked)}
              onForget={() => accounts.do({ kind: "forget", machine: picked.machine })}
              onAsk={onAsk}
              cut={cut}
              stopped={picked.stopped ?? null}
              leaves={leaves(picked)}
              onHere={() => {
                letGo();
                setChosen(HOME);
              }}
            />
          ) : null
        }
      />
      {same && !picked ? (
        <AlsoInTheAccount
          name={computerName(otherOf(mine))}
          home={leaving(same)}
          onForget={() => accounts.do({ kind: "forget", machine: same.machine })}
          doing={doing}
          isCut={cut !== null}
          leaves={leaves(same)}
          used={view.uses[same.machine]}
          onShow={showAgain}
        />
      ) : null}
      {usedByGone(view).map((used) => (
        <UsedByGone key={used.machine} used={used} name={calledOf(used, null, another())} />
      ))}
    </>
  );
}
