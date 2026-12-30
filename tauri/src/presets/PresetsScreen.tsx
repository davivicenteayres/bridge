import { useState } from "react";
import { Character } from "../characters/Character.tsx";
import { Glass, Page } from "../shell/Glass.tsx";
import { SymbolIcon } from "../shell/Icons.tsx";
import { drafts, type DraftKeeper } from "./drafts.ts";
import { PresetEditor, outsideOf, outsideTexts } from "./PresetEditor.tsx";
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

export const pageLine = "Um preset diz como o agente nasce. Vale em todos os seus computadores.";

type Ask = { title: string; says: string; yes: string; run: () => void };

export function asks(name: string) {
  return {
    leave: {
      title: "Descartar o que você mudou?",
      says: "O que você mudou e não salvou se perde.",
      yes: "Descartar",
    },
    skip: {
      title: `Deixar o ${name} agir sem pedir confirmação?`,
      says: "Os agentes deste preset vão rodar comandos, mudar arquivos e usar a rede sem perguntar antes. Ligue só num preset em que você confia.",
      yes: "Ligar",
    },
    reset: {
      title: `Voltar o ${name} aos valores do ccd?`,
      says: "Modelo, esforço, janela, ferramentas, permissões e instruções voltam a ser os do ccd.",
      yes: "Voltar ao ccd",
    },
    remove: {
      title: `Apagar o preset ${name}?`,
      says: "Os agentes que já estão ligados com ele continuam rodando.",
      yes: "Apagar",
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
          Cancelar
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
              <Character role={roleOf(preset)} mood="working" size={34} />
              <span>
                <b>{preset.name}</b>
                <small className="secondary">{lineOf(preset, choices)}</small>
              </span>
              {preset.id === chosen && edited ? (
                <span className="dot orange" aria-label="não salvo" />
              ) : null}
              {outsideOf(preset, onMac) !== "off" ? (
                <span className="pill" title={outsideTexts.name}>
                  {outsideOf(preset, onMac) === "on" ? "de fora" : "Windows"}
                </span>
              ) : null}
              {preset.skipPermissions ? (
                <span
                  className="bolt"
                  role="img"
                  title="Age sem pedir confirmação"
                  aria-label="Age sem pedir confirmação"
                >
                  <SymbolIcon name="boltFill" />
                </span>
              ) : null}
            </button>
          </li>
        ))}
      </ul>
      <button type="button" className="preset-new" onClick={create}>
        <SymbolIcon name="plus" /> Novo preset
      </button>
    </section>
  );
}

export function PresetsBoard({
  presets,
  choices,
  actions,
  onMac,
  channels,
  keeper = drafts,
}: {
  presets: Preset[];
  choices: Choices;
  actions: PresetActions;
  onMac: boolean;
  channels: boolean;
  keeper?: DraftKeeper;
}) {
  const [chosen, setChosen] = useState<string>(() => keeper.read()?.id ?? presets[0]?.id ?? "");
  const [draft, showDraft] = useState<Preset | null>(() => keeper.read());
  const [ask, setAsk] = useState<Ask | null>(null);
  const [problem, setProblem] = useState<string | null>(null);

  const saved = presets.find((preset) => preset.id === chosen) ?? presets[0];
  if (saved === undefined) {
    return <p className="secondary">Nenhum preset.</p>;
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
            title="Põe os valores do ccd de volta"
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
            Voltar ao ccd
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
          Apagar
        </button>
      )}
      <button
        type="button"
        className="capsule"
        disabled={edited}
        title={edited ? "Salve antes de duplicar" : "Uma cópia, que nasce pedindo confirmação"}
        onClick={() => void actions.duplicate(saved.id).then(made)}
      >
        Duplicar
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
        Salvar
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
        <p className="secondary preset-note">{pageLine}</p>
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
          channels={channels}
        />
      </div>
    </div>
  );
}

export function PresetsScreen({
  presets,
  actions,
  onMac,
  channels,
  keeper = drafts,
}: {
  presets: PresetsState;
  actions: PresetActions;
  onMac: boolean;
  channels: boolean;
  keeper?: DraftKeeper;
}) {
  switch (presets.state) {
    case "looking":
      return (
        <Page title="Presets" lines={[]}>
          <p className="secondary">Lendo os presets…</p>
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
            channels={channels}
            keeper={keeper}
          />
        </Page>
      );
  }
}
