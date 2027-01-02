import { useRef, useState, type ReactNode } from "react";
import type { Computer } from "../computer.ts";
import type { Account, Provider, You } from "../host/people.ts";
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
  type AsksPresence,
  markedOf,
  notToldLine,
  providerName,
  providersOf,
  rowsOf,
  sitesOf,
  type ProfileRow,
} from "./profile.ts";
import { DeleteProof } from "./DeleteProof.tsx";
import { profileAsks, profileMarked, profilePage } from "../words/profile.ts";
import { buttons, tabs } from "../words/shared.ts";

export type ProfileActs = {
  onRename: (name: string) => void;
  onLeave: () => void;
  onSwitch: () => void;
  onRemove: (number: number) => void;
  onDelete: (provider: Provider) => void;
  asksPresence?: AsksPresence;
  onKeep: () => void;
  onOpenProvider: (provider: Provider) => void;
  photo: PhotoActs;
};

export type PhotoActs = {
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

function PhotoButtons({ owner, photo }: { owner: You; photo: PhotoActs }) {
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
        {profilePage.choosePhoto()}
      </button>
      {owner.hasAccountPhoto && !owner.usesAccountPhoto ? (
        <button type="button" className="capsule" onClick={photo.onUseAccount}>
          {profilePage.accountPhoto()}
        </button>
      ) : null}
      {owner.photo === null ? null : (
        <button type="button" className="capsule" onClick={photo.onRemove}>
          {profilePage.removePhoto()}
        </button>
      )}
      {problem === null ? null : <p role="alert">{photoProblems[problem]()}</p>}
    </div>
  );
}

function Nickname({
  owner,
  photo,
  onRename,
}: {
  owner: You;
  photo: PhotoActs;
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
    <Glass className="card profile-you" label={profilePage.nickname()}>
      <Face name={edited ?? owner.name} photo={owner.photo} />
      <label>
        <span className="callout">{profilePage.nickname()}</span>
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
        <small className="secondary">{profilePage.nicknameLine()}</small>
      </label>
      <PhotoButtons owner={owner} photo={photo} />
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
    <Glass className="card settings" label={profilePage.computers()}>
      <h2>{profilePage.computers()}</h2>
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
                  {profilePage.notMe()}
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
      <Glass className="ask" label={profileAsks.change()}>
        <h2 className="ask-title">{profileAsks.change()}</h2>
        <p className="ask-message">{profileAsks.changeSays()}</p>
        {onDelete ? <p className="ask-message ask-note">{profileAsks.changeAlone()}</p> : null}
        <div className="ask-buttons">
          <button type="button" className="capsule" autoFocus onClick={onDone}>
            {buttons.cancel()}
          </button>
          <button type="button" className="capsule danger" onClick={onSwitch}>
            {profileAsks.changeYes()}
          </button>
          {onDelete ? (
            <button type="button" className="capsule ask-aside" onClick={onDelete}>
              {profileAsks.deleteOld()}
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
  owner: You;
  acts: ProfileActs;
  onDone: () => void;
  onAsk: (ask: ProfileAsk) => void;
}) {
  const known = providersOf(owner.provider);
  const ofSite = sitesOf(owner.provider);
  const then = (act: () => void) => () => {
    onDone();
    act();
  };
  if (ask.at === "removed") {
    return (
      <Modal onCancel={onDone}>
        <Glass className="ask" label={profileAsks.removed()}>
          <h2 className="ask-title">{profileAsks.removed()}</h2>
          <p className="ask-message">{profileAsks.removedSays()}</p>
          <p className="ask-message">
            <b>{profileAsks.someone({ sites: ofSite })}</b> {profileAsks.someoneAgain()}
          </p>
          <ol className="ask-message ask-steps">
            <li>{profileAsks.changePassword({ sites: ofSite })}</li>
            <li>{profileAsks.dropOthers()}</li>
          </ol>
          <div className="ask-buttons">
            <button type="button" className="capsule" onClick={onDone}>
              {profileAsks.notNow()}
            </button>
            {known.map((one, at) => (
              <button
                key={one}
                type="button"
                className="capsule primary"
                autoFocus={at === 0}
                onClick={then(() => acts.onOpenProvider(one))}
              >
                {profilePage.open({ site: providerName[one] })}
              </button>
            ))}
          </div>
        </Glass>
      </Modal>
    );
  }
  if (ask.at === "leave") {
    return (
      <Modal onCancel={onDone}>
        <Glass className="ask" label={profileAsks.leave()}>
          <h2 className="ask-title">{profileAsks.leave()}</h2>
          <p className="ask-message">{profileAsks.leaveSays()}</p>
          <div className="ask-buttons">
            <button type="button" className="capsule" autoFocus onClick={onDone}>
              {buttons.cancel()}
            </button>
            <button type="button" className="capsule danger" onClick={then(acts.onLeave)}>
              {profileAsks.leaveYes()}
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
      <Glass className="ask" label={profileAsks.delete()}>
        <h2 className="ask-title">{profileAsks.delete()}</h2>
        <p className="ask-message">{profileAsks.deleteSays()}</p>
        {notTold ? <p className="ask-message ask-note">{notTold}</p> : null}
        <p className="ask-message">
          <b>{words.first}</b> {words.rest}
        </p>
        <DeleteProof asks={acts.asksPresence} />
        <div className="ask-buttons">
          <button type="button" className="capsule" autoFocus onClick={onDone}>
            {buttons.cancel()}
          </button>
          {known.map((one) => (
            <button
              key={one}
              type="button"
              className="capsule danger"
              onClick={then(() => acts.onDelete(one))}
            >
              {owner.provider === null ? words.yesWith({ site: providerName[one] }) : words.yes}
            </button>
          ))}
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
  owner: You;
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
  const marked = markedOf(account, computers, here, owner.provider, now);
  return (
    <Page
      title={tabs.profile()}
      lines={problem ? [{ text: problem, problem: true }] : busy ? [{ text: busy }] : []}
    >
      {marked ? (
        <Glass className="card profile-alert" tint="orange" label={marked.title}>
          <h2>{marked.title}</h2>
          <p>{marked.who}</p>
          {marked.cancel ? <p>{marked.cancel}</p> : null}
          {account.mayCancel ? (
            <button type="button" className="capsule primary" onClick={acts.onKeep}>
              {profileMarked.keep()}
            </button>
          ) : null}
        </Glass>
      ) : null}
      {account.hasNoOwner ? (
        <Glass className="card profile-alert" tint="orange" label={profilePage.blocked()}>
          <h2>{profilePage.blocked()}</h2>
          <p>
            {marked
              ? profilePage.blockedMarked({ sites: sitesOf(owner.provider) })
              : profilePage.blockedAsk({ sites: sitesOf(owner.provider) })}
          </p>
          <div className="profile-buttons">
            {providersOf(owner.provider).map((one) => (
              <button
                key={one}
                type="button"
                className="capsule"
                onClick={() => acts.onOpenProvider(one)}
              >
                {profilePage.open({ site: providerName[one] })}
              </button>
            ))}
            {marked ? null : (
              <button
                type="button"
                className="capsule quiet-danger"
                onClick={() => setAsk({ at: "delete" })}
              >
                {profilePage.deleteIt()}
              </button>
            )}
          </div>
        </Glass>
      ) : null}
      <Nickname photo={acts.photo} owner={owner} onRename={acts.onRename} />
      <Line
        title={
          owner.provider === null
            ? profilePage.yours()
            : profilePage.signedInWith({ site: providerName[owner.provider] })
        }
        says={profilePage.twoSteps({ sites: sitesOf(owner.provider, "inSite") })}
      >
        <span className="profile-buttons">
          <button type="button" className="capsule" onClick={() => setAsk({ at: "switch" })}>
            {profilePage.change()}
          </button>
          <button type="button" className="capsule" onClick={() => setAsk({ at: "leave" })}>
            {profilePage.leave()}
          </button>
        </span>
      </Line>
      <Computers
        rows={rowsOf(account, computers, here, now)}
        here={here}
        onRemove={acts.onRemove}
      />
      {marked || account.hasNoOwner ? null : (
        <Line title={profilePage.deleteAccount()} says={profilePage.deleteLine()}>
          <button
            type="button"
            className="capsule quiet-danger"
            onClick={() => setAsk({ at: "delete" })}
          >
            {profilePage.delete()}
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
