import { useEffect } from "react";
import {
  nobody,
  type AccountStore,
  type AccountView,
  type LoginFailure,
} from "../host/accountStore.ts";
import { offeredUntold, useLogins } from "../host/logins.ts";
import type { Provider } from "../host/people.ts";
import { closedLine } from "../profile/profile.ts";
import { loginSays, mayNeedTheLog, useAccount } from "../profile/LiveProfile.tsx";
import { FirstOpen, type LiveLogin } from "./FirstOpen.tsx";
import type { Side } from "./film.ts";
import { firstPage } from "../words/firstOpen.ts";
import { profilePage } from "../words/profile.ts";
import { buttons } from "../words/shared.ts";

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

export const offersLogins = ({ isIn }: Pick<AccountView, "isIn">): boolean => isIn !== true;

export function liveLogin(
  {
    isIn,
    login,
    you,
    hasGivenUp,
    isSilent,
  }: Pick<AccountView, "isIn" | "login" | "you" | "hasGivenUp" | "isSilent">,
  logins: readonly Provider[] | null,
  store: Pick<AccountStore, "login" | "giveUp">,
  onProfile: () => void,
  onOpenLog: () => void,
  onLater: () => void,
): LiveLogin {
  const failure = login?.at === "failed" ? login.failure : null;
  const isGoing = login !== null && failure === null;
  const isWaiting = login?.at === "asking" && isSilent;
  const later = () => {
    if (isGoing) store.giveUp("login");
    onLater();
  };
  const closed = closedLine(you.provider, logins);
  return {
    hasEntered: isIn === true,
    page: {
      isGoing,
      says: isWaiting
        ? [firstPage.stillTrying()]
        : login === null
          ? closed === null
            ? []
            : [closed]
          : loginSays(login),
      logins: logins ?? offeredUntold,
      acts: [
        ...(isGoing ? [{ label: buttons.cancel(), act: () => store.giveUp("login") }] : []),
        ...(failure?.why === "inAnotherAccount"
          ? [{ label: profilePage.change(), act: onProfile }]
          : []),
        ...(failure !== null && mayNeedTheLog(failure)
          ? [{ label: profilePage.openLog(), act: onOpenLog }]
          : []),
        ...((
          failure === null
            ? isWaiting || (hasGivenUp && !isGoing && isIn !== true)
            : mayEnterLater(failure)
        )
          ? [{ label: firstPage.later(), act: later }]
          : []),
      ],
      onEnter: (provider) => store.login(provider),
    },
  };
}

const nothing = () => {};

export const demoWaits = liveLogin(
  {
    isIn: false,
    login: { at: "asking", with: "github" },
    you: nobody,
    hasGivenUp: false,
    isSilent: true,
  },
  null,
  { login: nothing, giveUp: nothing },
  nothing,
  nothing,
  nothing,
);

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
  const logins = useLogins(offersLogins(view));
  useEffect(() => store.look(), [store]);
  return (
    <FirstOpen
      here={here}
      linked={linked}
      live={liveLogin(view, logins, store, onProfile, onOpenLog, onLater)}
      onDone={onDone}
    />
  );
}
