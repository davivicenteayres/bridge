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
};

function BuildCard({ build, moves, marked }: { build: BuildLine; moves: Moves; marked: boolean }) {
  const busy = moves.running;
  return (
    <Glass
      className={marked ? "card request-build marked" : "card request-build"}
      tint="orange"
      label={`Pedido de build do @${build.from}`}
    >
      {marked ? <p className="marked-note">{requestTexts.fromAlert}</p> : null}
      <p>
        <b>@{build.from}</b> pede pra rodar <code>{build.command}</code> no {build.repo}.
      </p>
      <dl className="request-rows">
        <dt>Commit</dt>
        <dd>
          <code>{build.commit}</code>
        </dd>
        <dt>Canal</dt>
        <dd>{build.channel}</dd>
        {build.task ? (
          <>
            <dt>Tarefa</dt>
            <dd>{build.task}</dd>
          </>
        ) : null}
      </dl>
      <p className="secondary">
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
