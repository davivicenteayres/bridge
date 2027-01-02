import { DemoVouch, isVouchWord } from "./ponte/DemoVouch.tsx";
import { Vouch } from "./ponte/Vouch.tsx";
import { demoNoticesOff } from "./settings/NoticesRow.tsx";
import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type ReactNode,
  useSyncExternalStore,
} from "react";
import { MacViewProvider, useSharedMacView } from "./mac/MacViewProvider.tsx";
import { useNeverHadMac } from "./mac/newMac.ts";
import { thisComputer } from "./computer.ts";
import { demo } from "./demo.ts";
import { tellFont } from "./design/font.ts";
import { LiveApprovalCard } from "./elo/ApprovalCard.tsx";
import { useApproval } from "./elo/approval.ts";
import { useLink, type EloLinkState } from "./elo/link.ts";
import { firstOpenAsked, type Asked } from "./firstOpen/asked.ts";
import { loginDoor, type LoginDoor } from "./firstOpen/door.ts";
import { demoWaits, FirstAccount, oweFilm, owesFilm } from "./firstOpen/FirstAccount.tsx";
import { FirstOpen } from "./firstOpen/FirstOpen.tsx";
import { hereComputer, type Here } from "./here.ts";
import { DemoHub, isHubWord } from "./ponte/DemoHub.tsx";
import { isJoinWord } from "./ponte/DemoJoin.tsx";
import { LivePonte } from "./ponte/LivePonte.tsx";
import { DemoProfile, demoYou, isProfileWord } from "./profile/DemoProfile.tsx";
import { cutWord } from "./ponte/hub.ts";
import { LiveProfile, useAccount } from "./profile/LiveProfile.tsx";
import { HostNotices, useHost } from "./host/HostPanel.tsx";
import { OpensAtLogin } from "./host/OpensAtLogin.tsx";
import {
  accountStore,
  DemoPonte,
  hostStore,
  parseDemoComputer,
  type DemoComputer,
} from "./host/live.tsx";
import { asksBefore, drafts } from "./presets/drafts.ts";
import { LeaveDrafts } from "./presets/LeaveDrafts.tsx";
import { FirstQuestion } from "./settings/FirstQuestion.tsx";
import { coreSettings, firstAsk, problemOf, type FirstAsk } from "./settings/settings.ts";
import { Footer } from "./shell/Footer.tsx";
import { arrived, chose, opening } from "./shell/opening.ts";
import { WindowCorner } from "./shell/WindowButtons.tsx";
import { WindowRow } from "./shell/WindowRow.tsx";
import { drawsOwnFrame } from "./shell/windowFrame.ts";
import { coverLayer } from "./shell/windowLayer.ts";
import { RefreshButton } from "./shell/RefreshButton.tsx";
import { RefreshContext, refresher } from "./shell/refresh.ts";
import { noTrayAsks, trayAsks, useTrayAsks, type TrayAsks } from "./shell/trayAsk.ts";
import { tellCore, watchVisibility } from "./shell/visibility.ts";
import { Tabs } from "./shell/Tabs.tsx";
import { unknownStatus, useShellStatus, type ShellStatus } from "./shell/status.ts";
import { invoke } from "@tauri-apps/api/core";
import { firstTab, parseTab, tabForKeys, tabs, type TabId } from "./shell/tabs.ts";
import { LiveAgentsTab } from "./tabs/AgentsTab.tsx";
import { LiveBridgeTab } from "./tabs/BridgeTab.tsx";
import { HistoryTab } from "./tabs/HistoryTab.tsx";
import { LivePresetsTab } from "./tabs/PresetsTab.tsx";
import { now as spoken, watch } from "./words/language.ts";
import { SettingsTab } from "./tabs/SettingsTab.tsx";

function Content({
  tab,
  here,
  link,
  asks,
  demoComputer,
  hasAccounts,
  onProfile,
  onJoin,
  onAway,
}: {
  tab: TabId;
  here: Here;
  link: EloLinkState | null;
  asks: TrayAsks;
  demoComputer: DemoComputer | null;
  hasAccounts: boolean;
  onProfile: () => void;
  onJoin: () => void;
  onAway: (isAway: boolean) => void;
}) {
  const { computers } = useHost(hostStore);
  const { standing } = useAccount(accountStore);
  const answers = cutWord(standing) === null && computers.some(({ waiting }) => !waiting);
  switch (tab) {
    case "agents":
      return (
        <LiveAgentsTab
          here={here}
          isNew={demoComputer === "hubNew"}
          hasOthers={computers.some(({ waiting }) => !waiting)}
          onJoin={hasAccounts || demoComputer === "hubNew" ? onJoin : null}
        />
      );
    case "bridge":
      if (isHubWord(demoComputer) || isJoinWord(demoComputer) || isVouchWord(demoComputer))
        return <DemoHub here={here} asks={asks} word={demoComputer} onAway={onAway} />;
      if (demoComputer !== null && !isProfileWord(demoComputer))
        return <DemoPonte word={demoComputer} />;
      if (hasAccounts)
        return (
          <LivePonte
            here={here}
            asks={asks}
            hosts={hostStore}
            accounts={accountStore}
            onProfile={onProfile}
            onAway={onAway}
          />
        );
      return (
        <>
          {demo || hereComputer(here) !== "windows" ? null : (
            <OpensAtLogin hosts={hostStore} source={coreSettings} />
          )}
          <HostNotices store={hostStore} className="host-notices" />
          <LiveBridgeTab here={here} demo={demo} asks={asks} />
        </>
      );
    case "presets":
      return <LivePresetsTab here={here} />;
    case "history":
      return <HistoryTab here={here} />;
    case "settings":
      return demoComputer === "noticesOff" ? (
        <SettingsTab here={here} link={link} answersOthers notices={demoNoticesOff} />
      ) : (
        <SettingsTab here={here} link={link} answersOthers={answers} />
      );
    case "profile":
      if (isProfileWord(demoComputer)) return <DemoProfile here={here} word={demoComputer} />;
      return hasAccounts ? (
        <LiveProfile
          store={accountStore}
          computers={computers}
          here={hereComputer(here) ?? "windows"}
        />
      ) : null;
  }
}

export function Shell({
  here,
  link = null,
  status = unknownStatus,
  start = firstTab,
  over,
  asks = noTrayAsks,
  demoComputer = null,
  hasAccounts = false,
}: {
  here: Here;
  link?: EloLinkState | null;
  status?: ShellStatus;
  start?: TabId;
  over?: ReactNode | undefined;
  asks?: TrayAsks;
  demoComputer?: DemoComputer | null;
  hasAccounts?: boolean;
}) {
  const [open, setOpen] = useState(() => opening(start));
  if (start !== open.start) setOpen(arrived(open, start));
  const tab = open.tab;
  const [leaving, setLeaving] = useState<TabId | null>(null);
  const setTab = useCallback((next: TabId) => {
    setLeaving(null);
    setOpen((now) => chose(now, next));
  }, []);
  const choose = useCallback(
    (next: TabId) => (asksBefore(tab, next, drafts) ? setLeaving(next) : setTab(next)),
    [tab, setTab],
  );

  useEffect(() => asks.subscribe(() => setTab("bridge")), [asks, setTab]);
  useEffect(
    () =>
      hostStore.subscribe(() => {
        if (hostStore.read().asksToShow !== null) choose("bridge");
      }),
    [choose],
  );
  const mac = hereComputer(here) === "mac";
  const isNew = useNeverHadMac(useSharedMacView());
  const isAlone = (isNew || demoComputer === "hubNew" || demoComputer === "film") && !mac;
  const { you, isIn } = useAccount(accountStore);
  const isDemoProfile = isProfileWord(demoComputer);
  const hasProfile = isDemoProfile || hasAccounts;
  const card = useRef<HTMLDivElement>(null);
  const covered = over !== undefined && over !== null;
  const [isAway, setAway] = useState(false);

  const cover = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (covered) card.current?.focus();
  }, [covered]);
  // The cover makes the frame inert: the window buttons move onto it (WindowCorner, T11306).
  useEffect(() => (covered && cover.current ? coverLayer(cover.current) : undefined), [covered]);

  useEffect(() => {
    function onKey(event: KeyboardEvent) {
      if (covered || leaving !== null) return;
      const next = tabForKeys(event, mac, hasProfile);
      if (!next) return;
      event.preventDefault();
      choose(next);
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [mac, covered, leaving, choose, hasProfile]);

  const title = tabs.find((item) => item.id === tab)?.title;
  const ownFrame = typeof document !== "undefined" && drawsOwnFrame(document.documentElement);
  return (
    <div className="shell">
      <div className="frame" inert={covered}>
        <WindowRow own={ownFrame}>
          <Tabs
            selected={tab}
            onSelect={choose}
            profile={
              isDemoProfile
                ? demoYou(demoComputer)
                : hasAccounts
                  ? isIn === false
                    ? { name: "", photo: null }
                    : you
                  : null
            }
          />
          <RefreshButton />
          {ownFrame ? <WindowCorner /> : null}
        </WindowRow>
        <main className="scroll" role="tabpanel" aria-label={title}>
          <Content
            tab={tab}
            here={here}
            link={link}
            asks={asks}
            demoComputer={demoComputer}
            hasAccounts={hasAccounts}
            onProfile={() => choose("profile")}
            onJoin={() => {
              const now = accountStore.read();
              choose(now.isIn || now.forgotYou.length > 0 ? "bridge" : "profile");
              if (now.isIn && now.forgotYou.length === 0) accountStore.join();
            }}
            onAway={setAway}
          />
        </main>
        <Footer
          isAboutHome={tab !== "profile" && !isAway && !isAlone}
          here={here}
          link={link}
          demo={status.demo}
        />
      </div>
      {isVouchWord(demoComputer) ? (
        <DemoVouch word={demoComputer} here={hereComputer(here) ?? "windows"} />
      ) : hasAccounts && !covered ? (
        <LiveVouch here={here} />
      ) : null}
      {leaving !== null && !covered ? (
        <LeaveDrafts
          name={drafts.read()?.name ?? ""}
          onStay={() => setLeaving(null)}
          onLeave={() => {
            drafts.keep(null);
            setTab(leaving);
          }}
        />
      ) : null}
      {covered ? (
        <div className="over" ref={cover}>
          <div className="glass over-card" role="dialog" aria-modal="true" tabIndex={-1} ref={card}>
            {over}
          </div>
        </div>
      ) : null}
    </div>
  );
}

function LiveVouch({ here }: { here: Here }) {
  const { vouching, names } = useAccount(accountStore);
  useEffect(() => hostStore.seeAll(), []);
  return vouching ? (
    <Vouch
      vouching={vouching}
      here={hereComputer(here) ?? "windows"}
      names={names}
      acts={{
        onAnswer: (typed) => accountStore.vouch(typed),
        onType: (hasTyped) => accountStore.typesVouch(hasTyped),
        onRetry: () => accountStore.retryVouch(),
        onClose: () => accountStore.closeVouch(),
      }}
    />
  ) : null;
}

const readsIn = () => accountStore.read().isIn === true;

export function App() {
  useSyncExternalStore(watch, spoken, spoken);
  const [here, setHere] = useState<Here>({ state: "asking" });
  const [startAsked, setStart] = useState<TabId>(firstTab);
  const [ask, setAsk] = useState<FirstAsk>({ state: "checking" });
  const link = useLink();
  const status = useShellStatus();
  const approval = useApproval();
  const [refresh] = useState(refresher);
  const [asks] = useState(trayAsks);
  useTrayAsks(asks);
  const [hasAccounts, setHasAccounts] = useState<boolean | null>(null);
  const [introduced, setIntroduced] = useState<"no" | "app" | "profile">("no");
  const [isOwed, setOwed] = useState(() => owesFilm(localStorage));
  const isIn = useSyncExternalStore(accountStore.subscribe, readsIn, readsIn);
  const introduce = (to: "app" | "profile", owes: boolean) => {
    oweFilm(localStorage, owes);
    setOwed(owes);
    setIntroduced(to);
  };
  const [demoComputer, setDemoComputer] = useState<DemoComputer | null>(null);
  const start = isProfileWord(demoComputer) || introduced === "profile" ? "profile" : startAsked;

  useEffect(() => {
    hostStore.follow();
    let current = true;
    invoke("host_accounts").then(
      (has) => {
        if (!current) return;
        setHasAccounts(has === true);
        if (has === true) accountStore.look();
      },
      () => {
        if (current) setHasAccounts(false);
      },
    );
    invoke("demo_computer").then(
      (word) => {
        if (current) setDemoComputer(parseDemoComputer(word));
      },
      () => {},
    );
    return () => {
      current = false;
    };
  }, []);

  const [first, setFirst] = useState<Asked | null>(null);
  const [door, setDoor] = useState<LoginDoor | null>(null);

  useEffect(() => watchVisibility(document, tellCore), []);

  useEffect(() => {
    let current = true;
    firstOpenAsked().then(
      async (asked) => {
        const login = asked ? await loginDoor() : null;
        if (!current) return;
        setDoor(login);
        setFirst(asked);
      },
      () => {
        if (current) setFirst(null);
      },
    );
    return () => {
      current = false;
    };
  }, []);

  useEffect(() => tellFont(document), []);

  useEffect(() => {
    let current = true;
    coreSettings.read().then(
      (saved) => {
        if (current) setAsk(firstAsk(saved));
      },
      () => {
        if (current) setAsk({ state: "answered" });
      },
    );
    return () => {
      current = false;
    };
  }, []);

  function answerFirst(yes: boolean) {
    if (ask.state !== "asking" || ask.saving) return;
    setAsk({ state: "asking", saving: true, problem: null });
    coreSettings.setAcceptsWarnings(yes).then(
      () => setAsk({ state: "answered" }),
      (error: unknown) => setAsk({ state: "asking", saving: false, problem: problemOf(error) }),
    );
  }

  useEffect(() => {
    let current = true;
    invoke("start_section").then(
      (answer) => {
        const tab = parseTab(answer);
        if (current && tab) setStart(tab);
      },
      () => {
        if (current) setStart(firstTab);
      },
    );
    thisComputer().then(
      (computer) => {
        if (current) setHere(computer ? { state: "known", computer } : { state: "unknown" });
      },
      () => {
        if (current) setHere({ state: "unknown" });
      },
    );
    return () => {
      current = false;
    };
  }, []);

  if (first !== null)
    return (
      <FirstOpen
        here={hereComputer(here) === "mac" ? "mac" : "windows"}
        linked={link === "ligado"}
        door={door}
        live={first.waits ? demoWaits : null}
        part={first.part}
        at={first.at}
        framesPerSecond={first.framesPerSecond}
        measured={first.measured}
        onDone={() => setFirst(null)}
      />
    );
  const isNew = ask.state === "asking" && introduced === "no" && !isOwed;
  if (hasAccounts && (isNew || (isOwed && isIn)))
    return (
      <FirstAccount
        store={accountStore}
        here={hereComputer(here) === "mac" ? "mac" : "windows"}
        linked={link === "ligado"}
        onProfile={() => introduce("profile", true)}
        onOpenLog={() => void invoke("open_log").catch(() => {})}
        onLater={() => introduce("app", true)}
        onDone={() => introduce(introduced === "no" ? "app" : introduced, false)}
      />
    );
  const over =
    approval !== null ? (
      <LiveApprovalCard key={approval.id} card={approval} />
    ) : ask.state === "asking" && hasAccounts !== null ? (
      <FirstQuestion saving={ask.saving} problem={ask.problem} onAnswer={answerFirst} />
    ) : undefined;
  return (
    <RefreshContext value={refresh}>
      <MacViewProvider>
        <Shell
          here={here}
          link={link}
          status={status}
          start={start}
          over={over}
          asks={asks}
          demoComputer={demoComputer}
          hasAccounts={hasAccounts === true}
        />
      </MacViewProvider>
    </RefreshContext>
  );
}
