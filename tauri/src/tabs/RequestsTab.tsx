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
    "A Bridge do Mac não está atendendo pedidos de build. Ligue “Atender pedidos” na aba Pedidos do Mac, ou atualize a Bridge do Mac.",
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

function BuildCard({ build, moves, marked }: { build: BuildLine; moves: Moves; marked: boolean }) {
  const busy = moves.running;
  const task = taskLine(build);
  return (
    <Glass
      className={marked ? "card request-build marked" : "card request-build"}
      tint="pink"
      label={`Pedido de build do @${build.from}`}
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
}: {
  mac: MacView | null;
  moves?: Moves;
  marked?: string | null;
}) {
  const lines = [{ text: requestTexts.lead }];
  const builds = mac?.builds;
  return (
    <Page title="Pedidos" lines={lines}>
      {mac === null || mac.link === "notLinked" ? (
        <Empty text={mac?.problem ?? requestTexts.notLinked} />
      ) : builds === null || builds === undefined ? (
        <Empty text={requestTexts.notServed} />
      ) : builds.length === 0 ? (
        <Empty text={requestTexts.none} detail={requestTexts.noneDetail} />
      ) : (
        builds.map((build) => (
          <BuildCard
            key={build.request}
            build={build}
            moves={moves}
            marked={build.request === marked}
          />
        ))
      )}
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
