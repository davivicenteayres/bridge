import { invoke } from "@tauri-apps/api/core";
import { speak, type Language } from "../words/language.ts";
import { languageCard } from "../words/speaking.ts";

export type LanguageChoice = "system" | Language;

export const choices = (): { id: LanguageChoice; label: string }[] => [
  { id: "system", label: languageCard.system() },
  { id: "pt", label: languageCard.portuguese() },
  { id: "en", label: languageCard.english() },
];

export function choiceIn(settings: unknown): LanguageChoice | null {
  if (typeof settings !== "object" || settings === null) return null;
  const kept: unknown = Reflect.get(settings, "lingua");
  return kept === "system" || kept === "pt" || kept === "en" ? kept : null;
}

export type LanguageSource = {
  read: () => Promise<LanguageChoice | null>;
  choose: (choice: LanguageChoice) => Promise<Language>;
};

export const coreLanguage: LanguageSource = {
  read: async () => choiceIn(await invoke("read_settings")),
  choose: async (choice) => {
    const told: unknown = await invoke("choose_language", { word: choice });
    if (told !== "pt" && told !== "en") throw languageCard.notSaved();
    return told;
  },
};

export async function choose(source: LanguageSource, choice: LanguageChoice): Promise<void> {
  speak(await source.choose(choice));
}
