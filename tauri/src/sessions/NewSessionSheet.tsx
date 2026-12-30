import { SymbolIcon } from "../shell/Icons.tsx";
import type { ReactNode } from "react";
import type { Computer } from "../computer.ts";
import { Modal } from "../shell/Modal.tsx";
import { AskGlass } from "../shell/Glass.tsx";
import {
  acceptButton,
  acceptFailed,
  acceptWhy,
  placeOf,
  placeWord,
  presetLabel,
  sheetTexts,
  startsWith,
  stepWhy,
  useNewSession,
  type Sheet,
  type SheetActions,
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
    <AskGlass className="sheet" label={title}>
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
              <span className="warning">
                <SymbolIcon name="boltFill" /> {sheetTexts.noConfirmation}
              </span>
            ) : null}
          </Field>
        ) : null}
        <Field title={sheetTexts.folder}>
          <select
            aria-label={sheetTexts.folder}
            className="sheet-folder"
            value={placeWord(sheet.place)}
            onChange={(event) => actions.put(placeOf(event.target.value))}
          >
            <option value="standard">{sheetTexts.standard(sheet.folders?.standard ?? null)}</option>
            {sheet.folders && sheet.folders.used.length > 0 ? (
              <optgroup label={sheetTexts.used(computer)}>
                {sheet.folders.used.map((path) => (
                  <option key={path} value={placeWord({ kind: "used", path })}>
                    {path}
                  </option>
                ))}
              </optgroup>
            ) : null}
            <option value="other">{sheetTexts.other}</option>
          </select>
          {sheet.place.kind === "other" ? (
            <input
              aria-label={sheetTexts.path}
              className="mono sheet-folder"
              value={sheet.folder}
              placeholder={sheetTexts.folderHint(computer)}
              onChange={(event) => actions.type("folder", event.target.value)}
            />
          ) : null}
          {sheet.folders?.problem ? (
            <small className="problem">{sheet.folders.problem}</small>
          ) : null}
        </Field>
        <Field title={sheetTexts.name}>
          <input
            aria-label={sheetTexts.name}
            value={sheet.name}
            placeholder={sheetTexts.nameHint(sheet.suggested)}
            onChange={(event) => actions.type("name", event.target.value)}
          />
        </Field>
        <Field title={sheetTexts.message}>
          <textarea
            aria-label={sheetTexts.message}
            value={sheet.message}
            onChange={(event) => actions.type("message", event.target.value)}
          />
          <small className="secondary">{sheetTexts.messageNote}</small>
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
    </AskGlass>
  );
}

export function NewSessionDialog({
  computer,
  onOpened,
  onCancel,
}: {
  computer: Computer;
  onOpened: (name: string, note: string | null) => void;
  onCancel: () => void;
}) {
  const { sheet, actions } = useNewSession(onOpened);
  return (
    <Modal className="ask-dialog sheet-dialog" onCancel={() => onCancel()}>
      <NewSessionCard computer={computer} sheet={sheet} actions={actions} onCancel={onCancel} />
    </Modal>
  );
}
