import { Drawing, useColors } from "../firstOpen/Drawing.tsx";
import type { Machine } from "../firstOpen/shapes.ts";
import { MiddleName } from "../shell/MiddleName.tsx";
import { hubLayers, PLACES, VIEW } from "./drawing.ts";
import { around, type Spoke } from "./hub.ts";

const sides = [
  "at-top at-left",
  "at-top at-right",
  "at-bottom at-left",
  "at-bottom at-right",
] as const;

export type HubHere = { name: string; line: string; drawn: Machine };

function Words({ spoke }: { spoke: Spoke }) {
  return (
    <>
      <MiddleName name={spoke.name} />
      <span className={spoke.isWell ? "spoke-line secondary" : "spoke-line spoke-trouble"}>
        {spoke.line}
      </span>
      {spoke.under ? (
        <span
          className={spoke.isWell ? "spoke-under secondary" : "spoke-under spoke-help secondary"}
        >
          {spoke.under}
        </span>
      ) : null}
    </>
  );
}

export function Hub({
  here,
  spokes,
  chosen,
  onChoose,
  onJoin,
}: {
  here: HubHere;
  spokes: readonly Spoke[];
  chosen: string;
  onChoose: (key: string) => void;
  onJoin: () => void;
}) {
  const colors = useColors();
  const { seen, rest, places } = around(spokes);
  const layers = () => hubLayers(here.drawn, seen, places, chosen, 0, true);
  const press = (spoke: Spoke) => (spoke.opens === "join" ? onJoin() : onChoose(spoke.key));
  const button = (spoke: Spoke, className: string) => (
    <button
      key={spoke.key}
      type="button"
      className={className}
      aria-pressed={spoke.opens === "join" ? undefined : spoke.key === chosen}
      onClick={() => press(spoke)}
    >
      <Words spoke={spoke} />
      {spoke.opens === "join" ? <span className="spoke-join">Juntar</span> : null}
    </button>
  );
  return (
    <section className="hub" aria-label="Seus computadores">
      <div className="hub-scene">
        <Drawing
          className="hub-canvas"
          view={VIEW}
          layers={layers}
          colors={colors}
          still={0}
          at={0}
        />
        <p className="hub-here">
          <MiddleName name={here.name} />
          <span className="secondary">{here.line}</span>
        </p>
        {PLACES.slice(0, places).map((_, at) => {
          const spoke = seen[at];
          const side = sides[at] ?? "";
          if (spoke) return button(spoke, `spoke ${side}`);
          return (
            <button key="empty" type="button" className={`spoke ${side}`} onClick={onJoin}>
              <span className="secondary">+ Juntar computador</span>
            </button>
          );
        })}
      </div>
      {places === seen.length ? (
        <div className="hub-rest">
          {rest.map((spoke) => button(spoke, "spoke in-row"))}
          <button type="button" className="spoke in-row" onClick={onJoin}>
            <span className="secondary">+ Juntar computador</span>
          </button>
        </div>
      ) : null}
    </section>
  );
}
