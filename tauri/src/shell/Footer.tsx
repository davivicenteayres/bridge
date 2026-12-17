import { computerName } from "../computer.ts";
import type { Here } from "../here.ts";
import { other } from "./places.ts";

export function footerLine(here: Here): string {
  if (here.state !== "known") return "Procurando o outro computador…";
  return `${computerName(other(here.computer))} · conectado · visto agora`;
}

export function Footer({ here, demo, channels }: { here: Here; demo: boolean; channels: boolean }) {
  return (
    <footer className="footer">
      {demo ? <span className="pill orange">Demonstração</span> : null}
      <span className="secondary">{footerLine(here)}</span>
      {channels ? <span className="pill channels">● Channels conectado</span> : null}
    </footer>
  );
}
