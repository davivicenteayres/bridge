import { useState } from "react";
import { Character } from "../characters/Character.tsx";
import { Glass, Page } from "../shell/Glass.tsx";
import { SymbolIcon } from "../shell/Icons.tsx";
import { drafts, type DraftKeeper } from "./drafts.ts";
import { PresetEditor, outsideOf } from "./PresetEditor.tsx";
import {
  canSave,
  differsFromCcd,
  hasChanges,
  lineOf,
  needsConfirmation,
  roleOf,
  type Choices,
  type Preset,
  type PresetActions,
  type PresetsState,
} from "./presets.ts";
import {
  presetBits,
  presetAsks,
  presetButtons,
  presetElsewhere,
  presetsPage,
} from "../words/presets.ts";
import { buttons as said } from "../words/shared.ts";

type Ask = { title: string; says: string; yes: string; run: () => void };

export function asks(name: string) {
  return {
    leave: {
      title: presetAsks.discardYours(),
      says: presetAsks.discardSays(),
      yes: presetButtons.discard(),
    },
    skip: {
      title: presetAsks.skip({ name }),
      says: presetAsks.skipSays(),
      yes: presetButtons.turnOn(),
    },
    reset: {
      title: presetAsks.reset({ name }),
      says: presetAsks.resetSays(),
      yes: presetButtons.reset(),
    },
    remove: {
      title: presetAsks.delete({ name }),
      says: presetAsks.deleteSays(),
      yes: presetButtons.delete(),
    },
  } as const;
}

function AskCard({ ask, cancel }: { ask: Ask; cancel: () => void }) {
  return (
    <Glass className="ask" tint="orange" label={ask.title}>
      <b>{ask.title}</b>
      <p className="callout">{ask.says}</p>
      <div className="buttons">
        <button type="button" className="capsule" onClick={cancel}>
          {said.cancel()}
        </button>
        <button type="button" className="capsule danger" onClick={ask.run}>
          {ask.yes}
        </button>
      </div>
    </Glass>
  );
}

function PresetList({
  presets,
  choices,
  chosen,
  edited,
  onMac,
  pick,
  create,
}: {
  presets: Preset[];
  choices: Choices;
  chosen: string;
  edited: boolean;
  onMac: boolean;
  pick: (id: string) => void;
  create: () => void;
}) {
  return (
    <section className="preset-list" aria-label="Presets">
      <ul>
        {presets.map((preset) => (
          <li key={preset.id}>
            <button
              type="button"
              className="preset-card"
              aria-pressed={preset.id === chosen}
              onClick={() => pick(preset.id)}
            >
              <span className="preset-who">
                <Character role={roleOf(preset)} mood="working" size={34} />
                <span>
                  <b>{preset.name}</b>
                  <small className="secondary">{lineOf(preset, choices)}</small>
                </span>
              </span>
              <span className="preset-marks">
                {preset.id === chosen && edited ? (
                  <span className="dot orange" aria-label={presetsPage.unsaved()} />
                ) : null}
                {outsideOf(preset, onMac) !== "off" ? (
                  <span className="pill" title={presetElsewhere.name()}>
                    {outsideOf(preset, onMac) === "on" ? presetBits.fromOutsideTag() : "Windows"}
                  </span>
                ) : null}
                {preset.skipPermissions ? (
                  <span
                    className="bolt"
                    role="img"
                    title={presetsPage.skips()}
                    aria-label={presetsPage.skips()}
                  >
                    <SymbolIcon name="boltFill" />
                  </span>
                ) : null}
              </span>
            </button>
          </li>
        ))}
      </ul>
      <button type="button" className="preset-new" onClick={create}>
        <SymbolIcon name="plus" /> {presetsPage.newOne()}
      </button>
    </section>
  );
}

export function PresetsBoard({
  presets,
  choices,
  actions,
  onMac,
  keeper = drafts,
}: {
  presets: Preset[];
  choices: Choices;
  actions: PresetActions;
  onMac: boolean;
  keeper?: DraftKeeper;
}) {
  const [chosen, setChosen] = useState<string>(() => keeper.read()?.id ?? presets[0]?.id ?? "");
  const [draft, showDraft] = useState<Preset | null>(() => keeper.read());
  const [ask, setAsk] = useState<Ask | null>(null);
  const [problem, setProblem] = useState<string | null>(null);

  const saved = presets.find((preset) => preset.id === chosen) ?? presets[0];
  if (saved === undefined) {
    return <p className="secondary">{presetsPage.none()}</p>;
  }
  const current = draft !== null && draft.id === saved.id ? draft : saved;
  const edited = hasChanges(current, saved);
  const texts = asks(current.name);

  const setDraft = (next: Preset | null) => {
    showDraft(next);
    keeper.keep(next !== null && hasChanges(next, saved) ? next : null);
  };
  const leaveThen = (go: () => void) => {
    if (!edited) {
      go();
      return;
    }
    setAsk({
      ...texts.leave,
      run: () => {
        setAsk(null);
        setDraft(null);
        go();
      },
    });
  };
  const open = (id: string) => {
    setChosen(id);
    setDraft(null);
    setProblem(null);
  };
  const done = (result: string | null) => setProblem(result);
  const made = (result: Preset | string) => {
    if (typeof result === "string") setProblem(result);
    else open(result.id);
  };

  const buttons = (
    <>
      {saved.builtIn ? (
        differsFromCcd(saved, choices) ? (
          <button
            type="button"
            className="capsule"
            title={presetButtons.resetHint()}
            onClick={() =>
              setAsk({
                ...texts.reset,
                run: () => {
                  setAsk(null);
                  setDraft(null);
                  void actions.reset(saved.id).then(done);
                },
              })
            }
          >
            {presetButtons.reset()}
          </button>
        ) : null
      ) : (
        <button
          type="button"
          className="capsule danger"
          onClick={() =>
            setAsk({
              ...texts.remove,
              run: () => {
                setAsk(null);
                void actions.remove(saved.id).then((result) => {
                  done(result);
                  if (result === null) open(presets[0]?.id ?? "");
                });
              },
            })
          }
        >
          {presetButtons.delete()}
        </button>
      )}
      <button
        type="button"
        className="capsule"
        disabled={edited}
        title={edited ? presetButtons.saveFirst() : presetButtons.copyHint()}
        onClick={() => void actions.duplicate(saved.id).then(made)}
      >
        {presetButtons.duplicate()}
      </button>
      <button
        type="button"
        className="capsule primary"
        disabled={!canSave(current, saved)}
        onClick={() =>
          void actions.save(current).then((result) => {
            done(result);
            if (result === null) setDraft(null);
          })
        }
      >
        {presetButtons.save()}
      </button>
    </>
  );

  return (
    <div className="presets">
      <div className="preset-column">
        <PresetList
          onMac={onMac}
          presets={presets}
          choices={choices}
          chosen={saved.id}
          edited={edited}
          pick={(id) => leaveThen(() => open(id))}
          create={() => leaveThen(() => void actions.create().then(made))}
        />
        <p className="secondary preset-note">{presetsPage.line()}</p>
      </div>
      <div className="preset-side">
        {ask ? <AskCard ask={ask} cancel={() => setAsk(null)} /> : null}
        <PresetEditor
          draft={current}
          saved={saved}
          choices={choices}
          change={(patch) => setDraft({ ...current, ...patch })}
          turnSkip={(on) => {
            if (!needsConfirmation(on, saved)) {
              setDraft({ ...current, skipPermissions: on });
              return;
            }
            setAsk({
              ...texts.skip,
              run: () => {
                setAsk(null);
                setDraft({ ...current, skipPermissions: true });
              },
            });
          }}
          buttons={buttons}
          problem={problem}
          onMac={onMac}
        />
      </div>
    </div>
  );
}

export function PresetsScreen({
  presets,
  actions,
  onMac,
  keeper = drafts,
}: {
  presets: PresetsState;
  actions: PresetActions;
  onMac: boolean;
  keeper?: DraftKeeper;
}) {
  switch (presets.state) {
    case "looking":
      return (
        <Page title="Presets" lines={[]}>
          <p className="secondary">{presetsPage.reading()}</p>
        </Page>
      );
    case "failed":
      return (
        <Page title="Presets" lines={[{ text: presets.why, problem: true }]}>
          {null}
        </Page>
      );
    case "seen":
      return (
        <Page title="Presets" lines={[]}>
          <PresetsBoard
            presets={presets.presets}
            choices={presets.choices}
            actions={actions}
            onMac={onMac}
            keeper={keeper}
          />
        </Page>
      );
  }
}
