export const sameFolderTexts = {
  title: "Há outro agente na mesma pasta",
  bringAnyway: "Trazer mesmo assim",
  cancel: "Cancelar",
};

export type InFolder = { name: string; folder: string };

const joined = (names: string[]): string =>
  names.length < 2 ? names.join("") : `${names.slice(0, -1).join(", ")} e ${names.at(-1) ?? ""}`;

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
    const isOne = stay.length === 1;
    const who = joined(stay.map((one, at) => `${at === 0 ? "O" : "o"} ${one.name}`));
    const pasta = joined(group.map((one) => `do ${one.name}`));
    const owners = group.length + stay.length === 2 ? "dos dois" : "de todos";
    return [
      `${who} também ${isOne ? "trabalha" : "trabalham"} na pasta ${pasta} e ${isOne ? "fica" : "ficam"} no ${from}. ` +
        `As mudanças sem commit ${owners} ${comes ? "vêm" : "vão"} com o ${first.name}.`,
    ];
  });
}
