import { Character } from "../characters/Character.tsx";
import { Glass, Page } from "../shell/Glass.tsx";
import type { Demo } from "../shell/places.ts";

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
              <span className="pill orange" title="Age sem pedir confirmação">
                ⚡
              </span>
            ) : null}
          </Glass>
        ))}
      </div>
    </Page>
  );
}
