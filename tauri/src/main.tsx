import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App.tsx";
import "./design/tokens.css";
import { coreGlass, markRoot } from "./settings/windowGlass.ts";
import { traceIfAsked } from "./trace/measure.ts";
import "./style.css";

coreGlass.inUse().then(
  (glass) => markRoot(document.documentElement, glass),
  () => markRoot(document.documentElement, "nenhum"),
);

const root = document.getElementById("root");
if (root) {
  createRoot(root).render(
    <StrictMode>
      <App />
    </StrictMode>,
  );
  void traceIfAsked();
}
