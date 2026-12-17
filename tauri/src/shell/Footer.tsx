import { footerLine, type EloLinkState } from "../elo/link.ts";
import type { Here } from "../here.ts";

export function Footer({
  here,
  link,
  demo,
  channels,
}: {
  here: Here;
  link: EloLinkState | null;
  demo: boolean;
  channels: boolean;
}) {
  return (
    <footer className="footer">
      {demo ? <span className="pill orange">Demonstração</span> : null}
      <span className="secondary">{footerLine(here, link, demo)}</span>
      {channels ? <span className="pill channels">● Channels conectado</span> : null}
    </footer>
  );
}
