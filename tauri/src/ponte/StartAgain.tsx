import type { Computer } from "../computer.ts";
import { thisPlace } from "../words/lists.ts";
import { Said } from "../words/Said.tsx";
import { Glass, Page } from "../shell/Glass.tsx";
import { tabs } from "../words/shared.ts";
import { join, startAgain } from "../words/joining.ts";

export type ForgotUs = { machine: string; name: string | null; asked?: string | null };

export function StartAgain({
  by,
  here = "windows",
  isAll,
  mayStart = true,
  confirms = [],
  problem = null,
  isBusy = false,
  onForget,
  onStart,
  onClose,
}: {
  by: ForgotUs;
  here?: Computer;
  isAll: boolean;
  mayStart?: boolean;
  confirms?: readonly string[];
  problem?: string | null;
  isBusy?: boolean;
  onForget: () => void;
  onStart: () => void;
  onClose: () => void;
}) {
  const it = by.name === null ? startAgain.theOther() : startAgain.named({ name: by.name });
  const title = isAll
    ? startAgain.byAll()
    : by.asked && !mayStart
      ? startAgain.tookOut({
          by: by.asked,
          here: thisPlace(here),
          from: by.name === null ? startAgain.anotherYours() : it,
        })
      : by.name === null
        ? startAgain.byOther()
        : startAgain.byNamed({ name: by.name });
  return (
    <Page title={join.title()} lines={[]} back={{ label: tabs.ponte(), onClick: onClose }}>
      <Glass className="join-card" label={title}>
        <div className="join-step">
          <h2>{title}</h2>
          {mayStart ? (
            <>
              <p>{startAgain.fromZero()}</p>
              <p>{isAll ? startAgain.notYouAll({ it }) : startAgain.notYou({ it })}</p>
            </>
          ) : (
            <>
              <p>{startAgain.receivesOnly({ it })}</p>
              <p>
                <Said line={startAgain.runThere()} />
              </p>
            </>
          )}
          {confirms.map((line) => (
            <p key={line}>{line}</p>
          ))}
          {problem ? <p role="status">{problem}</p> : null}
          <div className="join-buttons">
            <button type="button" className="capsule" disabled={isBusy} onClick={onForget}>
              {startAgain.forget({ it })}
            </button>
            {mayStart ? (
              <button type="button" className="capsule" disabled={isBusy} onClick={onStart}>
                {startAgain.start()}
              </button>
            ) : null}
          </div>
        </div>
      </Glass>
    </Page>
  );
}
