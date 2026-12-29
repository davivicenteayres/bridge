import { invoke } from "@tauri-apps/api/core";

export type Tone = "good" | "waiting" | "bad";

export type MessageAnswer = {
  says: string;
  tone: Tone;
  keepsText: boolean;
  needsAnswer: boolean;
};

export type SendMessage = (sessionId: string, text: string) => Promise<MessageAnswer>;

const tones: readonly unknown[] = ["good", "waiting", "bad"];

export function parseAnswer(value: unknown): MessageAnswer | null {
  if (typeof value !== "object" || value === null) return null;
  const { says, tone, keepsText, needsAnswer } = value as Record<string, unknown>;
  if (
    typeof says !== "string" ||
    !tones.includes(tone) ||
    typeof keepsText !== "boolean" ||
    typeof needsAnswer !== "boolean"
  )
    return null;
  return { says, tone: tone as Tone, keepsText, needsAnswer };
}

export function unsure(why: string): MessageAnswer {
  return {
    says: `Não sei se chegou: ${why} Confere no agente antes de mandar de novo.`,
    tone: "waiting",
    keepsText: true,
    needsAnswer: false,
  };
}

function sender(command: string): SendMessage {
  return async (sessionId, text) => {
    try {
      const answer = parseAnswer(await invoke(command, { sessionId, text }));
      return answer ?? unsure("o núcleo respondeu num formato que a tela não conhece.");
    } catch {
      return unsure("o núcleo não respondeu.");
    }
  };
}

export const sendMessage = sender("send_message");
export const sendToMac = sender("mac_message");

export function sendsNow(event: {
  key: string;
  ctrlKey: boolean;
  metaKey: boolean;
  isComposing: boolean;
}): boolean {
  return event.key === "Enter" && (event.ctrlKey || event.metaKey) && !event.isComposing;
}
