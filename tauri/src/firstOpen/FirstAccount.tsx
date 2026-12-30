import { useEffect } from "react";
import type { AccountStore, AccountView } from "../host/accountStore.ts";
import { loginSays, mayNeedTheLog, useAccount } from "../profile/LiveProfile.tsx";
import { FirstOpen, type LiveLogin } from "./FirstOpen.tsx";
import type { Side } from "./film.ts";

export function liveLogin(
  { isIn, login }: Pick<AccountView, "isIn" | "login">,
  store: Pick<AccountStore, "login" | "giveUp">,
  onProfile: () => void,
  onOpenLog: () => void,
): LiveLogin {
  const failure = login?.at === "failed" ? login.failure : null;
  const isGoing = login !== null && failure === null;
  return {
    hasEntered: isIn === true,
    page: {
      isGoing,
      says: login === null ? [] : loginSays(login),
      acts: [
        ...(isGoing ? [{ label: "Cancelar", act: () => store.giveUp("login") }] : []),
        ...(failure?.why === "inAnotherAccount"
          ? [{ label: "Trocar de conta…", act: onProfile }]
          : []),
        ...(failure !== null && mayNeedTheLog(failure)
          ? [{ label: "Abrir o log", act: onOpenLog }]
          : []),
      ],
      onEnter: (provider) => store.login(provider),
    },
  };
}

export function FirstAccount({
  store,
  here,
  linked,
  onProfile,
  onOpenLog,
  onDone,
}: {
  store: AccountStore;
  here: Side;
  linked: boolean;
  onProfile: () => void;
  onOpenLog: () => void;
  onDone: () => void;
}) {
  const view = useAccount(store);
  useEffect(() => store.look(), [store]);
  return (
    <FirstOpen
      here={here}
      linked={linked}
      live={liveLogin(view, store, onProfile, onOpenLog)}
      onDone={onDone}
    />
  );
}
