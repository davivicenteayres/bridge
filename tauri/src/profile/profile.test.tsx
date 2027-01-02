import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import type { Account, AccountMachine, You } from "../host/people.ts";
import type { HostListed } from "../host/words.ts";
import { Profile, type ProfileAsk } from "./Profile.tsx";
import {
  deleteProof,
  deletingWords,
  isBehind,
  loginLines,
  markedOf,
  notToldLine,
  refusalLine,
  rowsOf,
} from "./profile.ts";

const now = new Date(2026, 11, 30, 15, 0);
const at = (...when: [number, number, number, number]) => new Date(2026, ...when).getTime() / 1000;
const id = (number: number) => `${number}`.padStart(2, "0").repeat(32);

const machine = (number: number, rest: Partial<AccountMachine> = {}): AccountMachine => ({
  number,
  since: at(11, 12, 9, 0),
  saysItIs: "mac",
  machine: id(number),
  isYou: false,
  isLinkedToYou: false,
  isLoose: false,
  isForgotten: false,
  enteredByCode: false,
  ...rest,
});
const you = machine(1, { isYou: true, isLinkedToYou: true, saysItIs: "windows" });
const stranger = machine(9, { machine: null, since: at(11, 30, 14, 20) });

const listed = (number: number, name: string | null): HostListed => ({
  machine: id(number),
  name,
  system: "mac",
  controls: true,
  waiting: false,
});

const account = (rest: Partial<Account> = {}): Account => ({
  hasNoOwner: false,
  deletesNow: false,
  mayCancel: false,
  deletion: null,
  notDelivered: [],
  links: [],
  machines: [you, machine(2, { isLinkedToYou: true }), stranger],
  ...rest,
});
const known = [listed(2, "Torre")];

const may = (rest: Partial<Account>) =>
  rowsOf(account(rest), known, "mac", now).some(({ mayRemove }) => mayRemove);
const nothing = () => undefined;
const ways = (page: string) => page.split("Apagar…").length + page.split("Apagar a conta…").length;

const shown = (rest: Partial<Account>, start: ProfileAsk | null = null, owner: Partial<You> = {}) =>
  renderToStaticMarkup(
    <Profile
      owner={{
        machine: null,
        name: "Ana",
        provider: "google",
        photo: null,
        hasAccountPhoto: false,
        usesAccountPhoto: false,
        ...owner,
      }}
      account={account(rest)}
      computers={known}
      here="windows"
      start={start}
      acts={{
        onRename: nothing,
        onLeave: nothing,
        onSwitch: nothing,
        onRemove: nothing,
        onDelete: nothing,
        onKeep: nothing,
        onOpenProvider: nothing,
        photo: { onChoose: nothing, onUseAccount: nothing, onRemove: nothing },
      }}
    />,
  );

test("each computer says how it stands, and only a stranger can be taken out", () => {
  const rows = rowsOf(account(), known, "windows", now);
  expect(rows.map(({ name, tag, mayRemove }) => [name, tag.words, mayRemove])).toEqual([
    ["Este Windows", "você está aqui", false],
    ["Torre", "com ponte", false],
    ["Outro computador", "sem ponte", true],
  ]);
  expect(rows[2]?.line).toBe("Diz ser um Mac. Entrou hoje, 14:20");
});

test("a kind of computer we do not know yet is shown and can be taken out", () => {
  const newer = machine(9, { machine: null, saysItIs: "unknown", since: at(11, 30, 14, 20) });
  const [row] = rowsOf(account({ machines: [newer, you] }), known, "windows", now);
  expect([row?.name, row?.line]).toEqual(["Outro computador", "Entrou hoje, 14:20"]);
  expect(row?.mayRemove).toBe(true);
});

test("a no this Bridge does not know asks for a newer one", () => {
  const update = "Atualize a Bridge e tente de novo.";
  expect(refusalLine({ kind: "wasNotMe", why: "needsUpdate" })).toBe(update);
  expect(loginLines({ why: "needsUpdate", times: 2 }, "github")).toEqual([update]);
});

test("one linked only through another computer never says it has a bridge, and is not taken out", () => {
  const through = machine(3, { machine: null, isLinkedToYou: true, saysItIs: "linux" });
  const [row] = rowsOf(account({ machines: [through] }), known, "mac", now);
  expect(row?.tag).toEqual({ words: "ligado a outro seu", isGood: false });
  expect(row?.line).toStartWith("Diz ser um Linux.");
  expect(row?.mayRemove).toBe(false);
});

test("a computer without a say in the account offers to take nobody out", () => {
  const loose = [{ ...you, isLoose: true }, stranger];
  expect(may({})).toBe(true);
  expect(may({ machines: loose })).toBe(false);
  expect(may({ hasNoOwner: true })).toBe(false);
});

test("a marked account says who asked and where to cancel", () => {
  const deletion = { at: at(12, 6, 14, 32), askedBy: 9 };
  const marked = (rest: Partial<Account>) =>
    markedOf(account({ deletion, ...rest }), known, "windows", "github", now);
  expect(marked({})).toEqual({
    title: "A conta será apagada em 6 de janeiro, 14:32",
    who: "Quem pediu foi o computador que entrou hoje, 14:20. Se não foi você, cancele e troque a senha do GitHub.",
    cancel: "Para cancelar, abra a Bridge em “Torre”.",
  });
  expect(marked({ mayCancel: true })?.cancel).toBeNull();
  expect(marked({ deletion: { at: 0, askedBy: 1 } })?.who).toBe("Você pediu neste computador.");
  expect(marked({ hasNoOwner: true })?.who).not.toContain("cancele");
  expect(marked({ deletion: null })).toBeNull();
});

test("one that only receives, or came by code, is never where to cancel", () => {
  const deletion = { at: at(12, 6, 14, 32), askedBy: 9 };
  const linux = machine(2, { isLinkedToYou: true, since: at(11, 1, 9, 0) });
  const where = (machines: AccountMachine[], controls: boolean) => {
    const torre = { ...listed(2, "Torre"), controls };
    return markedOf(account({ deletion, machines }), [torre], "windows", "github", now)?.cancel;
  };
  const byCode = { ...linux, enteredByCode: true };
  expect(where([you, linux], true)).toBe("Para cancelar, abra a Bridge em “Torre”.");
  expect(where([you, linux, stranger], false)).toContain("que entrou hoje");
  expect(where([you, linux], false)).toBe("Daqui não dá para cancelar.");
  expect(where([you, byCode], true)).toBe("Daqui não dá para cancelar.");
});

test("deleting says who was forgotten without knowing it, and how long it takes from here", () => {
  expect(notToldLine(account(), known, "mac")).toBeNull();
  expect(notToldLine(account({ notDelivered: [2] }), known, "mac")).toBe(
    "“Torre” ainda não soube que foi esquecido. Se apagar agora, só vai saber ao entrar de novo na mesma conta.",
  );
  expect(notToldLine(account({ notDelivered: [1] }), known, "mac")).toBeNull();
  expect(deletingWords(account({ deletesNow: true })).yes).toBe("Entrar de novo e apagar");
  expect(deletingWords(account()).first).toBe("Daqui, leva 7 dias.");
  expect(deletingWords(account({ hasNoOwner: true })).rest).not.toContain("cancelar");
});

test("the page offers one way to delete, and none when it is already marked", () => {
  expect(ways(shown({}))).toBe(3);
  expect(ways(shown({ hasNoOwner: true }))).toBe(3);
  const marked = shown({ deletion: { at: 0, askedBy: 9 }, mayCancel: true });
  expect(ways(marked)).toBe(2);
  expect(marked).toContain("Não apagar");
  expect(marked).not.toContain("GitHub");
});

test("switching accounts offers to delete the old one only when nobody else is in it", () => {
  const alone = shown({ machines: [you] }, { at: "switch" });
  expect(alone).toContain("As pontes deste computador caem");
  expect(alone).toContain("Apagar a conta antiga…");
  expect(shown({}, { at: "switch" })).not.toContain("conta antiga");
});

test("the photo buttons are only the ones that can do something", () => {
  expect(shown({})).toContain("Trocar foto…");
  expect(shown({})).not.toContain("Usar a da conta");
  expect(shown({})).not.toContain("Tirar a foto");
  expect(shown({}, null, { hasAccountPhoto: true })).toContain("Usar a da conta");
  expect(shown({}, null, { hasAccountPhoto: true, usesAccountPhoto: true })).not.toContain(
    "Usar a da conta",
  );
  expect(shown({}, null, { photo: "A".repeat(65_536) })).toContain("Tirar a foto");
});

test("when the site of the account is not known, both are offered and none is guessed", () => {
  const page = shown({ deletesNow: true }, { at: "delete" }, { provider: null });
  expect(page).not.toContain("Entrou com o");
  expect(page).toContain("em duas etapas no GitHub ou no Google");
  expect(page).toContain("Entrar com GitHub e apagar");
  expect(page).toContain("Entrar com Google e apagar");
  expect(shown({ deletesNow: true }, { at: "delete" })).toContain("Entrar de novo e apagar");
});

test("deleting says first who confirms it, and when nothing here can", () => {
  expect(shown({}, { at: "delete" })).toContain("Antes, o Windows Hello confirma que é você.");
  expect(deleteProof(true)).toBe(
    "Este Windows não tem o Windows Hello. Só entrar de novo na conta confirma que é você.",
  );
});

test("the account is behind only while a bridge here is missing there, and a stranger could be it", () => {
  const two = [you, stranger];
  expect(isBehind(account({ machines: two }), known)).toBe(true);
  expect(isBehind(account(), known)).toBe(false);
  expect(isBehind(account({ machines: two }), [])).toBe(false);
  expect(isBehind(account({ machines: two }), [{ ...listed(2, "Torre"), waiting: true }])).toBe(
    false,
  );
  expect(isBehind(account({ machines: [you] }), known)).toBe(false);
  const gone = machine(9, { machine: null, isForgotten: true });
  expect(isBehind(account({ machines: [you, gone] }), known)).toBe(false);
});
