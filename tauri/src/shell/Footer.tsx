import { footerLine, type EloLinkState } from "../elo/link.ts";
import type { Here } from "../here.ts";
import { frame } from "../words/pausing.ts";

export function Footer({
  isAboutHome = true,
  here,
  link,
  demo,
}: {
  isAboutHome?: boolean;
  here: Here;
  link: EloLinkState | null;
  demo: boolean;
}) {
  return (
    <footer className="footer">
      {demo ? <span className="pill orange">{frame.demo()}</span> : null}
      <span className="secondary">{isAboutHome ? footerLine(here, link) : "\u00a0"}</span>
    </footer>
  );
}
