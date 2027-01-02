import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState, useSyncExternalStore } from "react";
import type { Computer } from "../computer.ts";
import type {
  AccountStore,
  AccountView,
  Login,
  LoginFailure,
  Silent,
} from "../host/accountStore.ts";
import type { Provider, You } from "../host/people.ts";
import type { HostListed } from "../host/words.ts";
import { Glass, Page } from "../shell/Glass.tsx";
import { atMost, documentPage, lookWhileShown } from "../shell/looking.ts";
import { Face } from "./Face.tsx";
import { Profile, SwitchAsk } from "./Profile.tsx";
import { standingLine } from "../ponte/hub.ts";
import { offeredUntold, useLogins } from "../host/logins.ts";
import { closedLine, isBehind, loginLines, providerName, refusalLine } from "./profile.ts";
import { profileAsks, profilePage } from "../words/profile.ts";
import { buttons, tabs } from "../words/shared.ts";

export const useAccount = (store: AccountStore): AccountView =>
  useSyncExternalStore(store.subscribe, store.read, store.read);

const presenceIsMissing = () => invoke<boolean>("presence_is_missing");

const run = (command: string, what?: Record<string, unknown>) => {
  invoke(command, what).catch(() => {});
};

export function loginSays(login: Login): string[] {
  if (login.at === "asking") return [profilePage.opening({ site: providerName[login.with] })];
  return login.at === "browser" ? [profilePage.inBrowser()] : loginLines(login.failure, login.with);
}

export const mayNeedTheLog = ({ why, times }: LoginFailure): boolean =>
  times > 1 && ["lost", "noPage", "noPort"].includes(why);

function LoginSays({ login }: { login: Login }) {
  return (
    <div role="status">
      {loginSays(login).map((line) => (
        <p key={line}>{line}</p>
      ))}
    </div>
  );
}

export function Enter({
  login,
  logins = ["github", "google"],
  closed = null,
  hasLeftOld = null,
  standing = null,
  onEnter,
  onGiveUp,
  onSwitch,
  onOpenLog,
}: {
  login: Login | null;
  logins?: readonly Provider[];
  closed?: string | null;
  hasLeftOld?: boolean | null;
  standing?: string | null;
  onEnter: (provider: Provider) => void;
  onGiveUp: () => void;
  onSwitch: () => void;
  onOpenLog: () => void;
}) {
  const [isSwitching, setSwitching] = useState(false);
  const isGoing = login !== null && login.at !== "failed";
  const failure = login?.at === "failed" ? login.failure : null;
  return (
    <Page title={tabs.profile()} lines={[]}>
      {hasLeftOld === null ? null : (
        <Glass className="card profile-alert" label={profilePage.leftOld()}>
          <h2>{profilePage.leftOld()}</h2>
          <p>
            {hasLeftOld ? "" : `${profilePage.stillListed()} `}
            {profilePage.forgetFirst()}
          </p>
        </Glass>
      )}
      <Glass className="card profile-alert" label={profilePage.enterYours()}>
        <h2>{profilePage.sameAccount()}</h2>
        {standing ? <p>{standing}</p> : null}
        <p>{profilePage.without()}</p>
        {closed ? <p>{closed}</p> : null}
        {login ? <LoginSays login={login} /> : null}
        <div className="profile-buttons">
          {isGoing ? (
            <button type="button" className="capsule" onClick={onGiveUp}>
              {buttons.cancel()}
            </button>
          ) : (
            logins.map((provider) => (
              <button
                key={provider}
                type="button"
                className="capsule"
                onClick={() => onEnter(provider)}
              >
                {profilePage.enterWith({ site: providerName[provider] })}
              </button>
            ))
          )}
          {failure?.why === "inAnotherAccount" ? (
            <button type="button" className="capsule" onClick={() => setSwitching(true)}>
              {profilePage.change()}
            </button>
          ) : null}
          {failure !== null && mayNeedTheLog(failure) ? (
            <button type="button" className="capsule" onClick={onOpenLog}>
              {profilePage.openLog()}
            </button>
          ) : null}
        </div>
      </Glass>
      {isSwitching ? (
        <SwitchAsk
          onDone={() => setSwitching(false)}
          onSwitch={() => {
            setSwitching(false);
            onSwitch();
          }}
        />
      ) : null}
    </Page>
  );
}

const silentLine: Record<Silent, () => string> = {
  server: profilePage.noServer,
  here: profilePage.notOpened,
};

export function Away({
  owner,
  silent,
  isLooking,
  onLook,
}: {
  owner: You;
  silent: Silent;
  isLooking: boolean;
  onLook: () => void;
}) {
  return (
    <Page title={tabs.profile()} lines={[{ text: silentLine[silent]() }]}>
      <Glass className="card profile-you profile-away" label={profilePage.you()}>
        <Face name={owner.name} photo={owner.photo} />
        <b>{owner.name === "" ? profilePage.yours() : owner.name}</b>
        <button type="button" className="capsule" disabled={isLooking} onClick={onLook}>
          {buttons.again()}
        </button>
      </Glass>
    </Page>
  );
}

const LOOKS_AGAIN = 15_000;
const LOOKS_FOR_THE_BRIDGE = 8;

type EnterProps = Parameters<typeof Enter>[0];

function LiveEnter({
  entered,
  ...rest
}: Omit<EnterProps, "logins" | "closed"> & { entered: Provider | null }) {
  const logins = useLogins(true);
  return <Enter {...rest} logins={logins ?? offeredUntold} closed={closedLine(entered, logins)} />;
}

export function LiveProfile({
  store,
  computers,
  here,
}: {
  store: AccountStore;
  computers: readonly HostListed[];
  here: Computer;
}) {
  const view = useAccount(store);
  useEffect(() => store.look(), [store]);
  useEffect(() => {
    if (view.silent === null) return;
    return lookWhileShown(() => store.look(), documentPage, LOOKS_AGAIN);
  }, [store, view.silent]);
  const behind = view.account !== null && isBehind(view.account, computers);
  useEffect(() => {
    if (!behind) return;
    const look = atMost(LOOKS_FOR_THE_BRIDGE, () => store.look());
    return lookWhileShown(look, documentPage, LOOKS_AGAIN);
  }, [store, behind]);
  if (view.account === null && view.isIn !== false && view.silent !== null)
    return (
      <Away
        owner={view.you}
        silent={view.silent}
        isLooking={view.isLooking}
        onLook={() => store.look()}
      />
    );
  if (view.account === null && view.isIn !== false)
    return (
      <Page title={tabs.profile()} lines={[{ text: profilePage.talking() }]}>
        {null}
      </Page>
    );
  const standing = computers.length > 0 ? standingLine(view.standing) : null;
  if (view.account === null)
    return (
      <LiveEnter
        entered={view.you.provider}
        login={view.login}
        hasLeftOld={view.done?.kind === "switched" ? view.done.hasLeft : null}
        standing={standing}
        onEnter={(provider) => store.login(provider)}
        onGiveUp={() => store.giveUp("login")}
        onSwitch={() => store.do({ kind: "switchAccount" })}
        onOpenLog={() => run("open_log")}
      />
    );
  const failed = view.login?.at === "failed" ? view.login : null;
  const refused = view.refused ? refusalLine(view.refused) : null;
  return (
    <Profile
      owner={view.you}
      account={view.account}
      computers={computers}
      here={here}
      problem={refused ?? (failed ? loginLines(failed.failure, failed.with).join(" ") : standing)}
      busy={
        view.isConfirming
          ? profileAsks.waits()
          : view.isInBrowser
            ? profilePage.inBrowser()
            : view.doing === null
              ? null
              : profilePage.talking()
      }
      hasRemoved={view.done?.kind === "removed"}
      onSeen={() => store.dismiss()}
      acts={{
        onRename: (name) => store.rename(name),
        onLeave: () => store.do({ kind: "logout" }),
        onSwitch: () => store.do({ kind: "switchAccount" }),
        onRemove: (number) => store.do({ kind: "wasNotMe", number }),
        onDelete: (provider) => store.do({ kind: "deleteAccount", with: provider }),
        asksPresence: presenceIsMissing,
        onKeep: () => store.do({ kind: "cancelDeletion" }),
        onOpenProvider: (provider) => run("open_provider", { with: provider }),
        photo: {
          onChoose: (pixels) => store.change({ kind: "choosePhoto", pixels }),
          onUseAccount: () => store.change({ kind: "useAccountPhoto" }),
          onRemove: () => store.change({ kind: "removePhoto" }),
        },
      }}
    />
  );
}
