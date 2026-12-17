import { useEffect, useState, type ReactNode } from "react";
import { LivePairCard } from "../elo/PairCard.tsx";
import type { EloLinkState } from "../elo/link.ts";
import { hereComputer, type Here } from "../here.ts";
import { useMacView, type MacView } from "../mac/macView.ts";
import {
  codeParts,
  coreSettings,
  pageLine,
  problemOf,
  settingsGroups,
  texts,
  type Row,
  type SettingsSource,
  type SettingsView,
} from "../settings/settings.ts";
import { Glass, Page } from "../shell/Glass.tsx";

function Switch({
  name,
  on,
  enabled,
  onChange,
}: {
  name: string;
  on: boolean;
  enabled: boolean;
  onChange: (on: boolean) => void;
}) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={on}
      aria-label={name}
      className="switch"
      disabled={!enabled}
      onClick={() => onChange(!on)}
    />
  );
}

function Text({ text }: { text: string }) {
  return (
    <>
      {codeParts(text).map((part, index) =>
        part.code ? (
          <code key={index} className="mono">
            {part.text}
          </code>
        ) : (
          <span key={index}>{part.text}</span>
        ),
      )}
    </>
  );
}

function SettingsRow({
  row,
  onToggle,
  open,
  onMore,
}: {
  row: Row;
  onToggle: (on: boolean) => void;
  open: boolean;
  onMore: () => void;
}) {
  return (
    <li>
      <div>
        <span>{row.name}</span>
        {row.says.map((line) => (
          <small key={line} className="secondary">
            {line}
          </small>
        ))}
        {row.more ? (
          <button type="button" className="link" aria-expanded={open} onClick={onMore}>
            Saiba mais
          </button>
        ) : null}
        {row.more && open ? (
          <div className="more" aria-label={texts.question}>
            <strong>{texts.question}</strong>
            {texts.explanation.map((paragraph) => (
              <small key={paragraph} className="secondary">
                {paragraph}
              </small>
            ))}
          </div>
        ) : null}
      </div>
      {row.on === undefined ? null : (
        <Switch name={row.name} on={row.on} enabled={row.enabled ?? false} onChange={onToggle} />
      )}
    </li>
  );
}

export function SettingsScreen({
  here,
  view,
  onAccepts,
  startOpen = false,
  mac = null,
  pair,
}: {
  here: Here;
  view: SettingsView;
  onAccepts: (on: boolean) => void;
  startOpen?: boolean;
  mac?: MacView | null;
  pair?: ReactNode;
}) {
  const [open, setOpen] = useState(startOpen);
  return (
    <Page title="Ajustes" lines={[{ text: pageLine(here) }]}>
      {settingsGroups(here, view, mac).map((group) => (
        <Glass key={group.id} className="card settings" label={group.title}>
          <h2>{group.title}</h2>
          {group.seen ? (
            <p
              className={group.seen.stale ? "session-notice problem" : "tertiary seen"}
              role={group.seen.stale ? "status" : undefined}
            >
              {group.seen.text}
            </p>
          ) : null}
          <p className="secondary callout">
            <Text text={group.says} />
          </p>
          {group.rows.length > 0 ? (
            <ul className="rows">
              {group.rows.map((row) => (
                <SettingsRow
                  key={row.name}
                  row={row}
                  onToggle={onAccepts}
                  open={open}
                  onMore={() => setOpen(!open)}
                />
              ))}
            </ul>
          ) : null}
          {group.id === "connection" ? pair : null}
        </Glass>
      ))}
    </Page>
  );
}

export function SettingsTab({
  here,
  link = null,
  source = coreSettings,
}: {
  here: Here;
  link?: EloLinkState | null;
  source?: SettingsSource;
}) {
  const [view, setView] = useState<SettingsView>({ state: "reading" });
  const mac = useMacView();

  useEffect(() => {
    let current = true;
    source.read().then(
      (saved) => {
        if (current) setView({ state: "read", saved, saving: false, problem: null });
      },
      (error: unknown) => {
        if (current) setView({ state: "unreadable", problem: problemOf(error) });
      },
    );
    return () => {
      current = false;
    };
  }, [source]);

  function onAccepts(on: boolean) {
    if (view.state !== "read" || view.saving) return;
    const before = view.saved;
    setView({ state: "read", saved: before, saving: true, problem: null });
    source.setAcceptsWarnings(on).then(
      (saved) => setView({ state: "read", saved, saving: false, problem: null }),
      (error: unknown) =>
        setView({ state: "read", saved: before, saving: false, problem: problemOf(error) }),
    );
  }

  const pair = hereComputer(here) === "windows" ? <LivePairCard link={link} /> : undefined;
  return <SettingsScreen here={here} view={view} onAccepts={onAccepts} mac={mac} pair={pair} />;
}
