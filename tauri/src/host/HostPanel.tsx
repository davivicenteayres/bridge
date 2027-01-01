import { CodeField, Field, ReadOrders } from "./HostCode.tsx";
import { CopyCommand, WithCommand } from "./Command.tsx";
import { useAsking, type Asks } from "./homeComputer.ts";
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

function ErrandCard({
  errand,
  store,
  startsReading,
}: {
  errand: Errand;
  store: HostStore;
  startsReading: boolean;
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
            Continuar
          </button>
        ) : null}
        {mayTryAgain(errand) ? (
          <button
            type="button"
            className="capsule primary"
            onClick={() => void store.tryAgain(errand)}
          >
            Tentar de novo
          </button>
        ) : null}
        <button
          type="button"
          className="capsule"
          onClick={() => (over ? store.dismiss(errand.number) : store.cancel(errand.number))}
        >
          {over ? "Ok" : "Cancelar"}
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
  turnOn: "Ligar",
  turnOnAnyway: "Ligar aqui mesmo assim",
  cancel: "Cancelar a mudança",
  takeBack: "Ligar aqui",
  choose: "Ficar com o daqui",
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
          button="Já vi"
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
          button={showsAll ? "Fechar" : "Ver"}
          act={() => setShowsAll(!showsAll)}
        />
      ) : null}
      {(showsAll || stuck.length === 1 ? stuck : []).map(({ stuck: one, line }) => (
        <StuckCard
          key={one.crossing}
          line={line}
          button={stuckButtons[one.may]}
          act={() => void store.ask(unstick(one), shownOf(view, one))}
          other={
            one.may === "choose"
              ? {
                  button: "Ficar com o de lá",
                  act: () => void store.ask(unstick(one, "there"), shownOf(view, one)),
                }
              : null
          }
        />
      ))}
      {unreadable === null ? null : (
        <StuckCard
          line={unreadable}
          button="Deixar de lado"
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
      <label htmlFor={id}>Mensagem pra {shown.agent}</label>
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
          Fechar
        </button>
        <button
          type="submit"
          className="capsule primary"
          disabled={text.trim() === ""}
          title="Ctrl+Enter"
        >
          Enviar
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
  const title = `Parar “${agent}” em ${there}?`;
  return (
    <Glass className="ask" label={title}>
      <h2 className="ask-title">{title}</h2>
      <p className="secondary">Ele para agora. A conversa fica guardada.</p>
      <div className="ask-buttons">
        <button type="button" className="capsule" onClick={onCancel}>
          Cancelar
        </button>
        <button type="button" className="capsule danger" onClick={onStop}>
          Parar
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
}: {
  agent: HostAgent;
  computer: HostComputer;
  store: HostStore;
  text: string;
  onBring: () => void;
  onAsk: Asks | undefined;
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
      disabled={disabled || agent.isMoving}
      onClick={onClick}
    >
      {icon}
    </button>
  );
  return (
    <li className="host-row">
      <b title={shown.agent}>{shown.agent}</b>
      <span className="mono secondary">{clean(agent.project)}</span>
      <span className="secondary" title="Mensagens esperando ele terminar">
        {agent.messagesWaiting > 0 ? `✉ ${agent.messagesWaiting}` : ""}
      </span>
      {agent.isMoving ? (
        <span className="secondary">mudando de computador</span>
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
        <span className="secondary" title="Só dá pra mexer nele no terminal onde está aberto">
          num terminal
        </span>
      ) : (
        <span className="session-buttons">
          {button(`Trazer “${shown.agent}” pra cá`, <ActionIcon name="toHere" />, onBring)}
          {button(`Mandar mensagem a “${shown.agent}”`, <ActionIcon name="message" />, () =>
            setOpen(open === "message" ? null : "message"),
          )}
          {button(
            `Parar “${shown.agent}”`,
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
        title: `Novo agente em ${there}`,
        note: `Abre em segundo plano em ${there}, com um preset e uma pasta de lá.`,
        go: "Abrir",
      };
    case "bring": {
      const agent = clean(form.agent.name);
      return {
        title: `Trazer “${agent}” pra cá`,
        note: `“${agent}” vai parar em ${there} e continuar aqui, na mesma conversa.`,
        go: "Trazer",
      };
    }
    case "send": {
      const agent = clean(form.agent.name);
      return {
        title: `Levar “${agent}” para ${there}`,
        note: `“${agent}” vai parar aqui e continuar em ${there}, na mesma conversa.`,
        go: "Levar",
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
        <Field title="Preset">
          <select
            aria-label="Preset"
            value={preset}
            onChange={(event) => setPreset(event.target.value)}
          >
            {preset === "" ? <option value="">Escolha um</option> : null}
            {presets.map((one) => (
              <option key={one.id} value={one.id}>
                {clean(one.name)}
                {one.skipsPermissions ? "  ⚡" : ""}
              </option>
            ))}
          </select>
          {presets.find((one) => one.id === preset)?.skipsPermissions ? (
            <span className="host-warning">
              <SymbolIcon name="boltFill" /> Age sem pedir confirmação
            </span>
          ) : null}
        </Field>
        <Field title="Pasta">
          <select
            aria-label="Pasta"
            value={place === "+" && !takesCode ? "" : place}
            onChange={(event) => setChose(event.target.value)}
          >
            <option value="">Pasta padrão</option>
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
        <Field title="Nome">
          <input aria-label="Nome" value={name} onChange={(event) => setName(event.target.value)} />
          {problem ? <span className="host-warning">{problem}</span> : null}
        </Field>
        {form.kind === "open" ? (
          <Field title="Mensagem">
            <textarea
              aria-label="Mensagem inicial"
              rows={3}
              value={message}
              onChange={(event) => setMessage(event.target.value)}
            />
            <span className="secondary">Opcional. Vazia, o agente abre e espera.</span>
          </Field>
        ) : null}
      </ul>
      <div className="ask-buttons">
        <button type="button" className="capsule" onClick={onClose}>
          Cancelar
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
};

export function nobodyLine(isListed: boolean, answers: boolean): string {
  if (!isListed) return "Procurando os agentes…";
  return answers ? "Ligada. Nenhum agente aberto." : "Nenhum agente aberto.";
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
  const presets = list ? openPresets(list) : [];
  const noPresets =
    list && presets.length < list.presets.length
      ? updateForPresetsLine(computer.name)
      : list?.presets.length === 0
        ? noPresetsLine(computer.system ?? null, computer.name)
        : null;
  const cannot = presets.length === 0 || view.withoutClaude.includes(machine);
  const mine = here.agents.length > 0 ? null : "Nenhum agente daqui pode ir agora";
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
          />
        ))}
      <Glass label={there}>
        <div className="host-head">
          <span className="host-title">
            <b>{there}</b>
            {list ? (
              <span className="secondary">
                {` · ${list.agents.length} ${list.agents.length === 1 ? "agente" : "agentes"}`}
              </span>
            ) : null}
          </span>
          <select
            className="capsule"
            aria-label="Levar daqui"
            value=""
            disabled={cannot || mine !== null}
            title={noPresets ?? mine ?? `Leva um agente deste computador para ${there}`}
            onChange={(event) => {
              const agent = here.agents.find((one) => one.sessionId === event.target.value);
              if (agent) setForm({ kind: "send", agent });
            }}
          >
            <option value="">Levar daqui</option>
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
            title={noPresets ?? `Abre um agente em ${there}`}
            onClick={() => setForm({ kind: "open" })}
          >
            <SymbolIcon name="plus" /> Agente
          </button>
          {onForget ? (
            <button type="button" className="capsule" onClick={() => setForgetting(true)}>
              Esquecer…
            </button>
          ) : null}
        </div>
        {problem ? (
          <div className="host-problem">
            <span className="host-warning" role="status">
              ⚠ {stop === null ? <WithCommand line={problem} /> : problem}
            </span>
            {stop === null ? <CopyCommand line={problem} /> : null}
            {cut === null && stop?.tries !== false ? (
              <button
                type="button"
                className="capsule"
                disabled={isLooking}
                onClick={() => store.look(computer)}
              >
                Tentar de novo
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
        {list && list.agents.length > 0 ? (
          <ul className="host-rows">
            {list.agents.map((agent) => (
              <AgentRow
                key={agent.id}
                agent={agent}
                computer={computer}
                store={store}
                text={draftOf(view, machine, agent.id)}
                onAsk={onAsk}
                onBring={() => setForm({ kind: "bring", agent })}
              />
            ))}
          </ul>
        ) : list || !problem ? (
          <p className="secondary">{nobodyLine(list !== undefined, !problem)}</p>
        ) : null}
      </Glass>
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
