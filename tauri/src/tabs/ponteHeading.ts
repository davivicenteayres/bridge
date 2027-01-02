import { homeTexts } from "../host/homeRoad.ts";
import type { MacView } from "../mac/macView.ts";
import { moving, ponte } from "../words/computers.ts";
import { firstJoin } from "../words/joining.ts";
import { besides, whereAgentsAre, type OtherPlace } from "./whereAgentsAre.ts";

export type PonteHeading = { title: string; line: string };

export type PonteState = {
  mac: MacView | null;
  isAway?: boolean;
  isHomeClosed?: boolean;
  isAlone?: boolean;
  free: boolean;
  bringing: number | null;
  coming: number;
  here: number;
  hereInTerminal?: number;
  there: number;
  others?: readonly OtherPlace[];
};

export const timeLine = (agents: number): string =>
  `${agents === 1 ? moving.timeOne() : moving.timeMany()} ${moving.nothingLost()}`;

export function ponteHeading({
  mac,
  isAway = false,
  isHomeClosed = false,
  isAlone = false,
  free,
  bringing,
  coming,
  here,
  hereInTerminal = 0,
  there,
  others = [],
}: PonteState): PonteHeading {
  if (bringing !== null) {
    return {
      title: ponte.bringing({ count: bringing, computer: "Windows" }),
      line: ponte.macGetsFree(),
    };
  }
  if (free) {
    return {
      title: ponte.free(),
      line: ponte.freeHere(),
    };
  }
  if (isAlone && others.length === 0) return { title: firstJoin.title(), line: firstJoin.line() };
  if (isAlone)
    return {
      title: besides({ name: "Windows", has: here + hereInTerminal > 0 }, others),
      line: firstJoin.choose(),
    };
  if (isHomeClosed) return { title: homeTexts.title, line: homeTexts.line };
  if (isAway) {
    return {
      title: ponte.macByInternet(),
      line: ponte.macByInternetLine(),
    };
  }
  if (mac === null) {
    return { title: ponte.lookingMac(), line: ponte.waiting() };
  }
  if (mac.noAnswer) {
    return { title: ponte.macNoAnswer(), line: ponte.macNoAnswerLine() };
  }
  if (mac.link !== "live") {
    return {
      title: ponte.macAway(),
      line: ponte.macAwayLine(),
    };
  }
  const hasHere = here + hereInTerminal > 0;
  const title = whereAgentsAre(
    { name: "Windows", has: hasHere },
    { name: "Mac", has: coming + there > 0 },
    others,
  );
  if (hasHere && coming + there > 0) {
    return {
      title,
      line: coming > 0 ? ponte.bringMac() : ponte.noneFromMac(),
    };
  }
  if (coming > 0) {
    return {
      title,
      line: ponte.backOnWindows(),
    };
  }
  if (here > 0) {
    return {
      title,
      line: ponte.needComputer(),
    };
  }
  if (there > 0) {
    return {
      title,
      line: ponte.noneOfThem(),
    };
  }
  return {
    title: ponte.nobodyOnMac(),
    line: ponte.nobodyOnMacLine(),
  };
}
