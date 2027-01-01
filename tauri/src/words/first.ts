import { firstLanguage, now, speak, watch } from "./language.ts";

function sayLanguage(): void {
  document.documentElement.lang = now() === "pt" ? "pt-BR" : "en";
}

if (typeof window !== "undefined") {
  speak(firstLanguage(window));
  sayLanguage();
  watch(sayLanguage);
}
