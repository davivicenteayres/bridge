import { UsedByGone } from "../host/UsedHere.tsx";
import type { Times, Used } from "../host/uses.ts";
import { awakeNote } from "../host/awake.ts";
import { useEffect, useState } from "react";
import { computerName } from "../computer.ts";
import { demo } from "../demo.ts";
import { hereComputer, type Here } from "../here.ts";
import { demoDesk } from "../host/desk.ts";
import { useAway } from "../host/homeComputer.ts";
import { HostNotices, HostPanel, useHost } from "../host/HostPanel.tsx";
import { OpensQuestion } from "../host/OpensAtLogin.tsx";
import { demoHere, type DemoComputer } from "../host/live.tsx";
import type { AccountMachine, Path, Reach } from "../host/people.ts";
import { HostStore, usedByGone } from "../host/store.ts";
import { shownAs, type HostListed } from "../host/words.ts";
import type { Agent } from "../shell/places.ts";
import type { TrayAsks } from "../shell/trayAsk.ts";
import { LiveBridgeTab } from "../tabs/BridgeTab.tsx";
import { otherPlaces } from "../tabs/whereAgentsAre.ts";
import { DemoJoin, isJoinWord } from "./DemoJoin.tsx";
import { farewell } from "../host/homeRoad.ts";
import { AlsoInTheAccount, forgetNotices, maybeHome, Notices } from "./Forget.tsx";
import { HomeClosedCard } from "./HomeClosed.tsx";
import {
  asOne,
  HOME,
  nameOf,
  placeOf,
  pontesLines,
  spokesOf,
  cutWord,
  enterWord,
  withTies,
} from "./hub.ts";
import { Hub } from "./Hub.tsx";
import { StartAgain } from "./StartAgain.tsx";
import { card } from "../words/computers.ts";
import { demoNames, demoSays } from "../words/demo.ts";

const hubWords = [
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

const server = listed(2, { name: demoNames.server(), system: "linux" });
const more = [
  listed(3, { name: demoNames.meetingRoom(), system: "windows", waiting: true }),
  listed(4, { system: "mac" }),
  listed(5, { name: demoNames.shop(), system: "windows" }),
];

const copied = listed(2, { name: demoNames.server(), system: "linux", stopped: "twoOfIt" });

const cloud = listed(8, { name: demoNames.cloud(), system: "linux" });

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

const away = { line: demoSays.notNow(), isWell: false, isLinked: false };

const lost = listed(4, {}).machine;
const homeToo = listed(7, {}).machine;
const threeHoursAgo = Math.floor(Date.now() / 1000) - 3 * 3600 - 60;
const paths: Readonly<Record<string, Path>> = {
  [server.machine]: { machine: server.machine, how: "direct", lastSeen: null },
  [homeToo]: { machine: homeToo, how: "internet", lastSeen: null },
  [lost]: { machine: lost, how: "none", lastSeen: threeHoursAgo },
};
const slowPaths = {
  ...paths,
  [server.machine]: { machine: server.machine, how: "internet", lastSeen: null },
} satisfies typeof paths;
const reach: Reach = { server: "ok", wrongClocks: [lost] };

const laptop = "06".repeat(32);
const shows = (word: DemoComputer) =>
  word.startsWith("hubStuck")
    ? "stuck"
    : word === "hubBig"
      ? "big"
      : word === "hubBox"
        ? "box"
        : word === "hubNoClaude"
          ? "noClaude"
          : word === "hubNobody"
            ? "nobody"
            : word === "film"
              ? "film"
              : null;

const hour = 3600;
const nowSeconds = Math.floor(Date.now() / 1000);

function usedBy(isCut: boolean): Used {
  const at = (
    what: Times["what"],
    road: Times["road"],
    went: Times["went"],
    hours: number,
    count = 1,
  ): Times => {
    const last = nowSeconds - hours * hour;
    return { what, road, went, first: last - (count - 1) * 600, last, count };
  };
  return {
    machine: server.machine,
    name: server.name,
    times: [
      at("wrote", "direct", "done", 3, 3),
      at("opened", "direct", "done", 4),
      at("stopped", "internet", "notDone", 26),
      at("brought", "internet", "done", 27),
      at("opened", "internet", "refused", 49, 2),
    ],
    cut: isCut ? nowSeconds - 60 * hour : null,
    lost: null,
    unread: null,
  };
}

const homeOff = {
  isClosed: true,
  isWaiting: false,
  machine: null,
  name: "Mac",
  by: "them",
  tells: true,
  problem: null,
} as const;

const forgot = {
  forgotten: [{ machine: server.machine, notTold: [laptop] }],
  names: { [server.machine]: demoNames.server(), [laptop]: demoNames.workMac() },
  since: {},
  done: null,
  refused: null,
};

export function DemoHub({
  here,
  asks,
  word,
  onAway,
}: {
  here: Here;
  asks: TrayAsks;
  word: DemoComputer;
  onAway: (isAway: boolean) => void;
}) {
  const [joins, setJoins] = useState(isJoinWord(word) ? word : null);
  const [arrived, setArrived] = useState<readonly Agent[]>([]);
  const [store] = useState(
    () =>
      new HostStore(
        demoDesk(undefined, shows(word), ({ id, name, project }, preset) =>
          setArrived((before) => [
            ...before,
            {
              id: `arrived-${id}`,
              name,
              role: preset === "reviewer" ? "reviewer" : "builder",
              project,
              mood: "working",
            },
          ]),
        ),
      ),
  );
  const [chosen, setChosen] = useState(
    [
      "hubOther",
      "hubForget",
      "hubBig",
      "hubBox",
      "hubCut",
      "hubNoClaude",
      "hubNobody",
      "hubStopped",
      "hubUsed",
    ].includes(word)
      ? server.machine
      : HOME,
  );
  const view = useHost(store);
  useEffect(() => {
    store.follow();
    store.hear({ kind: "computers", all: [server] });
    store.hear({ kind: "used", used: usedBy(word === "hubUsed") });
    store.hear({ kind: "ready" });
    if (word === "hubBig" || word === "hubBox") {
      const landing = {
        kind: "claude" as const,
        name: "side-project-b1",
        preset: "builder",
        project: null,
      };
      void store.ask(
        { kind: "sendAway", on: server.machine, agent: "9", landing },
        shownAs("side-project-b1", demoNames.server()),
      );
    }
    for (const one of [
      server,
      listed(7, { name: "Mac" }),
      ...more.filter(({ waiting }) => !waiting),
      cloud,
    ])
      store.look({ machine: one.machine, name: nameOf(one) });
  }, [store, word]);
  const [opened, setOpened] = useState(false);
  const [starts, setStarts] = useState(word.startsWith("startAgain"));
  const [forgets, setForgets] = useState(word === "hubForgot");
  const mine = hereComputer(here) ?? "windows";
  const theirs = mine === "windows" ? "mac" : "windows";
  const isAway = word === "hubAway";
  const standing = word === "hubCut" ? "cut" : "fine";
  const isFilm = word === "film";
  const farName = mine === "windows" ? demoNames.workMac() : demoNames.tower();
  const same = listed(7, { name: isFilm ? farName : computerName(theirs), system: theirs });
  const [isHomeOff, setHomeOff] = useState(word === "hubHomeOff");
  const isOne = word === "hubOne" || word === "hubHomeForget";
  const isTied = word === "hubThree" || word === "hubFive" || isFilm;
  const twin = isAway || isOne || (isTied && !isFilm) ? same.machine : null;
  const at = placeOf(chosen, twin, isAway);
  const showsAway = isAway && at === twin;
  useAway(showsAway, onAway);
  const tied = word === "hubThree" || isFilm ? [same, server] : [same, server, cloud];
  const rest = isTied
    ? tied
    : word === "hubFull"
      ? [server, ...more]
      : twin
        ? [same, server]
        : [word === "hubStopped" ? copied : server];
  const isNew = word === "hubNew" || isFilm;
  const computers = forgets || word === "hubNew" ? [] : rest;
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
      : isTied
        ? [
            ...tied.map(({ machine }, place) => ({
              ...loose,
              number: place + 4,
              machine,
              isLinkedToYou: true,
            })),
            ...(word === "hubFive" ? [loose] : []),
          ]
        : [];
  const links: [number, number][] =
    word === "hubThree" || isFilm
      ? [[4, 5]]
      : [
          [3, 4],
          [4, 5],
          [4, 6],
          [5, 6],
        ];
  const picked = computers.find(({ machine }) => machine === at);
  if (starts)
    return (
      <StartAgain
        by={{
          machine: server.machine,
          name: word === "startAgainServer" ? demoNames.server() : demoNames.tower(),
          asked: word === "startAgainServer" ? computerName(theirs) : null,
        }}
        here={mine}
        mayStart={word !== "startAgainServer"}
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
    ...pontesLines(standing, reach, computers, since),
  ];
  return (
    <>
      <Notices lines={notices} enter={enterWord(standing, computers)} />
      {word === "hubOpens" && !opened ? (
        <OpensQuestion
          problem={null}
          isSaving={false}
          onYes={() => setOpened(true)}
          onNo={() => setOpened(true)}
        />
      ) : null}
      <HostNotices store={store} className="host-notices" startsOpen={word === "hubStuckAll"} />
      <LiveBridgeTab
        here={here}
        demo={demo}
        asks={asks}
        isAway={showsAway}
        isHomeClosed={isHomeOff || isNew}
        isAlone={isNew}
        onJoin={() => setJoins("join")}
        keepsMine={showsAway}
        arrived={arrived}
        awake={awakeNote(word === "hubAwake" ? 2 : 0, "pluggedIn")}
        others={otherPlaces(
          spokesOf(null, { ...view, computers, paths, standing }),
          view.lists,
          twin,
        )}
        renderHub={(home) => (
          <>
            {isHomeOff ? (
              <HomeClosedCard
                road={homeOff}
                onAgain={() => setHomeOff(false)}
                onOk={() => undefined}
              />
            ) : null}
            <Hub
              here={{
                name: computerName(mine),
                line: card.youAreHere(),
                drawn: mine === "mac" ? "note" : "desk",
              }}
              hasNotices={notices.length > 0}
              spokes={withTies(
                asOne(
                  spokesOf(
                    isHomeOff || isNew ? null : isAway ? { ...home, ...away } : home,
                    { ...view, computers, paths: word === "hubBig" ? slowPaths : paths, standing },
                    inTheAccount,
                  ),
                  twin,
                  isAway,
                ),
                isTied ? { machines: inTheAccount, links } : null,
                twin,
              )}
              chosen={at}
              onChoose={setChosen}
              onJoin={() => setJoins("join")}
            />
          </>
        )}
        other={
          picked ? (
            <HostPanel
              computer={{ machine: picked.machine, name: nameOf(picked), system: picked.system }}
              store={store}
              here={demoHere}
              asksToForget={word === "hubForget"}
              cut={cutWord(standing)}
              stopped={picked.stopped ?? null}
              showsUse={word === "hubUsed"}
              onForget={() => setForgets(true)}
              onHere={() => setChosen(HOME)}
            />
          ) : null
        }
      />
      {isOne && !picked ? (
        <AlsoInTheAccount
          name={computerName(theirs)}
          home={
            word === "hubHomeForget"
              ? farewell({ link: "live", stuck: [] })
              : maybeHome(same, mine, true)
          }
          asksToForget={word === "hubHomeForget"}
          onForget={() => setForgets(true)}
        />
      ) : null}
      {forgets
        ? usedByGone({ ...view, computers }).map((used) => (
            <UsedByGone key={used.machine} used={used} name={used.name ?? ""} />
          ))
        : null}
    </>
  );
}
