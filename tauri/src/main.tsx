import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App.tsx";
import { markAccent, readAccent } from "./design/accent.ts";
import { afterFirstFrame, warmPresets } from "./presets/presets.ts";
import { warmPresetsScreen } from "./presets/warmScreen.tsx";
import { warmNewSessionSheet } from "./sessions/warmSheet.tsx";
import "./design/tokens.css";
import { coreGlass, markRoot } from "./settings/windowGlass.ts";
import { traceIfAsked } from "./trace/measure.ts";
import "./style.css";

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
  void traceIfAsked();
  afterFirstFrame(
    () =>
      void warmPresets().then(async (presets) => {
        await warmPresetsScreen(presets, false);
        await warmNewSessionSheet(presets);
      }),
  );
}
