import { useEffect, useState } from "react";
import { saidBy } from "./defaultFolder.ts";
import {
  coreProjects,
  nameOf,
  type ProjectKept,
  type ProjectsSource,
  type ProjectsView,
} from "./projectFolders.ts";
import { settingsFolders } from "../words/settings.ts";
import { buttons } from "../words/shared.ts";

export type Form = { before: string | null; folder: string; name: string | null };

export type ProjectsState = {
  view: ProjectsView | null;
  form: Form | null;
  forgetting: string | null;
  working: boolean;
  problem: string | null;
};

export const firstProjects: ProjectsState = {
  view: null,
  form: null,
  forgetting: null,
  working: false,
  problem: null,
};

export const formName = (form: Form) => form.name ?? nameOf(form.folder);

type Acts = {
  onForm: (form: Form | null) => void;
  onSave: (form: Form) => void;
  onForgetting: (project: string | null) => void;
  onForget: (project: string) => void;
};

function FormRow({ form, state, acts }: { form: Form; state: ProjectsState; acts: Acts }) {
  const name = formName(form);
  const isReady = form.folder.trim() !== "" && name.trim() !== "";
  return (
    <li className="folder-row">
      <div>
        <label>
          <small className="secondary">{settingsFolders.path()}</small>
          <input
            className="mono"
            value={form.folder}
            disabled={state.working}
            onChange={(event) => acts.onForm({ ...form, folder: event.target.value })}
          />
        </label>
        <label>
          <small className="secondary">{settingsFolders.projectName()}</small>
          <input
            value={name}
            disabled={state.working}
            onChange={(event) => acts.onForm({ ...form, name: event.target.value })}
          />
        </label>
        <small className="secondary">{settingsFolders.sameName()}</small>
        <Problem text={state.problem} />
      </div>
      <div className="folder-buttons">
        <button
          type="button"
          className="capsule"
          disabled={state.working}
          onClick={() => acts.onForm(null)}
        >
          {buttons.cancel()}
        </button>
        <button
          type="button"
          className="capsule primary"
          disabled={state.working || !isReady}
          onClick={() => acts.onSave(form)}
        >
          {state.working ? settingsFolders.keeping() : settingsFolders.keep()}
        </button>
      </div>
    </li>
  );
}

function Problem({ text }: { text: string | null }) {
  return text === null ? null : (
    <small className="problem" role="status">
      {text}
    </small>
  );
}

function KeptRow({ one, state, acts }: { one: ProjectKept; state: ProjectsState; acts: Acts }) {
  const { project, folder } = one;
  const isAsking = state.forgetting === project;
  return (
    <li className="folder-row">
      <div>
        <span>{project}</span>
        <span className="mono">{folder}</span>
        <Problem text={one.problem} />
        {isAsking ? <small className="secondary">{settingsFolders.stays()}</small> : null}
      </div>
      <div className="folder-buttons">
        <button
          type="button"
          className="capsule"
          disabled={state.working}
          onClick={() =>
            isAsking
              ? acts.onForgetting(null)
              : acts.onForm({ before: project, folder, name: project })
          }
        >
          {isAsking ? buttons.cancel() : settingsFolders.change()}
        </button>
        <button
          type="button"
          className="capsule"
          disabled={state.working}
          onClick={() => (isAsking ? acts.onForget(project) : acts.onForgetting(project))}
        >
          {settingsFolders.forget()}
        </button>
      </div>
    </li>
  );
}

export function ProjectFolderRowsView({ state, acts }: { state: ProjectsState; acts: Acts }) {
  const { view, form } = state;
  const canAdd = view !== null && view.problem === null;
  return (
    <ul className="rows">
      {view === null && state.problem === null ? (
        <li className="secondary">{settingsFolders.readingProjects()}</li>
      ) : null}
      {view?.problem ? (
        <li>
          <Problem text={view.problem} />
        </li>
      ) : null}
      {canAdd && view.kept.length === 0 && form === null ? (
        <li className="secondary">{settingsFolders.noProjects()}</li>
      ) : null}
      {view?.kept.map((one) =>
        form?.before === one.project ? (
          <FormRow key={one.project} form={form} state={state} acts={acts} />
        ) : (
          <KeptRow key={one.project} one={one} state={state} acts={acts} />
        ),
      )}
      {form?.before === null ? <FormRow form={form} state={state} acts={acts} /> : null}
      {form === null && state.problem !== null ? (
        <li>
          <Problem text={state.problem} />
        </li>
      ) : null}
      {canAdd && form === null ? (
        <li>
          <button
            type="button"
            className="capsule"
            disabled={state.working}
            onClick={() => acts.onForm({ before: null, folder: "", name: null })}
          >
            {settingsFolders.add()}
          </button>
        </li>
      ) : null}
    </ul>
  );
}

export async function settled(
  state: ProjectsState,
  asked: Promise<ProjectsView>,
): Promise<ProjectsState> {
  try {
    return { ...firstProjects, view: await asked };
  } catch (error) {
    return { ...state, working: false, problem: saidBy(error) };
  }
}

export function ProjectFolderRows({ source = coreProjects }: { source?: ProjectsSource }) {
  const [state, setState] = useState(firstProjects);

  useEffect(() => {
    let current = true;
    void settled(firstProjects, source.read()).then((now) => {
      if (current) setState(now);
    });
    return () => {
      current = false;
    };
  }, [source]);

  const ask = (asked: () => Promise<ProjectsView>) => {
    if (state.working) return;
    const now = { ...state, working: true, problem: null };
    setState(now);
    void settled(now, asked()).then(setState);
  };

  return (
    <ProjectFolderRowsView
      state={state}
      acts={{
        onForm: (form) => setState({ ...state, form, forgetting: null, problem: null }),
        onSave: (form) =>
          ask(() => source.keep(form.before, formName(form).trim(), form.folder.trim())),
        onForgetting: (forgetting) => setState({ ...state, form: null, forgetting, problem: null }),
        onForget: (project) => ask(() => source.forget(project)),
      }}
    />
  );
}
