import { useRef, useState, type ReactNode } from "react";
import type { Computer } from "../computer.ts";
import type { Owner } from "../host/accountStore.ts";
import type { Account } from "../host/people.ts";
import type { HostListed } from "../host/words.ts";
import type { Machine } from "../firstOpen/shapes.ts";
import { ComputerIcon } from "../shell/ComputerIcon.tsx";
import { Glass, Page } from "../shell/Glass.tsx";
import { HereBadge } from "../shell/HereBadge.tsx";
import { Modal } from "../shell/Modal.tsx";
import { Face } from "./Face.tsx";
import { photoProblems, readPhoto, type PhotoProblem } from "./photo.ts";
import {
  deletingWords,
  markedOf,
  notToldLine,
  providerName,
  rowsOf,
  type ProfileRow,
} from "./profile.ts";

export type ProfileActs = {
  onRename: (name: string) => void;
  onLeave: () => void;
  onSwitch: () => void;
  onRemove: (number: number) => void;
  onDelete: () => void;
  onKeep: () => void;
  onOpenProvider: () => void;
  photo?: PhotoActs;
};

export type PhotoActs = {
  now: string | null;
  hasAccountPhoto: boolean;
  onChoose: (photo: string) => void;
  onUseAccount: () => void;
  onRemove: () => void;
};

export type ProfileAsk = { at: "leave" } | { at: "switch" } | { at: "delete" } | { at: "removed" };

const icons: Record<Machine, string> = {
  note: "notebook",
  desk: "tower",
  server: "server",
  cloud: "server",
};

function PhotoButtons({ photo }: { photo: PhotoActs }) {
  const [problem, setProblem] = useState<PhotoProblem | null>(null);
  const field = useRef<HTMLInputElement>(null);
  async function choose(file: File | undefined) {
    if (file === undefined) return;
    const read = await readPhoto(file);
    if ("problem" in read) return setProblem(read.problem);
    setProblem(null);
    photo.onChoose(read.photo);
  }
  return (
    <div className="profile-photo">
      <input
        ref={field}
        type="file"
        accept="image/png,image/jpeg"
        hidden
        onChange={(event) => {
          void choose(event.target.files?.[0]);
          event.target.value = "";
        }}
      />
      <button type="button" className="capsule" onClick={() => field.current?.click()}>
        Trocar foto…
      </button>
      {photo.hasAccountPhoto ? (
        <button type="button" className="capsule" onClick={photo.onUseAccount}>
          Usar a da conta
        </button>
      ) : null}
      {photo.now === null ? null : (
        <button type="button" className="capsule" onClick={photo.onRemove}>
          Tirar a foto
        </button>
      )}
      {problem === null ? null : <p role="alert">{photoProblems[problem]}</p>}
    </div>
  );
}

function Nickname({
  owner,
  photo,
  onRename,
}: {
  owner: Owner;
  photo: PhotoActs | undefined;
  onRename: (name: string) => void;
}) {
  const [edited, setEdited] = useState<string | null>(null);
  const field = useRef<HTMLInputElement>(null);
  function keep() {
    const name = (edited ?? owner.name).trim();
    if (name !== "" && name !== owner.name) onRename(name);
    setEdited(null);
  }
  return (
    <Glass className="card profile-you" label="Apelido">
      <Face name={edited ?? owner.name} photo={photo?.now ?? null} />
      <label>
        <span className="callout">Apelido</span>
        <input
          ref={field}
          type="text"
          maxLength={40}
          value={edited ?? owner.name}
          onChange={(event) => setEdited(event.target.value)}
          onBlur={keep}
          onKeyDown={(event) => {
            if (event.key === "Enter") field.current?.blur();
          }}
        />
        <small className="secondary">É assim que a Bridge chama você neste computador.</small>
      </label>
      {photo ? <PhotoButtons photo={photo} /> : null}
    </Glass>
  );
}

function Computers({
  rows,
  here,
  onRemove,
}: {
  rows: ProfileRow[];
  here: Computer;
  onRemove: (number: number) => void;
}) {
  return (
    <Glass className="card settings" label="Computadores nesta conta">
      <h2>Computadores nesta conta</h2>
      <ul className="rows profile-computers">
        {rows.map((row) => (
          <li key={row.number}>
            <ComputerIcon kind={icons[row.drawn]} />
            <div>
              <b>{row.name}</b>
              <small className="secondary">{row.line}</small>
            </div>
            <span className="profile-end">
              {row.isYou ? (
                <HereBadge computer={here} />
              ) : (
                <span className={row.tag.isGood ? "pill green" : "pill gray"}>{row.tag.words}</span>
              )}
              {row.mayRemove ? (
                <button type="button" className="capsule" onClick={() => onRemove(row.number)}>
                  Não fui eu
                </button>
              ) : null}
            </span>
          </li>
        ))}
      </ul>
    </Glass>
  );
}

function Line({ title, says, children }: { title: string; says: string; children: ReactNode }) {
  return (
    <Glass className="card profile-line" label={title}>
      <div>
        <h2>{title}</h2>
        <p className="secondary callout">{says}</p>
      </div>
      {children}
    </Glass>
  );
}

export function SwitchAsk({
  onDone,
  onSwitch,
  onDelete = null,
}: {
  onDone: () => void;
  onSwitch: () => void;
  onDelete?: (() => void) | null;
}) {
  return (
    <Modal onCancel={onDone}>
      <Glass className="ask" label="Trocar de conta?">
        <h2 className="ask-title">Trocar de conta?</h2>
        <p className="ask-message">
          As pontes deste computador caem, e você junta os outros de novo com a conta nova. Os
          agentes continuam.
        </p>
        {onDelete ? (
          <p className="ask-message ask-note">
            Este é o único computador da conta antiga. Ela fica vazia no nosso servidor.
          </p>
        ) : null}
        <div className="ask-buttons">
          <button type="button" className="capsule" autoFocus onClick={onDone}>
            Cancelar
          </button>
          <button type="button" className="capsule danger" onClick={onSwitch}>
            Trocar de conta
          </button>
          {onDelete ? (
            <button type="button" className="capsule ask-aside" onClick={onDelete}>
              Apagar a conta antiga…
            </button>
          ) : null}
        </div>
      </Glass>
    </Modal>
  );
}

function Ask({
  ask,
  account,
  computers,
  here,
  owner,
  acts,
  onDone,
  onAsk,
}: {
  ask: ProfileAsk;
  account: Account;
  computers: readonly HostListed[];
  here: Computer;
  owner: Owner;
  acts: ProfileActs;
  onDone: () => void;
  onAsk: (ask: ProfileAsk) => void;
}) {
  const site = providerName[owner.provider];
  const then = (act: () => void) => () => {
    onDone();
    act();
  };
  if (ask.at === "removed") {
    return (
      <Modal onCancel={onDone}>
        <Glass className="ask" label="O computador saiu da sua conta">
          <h2 className="ask-title">O computador saiu da sua conta</h2>
          <p className="ask-message">
            Ele não tem ponte com este computador nem com os que estão ligados a este.
          </p>
          <p className="ask-message">
            <b>Alguém entrou na sua conta do {site}.</b> Se você não trocar a senha, essa pessoa
            entra de novo.
          </p>
          <ol className="ask-message ask-steps">
            <li>Troque a senha do {site}.</li>
            <li>Lá, desconecte os aparelhos que não conhece.</li>
          </ol>
          <div className="ask-buttons">
            <button type="button" className="capsule" onClick={onDone}>
              Agora não
            </button>
            <button
              type="button"
              className="capsule primary"
              autoFocus
              onClick={then(acts.onOpenProvider)}
            >
              Abrir o {site}
            </button>
          </div>
        </Glass>
      </Modal>
    );
  }
  if (ask.at === "leave") {
    return (
      <Modal onCancel={onDone}>
        <Glass className="ask" label="Sair da conta?">
          <h2 className="ask-title">Sair da conta?</h2>
          <p className="ask-message">
            Os seus outros computadores deixam de encontrar este até você entrar de novo. As pontes
            ficam guardadas, e os agentes abertos continuam.
          </p>
          <div className="ask-buttons">
            <button type="button" className="capsule" autoFocus onClick={onDone}>
              Cancelar
            </button>
            <button type="button" className="capsule danger" onClick={then(acts.onLeave)}>
              Sair
            </button>
          </div>
        </Glass>
      </Modal>
    );
  }
  if (ask.at === "switch") {
    const isAlone = account.machines.every(({ isYou }) => isYou);
    return (
      <SwitchAsk
        onDone={onDone}
        onSwitch={then(acts.onSwitch)}
        onDelete={isAlone ? () => onAsk({ at: "delete" }) : null}
      />
    );
  }
  const words = deletingWords(account);
  const notTold = notToldLine(account, computers, here);
  return (
    <Modal onCancel={onDone}>
      <Glass className="ask" label="Apagar a conta?">
        <h2 className="ask-title">Apagar a conta?</h2>
        <p className="ask-message">
          O servidor apaga o que guarda dela. Sem a conta, os seus computadores deixam de se
          encontrar, mesmo em casa. As pontes ficam guardadas e voltam quando eles entrarem de novo
          nela.
        </p>
        {notTold ? <p className="ask-message ask-note">{notTold}</p> : null}
        <p className="ask-message">
          <b>{words.first}</b> {words.rest}
        </p>
        <div className="ask-buttons">
          <button type="button" className="capsule" autoFocus onClick={onDone}>
            Cancelar
          </button>
          <button type="button" className="capsule danger" onClick={then(acts.onDelete)}>
            {words.yes}
          </button>
        </div>
      </Glass>
    </Modal>
  );
}

export function Profile({
  owner,
  account,
  computers,
  here,
  acts,
  problem = null,
  start = null,
  hasRemoved = false,
  busy = null,
  onSeen,
}: {
  owner: Owner;
  account: Account;
  computers: readonly HostListed[];
  here: Computer;
  acts: ProfileActs;
  problem?: string | null;
  start?: ProfileAsk | null;
  hasRemoved?: boolean;
  busy?: string | null;
  onSeen?: () => void;
}) {
  const [asked, setAsk] = useState(start);
  const ask: ProfileAsk | null = hasRemoved ? { at: "removed" } : asked;
  const [now] = useState(() => new Date());
  const site = providerName[owner.provider];
  const marked = markedOf(account, computers, here, owner.provider, now);
  return (
    <Page
      title="Perfil"
      lines={problem ? [{ text: problem, problem: true }] : busy ? [{ text: busy }] : []}
    >
      {marked ? (
        <Glass className="card profile-alert" tint="orange" label={marked.title}>
          <h2>{marked.title}</h2>
          <p>{marked.who}</p>
          {marked.cancel ? <p>{marked.cancel}</p> : null}
          {account.mayCancel ? (
            <button type="button" className="capsule primary" onClick={acts.onKeep}>
              Não apagar
            </button>
          ) : null}
        </Glass>
      ) : null}
      {account.hasNoOwner ? (
        <Glass className="card profile-alert" tint="orange" label="Esta conta está bloqueada">
          <h2>Esta conta está bloqueada</h2>
          <p>
            Dois computadores se esqueceram um ao outro. Troque a senha do {site}
            {marked ? "." : " e peça para apagar a conta: em 7 dias ela recomeça limpa."} Os que não
            foram esquecidos continuam ligados.
          </p>
          <div className="profile-buttons">
            <button type="button" className="capsule" onClick={acts.onOpenProvider}>
              Abrir o {site}
            </button>
            {marked ? null : (
              <button
                type="button"
                className="capsule quiet-danger"
                onClick={() => setAsk({ at: "delete" })}
              >
                Apagar a conta…
              </button>
            )}
          </div>
        </Glass>
      ) : null}
      <Nickname photo={acts.photo} owner={owner} onRename={acts.onRename} />
      <Line
        title={`Entrou com o ${site}`}
        says={`Ligue a verificação em duas etapas no ${site}, se ainda não ligou.`}
      >
        <span className="profile-buttons">
          <button type="button" className="capsule" onClick={() => setAsk({ at: "switch" })}>
            Trocar de conta…
          </button>
          <button type="button" className="capsule" onClick={() => setAsk({ at: "leave" })}>
            Sair…
          </button>
        </span>
      </Line>
      <Computers
        rows={rowsOf(account, computers, here, now)}
        here={here}
        onRemove={acts.onRemove}
      />
      {marked || account.hasNoOwner ? null : (
        <Line
          title="Apagar a conta"
          says="Tira do nosso servidor tudo o que ele guarda da sua conta."
        >
          <button
            type="button"
            className="capsule quiet-danger"
            onClick={() => setAsk({ at: "delete" })}
          >
            Apagar…
          </button>
        </Line>
      )}
      {ask ? (
        <Ask
          ask={ask}
          account={account}
          computers={computers}
          here={here}
          owner={owner}
          acts={acts}
          onDone={() => {
            setAsk(null);
            onSeen?.();
          }}
          onAsk={setAsk}
        />
      ) : null}
    </Page>
  );
}
