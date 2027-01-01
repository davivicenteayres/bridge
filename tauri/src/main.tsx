import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App.tsx";
import { markAccent, readAccent } from "./design/accent.ts";
import { startLight } from "./design/light.ts";
import { firstText, sayFirstText } from "./design/firstText.ts";
import { firstTheme, sayFirstTheme } from "./design/firstTheme.ts";
import { afterFirstFrame, warmPresets } from "./presets/presets.ts";
import { warmPresetsScreen } from "./presets/warmScreen.tsx";
import { warmNewSessionSheet } from "./sessions/warmSheet.tsx";
import "./design/tokens.css";
import { startFollowing, warmAppearance } from "./settings/appearance.ts";
import { coreGlass, markRoot } from "./settings/windowGlass.ts";
import { NO_WARM, traceIfAsked, type WarmSpans } from "./trace/measure.ts";
import "./style.css";
import { firstLanguage, speak, watch, now } from "./words/language.ts";

sayFirstTheme(firstTheme(document.documentElement));
sayFirstText(firstText(document.documentElement));
speak(firstLanguage(window));
const sayLanguage = () => {
  document.documentElement.lang = now() === "pt" ? "pt-BR" : "en";
};
sayLanguage();
watch(sayLanguage);
startFollowing(document.documentElement);
startLight(document);

coreGlass.inUse().then(
  (glass) => markRoot(document.documentElement, glass),
  () => markRoot(document.documentElement, "nenhum"),
);

function followAccent(): void {
  readAccent().then(
    (accent) => markAccent(document.documentElement.style, accent),
    () => markAccent(document.documentElement.style, null),
  );
}

followAccent();
document.addEventListener("visibilitychange", () => {
  if (document.visibilityState === "visible") followAccent();
});

const root = document.getElementById("root");
if (root) {
  createRoot(root).render(
    <StrictMode>
      <App />
    </StrictMode>,
  );
  const warmed = new Promise<WarmSpans>((done) => {
    afterFirstFrame(() => {
      const firstFrameMs = Math.round(performance.now());
      void warmAppearance();
      warmPresets()
        .then(async (presets) => {
          const presetsSpan = await warmPresetsScreen(presets, false);
          const sheetSpan = await warmNewSessionSheet(presets);
          done({ presets: presetsSpan, sheet: sheetSpan, firstFrameMs });
        })
        .catch(() => done({ ...NO_WARM, firstFrameMs }));
    });
  });
  void traceIfAsked(warmed);
}
