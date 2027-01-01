import { Glass } from "../shell/Glass.tsx";
import { firstJoin } from "../words/joining.ts";

export function FirstJoin({ onJoin }: { onJoin: (() => void) | null }) {
  return (
    <Glass className="card first-join" label={firstJoin.title()}>
      <p className="secondary">{onJoin ? firstJoin.line() : firstJoin.whenLinked()}</p>
      {onJoin ? (
        <button type="button" className="capsule" onClick={onJoin}>
          {firstJoin.button()}
        </button>
      ) : null}
    </Glass>
  );
}
