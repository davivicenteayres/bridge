import { useEffect, useState } from "react";
import { coreFolder, saidBy, type FolderSource, type FolderView } from "./defaultFolder.ts";
import { settingsFolders } from "../words/settings.ts";
import { buttons } from "../words/shared.ts";

export type RowState = {
  view: FolderView | null;
  editing: boolean;
  typed: string;
  working: boolean;
  note: string | null;
  problem: string | null;
};

export const firstRow: RowState = {
  view: null,
  editing: false,
  typed: "",
  working: false,
  note: null,
  problem: null,
};

export function DefaultFolderRowView({
  state,
  onEdit,
  onType,
  onChoose,
}: {
  state: RowState;
  onEdit: (editing: boolean) => void;
  onType: (typed: string) => void;
  onChoose: (folder: string | null) => void;
}) {
  const { view, working } = state;
  const problem = state.problem ?? view?.problem ?? null;
  const factory = view?.chosen ? view.factory : null;
  return (
    <li className="folder-row">
      <div>
        <span>{settingsFolders.standardShort()}</span>
        <small className="secondary">{settingsFolders.standardHere()}</small>
        {view?.folder ? <span className="mono">{view.folder}</span> : null}
        {view === null && problem === null ? (
          <small className="secondary">{settingsFolders.reading()}</small>
        ) : null}
        {problem ? (
          <small className="problem" role="status">
            {problem}
          </small>
        ) : null}
        {state.note ? (
          <small className="secondary" role="status">
            {state.note}
          </small>
        ) : null}
        {state.editing ? (
          <>
            <input
              aria-label={settingsFolders.newPath()}
              className="mono"
              value={state.typed}
              placeholder={view?.factory ?? ""}
              disabled={working}
              onChange={(event) => onType(event.target.value)}
            />
            <small className="secondary">{settingsFolders.trust()}</small>
          </>
        ) : null}
      </div>
      <div className="folder-buttons">
        {state.editing ? (
          <>
            <button
              type="button"
              className="capsule"
              disabled={working}
              onClick={() => onEdit(false)}
            >
              {buttons.cancel()}
            </button>
            <button
              type="button"
              className="capsule primary"
              disabled={working || state.typed.trim() === ""}
              onClick={() => onChoose(state.typed.trim())}
            >
              {working ? settingsFolders.using() : settingsFolders.trustAndUse()}
            </button>
          </>
        ) : (
          <>
            {factory ? (
              <button
                type="button"
                className="capsule"
                disabled={working}
                onClick={() => onChoose(null)}
              >
                {settingsFolders.backTo({ folder: factory })}
              </button>
            ) : null}
            <button
              type="button"
              className="capsule"
              disabled={view === null || working}
              onClick={() => onEdit(true)}
            >
              {settingsFolders.change()}
            </button>
          </>
        )}
      </div>
    </li>
  );
}

export async function choosing(
  state: RowState,
  folder: string | null,
  source: FolderSource,
): Promise<RowState> {
  try {
    const { view, trusted } = await source.choose(folder);
    return { ...firstRow, view, note: trusted ? null : settingsFolders.asksIfNeeded() };
  } catch (error) {
    return { ...state, working: false, note: null, problem: saidBy(error) };
  }
}

export function DefaultFolderRow({ source = coreFolder }: { source?: FolderSource }) {
  const [state, setState] = useState<RowState>(firstRow);

  useEffect(() => {
    let current = true;
    source.read().then(
      (view) => {
        if (current) setState((now) => ({ ...now, view }));
      },
      (error: unknown) => {
        if (current) setState((now) => ({ ...now, problem: saidBy(error) }));
      },
    );
    return () => {
      current = false;
    };
  }, [source]);

  return (
    <DefaultFolderRowView
      state={state}
      onEdit={(editing) => setState({ ...state, editing, typed: "", note: null, problem: null })}
      onType={(typed) => setState({ ...state, typed })}
      onChoose={(folder) => {
        if (state.working) return;
        const asked = { ...state, working: true, note: null, problem: null };
        setState(asked);
        void choosing(asked, folder, source).then(setState);
      }}
    />
  );
}
