import type { ReactNode } from "react";
import { Segmented } from "../shell/Segmented.tsx";
import { Character } from "../characters/Character.tsx";
import { Glass } from "../shell/Glass.tsx";
import { SymbolIcon } from "../shell/Icons.tsx";
import {
  effortsFor,
  hasChanges,
  modelGone,
  roleOf,
  shortcutHint,
  summaryOf,
  toolChips,
  windowMarks,
  windowSlider,
  windowStep,
  windowText,
  type Choice,
  type Choices,
  type Preset,
} from "./presets.ts";
import {
  presetBits,
  presetElsewhere,
  presetFields,
  presetHints,
  presetReads,
  presetSkip,
  presetsPage,
} from "../words/presets.ts";

export type Outside = "off" | "onlyHome" | "on";

export const outsideOf = (
  preset: Pick<Preset, "openFromOthers" | "openFromOutside">,
  onMac: boolean,
): Outside => {
  if (preset.openFromOthers) return "on";
  return onMac && preset.openFromOutside ? "onlyHome" : "off";
};

export function readSays(draft: Preset): string {
  if (draft.skipPermissions) return presetReads.locked();
  return draft.readOutside ? presetReads.on() : presetReads.off();
}

function Row({ title, hint, children }: { title: string; hint?: string; children: ReactNode }) {
  return (
    <li className="preset-row">
      <div>
        <b>{title}</b>
        {hint ? <small className="secondary">{hint}</small> : null}
      </div>
      <div className="preset-field">{children}</div>
    </li>
  );
}

function Switch({
  name,
  on,
  turn,
  says,
  warn,
  locked,
}: {
  name: string;
  on: boolean;
  turn: (on: boolean) => void;
  says: string;
  warn?: boolean;
  locked?: boolean;
}) {
  return (
    <div className="preset-switch">
      <button
        type="button"
        role="switch"
        aria-checked={on}
        aria-label={name}
        className="switch"
        disabled={locked}
        onClick={() => turn(!on)}
      />
      <div>
        <b>{name}</b>
        <small className={warn && on ? "orange-text" : "secondary"}>{says}</small>
      </div>
    </div>
  );
}

const tools = (): Choice[] => [
  { id: "lean", label: presetFields.lean() },
  { id: "full", label: presetFields.full() },
];

export function PresetEditor({
  draft,
  saved,
  choices,
  change,
  turnSkip,
  buttons,
  problem,
  onMac,
}: {
  draft: Preset;
  saved: Preset;
  choices: Choices;
  change: (patch: Partial<Preset>) => void;
  turnSkip: (on: boolean) => void;
  buttons: ReactNode;
  problem: string | null;
  onMac: boolean;
}) {
  const edited = hasChanges(draft, saved);
  const outside = outsideOf(draft, onMac);
  const gone = modelGone(choices, draft.model);
  return (
    <Glass className="preset-editor" label={presetsPage.label({ name: saved.name })}>
      <header className="preset-head">
        <Character role={roleOf(draft)} mood="working" size={52} />
        <div>
          <h2>
            {draft.name.trim() === "" ? presetsPage.unnamed() : draft.name}
            {edited ? <span className="pill orange">{presetsPage.unsaved()}</span> : null}
          </h2>
          <small className="secondary">{summaryOf(saved, choices)}</small>
        </div>
        <div className="buttons">{buttons}</div>
      </header>
      {problem ? <p className="problem">{problem}</p> : null}
      <ul className="preset-rows">
        <Row title={presetFields.nameAndShortcut()}>
          <input
            aria-label={presetFields.name()}
            value={draft.name}
            onChange={(event) => change({ name: event.target.value })}
          />
          <input
            aria-label={presetFields.shortcut()}
            className="mono shortcut"
            value={draft.shortcut}
            placeholder={presetBits.shortcutHint()}
            onChange={(event) => change({ shortcut: event.target.value })}
          />
          <small className="secondary">{shortcutHint(draft.shortcut)}</small>
        </Row>
        <Row title={presetFields.program()} hint={presetHints.program()}>
          <Segmented
            name={presetFields.program()}
            options={[{ id: "claude", label: "Claude Code" }]}
            chosen={draft.program}
            pick={() => {}}
          />
          <small className="secondary">{presetFields.othersLater()}</small>
        </Row>
        <Row title={presetFields.model()}>
          <Segmented
            name={presetFields.model()}
            options={choices.models}
            chosen={draft.model}
            pick={(model) => change({ model })}
          />
          {gone ? <small className="orange-text">{gone}</small> : null}
        </Row>
        <Row title={presetFields.effort()} hint={presetHints.effort()}>
          <Segmented
            name={presetFields.effort()}
            options={effortsFor(choices, draft.model, draft.effort)}
            chosen={draft.effort}
            pick={(effort) => change({ effort })}
          />
        </Row>
        <Row title={presetFields.window()} hint={presetHints.window()}>
          <div className="window-slider">
            <input
              type="range"
              aria-label={presetFields.window()}
              aria-valuetext={windowText(windowStep(draft.contextWindow))}
              min={windowSlider.min}
              max={windowSlider.max}
              step={windowSlider.step}
              value={windowStep(draft.contextWindow)}
              onChange={(event) =>
                change({ contextWindow: windowStep(Number(event.target.value)) })
              }
            />
            <div className="window-marks" aria-hidden="true">
              {windowMarks.map((mark) => (
                <span
                  key={mark}
                  className={mark === windowStep(draft.contextWindow) ? "chosen" : undefined}
                >
                  {windowText(mark)}
                </span>
              ))}
            </div>
            {windowMarks.includes(windowStep(draft.contextWindow)) ? null : (
              <span className="window-value">{windowText(windowStep(draft.contextWindow))}</span>
            )}
          </div>
        </Row>
        <Row
          title={presetFields.tools()}
          hint={draft.tools === "lean" ? presetFields.leanHint() : presetFields.fullHint()}
        >
          <Segmented
            name={presetFields.tools()}
            options={tools()}
            chosen={draft.tools}
            pick={(id) => change({ tools: id === "full" ? "full" : "lean" })}
          />
          <ul className="tool-chips" aria-label={presetsPage.toolsLead()}>
            {toolChips(draft.tools, choices.leanTools).map((chip) => (
              <li key={chip.text} className={chip.on ? "tool-chip" : "tool-chip off"}>
                {chip.text}
                {chip.on ? null : <span className="hidden-text">{presetsPage.butNot()}</span>}
              </li>
            ))}
          </ul>
        </Row>
        <Row title={presetFields.permissions()}>
          <Switch
            name={presetSkip.name()}
            on={draft.skipPermissions}
            turn={turnSkip}
            says={draft.skipPermissions ? presetSkip.on() : presetSkip.off()}
            warn
          />
        </Row>
        <Row title={presetFields.outside()} hint={presetFields.outsideHint()}>
          <Switch
            name={presetReads.name()}
            on={draft.readOutside || draft.skipPermissions}
            turn={(on) => change({ readOutside: on })}
            says={readSays(draft)}
            locked={draft.skipPermissions}
          />
        </Row>
        <Row title={presetBits.fromOutside()} hint={presetBits.others()}>
          <Switch
            name={presetElsewhere.name()}
            on={outside !== "off"}
            turn={(on) => change({ openFromOthers: on, openFromOutside: on })}
            says={presetElsewhere[outside]()}
          />
          {outside === "onlyHome" ? (
            <button
              type="button"
              className="capsule"
              onClick={() => change({ openFromOthers: true })}
            >
              {presetElsewhere.alsoOthers()}
            </button>
          ) : null}
        </Row>
        <Row title={presetFields.instructions()} hint={presetHints.instructions()}>
          <textarea
            aria-label={presetFields.instructions()}
            value={draft.extraInstructions}
            onChange={(event) => change({ extraInstructions: event.target.value })}
          />
        </Row>
        <Row title={presetFields.character()} hint={presetHints.optional()}>
          <select
            aria-label={presetFields.character()}
            value={draft.role ?? ""}
            onChange={(event) =>
              change({ role: event.target.value === "" ? null : event.target.value })
            }
          >
            <option value="">{presetFields.noCharacter()}</option>
            {choices.roles.map((role) => (
              <option key={role.id} value={role.id}>
                {role.label}
              </option>
            ))}
          </select>
          <small className="secondary">{presetFields.characterHint()}</small>
        </Row>
      </ul>
      <p className="secondary callout keys-note">
        <SymbolIcon name="lockFill" /> {presetFields.keys()}
      </p>
    </Glass>
  );
}
