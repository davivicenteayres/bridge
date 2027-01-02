import type { AgentLine, AgentsState } from "../agents.ts";
import type { WindowsModeControl } from "../bridge/ModeButtons.tsx";
import { demo } from "../demo.ts";
import type { AccountMachine } from "../host/people.ts";
import { unlinked, type MacView } from "../mac/macView.ts";
import {
  browserTimers,
  hiddenRender,
  warmOnce,
  type WarmSpan,
  type WarmTimers,
} from "../presets/warmScreen.tsx";
import { BridgeTab } from "../tabs/BridgeTab.tsx";
import { card } from "../words/computers.ts";
import { Hub } from "./Hub.tsx";
import { HOME, spokesOf, withTies, type Home } from "./hub.ts";

const nothing = (): void => undefined;

const line: AgentLine = {
  id: "aquecimento",
  label: "b1",
  folder: "bridge",
  folderName: "bridge",
  shortId: null,
  sessionId: null,
  shown: "working",
  inTerminal: false,
  canResume: false,
  endAction: null,
  attachCommand: null,
  resumeCommand: null,
  opensTerminal: false,
  goesToTerminal: false,
  parked: null,
  runningSinceMs: null,
  role: "builder",
};

const sessions: AgentsState = {
  state: "seen",
  view: { computer: "windows", background: [line], inTerminal: [], problem: null },
  now: 0,
};

const mac: MacView = {
  ...unlinked,
  link: "live",
  status: { onPower: true, lidOpen: true, parkWaitSeconds: null, availableBytes: 7e9 },
  agents: [{ session: null, name: "exp", role: "explorer", project: "bridge", mood: "working" }],
  card: [
    {
      session: null,
      name: "exp",
      role: "explorer",
      project: "bridge",
      mood: "working",
      inTerminal: false,
      comes: true,
    },
  ],
};

export const restingMode: WindowsModeControl = {
  view: { state: "known", mode: { free: false, parked: 0, problem: null, turnWaitMinutes: 3 } },
  progress: null,
  running: false,
  asking: null,
  menuOpen: false,
  onMenu: nothing,
  onCloseMenu: nothing,
  onAsk: nothing,
  onConfirm: nothing,
  onCancelAsk: nothing,
  onWake: nothing,
  onCancelRun: nothing,
  onAnswer: nothing,
  refresh: nothing,
};

const linked = "aquecimento";

const inTheAccount = [linked, null].map((machine, at): AccountMachine => ({
  number: at + 1,
  machine,
  since: 0,
  saysItIs: "linux",
  isYou: false,
  isLinkedToYou: machine !== null,
  isLoose: machine === null,
  isForgotten: false,
  enteredByCode: false,
}));

const spokes = (home: Home) =>
  withTies(
    spokesOf(
      home,
      {
        computers: [
          { machine: linked, name: linked, system: "linux", controls: true, waiting: false },
        ],
        lists: {},
        problems: {},
      },
      inTheAccount,
    ),
    { machines: inTheAccount, links: [[1, 2]] },
    null,
  );

export function warmPonte() {
  return (
    <BridgeTab
      here={{ state: "known", computer: "windows" }}
      demo={demo}
      sessions={sessions}
      mac={mac}
      mode={restingMode}
      renderHub={(home) => (
        <Hub
          here={{ name: "Windows", line: card.youAreHere(), drawn: "desk" }}
          spokes={spokes(home)}
          chosen={HOME}
          onChoose={nothing}
          onJoin={nothing}
        />
      )}
    />
  );
}

export type PonteMount = (committed: () => void) => () => void;

export const hiddenPonteMount: PonteMount = (committed) => hiddenRender(warmPonte(), committed);

export const warmPonteScreen = (
  timers: WarmTimers = browserTimers,
  mount: PonteMount = hiddenPonteMount,
): Promise<WarmSpan> => warmOnce(mount, timers);
