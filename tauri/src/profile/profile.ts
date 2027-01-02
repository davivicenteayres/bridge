import type { Computer } from "../computer.ts";
import type { Machine } from "../firstOpen/shapes.ts";
import type { LoginFailure, Refused } from "../host/accountStore.ts";
import type { Account, AccountMachine, AccountWhy, Provider } from "../host/people.ts";
import type { HostListed } from "../host/words.ts";
import { drawnAs, enteredAt, nameOf } from "../ponte/hub.ts";
import { clock, day } from "../words/language.ts";
import { either, list } from "../words/lists.ts";
import { people } from "../words/shared.ts";
import {
  profileAsks,
  profileLogin,
  profileMarked,
  profilePage,
  profileRefusals,
} from "../words/profile.ts";

export type ProfileRow = {
  number: number;
  name: string;
  line: string;
  tag: { words: string; isGood: boolean };
  drawn: Machine;
  isYou: boolean;
  mayRemove: boolean;
};

export const providerName: Record<Provider, string> = { github: "GitHub", google: "Google" };

export const providersOf = (known: Provider | null): readonly Provider[] =>
  known === null ? ["github", "google"] : [known];

export const closedLine = (
  entered: Provider | null,
  logins: readonly Provider[] | null,
): string | null =>
  entered === null || logins === null || logins.includes(entered)
    ? null
    : profilePage.lastTime({ site: providerName[entered] });

export const sitesOf = (known: Provider | null, link: "ofSite" | "inSite" = "ofSite") =>
  either(providersOf(known).map((one) => profilePage[link]({ site: providerName[one] })));

const mineIs: Record<Computer, () => string> = {
  mac: profilePage.thisMac,
  windows: profilePage.thisWindows,
};

const says: Record<AccountMachine["saysItIs"], () => string> = {
  mac: () => `${profilePage.saysMac()} `,
  windows: () => `${profilePage.saysWindows()} `,
  linux: () => `${profilePage.saysLinux()} `,
  unknown: () => "",
};

function byCodeAt(since: number, now: Date): string {
  const at = new Date(since * 1000);
  return at.toDateString() === now.toDateString()
    ? profilePage.byCodeToday({ clock: clock(at) })
    : profilePage.byCodeOn({ day: day(at) });
}

const capital = (words: string) => `${words.charAt(0).toUpperCase()}${words.slice(1)}`;

const known = (machine: AccountMachine, computers: readonly HostListed[]) =>
  computers.find((one) => one.machine === machine.machine);

function nameIn(
  machine: AccountMachine,
  computers: readonly HostListed[],
  here: Computer,
): string | null {
  if (machine.isYou) return mineIs[here]();
  const listed = known(machine, computers);
  return listed ? nameOf(listed) : null;
}

function tagOf(machine: AccountMachine, hasBridge: boolean): ProfileRow["tag"] {
  if (machine.isYou) return { words: profilePage.youAreHere(), isGood: true };
  if (machine.isForgotten) return { words: profilePage.forgotten(), isGood: false };
  if (hasBridge) return { words: profilePage.linked(), isGood: true };
  return {
    words: machine.isLinkedToYou ? profilePage.linkedToYours() : profilePage.notLinked(),
    isGood: false,
  };
}

export const isBehind = (account: Account, computers: readonly HostListed[]): boolean =>
  account.machines.some((one) => !one.isYou && !one.isForgotten && one.machine === null) &&
  computers.some(
    (one) => !one.waiting && !account.machines.some(({ machine }) => machine === one.machine),
  );

export function rowsOf(
  account: Account,
  computers: readonly HostListed[],
  here: Computer,
  now: Date,
): ProfileRow[] {
  const me = account.machines.find(({ isYou }) => isYou);
  const mayRemove = !account.hasNoOwner && me !== undefined && !me.isLoose && !me.isForgotten;
  return account.machines.map((machine) => {
    const name = nameIn(machine, computers, here);
    const how = machine.enteredByCode
      ? byCodeAt(machine.since, now)
      : enteredAt(machine.since, now);
    return {
      number: machine.number,
      name: name ?? profilePage.another(),
      line:
        machine.isForgotten && !machine.isYou
          ? profilePage.forgottenByAnother()
          : `${name === null ? says[machine.saysItIs]() : ""}${capital(how)}`,
      tag: tagOf(machine, known(machine, computers) !== undefined),
      drawn: drawnAs(machine.saysItIs),
      isYou: machine.isYou,
      mayRemove: mayRemove && !machine.isYou && !machine.isLinkedToYou && !machine.isForgotten,
    };
  });
}

export type Marked = { title: string; who: string; cancel: string | null };

export function markedOf(
  account: Account,
  computers: readonly HostListed[],
  here: Computer,
  provider: Provider | null,
  now: Date,
): Marked | null {
  const { deletion, machines } = account;
  if (deletion === null) return null;
  const at = new Date(deletion.at * 1000);
  const asked = machines.find(({ number }) => number === deletion.askedBy);
  const name = asked ? nameIn(asked, computers, here) : null;
  const notYou = account.hasNoOwner ? "" : ` ${profileMarked.notYou({ sites: sitesOf(provider) })}`;
  const who = asked?.isYou
    ? profileMarked.byYou()
    : name !== null
      ? profileMarked.byNamed({ name }) + notYou
      : asked
        ? profileMarked.byEntered({ entered: enteredAt(asked.since, now) }) + notYou
        : profileMarked.byAnother() + notYou;
  const [oldest] = machines
    .filter((one) => !one.isYou && !one.isForgotten && !one.isLoose)
    .filter((one) => !one.enteredByCode && known(one, computers)?.controls !== false)
    .toSorted((a, b) => a.since - b.since);
  const oldestName = oldest ? nameIn(oldest, computers, here) : null;
  return {
    title: profileMarked.title({ day: day(at), clock: clock(at) }),
    who,
    cancel:
      account.mayCancel || account.hasNoOwner
        ? null
        : !oldest
          ? profileMarked.cannotCancel()
          : oldestName === null
            ? profileMarked.cancelEntered({ entered: enteredAt(oldest.since, now) })
            : profileMarked.cancelOn({ name: oldestName }),
  };
}

export function notToldLine(
  account: Account,
  computers: readonly HostListed[],
  here: Computer,
): string | null {
  const names = account.machines
    .filter((one) => !one.isYou && account.notDelivered.includes(one.number))
    .map((one) => nameIn(one, computers, here));
  if (names.length === 0) return null;
  const who = capital(list(names.map((name) => (name === null ? people.another() : `“${name}”`))));
  return names.length === 1 ? profileAsks.notToldOne({ who }) : profileAsks.notToldMany({ who });
}

export type AsksPresence = () => Promise<boolean>;

export const deleteProof = (isMissing: boolean): string =>
  isMissing ? profileAsks.noLockWindows() : profileAsks.confirmsWindows();

export const deletingWords = (account: Account) =>
  account.deletesNow
    ? {
        first: profileAsks.now(),
        rest: profileAsks.noUndo(),
        yes: profileAsks.nowYes(),
        yesWith: profileAsks.nowYesWith,
      }
    : {
        first: profileAsks.week(),
        rest: account.hasNoOwner ? profileAsks.startsClean() : profileAsks.allTold(),
        yes: profileAsks.weekYes(),
        yesWith: profileAsks.weekYesWith,
      };

const refusals: Partial<Record<AccountWhy, () => string>> = {
  sameGroup: profileRefusals.sameGroup,
  notNewer: profileRefusals.notNewer,
  noPower: profileRefusals.noPower,
  notThere: profileRefusals.notThere,
  forgotten: profileRefusals.forgotten,
  needsUpdate: profileRefusals.needsUpdate,
  mayNotCancel: profileRefusals.mayNotCancel,
  noServer: profileRefusals.noServer,
  noAnswer: profileRefusals.noAnswer,
  moving: profileRefusals.moving,
  busy: profileRefusals.busy,
};

export const refusalLine = ({ kind, why }: Refused): string =>
  why === "unsure"
    ? profileRefusals.unsure()
    : why === "notConfirmed"
      ? kind === "deleteAccount"
        ? profileAsks.notPresent()
        : profileRefusals.notConfirmed()
      : why === "boxFailed"
        ? profileRefusals.boxFailed()
        : kind === "useAccountPhoto" && why === "notThere"
          ? profileRefusals.noAccountPhoto()
          : (refusals[why]?.() ?? profileRefusals.nothingChanged());

const loginWhys: Partial<Record<LoginFailure["why"], () => string>> = {
  needsUpdate: profileRefusals.needsUpdate,
  notOpenYet: profileLogin.notOpenYet,
  expired: profileLogin.expired,
  inAnotherAccount: profileLogin.inAnotherAccount,
  noServer: profileRefusals.noServer,
  noAnswer: profileRefusals.noAnswer,
  tooManyMachines: profileLogin.tooManyMachines,
  tooManyToday: profileLogin.tooManyToday,
  busy: profileRefusals.busy,
};

export function loginLines({ why, times }: LoginFailure, provider: Provider): string[] {
  const site = providerName[provider];
  if (why === "saidNo" || why === "notAllowed") return [profileLogin.saidNo({ site })];
  if (why === "providerBusy" || why === "providerNoAnswer")
    return [profileLogin.providerBusy({ site })];
  if (why === "providerClosed") return [profileLogin.providerClosed({ site })];
  const said = loginWhys[why];
  if (said !== undefined) return [said()];
  const again = [profileLogin.notOpened()];
  return times > 1 ? [...again, profileLogin.reopen()] : again;
}
