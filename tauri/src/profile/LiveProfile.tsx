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
import { documentPage, lookWhileShown } from "../shell/looking.ts";
import { Face } from "./Face.tsx";
import { Profile, SwitchAsk } from "./Profile.tsx";
import { standingLine } from "../ponte/hub.ts";
import { offeredUntold, useLogins } from "../host/logins.ts";
import { closedLine, loginLines, providerName, refusalLine } from "./profile.ts";

export const useAccount = (store: AccountStore): AccountView =>
  useSyncExternalStore(store.subscribe, store.read, store.read);

const IN_BROWSER = "Termine de entrar no navegador. Esta tela espera por você.";

const run = (command: string, what?: Record<string, unknown>) => {
  invoke(command, what).catch(() => {});
};

export function loginSays(login: Login): string[] {
  if (login.at === "asking") return [`Abrindo o ${providerName[login.with]}…`];
  return login.at === "browser" ? [IN_BROWSER] : loginLines(login.failure, login.with);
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
    <Page title="Perfil" lines={[]}>
      {hasLeftOld === null ? null : (
        <Glass className="card profile-alert" label="Este computador saiu da conta antiga">
          <h2>Este computador saiu da conta antiga</h2>
          <p>
            {hasLeftOld
              ? "Nos seus outros computadores ele ainda aparece, sem ligação. Escolha Esquecer nele, em cada um, antes de juntar de novo."
              : "O servidor não respondeu, e ele ainda aparece na conta antiga. Nos seus outros computadores ele ainda aparece, sem ligação. Escolha Esquecer nele, em cada um, antes de juntar de novo."}
          </p>
        </Glass>
      )}
      <Glass className="card profile-alert" label="Entre na sua conta">
        <h2>Entre com a mesma conta em todos os seus computadores, e eles se encontram.</h2>
        {standing ? <p>{standing}</p> : null}
        <p>Sem entrar, a Bridge só chega aos outros computadores pela rede de casa.</p>
        {closed ? <p>{closed}</p> : null}
        {login ? <LoginSays login={login} /> : null}
        <div className="profile-buttons">
          {isGoing ? (
            <button type="button" className="capsule" onClick={onGiveUp}>
              Cancelar
            </button>
          ) : (
            logins.map((provider) => (
              <button
                key={provider}
                type="button"
                className="capsule"
                onClick={() => onEnter(provider)}
              >
                Entrar com {providerName[provider]}
              </button>
            ))
          )}
          {failure?.why === "inAnotherAccount" ? (
            <button type="button" className="capsule" onClick={() => setSwitching(true)}>
              Trocar de conta…
            </button>
          ) : null}
          {failure !== null && mayNeedTheLog(failure) ? (
            <button type="button" className="capsule" onClick={onOpenLog}>
              Abrir o log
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

const silentLine: Record<Silent, string> = {
  server: "Sem contato com o servidor. O que é deste computador continua funcionando.",
  here: "Não deu para abrir a sua conta agora. A Bridge tenta de novo sozinha.",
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
    <Page title="Perfil" lines={[{ text: silentLine[silent] }]}>
      <Glass className="card profile-you profile-away" label="Você">
        <Face name={owner.name} photo={owner.photo} />
        <b>{owner.name === "" ? "A sua conta" : owner.name}</b>
        <button type="button" className="capsule" disabled={isLooking} onClick={onLook}>
          Tentar de novo
        </button>
      </Glass>
    </Page>
  );
}

const LOOKS_AGAIN = 15_000;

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
      <Page title="Perfil" lines={[{ text: "Falando com o servidor…" }]}>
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
      busy={view.isInBrowser ? IN_BROWSER : view.doing === null ? null : "Falando com o servidor…"}
      hasRemoved={view.done?.kind === "removed"}
      onSeen={() => store.dismiss()}
      acts={{
        onRename: (name) => store.rename(name),
        onLeave: () => store.do({ kind: "logout" }),
        onSwitch: () => store.do({ kind: "switchAccount" }),
        onRemove: (number) => store.do({ kind: "wasNotMe", number }),
        onDelete: (provider) => store.do({ kind: "deleteAccount", with: provider }),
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
