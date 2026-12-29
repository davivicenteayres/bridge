import { useEffect, useState } from "react";
import type { BuildLine, MacView } from "../mac/macView.ts";
import { useSharedMacView } from "../mac/MacViewProvider.tsx";
import { MoveNoteLine } from "../mac/MoveNoteLine.tsx";
import { noMoves, useMacMoves, type Moves } from "../mac/moves.ts";
import { Glass, Page } from "../shell/Glass.tsx";

export const requestTexts = {
  lead: "Builds que os agentes pedem pro Mac: aprove ou negue daqui, com o Windows Hello.",
  none: "Nenhum pedido agora.",
  noneDetail:
    "Quando um agente pedir um build ao Mac, o pedido aparece aqui enquanto o Touch ID espera.",
  notLinked: "Os pedidos de build do Mac aparecem aqui quando as duas Bridges estiverem ligadas.",
  notServed:
    "A Bridge do Mac não está atendendo pedidos de build. É opcional, só pra quem usa o Kiwi Channels. Pra ligar, use “Atender pedidos” na aba Pedidos do Mac, ou atualize a Bridge do Mac.",
  approve: "Aprovar",
  deny: "Negar",
  alsoMac: "O Touch ID do Mac também pode responder: vale o primeiro.",
  fromAlert: "Veio do aviso",
  title: "Um agente pede um build no Mac",
  subtitle: "Confira e aprove com o Windows Hello",
  runsAs: "usuário kiwibuild (sem acesso aos teus arquivos)",
};

function HelloIcon() {
  return (
    <svg
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.8"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d="M4 8V6a2 2 0 0 1 2-2h2" />
      <path d="M16 4h2a2 2 0 0 1 2 2v2" />
      <path d="M20 16v2a2 2 0 0 1-2 2h-2" />
      <path d="M8 20H6a2 2 0 0 1-2-2v-2" />
      <path d="M9 9.5v1" />
      <path d="M15 9.5v1" />
      <path d="M8.5 14.5a5 5 0 0 0 7 0" />
    </svg>
  );
}

function project(build: BuildLine): string {
  return build.repo === build.channel ? build.repo : `${build.repo} · canal ${build.channel}`;
}

function taskLine(build: BuildLine): string | null {
  const parts = [build.task, build.branch === null ? null : `branch ${build.branch}`];
  const line = parts.filter((part) => part !== null).join(" · ");
  return line === "" ? null : line;
}

export const LEAVE_MS = 350;

export type Shown = { build: BuildLine; leaving: boolean };

export type Later = (then: () => void, ms: number) => () => void;

export type Leaving = { later: Later; reduced: () => boolean };

const realLeaving: Leaving = {
  later: (then, ms) => {
    const timer = setTimeout(then, ms);
    return () => clearTimeout(timer);
  },
  reduced: () =>
    typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches,
};

const NO_BUILDS: readonly BuildLine[] = [];

export function nextShown(
  shown: readonly Shown[],
  builds: readonly BuildLine[],
  reduced: boolean,
): Shown[] {
  const live = new Set(builds.map((build) => build.request));
  const next: Shown[] = builds.map((build) => ({ build, leaving: false }));
  if (reduced) return next;
  for (const [at, each] of shown.entries()) {
    if (!live.has(each.build.request))
      next.splice(Math.min(at, next.length), 0, { build: each.build, leaving: true });
  }
  return next;
}

export function leaveLater(
  shown: readonly Shown[],
  later: Later,
  drop: (requests: readonly string[]) => void,
): (() => void) | undefined {
  const going = shown.filter((each) => each.leaving).map((each) => each.build.request);
  if (going.length === 0) return undefined;
  return later(() => drop(going), LEAVE_MS);
}

function withoutGone(shown: readonly Shown[], going: readonly string[]): Shown[] {
  return shown.filter((each) => !(each.leaving && going.includes(each.build.request)));
}

function useShown(builds: readonly BuildLine[], leaving: Leaving): Shown[] {
  const [seen, setSeen] = useState(builds);
  const [shown, setShown] = useState(() => nextShown([], builds, true));
  if (seen !== builds) {
    setSeen(builds);
    setShown(nextShown(shown, builds, leaving.reduced()));
  }
  useEffect(
    () => leaveLater(shown, leaving.later, (going) => setShown((now) => withoutGone(now, going))),
    [shown, leaving],
  );
  return shown;
}

export function BuildCard({
  build,
  moves,
  marked,
  leaving = false,
}: {
  build: BuildLine;
  moves: Moves;
  marked: boolean;
  leaving?: boolean;
}) {
  const busy = moves.running;
  const task = taskLine(build);
  const classes = ["card request-build", marked ? "marked" : null, leaving ? "leaving" : null];
  return (
    <Glass
      className={classes.filter(Boolean).join(" ")}
      tint="pink"
      label={`Pedido de build do @${build.from}`}
      gone={leaving}
    >
      <div className="request-body">
        {marked ? <p className="marked-note">{requestTexts.fromAlert}</p> : null}
        <div className="request-badge">
          <HelloIcon />
        </div>
        <div className="request-heading">
          <h2>{requestTexts.title}</h2>
          <p className="secondary">{requestTexts.subtitle}</p>
        </div>
        <dl className="request-rows">
          <dt>Comando</dt>
          <dd>
            <code className="request-command">{build.run ?? build.command}</code>
          </dd>
          <dt>Projeto</dt>
          <dd>{project(build)}</dd>
          {task === null ? null : (
            <>
              <dt>Tarefa</dt>
              <dd>{task}</dd>
            </>
          )}
          <dt>Commit</dt>
          <dd>
            <code>{build.commit}</code>
            {build.subject === null ? null : <span> · {build.subject}</span>}
          </dd>
          <dt>Pedido por</dt>
          <dd>
            @{build.from} no Windows{build.asked === null ? "" : ` · ${build.asked}`}
          </dd>
          <dt>Roda como</dt>
          <dd>{requestTexts.runsAs}</dd>
        </dl>
        <p className="secondary request-foot">
          {build.waits}. {requestTexts.alsoMac}
        </p>
        <div className="buttons">
          <button
            type="button"
            className="capsule"
            disabled={busy || !moves.can("denyBuild")}
            onClick={() => moves.run("denyBuild", [build.request])}
          >
            {requestTexts.deny}
          </button>
          <button
            type="button"
            className="capsule primary"
            disabled={busy || !moves.can("approveBuild")}
            onClick={() => moves.run("approveBuild", [build.request])}
          >
            {requestTexts.approve}
          </button>
        </div>
      </div>
    </Glass>
  );
}

function Empty({ text, detail }: { text: string; detail?: string }) {
  return (
    <Glass className="card">
      <p className="secondary">{text}</p>
      {detail ? <p className="secondary">{detail}</p> : null}
    </Glass>
  );
}

export function RequestsTab({
  mac,
  moves = noMoves,
  marked = null,
  leaving = realLeaving,
}: {
  mac: MacView | null;
  moves?: Moves;
  marked?: string | null;
  leaving?: Leaving;
}) {
  const lines = [{ text: requestTexts.lead }];
  const linked = mac !== null && mac.link !== "notLinked";
  const builds = linked ? mac.builds : null;
  const shown = useShown(builds ?? NO_BUILDS, leaving);
  const waiting = shown.some((each) => !each.leaving);
  return (
    <Page title="Pedidos" lines={lines}>
      <div className="request-list">
        {shown.map((each) => (
          <BuildCard
            key={each.build.request}
            build={each.build}
            moves={each.leaving ? noMoves : moves}
            marked={!each.leaving && each.build.request === marked}
            leaving={each.leaving}
          />
        ))}
        {waiting ? null : !linked ? (
          <Empty text={mac?.problem ?? requestTexts.notLinked} />
        ) : builds === null || builds === undefined ? (
          <Empty text={requestTexts.notServed} />
        ) : (
          <Empty text={requestTexts.none} detail={requestTexts.noneDetail} />
        )}
      </div>
      <MoveNoteLine moves={moves} />
    </Page>
  );
}

export function waitingBuilds(mac: MacView | null): number {
  return mac?.builds?.length ?? 0;
}

export function LiveRequestsTab({ marked = null }: { marked?: string | null }) {
  const mac = useSharedMacView();
  const moves = useMacMoves(mac?.link ?? null);
  return <RequestsTab mac={mac} moves={moves} marked={marked} />;
}
