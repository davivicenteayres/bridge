import { documentPage, lookWhileShown } from "../shell/looking.ts";
import { CodeField, Field, ReadOrders } from "./HostCode.tsx";
import { CopyCommand, WithCommand } from "./Command.tsx";
import { useAsking, type Asks } from "./homeComputer.ts";
import { UsedLine } from "./UsedHere.tsx";
import { stopOf } from "./stopped.ts";
import { useEffect, useId, useState, useSyncExternalStore, type ReactNode } from "react";
import { shownTint, shownWords } from "../agents.ts";
import { ForgetAsk, type Leaving } from "../ponte/Forget.tsx";
import { sendsNow } from "../sessions/message.ts";
import { ActionIcon } from "../shell/ActionIcon.tsx";
import { Glass } from "../shell/Glass.tsx";
import { SymbolIcon } from "../shell/Icons.tsx";
import { Modal } from "../shell/Modal.tsx";
import { ShownIcon } from "../shell/StateIcon.tsx";
import {
  draftOf,
  asksToGoOn,
  codeKey,
  isGood,
  isOver,
  mayTryAgain,
  lineOf,
  shownOf,
  stuckOf,
  unreadableOf,
  warningsOf,
  type Errand,
  type HostComputer,
  type HostStore,
  type HostView,
  nameOf,
} from "./store.ts";
import {
  another,
  clean,
  manyLine,
  apartLine,
  apartThroughLine,
  codeWords,
  isLook,
  keptAsideLine,
  makesLine,
  newProjectLine,
  leftLines,
  machineOf,
  nameProblem,
  noPresetsLine,
  openPresets,
  ordersLine,
  shownAs,
  unstick,
  updateForPresetsLine,
  updateWords,
  type HostAgent,
  type HostPreset,
  type Stopped,
} from "./words.ts";
import { card } from "../words/computers.ts";
import { forgetting, panel } from "../words/joining.ts";
import { buttons } from "../words/shared.ts";

export type MyAgent = { sessionId: string; name: string };
export type HostForm =
  | { kind: "open" }
  | { kind: "bring"; agent: HostAgent }
  | { kind: "send"; agent: MyAgent };

export const useHost = (store: HostStore): HostView =>
  useSyncExternalStore(store.subscribe, store.read, store.read);

export function firstPreset(presets: readonly HostPreset[]): string {
  const only = presets[0];
  return presets.length === 1 && only ? only.id : "";
}

export function SeeHere({
  errand,
  store,
  onHere,
}: {
  errand: Errand;
  store: Pick<HostStore, "dismiss">;
  onHere: () => void;
}) {
  if (!isGood(errand) || errand.request.kind !== "bringHere") return null;
  return (
    <button
      type="button"
      className="capsule primary"
      onClick={() => {
        store.dismiss(errand.number);
        onHere();
      }}
    >
      {panel.seeHere()}
    </button>
  );
}

function ErrandCard({
  errand,
  store,
  startsReading,
  onHere,
}: {
  errand: Errand;
  store: HostStore;
  startsReading: boolean;
  onHere?: (() => void) | undefined;
}) {
  const over = isOver(errand);
  const { step } = errand;
  const called = (machine: string) => nameOf(store.read(), machine);
  const left = errand.leftOut ? leftLines(errand.leftOut, errand.shown, called) : [];
  return (
    <Glass className="host-errand">
      <p role="status" className={over && !isGood(errand) ? "host-warning" : undefined}>
        {over ? (isGood(errand) ? "✓ " : "⚠ ") : ""}
        <WithCommand line={lineOf(errand)} />
      </p>
      <div className="host-errand-acts">
        <CopyCommand line={lineOf(errand)} />
        {!over && typeof step === "object" && "claude" in step ? (
          <ReadOrders
            asked={step.claude}
            since={step.since}
            from={ordersLine(errand.request, errand.shown)}
            startOpen={startsReading}
            onAccept={() => store.goesOn(errand.number)}
            onRefuse={() => store.cancel(errand.number)}
          />
        ) : !over && asksToGoOn(step) ? (
          <button
            type="button"
            className="capsule primary"
            onClick={() => store.goesOn(errand.number)}
          >
            {buttons.goOn()}
          </button>
        ) : null}
        {onHere ? <SeeHere errand={errand} store={store} onHere={onHere} /> : null}
        {mayTryAgain(errand) ? (
          <button
            type="button"
            className="capsule primary"
            onClick={() => void store.tryAgain(errand)}
          >
            {buttons.again()}
          </button>
        ) : null}
        <button
          type="button"
          className="capsule"
          onClick={() => (over ? store.dismiss(errand.number) : store.cancel(errand.number))}
        >
          {over ? buttons.ok() : buttons.cancel()}
        </button>
      </div>
      {!over && typeof step === "object" && "of" in step && step.of > 0 ? (
        <progress value={Math.min(step.at, step.of)} max={step.of} />
      ) : null}
      {left.length > 0 ? <p className="secondary">{left.join(" ")}</p> : null}
    </Glass>
  );
}

const stuckButtons = {
  turnOn: panel.turnOn,
  turnOnAnyway: panel.turnOnAnyway,
  cancel: panel.cancelMove,
  takeBack: panel.takeBack,
  choose: panel.keepMine,
};

function StuckCard({
  line,
  button,
  act,
  other = null,
}: {
  line: string;
  button: string;
  act: () => void;
  other?: { button: string; act: () => void } | null;
}) {
  return (
    <Glass className="host-errand">
      <p role="status">{line}</p>
      <div className="host-choices">
        <button type="button" className="capsule" onClick={act}>
          {button}
        </button>
        {other === null ? null : (
          <button type="button" className="capsule" onClick={other.act}>
            {other.button}
          </button>
        )}
      </div>
    </Glass>
  );
}

export function HostNotices({
  store,
  className,
  startsOpen = false,
}: {
  store: HostStore;
  className: string;
  startsOpen?: boolean;
}) {
  const view = useHost(store);
  const [showsAll, setShowsAll] = useState(startsOpen);
  const alone = view.errands.filter(
    ({ request }) => machineOf(request) === null && !isLook(request),
  );
  const warnings = warningsOf(view);
  const stuck = stuckOf(view);
  const unreadable = unreadableOf(view);
  if (warnings.length + alone.length + stuck.length + view.kept.length === 0 && unreadable === null)
    return null;
  return (
    <div className={className}>
      {warnings.map(({ crossing, line }) => (
        <Glass key={crossing}>
          <p className="host-warning" role="status">
            ⚠ {line}
          </p>
        </Glass>
      ))}
      {view.kept.map((kept) => (
        <StuckCard
          key={`${kept.crossing} ${kept.commit}`}
          line={keptAsideLine(kept)}
          button={panel.saw()}
          act={() =>
            void store.ask(
              { kind: "sawKeptAside", crossing: kept.crossing, isTalk: kept.commit === null },
              shownAs("", another()),
            )
          }
        />
      ))}
      {stuck.length > 1 ? (
        <StuckCard
          line={manyLine(stuck.length)}
          button={showsAll ? buttons.close() : forgetting.show()}
          act={() => setShowsAll(!showsAll)}
        />
      ) : null}
      {(showsAll || stuck.length === 1 ? stuck : []).map(({ stuck: one, line }) => (
        <StuckCard
          key={one.crossing}
          line={line}
          button={stuckButtons[one.may]()}
          act={() => void store.ask(unstick(one), shownOf(view, one))}
          other={
            one.may === "choose"
              ? {
                  button: panel.keepTheirs(),
                  act: () => void store.ask(unstick(one, "there"), shownOf(view, one)),
                }
              : null
          }
        />
      ))}
      {unreadable === null ? null : (
        <StuckCard
          line={unreadable}
          button={panel.setAside()}
          act={() => void store.ask({ kind: "setUnreadableAside" }, shownAs("", another()))}
        />
      )}
      {alone.map((errand) => (
        <ErrandCard key={errand.number} errand={errand} store={store} startsReading={false} />
      ))}
    </div>
  );
}

function Balloon({
  agent,
  computer,
  store,
  text,
  onClose,
}: {
  agent: HostAgent;
  computer: HostComputer;
  store: HostStore;
  text: string;
  onClose: () => void;
}) {
  const id = useId();
  const shown = shownAs(agent.name, computer.name);
  const send = () => {
    if (text.trim() === "") return;
    store.keepDraft(computer.machine, agent.id, "");
    void store.ask({ kind: "say", on: computer.machine, agent: agent.id, text }, shown);
    onClose();
  };
  return (
    <form
      className="message-balloon"
      onSubmit={(event) => {
        event.preventDefault();
        send();
      }}
      onKeyDown={(event) => {
        if (event.key === "Escape") onClose();
      }}
    >
      <label htmlFor={id}>{panel.messageTo({ agent: shown.agent })}</label>
      <textarea
        id={id}
        rows={4}
        autoFocus
        value={text}
        onChange={(event) => store.keepDraft(computer.machine, agent.id, event.target.value)}
        onKeyDown={(event) => {
          if (!sendsNow({ ...event, isComposing: event.nativeEvent.isComposing })) return;
          event.preventDefault();
          send();
        }}
      />
      <div className="message-buttons">
        <button type="button" className="capsule" onClick={onClose}>
          {buttons.close()}
        </button>
        <button
          type="submit"
          className="capsule primary"
          disabled={text.trim() === ""}
          title="Ctrl+Enter"
        >
          {panel.sendMessage()}
        </button>
      </div>
    </form>
  );
}

function StopCard({
  agent,
  there,
  onStop,
  onCancel,
}: {
  agent: string;
  there: string;
  onStop: () => void;
  onCancel: () => void;
}) {
  const title = panel.askStop({ agent, there });
  return (
    <Glass className="ask" label={title}>
      <h2 className="ask-title">{title}</h2>
      <p className="secondary">{panel.stopNote()}</p>
      <div className="ask-buttons">
        <button type="button" className="capsule" onClick={onCancel}>
          {buttons.cancel()}
        </button>
        <button type="button" className="capsule danger" onClick={onStop}>
          {panel.stopGo()}
        </button>
      </div>
    </Glass>
  );
}

function AgentRow({
  agent,
  computer,
  store,
  text,
  onBring,
  onAsk,
  isOld,
}: {
  agent: HostAgent;
  computer: HostComputer;
  store: HostStore;
  text: string;
  onBring: () => void;
  onAsk: Asks | undefined;
  isOld: boolean;
}) {
  const [open, setOpen] = useState<"message" | "stop" | null>(null);
  useAsking(open !== null, onAsk);
  const shown = shownAs(agent.name, computer.name);
  const button = (label: string, icon: ReactNode, onClick: () => void, disabled = false) => (
    <button
      type="button"
      className="capsule icon-only"
      aria-label={label}
      title={label}
      disabled={disabled || isOld || agent.isMoving}
      onClick={onClick}
    >
      {icon}
    </button>
  );
  return (
    <li className="host-row">
      <b title={shown.agent}>{shown.agent}</b>
      <span className="mono secondary">{clean(agent.project)}</span>
      <span className="secondary" title={panel.waiting()}>
        {agent.messagesWaiting > 0 ? `✉ ${agent.messagesWaiting}` : ""}
      </span>
      {agent.isMoving ? (
        <span className="secondary">{panel.moving()}</span>
      ) : (
        <span className={`pill ${shownTint(agent.shown)}`}>
          <ShownIcon shown={agent.shown} />
          {shownWords(agent.shown)}
        </span>
      )}
      {agent.kind === "unknown" ? (
        <span className="secondary" title={updateWords.hint}>
          {updateWords.agent}
        </span>
      ) : agent.inTerminal ? (
        <span className="secondary" title={panel.onlyThere()}>
          {panel.inTerminal()}
        </span>
      ) : (
        <span className="session-buttons">
          {button(panel.bring({ agent: shown.agent }), <ActionIcon name="toHere" />, onBring)}
          {button(panel.write({ agent: shown.agent }), <ActionIcon name="message" />, () =>
            setOpen(open === "message" ? null : "message"),
          )}
          {button(
            panel.stop({ agent: shown.agent }),
            <ActionIcon name="stop" />,
            () => setOpen("stop"),
            !agent.canStop,
          )}
        </span>
      )}
      {open === "message" ? (
        <Balloon
          agent={agent}
          computer={computer}
          store={store}
          text={text}
          onClose={() => setOpen(null)}
        />
      ) : null}
      {open === "stop" ? (
        <Modal onCancel={() => setOpen(null)}>
          <StopCard
            agent={shown.agent}
            there={shown.there}
            onCancel={() => setOpen(null)}
            onStop={() => {
              setOpen(null);
              void store.ask({ kind: "stop", on: computer.machine, agent: agent.id }, shown);
            }}
          />
        </Modal>
      ) : null}
    </li>
  );
}

function wordsOf(form: HostForm, there: string) {
  switch (form.kind) {
    case "open":
      return {
        title: panel.openTitle({ there }),
        note: panel.openNote({ there }),
        go: panel.openGo(),
      };
    case "bring": {
      const agent = clean(form.agent.name);
      return {
        title: panel.bring({ agent }),
        note: panel.bringNote({ agent, there }),
        go: panel.bringGo(),
      };
    }
    case "send": {
      const agent = clean(form.agent.name);
      return {
        title: panel.sendTitle({ agent, there }),
        note: panel.sendNote({ agent, there }),
        go: panel.sendGo(),
      };
    }
  }
}

export function HostFormCard({
  form,
  computer,
  store,
  presets,
  projects,
  chosen = firstPreset(presets),
  onClose,
}: {
  form: HostForm;
  computer: HostComputer;
  store: HostStore;
  presets: readonly HostPreset[];
  projects: readonly string[];
  chosen?: string;
  onClose: () => void;
}) {
  const [preset, setPreset] = useState(chosen);
  const [chose, setChose] = useState<string | null>(null);
  const [name, setName] = useState(form.kind === "open" ? "" : form.agent.name);
  const [message, setMessage] = useState("");
  const [takesCode, setTakesCode] = useState(true);
  const view = useHost(store);
  const words = wordsOf(form, clean(computer.name));
  const trimmed = name.trim();
  const problem = trimmed === "" ? null : nameProblem(trimmed, form.kind === "open");
  const on = computer.machine;
  const codeOn = form.kind === "bring" ? on : null;
  const codeOf =
    form.kind === "open" ? null : form.kind === "bring" ? form.agent.id : form.agent.sessionId;
  useEffect(() => {
    if (codeOf !== null) store.lookAtCode(codeOn, codeOf, computer.name);
  }, [store, codeOn, codeOf, computer.name]);
  const seen = codeOf === null ? undefined : (view.codes[codeKey(codeOn, codeOf)] ?? "looking");
  const folder = typeof seen === "object" && "seen" in seen ? seen.folder : "";
  const same = projects.find((one) => one.toLowerCase() === folder.toLowerCase());
  const made = folder !== "" && same === undefined;
  const named =
    form.kind === "bring" && projects.includes(form.agent.project) ? form.agent.project : same;
  const place = chose ?? (named === undefined ? (made ? "+" : "") : `=${named}`);
  const creates = place === "+" && takesCode;
  const project = place.startsWith("=") ? place.slice(1) : creates ? folder : null;
  const goesWith = takesCode && project !== null;
  const isLooking = takesCode && seen === "looking" && (project !== null || chose === null);
  const isComing = form.kind === "bring";
  const onlyReceives = isComing && computer.controls === false;
  const through =
    typeof seen === "object" && "seen" in seen ? seen.through.find((one) => one !== on) : undefined;
  const also = creates
    ? [
        makesLine(folder, computer.name, isComing),
        ...(onlyReceives || through !== undefined ? [codeWords.noAddress] : []),
      ]
    : onlyReceives
      ? [apartLine(computer.name)]
      : through === undefined
        ? []
        : [apartThroughLine(nameOf(view, through))];
  const go = () => {
    const code = goesWith && typeof seen === "object" && "seen" in seen ? { code: seen.seen } : {};
    const kind =
      form.kind === "open"
        ? (presets.find((one) => one.id === preset)?.kind ?? "claude")
        : form.kind === "bring"
          ? form.agent.kind
          : "claude";
    const landing = { kind, name: trimmed, preset, project, ...(creates ? { creates } : {}) };
    if (form.kind === "open") {
      const opening = { ...landing, message };
      void store.ask({ kind: "open", on, opening }, shownAs(trimmed, computer.name));
    } else {
      const shown = shownAs(form.agent.name, computer.name);
      void store.ask(
        form.kind === "bring"
          ? { kind: "bringHere", on, agent: form.agent.id, landing, ...code }
          : { kind: "sendAway", on, agent: form.agent.sessionId, landing, ...code },
        shown,
      );
    }
    onClose();
  };
  return (
    <Glass className="ask sheet" label={words.title}>
      <h2 className="ask-title">{words.title}</h2>
      <p className="secondary">{words.note}</p>
      <ul className="preset-rows">
        <Field title={panel.preset()}>
          <select
            aria-label={panel.preset()}
            value={preset}
            onChange={(event) => setPreset(event.target.value)}
          >
            {preset === "" ? <option value="">{panel.chooseOne()}</option> : null}
            {presets.map((one) => (
              <option key={one.id} value={one.id}>
                {clean(one.name)}
                {one.skipsPermissions ? "  ⚡" : ""}
              </option>
            ))}
          </select>
          {presets.find((one) => one.id === preset)?.skipsPermissions ? (
            <span className="host-warning">
              <SymbolIcon name="boltFill" /> {panel.noConfirm()}
            </span>
          ) : null}
        </Field>
        <Field title={panel.folder()}>
          <select
            aria-label={panel.folder()}
            value={place === "+" && !takesCode ? "" : place}
            onChange={(event) => setChose(event.target.value)}
          >
            <option value="">{panel.standard()}</option>
            {made && takesCode ? <option value="+">{newProjectLine(folder)}</option> : null}
            {projects.map((one) => (
              <option key={one} value={`=${one}`}>
                {clean(one)}
              </option>
            ))}
          </select>
        </Field>
        {seen === undefined ? null : (
          <CodeField
            seen={seen}
            hasFolder={place !== ""}
            isComing={isComing}
            also={also}
            takes={takesCode}
            onTakes={setTakesCode}
          />
        )}
        <Field title={panel.name()}>
          <input
            aria-label={panel.name()}
            value={name}
            onChange={(event) => setName(event.target.value)}
          />
          {problem ? <span className="host-warning">{problem}</span> : null}
        </Field>
        {form.kind === "open" ? (
          <Field title={panel.message()}>
            <textarea
              aria-label={panel.firstMessage()}
              rows={3}
              value={message}
              onChange={(event) => setMessage(event.target.value)}
            />
            <span className="secondary">{panel.optional()}</span>
          </Field>
        ) : null}
      </ul>
      <div className="ask-buttons">
        <button type="button" className="capsule" onClick={onClose}>
          {buttons.cancel()}
        </button>
        <button
          type="button"
          className="capsule primary"
          disabled={preset === "" || trimmed === "" || problem !== null || isLooking}
          onClick={go}
        >
          {words.go}
        </button>
      </div>
    </Glass>
  );
}

export type HostHere = {
  agents: readonly MyAgent[];
  presets: readonly HostPreset[];
  projects: readonly string[];
};

type PanelProps = {
  computer: HostComputer;
  store: HostStore;
  here: HostHere;
  startForm?: HostForm | null;
  startsReading?: boolean;
  chosen?: string;
  onForget?: () => void;
  home?: Leaving | null;
  entered?: string | null;
  asksToForget?: boolean;
  onAsk?: Asks;
  cut?: string | null;
  stopped?: Stopped | null;
  leaves?: readonly string[];
  showsUse?: boolean;
  onHere?: () => void;
};

export function nobodyLine(isListed: boolean, answers: boolean): string {
  if (!isListed) return panel.looking();
  return answers ? panel.onAndEmpty() : panel.empty();
}

export function oldLine(last: number, now: Date): string {
  const minutes = Math.floor((now.getTime() / 1000 - last) / 60);
  if (minutes < 1) return panel.oldLess();
  if (minutes < 60) return panel.oldMinutes({ count: minutes });
  if (minutes < 24 * 60) return panel.oldHours({ count: Math.floor(minutes / 60) });
  return panel.oldDays({ count: Math.floor(minutes / (24 * 60)) });
}

function useClock(isRunning: boolean): Date {
  const [now, setNow] = useState(() => new Date());
  useEffect(() => {
    if (!isRunning) return;
    return lookWhileShown(() => setNow(new Date()), documentPage, 20_000);
  }, [isRunning]);
  return now;
}

export function HostPanel(props: PanelProps) {
  return <OnePanel key={props.computer.machine} {...props} />;
}

function OnePanel({
  computer,
  store,
  here,
  startForm = null,
  startsReading = false,
  chosen,
  onForget,
  home = null,
  entered = null,
  asksToForget = false,
  onAsk,
  cut = null,
  stopped = null,
  leaves,
  showsUse = false,
  onHere,
}: PanelProps) {
  const [isForgetting, setForgetting] = useState(asksToForget);
  const view = useHost(store);
  const [form, setForm] = useState(startForm);
  useAsking(isForgetting || form !== null, onAsk);
  useEffect(() => store.watch(computer), [store, computer]);
  const { machine } = computer;
  const there = clean(computer.name);
  const stop = cut === null && stopped !== null ? stopOf(stopped, there) : null;
  const list = cut === null && stop === null ? view.lists[machine] : undefined;
  const problem = cut ?? stop?.line ?? view.problems[machine];
  const isLooking = view.looking.includes(machine);
  const isOld = list !== undefined && (!!problem || view.paths[machine]?.how === "none");
  const isQuiet = isOld && cut === null && stop === null && view.silent.includes(machine);
  const warning = isQuiet ? null : problem;
  const now = useClock(isOld);
  const presets = list ? openPresets(list) : [];
  const noPresets =
    list && presets.length < list.presets.length
      ? updateForPresetsLine(computer.name)
      : list?.presets.length === 0
        ? noPresetsLine(computer.system ?? null, computer.name)
        : null;
  const cannot = presets.length === 0 || view.withoutClaude.includes(machine);
  const mine = here.agents.length > 0 ? null : panel.noneToSend();
  return (
    <div className="host-panel">
      {view.errands
        .filter(({ request }) => machineOf(request) === machine && !isLook(request))
        .map((errand) => (
          <ErrandCard
            key={errand.number}
            errand={errand}
            store={store}
            startsReading={startsReading}
            onHere={onHere}
          />
        ))}
      <Glass label={there}>
        <div className="host-head">
          <span className="host-title">
            <b>{there}</b>
            {list && !isOld ? (
              <span className="secondary">
                {` · ${card.agents({ count: list.agents.length })}`}
              </span>
            ) : null}
          </span>
          <select
            className="capsule"
            aria-label={panel.send()}
            value=""
            disabled={cannot || mine !== null}
            title={noPresets ?? mine ?? panel.sendHelp({ there })}
            onChange={(event) => {
              const agent = here.agents.find((one) => one.sessionId === event.target.value);
              if (agent) setForm({ kind: "send", agent });
            }}
          >
            <option value="">{panel.send()}</option>
            {here.agents.map((one) => (
              <option key={one.sessionId} value={one.sessionId}>
                {clean(one.name)}
              </option>
            ))}
          </select>
          <button
            type="button"
            className="capsule"
            disabled={cannot}
            title={noPresets ?? panel.openHelp({ there })}
            onClick={() => setForm({ kind: "open" })}
          >
            <SymbolIcon name="plus" /> {panel.agent()}
          </button>
          {onForget ? (
            <button type="button" className="capsule" onClick={() => setForgetting(true)}>
              {forgetting.begin()}
            </button>
          ) : null}
        </div>
        {warning ? (
          <div className="host-problem">
            <span className="host-warning" role="status">
              ⚠ {stop === null ? <WithCommand line={warning} /> : warning}
            </span>
            {stop === null ? <CopyCommand line={warning} /> : null}
            {cut === null && stop?.tries !== false && !isOld ? (
              <button
                type="button"
                className="capsule"
                disabled={isLooking}
                onClick={() => store.look(computer)}
              >
                {buttons.again()}
              </button>
            ) : null}
          </div>
        ) : null}
        {stop?.next ? (
          <p className="host-next">
            {stop.next
              .split("`")
              .map((words, at) => (at % 2 === 0 ? words : <code key={words}>{words}</code>))}
          </p>
        ) : null}
        {noPresets ? (
          <div className="host-problem">
            <span className="secondary">
              <WithCommand line={noPresets} />
            </span>
            <CopyCommand line={noPresets} />
          </div>
        ) : null}
        {isOld ? (
          <div className="host-problem">
            <span className="secondary">{oldLine(view.listedAt[machine] ?? 0, now)}</span>
            <button
              type="button"
              className="capsule"
              disabled={isLooking}
              onClick={() => store.look(computer)}
            >
              {buttons.again()}
            </button>
          </div>
        ) : null}
        {list && list.agents.length > 0 ? (
          <ul className={isOld ? "host-rows is-old" : "host-rows"}>
            {list.agents.map((agent) => (
              <AgentRow
                key={agent.id}
                agent={agent}
                computer={computer}
                store={store}
                text={draftOf(view, machine, agent.id)}
                onAsk={onAsk}
                onBring={() => setForm({ kind: "bring", agent })}
                isOld={isOld}
              />
            ))}
          </ul>
        ) : list || !problem ? (
          <p className="secondary">{nobodyLine(list !== undefined, !problem)}</p>
        ) : null}
      </Glass>
      <UsedLine used={view.uses[machine]} name={there} startsOpen={showsUse} onAsk={onAsk} />
      {isForgetting && onForget ? (
        <ForgetAsk
          name={there}
          home={home}
          entered={entered}
          {...(leaves ? { leaves } : {})}
          onDone={() => setForgetting(false)}
          onForget={onForget}
        />
      ) : null}
      {form ? (
        <Modal onCancel={() => setForm(null)}>
          <HostFormCard
            form={form}
            computer={computer}
            store={store}
            presets={form.kind === "bring" ? here.presets : presets}
            projects={form.kind === "bring" ? here.projects : (list?.projects ?? [])}
            {...(chosen === undefined ? {} : { chosen })}
            onClose={() => setForm(null)}
          />
        </Modal>
      ) : null}
    </div>
  );
}
