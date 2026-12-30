import { useEffect } from "react";
import type { AccountStore, AccountView, LoginFailure } from "../host/accountStore.ts";
import { loginSays, mayNeedTheLog, useAccount } from "../profile/LiveProfile.tsx";
import { FirstOpen, type LiveLogin } from "./FirstOpen.tsx";
import type { Side } from "./film.ts";

const OWED = "firstFilmOwed";
type Shelf = Pick<Storage, "getItem" | "setItem" | "removeItem">;

export const owesFilm = (shelf: Shelf): boolean => shelf.getItem(OWED) !== null;

export function oweFilm(shelf: Shelf, owes: boolean): void {
  if (owes) shelf.setItem(OWED, "yes");
  else shelf.removeItem(OWED);
}

export const mayEnterLater = (failure: LoginFailure): boolean =>
  ["noServer", "noAnswer", "notOpenYet", "providerBusy", "providerNoAnswer"].includes(
    failure.why,
  ) || mayNeedTheLog(failure);

export function liveLogin(
  { isIn, login }: Pick<AccountView, "isIn" | "login">,
  store: Pick<AccountStore, "login" | "giveUp">,
  onProfile: () => void,
  onOpenLog: () => void,
  onLater: () => void,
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
        ...(failure !== null && mayEnterLater(failure)
          ? [{ label: "Entrar depois", act: onLater }]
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
  onLater,
  onDone,
}: {
  store: AccountStore;
  here: Side;
  linked: boolean;
  onProfile: () => void;
  onOpenLog: () => void;
  onLater: () => void;
  onDone: () => void;
}) {
  const view = useAccount(store);
  useEffect(() => store.look(), [store]);
  return (
    <FirstOpen
      here={here}
      linked={linked}
      live={liveLogin(view, store, onProfile, onOpenLog, onLater)}
      onDone={onDone}
    />
  );
}
