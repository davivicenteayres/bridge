import { useEffect, useRef, type ReactNode } from "react";
import type { Computer } from "../computer.ts";
import { Glass } from "../shell/Glass.tsx";
import {
  acceptButton,
  acceptFailed,
  acceptWhy,
  presetLabel,
  sheetTexts,
  startsWith,
  stepWhy,
  useNewSession,
  type Sheet,
  type SheetActions,
  suggestedName,
} from "./newSession.ts";

function Field({ title, children }: { title: string; children: ReactNode }) {
  return (
    <li>
      <div>
        <b>{title}</b>
      </div>
      <div className="preset-field">{children}</div>
    </li>
  );
}

function AskBox({
  sheet,
  computer,
  actions,
}: {
  sheet: Sheet;
  computer: Computer;
  actions: SheetActions;
}) {
  const { ask } = sheet;
  if (ask === null) return null;
  if (!ask.tried) {
    return (
      <div className="sheet-ask" role="status">
        <p className="warning">{acceptWhy(ask.step, computer)}</p>
        <button
          type="button"
          className="capsule"
          disabled={sheet.opening}
          onClick={() => actions.accept(ask.step)}
        >
          {acceptButton(ask.step)}
        </button>
      </div>
    );
  }
  return (
    <div className="sheet-ask" role="status">
      <p className="warning">
        {acceptFailed(ask.step, computer)} {stepWhy(ask.step, computer)}
      </p>
      {ask.command ? (
        <>
          <code className="sheet-command mono">{ask.command}</code>
          <button type="button" className="capsule" onClick={actions.copy}>
            {sheetTexts.copy}
          </button>
        </>
      ) : null}
      {sheet.note ? <p className="secondary">{sheet.note}</p> : null}
    </div>
  );
}

export function NewSessionCard({
  computer,
  sheet,
  actions,
  onCancel,
}: {
  computer: Computer;
  sheet: Sheet;
  actions: SheetActions;
  onCancel: () => void;
}) {
  const title = sheetTexts.title(computer);
  const read = sheet.presets.state === "read" ? sheet.presets : null;
  const preset = read?.list.find((one) => one.id === sheet.presetId) ?? null;
  return (
    <Glass className="ask sheet" label={title}>
      <h2 className="ask-title">{title}</h2>
      <p className="secondary">{sheetTexts.subtitle}</p>
      {sheet.presets.state === "reading" ? <p className="secondary">{sheetTexts.loading}</p> : null}
      {sheet.presets.state === "failed" ? <p className="problem">{sheet.presets.why}</p> : null}
      <ul className="preset-rows">
        <Field title={sheetTexts.preset}>
          <select
            aria-label={sheetTexts.preset}
            value={sheet.presetId}
            disabled={read === null}
            onChange={(event) => actions.choose(event.target.value)}
          >
            {read?.list.map((one) => (
              <option key={one.id} value={one.id}>
                {presetLabel(one)}
              </option>
            ))}
          </select>
        </Field>
        {preset && read ? (
          <Field title={sheetTexts.startsWith}>
            <span className="secondary">{startsWith(preset, read.choices)}</span>
            {preset.skipPermissions ? (
              <span className="warning">⚡ {sheetTexts.noConfirmation}</span>
            ) : null}
          </Field>
        ) : null}
        <Field title={sheetTexts.folder}>
          <input
            aria-label={sheetTexts.folder}
            className="mono sheet-folder"
            value={sheet.folder}
            placeholder={sheetTexts.folderHint(computer)}
            onChange={(event) => actions.type("folder", event.target.value)}
          />
        </Field>
        <Field title={sheetTexts.name}>
          <input
            aria-label={sheetTexts.name}
            value={sheet.name}
            placeholder={sheetTexts.nameHint(suggestedName(sheet))}
            onChange={(event) => actions.type("name", event.target.value)}
          />
        </Field>
        <Field title={sheetTexts.invite}>
          <textarea
            aria-label={sheetTexts.invite}
            value={sheet.invite}
            onChange={(event) => actions.type("invite", event.target.value)}
          />
          <small className="secondary">{sheetTexts.inviteNote}</small>
        </Field>
      </ul>
      <AskBox sheet={sheet} computer={computer} actions={actions} />
      {sheet.problem && sheet.ask === null ? <p className="problem">{sheet.problem}</p> : null}
      <div className="ask-buttons">
        <button type="button" className="capsule" onClick={onCancel}>
          {sheetTexts.cancel}
        </button>
        <button
          type="button"
          className="capsule primary"
          disabled={sheet.opening || preset === null}
          onClick={actions.open}
        >
          {sheet.opening ? sheetTexts.opening : sheet.ask ? sheetTexts.again : sheetTexts.open}
        </button>
      </div>
    </Glass>
  );
}

export function NewSessionDialog({
  computer,
  onOpened,
  onCancel,
}: {
  computer: Computer;
  onOpened: (name: string) => void;
  onCancel: () => void;
}) {
  const { sheet, actions } = useNewSession(onOpened);
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const open = dialog.current;
    if (open && !open.open) open.showModal();
    return () => open?.close();
  }, []);
  return (
    <dialog
      ref={dialog}
      className="ask-dialog sheet-dialog"
      onCancel={(event) => {
        event.preventDefault();
        onCancel();
      }}
    >
      <NewSessionCard computer={computer} sheet={sheet} actions={actions} onCancel={onCancel} />
    </dialog>
  );
}
