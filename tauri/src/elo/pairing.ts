import { invoke } from "@tauri-apps/api/core";
import type { EloLinkState } from "./link.ts";
import type { WindowsHello } from "../mac/macView.ts";

export type KeyView =
  | { state: "reading" }
  | { state: "read"; supported: boolean; hasKey: boolean; sha256: string | null }
  | { state: "failedRead"; problem: string }
  | { state: "unreadable" };

export type PairView =
  | { state: "idle" }
  | { state: "confirming" }
  | { state: "confirmingRemove" }
  | { state: "working" }
  | { state: "removing" }
  | { state: "removed" }
  | { state: "code"; code: string }
  | { state: "failed"; problem: string };

export type PairAction =
  | "register"
  | "again"
  | "confirm"
  | "remove"
  | "confirmRemove"
  | "retry"
  | "cancel"
  | "done";

export type PairButton = {
  label: string;
  action: PairAction;
  primary: boolean;
  enabled: boolean;
  focus?: boolean;
};

export type PairCardModel = {
  says: string[];
  problem: string | null;
  code: string | null;
  buttons: PairButton[];
};

export const pairTexts = {
  title: "Windows Hello",
  needed:
    "Pra este Windows pedir coisas ao Mac, a chave do Windows Hello precisa estar registrada lá. É uma vez só.",
  hasKey:
    "Este Windows já tem a chave da Bridge. Registre no Mac pra usar a mesma, ou registre de novo com uma chave nova.",
  macHasThis: "O Mac já tem a chave deste Windows.",
  macHasOther: "O Mac tem a chave de outro Windows.",
  noLink: "Ligue o elo nos Ajustes da Bridge do Mac pra registrar.",
  noHello:
    "Este Windows não tem o Windows Hello configurado. Configure um PIN ou a biometria nos Ajustes do Windows.",
  reading: "Olhando o Windows Hello…",
  unreadable: "A Bridge não conseguiu olhar o Windows Hello. Feche e abra de novo.",
  working: "Registrando… se o Windows Hello pedir, confirme com o PIN ou a biometria.",
  compare:
    "Confira no Mac: o cartão da Bridge de lá mostra o mesmo código. Se for igual, aceite no Mac com o Touch ID.",
  noAnswer: "O Mac não avisa este Windows: a chave vale a partir do aceite lá.",
  register: "Registrar no Mac",
  again: "Registrar de novo",
  done: "Pronto",
  cancel: "Cancelar",
  confirmAgain:
    "A chave de agora deixa de valer. Até o Mac aceitar a nova, nada que mude o Mac pode ser aprovado deste Windows.",
  failed: "O registro não deu certo.",
  remove: "Tirar a chave",
  confirmRemove: "Tirar",
  confirmRemoveSays:
    "A chave sai do Windows Hello deste Windows, e ele deixa de aprovar coisas no Mac até registrar uma chave de novo. O Mac guarda só a parte pública da chave, que sozinha não aprova nada. Pra limpar lá também, tire a chave “windows-hello” nos Ajustes da Bridge do Mac, em Elo com o Windows.",
  removing: "Tirando a chave do Windows Hello…",
  removed:
    "A chave saiu deste Windows. No Mac ela ainda aparece em Elo com o Windows, nos Ajustes da Bridge: tire lá também.",
  removeFailed: "A chave não saiu do Windows Hello.",
  failedRead:
    "A chave pode existir, então a Bridge só oferece registrar depois de conseguir ler. Se o Windows Hello estiver bloqueado, desbloqueie com o PIN nos Ajustes do Windows. Tirar a chave funciona mesmo sem ler.",
  retry: "Tentar de novo",
} as const;

export function formatCode(code: string): string {
  return `${code.slice(0, 3)} ${code.slice(3)}`;
}

export function parseKeyState(value: unknown): KeyView {
  if (typeof value !== "object" || value === null || Array.isArray(value)) {
    return { state: "unreadable" };
  }
  const supported: unknown = Reflect.get(value, "supported");
  const hasKey: unknown = Reflect.get(value, "hasKey");
  const problem: unknown = Reflect.get(value, "problem");
  const sha256: unknown = Reflect.get(value, "sha256");
  if (typeof supported !== "boolean" || typeof hasKey !== "boolean") return { state: "unreadable" };
  if (typeof problem === "string" && problem !== "") return { state: "failedRead", problem };
  if (problem !== null && problem !== undefined) return { state: "unreadable" };
  return { state: "read", supported, hasKey, sha256: isDigest(sha256) ? sha256 : null };
}

export function isDigest(value: unknown): value is string {
  return typeof value === "string" && /^[0-9a-f]{64}$/.test(value);
}

export type MacKey = "unknown" | "none" | "same" | "other";

export function macKeyOf(key: KeyView, onMac: WindowsHello | null): MacKey {
  if (onMac === null) return "unknown";
  if (!onMac.registered) return "none";
  if (key.state !== "read" || key.sha256 === null || onMac.sha256 === null) return "unknown";
  return key.sha256 === onMac.sha256 ? "same" : "other";
}

export function parseCode(value: unknown): string | null {
  return typeof value === "string" && /^[0-9]{6}$/.test(value) ? value : null;
}

export function problemOf(error: unknown): string {
  return typeof error === "string" && error !== "" ? error : pairTexts.failed;
}

export type PairSource = {
  keyState: () => Promise<KeyView>;
  register: (again: boolean) => Promise<string>;
  removeKey: () => Promise<KeyView>;
};

export const corePairing: PairSource = {
  keyState: async () => parseKeyState(await invoke("elo_key_state")),
  register: async (again) => {
    const code = parseCode(await invoke("elo_register", { again }));
    if (code === null) throw pairTexts.failed;
    return code;
  },
  removeKey: async () => parseKeyState(await invoke("elo_remove_key")),
};

export function readProblem(reason: string): string {
  return `Não deu pra ler a chave do Windows Hello: ${reason}.`;
}

export function removeProblemOf(error: unknown): string {
  return typeof error === "string" && error !== "" ? error : pairTexts.removeFailed;
}

export function pairCard(
  link: EloLinkState | null,
  key: KeyView,
  view: PairView,
  onMac: MacKey = "unknown",
): PairCardModel {
  if (view.state === "code") {
    return {
      says: [pairTexts.compare, pairTexts.noAnswer],
      problem: null,
      code: view.code,
      buttons: [{ label: pairTexts.done, action: "done", primary: true, enabled: true }],
    };
  }
  if (view.state === "confirming") {
    return {
      says: [pairTexts.confirmAgain],
      problem: null,
      code: null,
      buttons: [
        { label: pairTexts.again, action: "confirm", primary: false, enabled: link === "ligado" },
        { label: pairTexts.cancel, action: "cancel", primary: true, enabled: true, focus: true },
      ],
    };
  }
  if (view.state === "confirmingRemove") {
    return {
      says: [pairTexts.confirmRemoveSays],
      problem: null,
      code: null,
      buttons: [
        { label: pairTexts.confirmRemove, action: "confirmRemove", primary: false, enabled: true },
        { label: pairTexts.cancel, action: "cancel", primary: true, enabled: true, focus: true },
      ],
    };
  }
  if (key.state === "reading")
    return { says: [pairTexts.reading], problem: null, code: null, buttons: [] };
  if (key.state === "unreadable") {
    return { says: [], problem: pairTexts.unreadable, code: null, buttons: [] };
  }
  if (key.state === "failedRead") {
    const removing = view.state === "removing";
    return {
      says: removing ? [pairTexts.failedRead, pairTexts.removing] : [pairTexts.failedRead],
      problem: readProblem(key.problem),
      code: null,
      buttons: [
        { label: pairTexts.retry, action: "retry", primary: true, enabled: !removing },
        { label: pairTexts.remove, action: "remove", primary: false, enabled: !removing },
      ],
    };
  }
  if (!key.supported) return { says: [pairTexts.noHello], problem: null, code: null, buttons: [] };
  const linked = link === "ligado";
  const working = view.state === "working" || view.state === "removing";
  const says: string[] = [];
  if (view.state === "removed") says.push(pairTexts.removed);
  const same = key.hasKey && onMac === "same";
  if (same) says.push(pairTexts.macHasThis);
  else {
    if (onMac === "other") says.push(pairTexts.macHasOther);
    says.push(key.hasKey ? pairTexts.hasKey : pairTexts.needed);
  }
  if (view.state === "working") says.push(pairTexts.working);
  else if (view.state === "removing") says.push(pairTexts.removing);
  else if (!linked) says.push(pairTexts.noLink);
  const enabled = linked && !working;
  const buttons: PairButton[] = same
    ? []
    : [{ label: pairTexts.register, action: "register", primary: true, enabled }];
  if (key.hasKey) {
    buttons.push({ label: pairTexts.again, action: "again", primary: false, enabled });
    buttons.push({ label: pairTexts.remove, action: "remove", primary: false, enabled: !working });
  }
  return {
    says,
    problem: view.state === "failed" ? view.problem : null,
    code: null,
    buttons,
  };
}
