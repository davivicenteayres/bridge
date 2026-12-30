import { footerLine, type EloLinkState } from "../elo/link.ts";
import type { Here } from "../here.ts";

export function Footer({
  isAboutHome = true,
  here,
  link,
  demo,
  channels,
}: {
  isAboutHome?: boolean;
  here: Here;
  link: EloLinkState | null;
  demo: boolean;
  channels: boolean;
}) {
  return (
    <footer className="footer">
      {demo ? <span className="pill orange">Demonstração</span> : null}
      <span className="secondary">{isAboutHome ? footerLine(here, link) : "\u00a0"}</span>
      {channels ? <span className="pill channels">● Channels conectado</span> : null}
    </footer>
  );
}
