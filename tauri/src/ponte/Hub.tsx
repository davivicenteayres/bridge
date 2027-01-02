import { Drawing, useColors } from "../firstOpen/Drawing.tsx";
import type { Machine } from "../firstOpen/shapes.ts";
import { MiddleName } from "../shell/MiddleName.tsx";
import { hubLayers, PLACES, VIEW } from "./drawing.ts";
import { around, HOME, type Spoke } from "./hub.ts";
import { card } from "../words/computers.ts";

const sides = [
  "at-top at-left",
  "at-top at-right",
  "at-bottom at-left",
  "at-bottom at-right",
] as const;

export type HubHere = { name: string; line: string; drawn: Machine };

function Words({ spoke, isInRow }: { spoke: Spoke; isInRow: boolean }) {
  const tied = spoke.opens === "join" ? null : spoke.tied;
  return (
    <>
      <MiddleName name={spoke.name} />
      <span className={spoke.isWell ? "spoke-line secondary" : "spoke-line spoke-trouble"}>
        {spoke.line}
      </span>
      {spoke.entered ? <span className="spoke-under secondary">{spoke.entered}</span> : null}
      {spoke.under ? (
        <span
          className={spoke.isWell ? "spoke-under secondary" : "spoke-under spoke-help secondary"}
        >
          {spoke.under}
        </span>
      ) : null}
      {tied ? <span className={isInRow ? "secondary" : "hidden-text"}>{tied}</span> : null}
    </>
  );
}

function OwnWords({ here }: { here: HubHere }) {
  return (
    <>
      <MiddleName name={here.name} />
      <span className="secondary">{here.line}</span>
    </>
  );
}

export function OwnButton({
  here,
  className,
  isHere,
  onChoose,
}: {
  here: HubHere;
  className: string;
  isHere: boolean;
  onChoose: (key: string) => void;
}) {
  return (
    <button
      type="button"
      className={className}
      aria-pressed={isHere}
      onClick={() => onChoose(HOME)}
    >
      <OwnWords here={here} />
    </button>
  );
}

export function Hub({
  here,
  spokes,
  chosen,
  hasNotices = false,
  onChoose,
  onJoin,
}: {
  here: HubHere;
  spokes: readonly Spoke[];
  chosen: string;
  hasNotices?: boolean;
  onChoose: (key: string) => void;
  onJoin: () => void;
}) {
  const colors = useColors();
  const { seen, rest, places } = around(spokes);
  const isFull = places === seen.length;
  const layers = () => hubLayers(here.drawn, seen, places, chosen, 0, true);
  const isHere = chosen === HOME && !spokes.some(({ key }) => key === HOME);
  const ownButton = (className: string) => (
    <OwnButton here={here} className={className} isHere={isHere} onChoose={onChoose} />
  );
  const press = (spoke: Spoke) => (spoke.opens === "join" ? onJoin() : onChoose(spoke.key));
  const button = (spoke: Spoke, className: string) => (
    <button
      key={spoke.key}
      type="button"
      className={className}
      aria-pressed={spoke.opens === "join" ? undefined : spoke.key === chosen}
      onClick={() => press(spoke)}
    >
      <Words spoke={spoke} isInRow={className.includes("in-row")} />
      {spoke.opens === "join" ? <span className="spoke-join">{card.add()}</span> : null}
    </button>
  );
  return (
    <section className={hasNotices ? "hub has-notices" : "hub"} aria-label={card.yours()}>
      <div className="hub-scene">
        <Drawing
          className="hub-canvas"
          view={VIEW}
          layers={layers}
          colors={colors}
          still={0}
          at={0}
          sign={JSON.stringify([here.drawn, seen, places, chosen, colors])}
        />
        {spokes.length === 0 ? (
          <p className="hub-here">
            <OwnWords here={here} />
          </p>
        ) : (
          ownButton("hub-here")
        )}
        {PLACES.slice(0, places).map((_, at) => {
          const spoke = seen[at];
          const side = sides[at] ?? "";
          if (spoke) return button(spoke, `spoke ${side}`);
          return (
            <button key="empty" type="button" className={`spoke ${side}`} onClick={onJoin}>
              <span className="secondary">{card.addOne()}</span>
            </button>
          );
        })}
      </div>
      {isFull || hasNotices ? (
        <div className={isFull ? "hub-rest" : "hub-rest only-low"}>
          {hasNotices && spokes.length > 0 ? ownButton("spoke in-row only-low") : null}
          {hasNotices ? seen.map((spoke) => button(spoke, "spoke in-row only-low")) : null}
          {rest.map((spoke) => button(spoke, "spoke in-row"))}
          <button type="button" className="spoke in-row" onClick={onJoin}>
            <span className="secondary">{card.addOne()}</span>
          </button>
        </div>
      ) : null}
    </section>
  );
}
