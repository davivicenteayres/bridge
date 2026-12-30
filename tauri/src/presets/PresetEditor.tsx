import type { ReactNode } from "react";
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

export const outsideTexts = {
  name: "Pode abrir pelo Windows",
  on: "A Bridge do Windows pode abrir um agente com este preset neste Mac, na pasta padrão ou numa das Pastas dos projetos, depois do seu Windows Hello.",
  off: "Só abre por aqui. Ligado, a Bridge do Windows também abre, depois do seu Windows Hello.",
} as const;

export const readTexts = {
  name: "Pode consultar arquivos fora da pasta",
  on: "Ele abre qualquer arquivo da sua pasta de usuário, chaves também. Procurar ou mudar algo de fora segue o modo de permissão do Claude Code. Pra proteger uma pasta, ponha uma regra pra ela nas permissões do Claude Code: um hook sozinho não vê atalhos. Mudar aqui vale pros agentes abertos daqui em diante.",
  off: "Vale o modo de permissão do Claude Code: no manual, o agente pede antes de ler algo de fora; no automático, já lê sem pedir. A resposta vale enquanto o agente estiver aberto. Para abrir arquivos sem perguntar, ligue a caixinha. Mudar aqui vale pros agentes abertos daqui em diante.",
  locked:
    'Com "Agir sem pedir confirmação" ligado, o agente já lê e muda arquivos de fora sem perguntar.',
} as const;

export function readSays(draft: Preset): string {
  if (draft.skipPermissions) return readTexts.locked;
  return draft.readOutside ? readTexts.on : readTexts.off;
}

export const skipTexts = {
  name: "Agir sem pedir confirmação",
  on: "O agente roda comandos sozinho. Em preset novo, isso nasce desligado.",
  off: "Vale o modo de permissão do Claude Code: no manual, o agente pergunta antes de rodar comandos e mudar arquivos; no automático, o Claude Code decide.",
} as const;

export const keysNote =
  "O preset vai junto quando o agente muda de computador. Chaves e senhas nunca são copiadas: cada computador usa as suas.";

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

function Segmented({
  name,
  options,
  chosen,
  pick,
}: {
  name: string;
  options: Choice[];
  chosen: string;
  pick: (id: string) => void;
}) {
  return (
    <div className="segmented" role="group" aria-label={name}>
      {options.map((option) => (
        <button
          key={option.id}
          type="button"
          aria-pressed={option.id === chosen}
          onClick={() => pick(option.id)}
        >
          {option.label}
        </button>
      ))}
    </div>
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

const tools: Choice[] = [
  { id: "lean", label: "Enxuto" },
  { id: "full", label: "Completo" },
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
  channels,
}: {
  draft: Preset;
  saved: Preset;
  choices: Choices;
  change: (patch: Partial<Preset>) => void;
  turnSkip: (on: boolean) => void;
  buttons: ReactNode;
  problem: string | null;
  onMac: boolean;
  channels: boolean;
}) {
  const edited = hasChanges(draft, saved);
  const gone = modelGone(choices, draft.model);
  return (
    <Glass className="preset-editor" label={`Preset ${saved.name}`}>
      <header className="preset-head">
        <Character role={roleOf(draft)} mood="working" size={52} />
        <div>
          <h2>
            {draft.name.trim() === "" ? "Sem nome" : draft.name}
            {edited ? <span className="pill orange">não salvo</span> : null}
          </h2>
          <small className="secondary">{summaryOf(saved, choices)}</small>
        </div>
        <div className="buttons">{buttons}</div>
      </header>
      {problem ? <p className="problem">{problem}</p> : null}
      <ul className="preset-rows">
        <Row title="Nome e atalho">
          <input
            aria-label="Nome"
            value={draft.name}
            onChange={(event) => change({ name: event.target.value })}
          />
          <input
            aria-label="Atalho"
            className="mono shortcut"
            value={draft.shortcut}
            placeholder="atalho"
            onChange={(event) => change({ shortcut: event.target.value })}
          />
          <small className="secondary">{shortcutHint(draft.shortcut)}</small>
        </Row>
        <Row title="Programa" hint="quem roda o agente">
          <Segmented
            name="Programa"
            options={[{ id: "claude", label: "Claude Code" }]}
            chosen={draft.program}
            pick={() => {}}
          />
          <small className="secondary">os outros entram depois</small>
        </Row>
        <Row title="Modelo">
          <Segmented
            name="Modelo"
            options={choices.models}
            chosen={draft.model}
            pick={(model) => change({ model })}
          />
          {gone ? <small className="orange-text">{gone}</small> : null}
        </Row>
        <Row title="Esforço" hint="o quanto ele pensa">
          <Segmented
            name="Esforço"
            options={effortsFor(choices, draft.model, draft.effort)}
            chosen={draft.effort}
            pick={(effort) => change({ effort })}
          />
        </Row>
        <Row title="Janela de contexto" hint="quando resumir a conversa">
          <div className="window-slider">
            <input
              type="range"
              aria-label="Janela de contexto"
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
          title="Ferramentas"
          hint={
            draft.tools === "lean"
              ? "menos ferramentas, mais rápido e barato"
              : "tudo que o Claude Code tem"
          }
        >
          <Segmented
            name="Ferramentas"
            options={tools}
            chosen={draft.tools}
            pick={(id) => change({ tools: id === "full" ? "full" : "lean" })}
          />
          <ul className="tool-chips" aria-label="Ferramentas do preset">
            {toolChips(draft.tools, choices.leanTools).map((chip) => (
              <li key={chip.text} className={chip.on ? "tool-chip" : "tool-chip off"}>
                {chip.text}
                {chip.on ? null : <span className="hidden-text">, fora</span>}
              </li>
            ))}
          </ul>
        </Row>
        <Row title="Permissões">
          <Switch
            name={skipTexts.name}
            on={draft.skipPermissions}
            turn={turnSkip}
            says={draft.skipPermissions ? skipTexts.on : skipTexts.off}
            warn
          />
        </Row>
        <Row title="Arquivos de fora" hint="o resto da sua pasta de usuário">
          <Switch
            name={readTexts.name}
            on={draft.readOutside || draft.skipPermissions}
            turn={(on) => change({ readOutside: on })}
            says={readSays(draft)}
            locked={draft.skipPermissions}
          />
        </Row>
        {onMac ? (
          <Row title="Pelo Windows" hint="elo com o Windows">
            <Switch
              name={outsideTexts.name}
              on={draft.openFromOutside}
              turn={(on) => change({ openFromOutside: on })}
              says={draft.openFromOutside ? outsideTexts.on : outsideTexts.off}
            />
          </Row>
        ) : null}
        <Row title="Instruções extras" hint="o que ele ouve ao nascer">
          <textarea
            aria-label="Instruções extras"
            value={draft.extraInstructions}
            onChange={(event) => change({ extraInstructions: event.target.value })}
          />
        </Row>
        {channels ? (
          <Row title="No Channels" hint="opcional">
            <select
              aria-label="No Channels"
              value={draft.channelsRole ?? ""}
              onChange={(event) =>
                change({ channelsRole: event.target.value === "" ? null : event.target.value })
              }
            >
              <option value="">Nenhuma</option>
              {choices.roles.map((role) => (
                <option key={role.id} value={role.id}>
                  {role.label}
                </option>
              ))}
            </select>
            <small className="secondary">a personalidade com que ele entra nos canais</small>
          </Row>
        ) : null}
      </ul>
      <p className="secondary callout keys-note">
        <SymbolIcon name="lockFill" /> {keysNote}
      </p>
    </Glass>
  );
}
