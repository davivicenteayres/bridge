import { homeTexts, toldLine, type RoadView } from "../host/homeRoad.ts";
import { Glass } from "../shell/Glass.tsx";
import { buttons } from "../words/shared.ts";

export function HomeClosedCard({
  road,
  isJoined = false,
  onAgain,
  onOk,
}: {
  road: RoadView;
  isJoined?: boolean;
  onAgain: () => void;
  onOk: () => void;
}) {
  const told = toldLine(road);
  return (
    <Glass className="card profile-line" label={homeTexts.title}>
      <div>
        {told || road.isClosed ? <p>{told ?? homeTexts.closed}</p> : null}
        {road.problem ? <p role="alert">{road.problem}</p> : null}
      </div>
      {road.isClosed ? (
        <span className="profile-buttons">
          <button type="button" className="capsule" onClick={onAgain}>
            {isJoined ? homeTexts.also : homeTexts.again}
          </button>
          {told ? (
            <button type="button" className="capsule" onClick={onOk}>
              {buttons.ok()}
            </button>
          ) : null}
        </span>
      ) : null}
    </Glass>
  );
}
