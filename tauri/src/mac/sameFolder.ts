import { owners, placeOf, subject } from "../words/lists.ts";
import { sameFolder as said } from "../words/computers.ts";

export type InFolder = { name: string; folder: string };

export function sameFolderLines(
  moving: readonly InFolder[],
  others: readonly InFolder[],
  from: string,
  comes: boolean,
): string[] {
  return [...new Set(moving.map((one) => one.folder))].flatMap((folder) => {
    const group = moving.filter((one) => one.folder === folder);
    const stay = others.filter((one) => one.folder === folder);
    const [first] = group;
    if (!first || stay.length === 0) return [];
    const named = {
      who: subject(stay.map(({ name }) => name)),
      owners: owners(group.map(({ name }) => name)),
      computer: placeOf(from),
    };
    const stays = stay.length === 1 ? said.staysOne(named) : said.staysMany(named);
    const isBoth = group.length + stay.length === 2;
    const changes = comes
      ? isBoth
        ? said.bothCome
        : said.allCome
      : isBoth
        ? said.bothGo
        : said.allGo;
    return [`${stays} ${changes({ agent: first.name })}`];
  });
}
