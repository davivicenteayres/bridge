import { ours, versionLine } from "../version.ts";
import { homeRoad, useHomeRoad } from "../host/homeRoad.ts";
import { HomeClosedCard } from "../ponte/HomeClosed.tsx";
import { useEffect, useState, type ReactNode } from "react";
import { useSharedMacView } from "../mac/MacViewProvider.tsx";
import { LivePairCard } from "../elo/PairCard.tsx";
import type { EloLinkState } from "../elo/link.ts";
import { hereComputer, type Here } from "../here.ts";
import { type MacView } from "../mac/macView.ts";
import {
  explanation,
  codeParts,
  coreSettings,
  pageLine,
  problemOf,
  settingsGroups,
  type LogView,
  type Row,
  type SettingsSource,
  type SettingsView,
} from "../settings/settings.ts";
import { AppearanceCard } from "../settings/AppearanceCard.tsx";
import { coreAppearance, type AppearanceSource } from "../settings/appearance.ts";
import { DefaultFolderRow } from "../settings/DefaultFolderRow.tsx";
import { coreFolder, type FolderSource } from "../settings/defaultFolder.ts";
import { ProjectFolderRows } from "../settings/ProjectFolderRows.tsx";
import { coreProjects, type ProjectsSource } from "../settings/projectFolders.ts";
import { EraseCard } from "../settings/EraseCard.tsx";
import { coreErasing, type ErasingSource } from "../settings/erasing.ts";
import { NoticesRow, type NoticesSource } from "../settings/NoticesRow.tsx";
import { GlassRow } from "../settings/GlassRow.tsx";
import { coreGlass, type GlassSource } from "../settings/windowGlass.ts";
import { Glass, Page } from "../shell/Glass.tsx";
import { settingsPage } from "../words/settings.ts";
import { acceptsAlone } from "../words/opening.ts";
import { tabs } from "../words/shared.ts";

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
  onAction,
  open,
  onMore,
}: {
  row: Row;
  onToggle: (on: boolean) => void;
  onAction: () => void;
  open: boolean;
  onMore: () => void;
}) {
  return (
    <li>
      <div>
        <span className={row.mono ? "mono" : undefined}>{row.name}</span>
        {row.says.map((line) => (
          <small key={line} className="secondary">
            {line}
          </small>
        ))}
        {row.more ? (
          <button type="button" className="link" aria-expanded={open} onClick={onMore}>
            {settingsPage.learnMore()}
          </button>
        ) : null}
        {row.more && open ? (
          <div className="more" aria-label={acceptsAlone.question()}>
            <strong>{acceptsAlone.question()}</strong>
            {explanation().map((paragraph) => (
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
      {row.action ? (
        <button type="button" className="capsule" disabled={!row.action.enabled} onClick={onAction}>
          {row.action.label}
        </button>
      ) : null}
    </li>
  );
}

export function SettingsScreen({
  here,
  view,
  log,
  onAccepts,
  onOpens,
  onOpenLog,
  startOpen = false,
  answersOthers = false,
  mac = null,
  pair,
  look,
  folder,
  projects,
  appearance,
  erase,
}: {
  here: Here;
  view: SettingsView;
  log: LogView;
  onAccepts: (on: boolean) => void;
  onOpens: (on: boolean) => void;
  onOpenLog: () => void;
  startOpen?: boolean;
  mac?: MacView | null;
  answersOthers?: boolean;
  pair?: ReactNode;
  look?: ReactNode;
  folder?: ReactNode;
  projects?: ReactNode;
  appearance?: ReactNode;
  erase?: ReactNode;
}) {
  const [open, setOpen] = useState(startOpen);
  return (
    <Page title={tabs.settings()} lines={[{ text: pageLine(here) }]}>
      {settingsGroups(here, view, log, mac, answersOthers).map((group) => (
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
                  onToggle={row.toggles === "opens" ? onOpens : onAccepts}
                  onAction={onOpenLog}
                  open={open}
                  onMore={() => setOpen(!open)}
                />
              ))}
              {group.id === "this-windows" ? look : null}
              {group.id === "sessions" ? folder : null}
            </ul>
          ) : null}
          {group.id === "projects-here" ? projects : null}
          {group.id === "connection" ? pair : null}
        </Glass>
      ))}
      {appearance}
      {erase}
      <p className="tertiary">{versionLine(ours)}</p>
    </Page>
  );
}

export function SettingsTab({
  here,
  link = null,
  answersOthers = false,
  source = coreSettings,
  glass = coreGlass,
  notices,
  folderSource = coreFolder,
  projectsSource = coreProjects,
  appearanceSource = coreAppearance,
  erasing = coreErasing,
}: {
  here: Here;
  link?: EloLinkState | null;
  answersOthers?: boolean;
  source?: SettingsSource;
  glass?: GlassSource;
  notices?: NoticesSource | undefined;
  folderSource?: FolderSource;
  projectsSource?: ProjectsSource;
  appearanceSource?: AppearanceSource;
  erasing?: ErasingSource;
}) {
  const [view, setView] = useState<SettingsView>({ state: "reading" });
  const mac = useSharedMacView();
  const road = useHomeRoad();
  const [log, setLog] = useState<LogView>({ state: "reading" });

  useEffect(() => {
    let current = true;
    source.logFolder().then(
      (folder) => {
        if (!current) return;
        setLog(
          folder === null
            ? { state: "none" }
            : { state: "known", folder, opening: false, problem: null },
        );
      },
      () => {
        if (current) setLog({ state: "none" });
      },
    );
    return () => {
      current = false;
    };
  }, [source]);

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

  function onSwitch(which: "accepts" | "opens", on: boolean) {
    if (view.state !== "read" || view.saving) return;
    const before = view.saved;
    setView({ state: "read", saved: before, saving: true, problem: null });
    const saving =
      which === "opens" ? source.setOpensWithWindows(on) : source.setAcceptsWarnings(on);
    saving.then(
      (saved) => setView({ state: "read", saved, saving: false, problem: null }),
      (error: unknown) =>
        setView({
          state: "read",
          saved: before,
          saving: false,
          problem: problemOf(error),
          failed: which,
        }),
    );
  }

  function onOpenLog() {
    if (log.state !== "known" || log.opening) return;
    const folder = log.folder;
    setLog({ state: "known", folder, opening: true, problem: null });
    source.openLog().then(
      () => setLog({ state: "known", folder, opening: false, problem: null }),
      (error: unknown) =>
        setLog({ state: "known", folder, opening: false, problem: problemOf(error) }),
    );
  }

  const onWindows = hereComputer(here) === "windows";
  const pair = !onWindows ? undefined : road.isClosed ? (
    <HomeClosedCard road={road} onAgain={homeRoad.reopen} onOk={homeRoad.stopTelling} />
  ) : (
    <LivePairCard link={link} onMac={mac?.settings?.windowsHello ?? null} />
  );
  const look = onWindows ? (
    <>
      {answersOthers ? <NoticesRow source={notices} /> : null}
      <GlassRow source={glass} />
    </>
  ) : undefined;
  const appearance = onWindows ? <AppearanceCard source={appearanceSource} /> : undefined;
  return (
    <SettingsScreen
      here={here}
      view={view}
      log={log}
      onAccepts={(on) => onSwitch("accepts", on)}
      onOpens={(on) => onSwitch("opens", on)}
      onOpenLog={onOpenLog}
      mac={mac}
      answersOthers={answersOthers}
      pair={pair}
      look={look}
      folder={<DefaultFolderRow source={folderSource} />}
      projects={<ProjectFolderRows source={projectsSource} />}
      appearance={appearance}
      erase={<EraseCard source={erasing} />}
    />
  );
}
