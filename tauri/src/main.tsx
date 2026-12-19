import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App.tsx";
import { markAccent, readAccent } from "./design/accent.ts";
import { firstText, sayFirstText } from "./design/firstText.ts";
import { firstTheme, sayFirstTheme } from "./design/firstTheme.ts";
import "./design/tokens.css";
import { startFollowing } from "./settings/appearance.ts";
import { coreGlass, markRoot } from "./settings/windowGlass.ts";
import { traceIfAsked } from "./trace/measure.ts";
import "./style.css";

sayFirstTheme(firstTheme(document.documentElement));
sayFirstText(firstText(document.documentElement));
startFollowing(document.documentElement);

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
}
