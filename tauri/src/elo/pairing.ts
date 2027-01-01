import { invoke } from "@tauri-apps/api/core";
import type { EloLinkState } from "./link.ts";
import type { WindowsHello } from "../mac/macView.ts";
import { helloKey } from "../words/hello.ts";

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
  return typeof error === "string" && error !== "" ? error : helloKey.failed();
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
    if (code === null) throw helloKey.failed();
    return code;
  },
  removeKey: async () => parseKeyState(await invoke("elo_remove_key")),
};

export function readProblem(reason: string): string {
  return helloKey.notRead({ why: reason });
}

export function removeProblemOf(error: unknown): string {
  return typeof error === "string" && error !== "" ? error : helloKey.removeFailed();
}

export function pairCard(
  link: EloLinkState | null,
  key: KeyView,
  view: PairView,
  onMac: MacKey = "unknown",
): PairCardModel {
  if (view.state === "code") {
    return {
      says: [helloKey.compare(), helloKey.noAnswer()],
      problem: null,
      code: view.code,
      buttons: [{ label: helloKey.done(), action: "done", primary: true, enabled: true }],
    };
  }
  if (view.state === "confirming") {
    return {
      says: [helloKey.confirmAgain()],
      problem: null,
      code: null,
      buttons: [
        { label: helloKey.again(), action: "confirm", primary: false, enabled: link === "ligado" },
        { label: helloKey.cancel(), action: "cancel", primary: true, enabled: true, focus: true },
      ],
    };
  }
  if (view.state === "confirmingRemove") {
    return {
      says: [helloKey.confirmRemoveSays()],
      problem: null,
      code: null,
      buttons: [
        { label: helloKey.confirmRemove(), action: "confirmRemove", primary: false, enabled: true },
        { label: helloKey.cancel(), action: "cancel", primary: true, enabled: true, focus: true },
      ],
    };
  }
  if (key.state === "reading")
    return { says: [helloKey.reading()], problem: null, code: null, buttons: [] };
  if (key.state === "unreadable") {
    return { says: [], problem: helloKey.unreadable(), code: null, buttons: [] };
  }
  if (key.state === "failedRead") {
    const removing = view.state === "removing";
    return {
      says: removing ? [helloKey.failedRead(), helloKey.removing()] : [helloKey.failedRead()],
      problem: readProblem(key.problem),
      code: null,
      buttons: [
        { label: helloKey.retry(), action: "retry", primary: true, enabled: !removing },
        { label: helloKey.remove(), action: "remove", primary: false, enabled: !removing },
      ],
    };
  }
  if (!key.supported) return { says: [helloKey.noHello()], problem: null, code: null, buttons: [] };
  const linked = link === "ligado";
  const working = view.state === "working" || view.state === "removing";
  const says: string[] = [];
  if (view.state === "removed") says.push(helloKey.removed());
  const same = key.hasKey && onMac === "same";
  if (same) says.push(helloKey.macHasThis());
  else {
    if (onMac === "other") says.push(helloKey.macHasOther());
    says.push(key.hasKey ? helloKey.hasKey() : helloKey.needed());
  }
  if (view.state === "working") says.push(helloKey.working());
  else if (view.state === "removing") says.push(helloKey.removing());
  else if (!linked) says.push(helloKey.noLink());
  const enabled = linked && !working;
  const buttons: PairButton[] = same
    ? []
    : [{ label: helloKey.register(), action: "register", primary: true, enabled }];
  if (key.hasKey) {
    buttons.push({ label: helloKey.again(), action: "again", primary: false, enabled });
    buttons.push({ label: helloKey.remove(), action: "remove", primary: false, enabled: !working });
  }
  return {
    says,
    problem: view.state === "failed" ? view.problem : null,
    code: null,
    buttons,
  };
}
