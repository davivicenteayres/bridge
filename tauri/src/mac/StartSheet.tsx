import { useEffect, useRef, useState, type ReactNode } from "react";
import { Glass } from "../shell/Glass.tsx";
import type { MacView } from "./macView.ts";
import { firstForm, formProblem, offered, startTexts, type StartForm } from "./start.ts";

export type StartState = { opening: boolean; problem: string | null };

function Field({ label, children }: { label: string; children: ReactNode }) {
  return (
    <label className="start-field">
      <span className="secondary">{label}</span>
      {children}
    </label>
  );
}

export function StartCard({
  mac,
  form,
  state,
  onChange,
  onOpen,
  onCancel,
}: {
  mac: MacView;
  form: StartForm;
  state: StartState;
  onChange: (form: StartForm) => void;
  onOpen: () => void;
  onCancel: () => void;
}) {
  const problem = state.problem ?? (form.invite.trim() === "" ? null : formProblem(form));
  const ready = !state.opening && formProblem(form) === null && offered(mac, form);
  return (
    <Glass className="ask start" label={startTexts.title}>
      <h2 className="ask-title">{startTexts.title}</h2>
      <p className="ask-message secondary">{startTexts.lead}</p>
      <Field label={startTexts.preset}>
        <select
          value={form.preset}
          onChange={(event) => onChange({ ...form, preset: event.target.value })}
        >
          {mac.starts.map((preset) => (
            <option key={preset.id} value={preset.id}>
              {preset.name}
            </option>
          ))}
        </select>
      </Field>
      <Field label={startTexts.project}>
        <select
          value={form.project}
          onChange={(event) => onChange({ ...form, project: event.target.value })}
        >
          {(mac.settings?.projectFolders ?? []).map((kept) => (
            <option key={kept.project} value={kept.project}>
              {kept.project}
            </option>
          ))}
        </select>
      </Field>
      <Field label={startTexts.name}>
        <input
          value={form.name}
          placeholder={startTexts.nameHint}
          onChange={(event) => onChange({ ...form, name: event.target.value })}
        />
      </Field>
      <Field label={startTexts.nick}>
        <input
          value={form.nick}
          placeholder={startTexts.nickHint}
          onChange={(event) => onChange({ ...form, nick: event.target.value })}
        />
      </Field>
      <Field label={startTexts.invite}>
        <textarea
          value={form.invite}
          spellCheck={false}
          onChange={(event) => onChange({ ...form, invite: event.target.value })}
        />
        <span className="tertiary">{startTexts.inviteNote}</span>
      </Field>
      {problem ? (
        <p className="session-notice problem" role="status">
          {problem}
        </p>
      ) : null}
      <div className="ask-buttons">
        <button type="button" className="capsule" onClick={onCancel}>
          {startTexts.cancel}
        </button>
        <button type="button" className="capsule primary" disabled={!ready} onClick={onOpen}>
          {startTexts.open}
        </button>
      </div>
    </Glass>
  );
}

export function StartSheet({
  mac,
  state,
  onOpen,
  onCancel,
}: {
  mac: MacView;
  state: StartState;
  onOpen: (form: StartForm) => void;
  onCancel: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [form, setForm] = useState<StartForm>(() => firstForm(mac));
  useEffect(() => {
    const open = dialog.current;
    if (open && !open.open) open.showModal();
    return () => open?.close();
  }, []);
  return (
    <dialog
      ref={dialog}
      className="ask-dialog"
      onCancel={(event) => {
        event.preventDefault();
        onCancel();
      }}
    >
      <StartCard
        mac={mac}
        form={form}
        state={state}
        onChange={setForm}
        onOpen={() => onOpen(form)}
        onCancel={onCancel}
      />
    </dialog>
  );
}
