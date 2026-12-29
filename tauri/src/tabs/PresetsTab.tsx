import { SymbolIcon } from "../shell/Icons.tsx";
import { Character } from "../characters/Character.tsx";
import { hereComputer, type Here } from "../here.ts";
import { PresetsScreen } from "../presets/PresetsScreen.tsx";
import { usePresets } from "../presets/presets.ts";
import { Glass, Page } from "../shell/Glass.tsx";
import type { Demo } from "../shell/places.ts";

export function LivePresetsTab({ here, channels }: { here: Here; channels: boolean }) {
  const { presets, actions } = usePresets();
  return (
    <PresetsScreen
      presets={presets}
      actions={actions}
      onMac={hereComputer(here) === "mac"}
      channels={channels}
    />
  );
}

export function PresetsTab({ demo }: { demo: Demo }) {
  return (
    <Page
      title="Presets"
      lines={[{ text: "Como cada agente liga: modelo, esforço, ferramentas e permissões." }]}
    >
      <div className="grid">
        {demo.presets.map((preset) => (
          <Glass key={preset.name} className="preset" label={preset.name}>
            <Character role={preset.role} mood="working" size={40} />
            <div>
              <b>{preset.name}</b>
              <small className="secondary">{preset.model}</small>
            </div>
            {preset.noConfirm ? (
              <span
                className="pill orange"
                role="img"
                title="Age sem pedir confirmação"
                aria-label="Age sem pedir confirmação"
              >
                <SymbolIcon name="boltFill" />
              </span>
            ) : null}
          </Glass>
        ))}
      </div>
    </Page>
  );
}
