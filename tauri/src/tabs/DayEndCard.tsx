import { useState } from "react";
import { ProgressList } from "../bridge/ModeButtons.tsx";
import { StillWorkingButtons } from "../bridge/StillWorking.tsx";
import { Glass } from "../shell/Glass.tsx";
import { Modal } from "../shell/Modal.tsx";
import {
  answerOf,
  canTurnOff,
  confirmMessage,
  confirmTitle,
  dayEndDetail,
  dayEndHeadline,
  dayEndLabel,
  offButton,
  offNowButton,
  questionOf,
  runningLine,
  type DayEnd,
  type DayEndAsk,
  type DayEndFacts,
} from "./dayEnd.ts";
import { parking } from "../words/pausing.ts";
import { buttons } from "../words/shared.ts";

export function ConfirmDayEnd({
  facts,
  onPick,
  onCancel,
}: {
  facts: DayEndFacts;
  onPick: (ask: DayEndAsk) => void;
  onCancel: () => void;
}) {
  const title = confirmTitle(facts);
  return (
    <Modal onCancel={() => onCancel()}>
      <Glass className="ask" tint="red" label={title}>
        <h2 className="ask-title">{title}</h2>
        {confirmMessage(facts)
          .split("\n\n")
          .map((part) => (
            <p key={part} className="ask-message">
              {part}
            </p>
          ))}
        <div className="ask-buttons">
          <button type="button" className="capsule" autoFocus onClick={onCancel}>
            {buttons.cancel()}
          </button>
          <button type="button" className="capsule danger" onClick={() => onPick("park")}>
            {offButton(facts)}
          </button>
          <button type="button" className="capsule danger" onClick={() => onPick("parkNow")}>
            {offNowButton(facts)}
          </button>
        </div>
      </Glass>
    </Modal>
  );
}

export function DayEndCard({
  facts,
  dayEnd,
  busy,
}: {
  facts: DayEndFacts;
  dayEnd: DayEnd;
  busy: boolean;
}) {
  const [asked, setAsked] = useState<DayEndFacts | null>(null);
  const question = questionOf(asked, facts);
  const blocked = busy || dayEnd.running !== null;
  return (
    <>
      <Glass className="day-end" label={dayEndLabel()}>
        <div className="day-end-head">
          <div>
            <p className="secondary small">{dayEndLabel()}</p>
            <h2 className="day-end-title">{dayEndHeadline(facts)}</h2>
            <p className="secondary">{dayEndDetail(facts)}</p>
          </div>
          <div className="day-end-buttons">
            {facts.windowsFree ? (
              <button
                type="button"
                className="capsule primary"
                disabled={blocked}
                onClick={() => dayEnd.run("resume", facts.withMac)}
              >
                {parking.resume()}
              </button>
            ) : null}
            <button
              type="button"
              className="capsule danger"
              disabled={blocked || !canTurnOff(facts)}
              onClick={() => setAsked(facts)}
            >
              {offButton(facts)}
            </button>
          </div>
        </div>
        {dayEnd.running ? (
          <p className="secondary small" role="status">
            {runningLine(dayEnd.running, dayEnd.progress?.mac !== null, Boolean(facts.alone))}
          </p>
        ) : null}
        {dayEnd.progress?.mac ? (
          <p className="secondary small">Mac: {dayEnd.progress.mac}</p>
        ) : null}
        {dayEnd.progress && dayEnd.progress.windows.lines.length > 0 ? (
          <ProgressList progress={dayEnd.progress.windows} />
        ) : null}
        {dayEnd.message ? (
          <p className={dayEnd.ok ? "done-line small" : "problem small"} role="status">
            {dayEnd.message}
          </p>
        ) : null}
        {dayEnd.asks && dayEnd.running === null ? (
          <StillWorkingButtons
            disabled={busy}
            onAnswer={(answer) => {
              if (answer === "keep") dayEnd.forget();
              else if (dayEnd.asks) dayEnd.run(...answerOf(dayEnd.asks, answer));
            }}
          />
        ) : null}
      </Glass>
      {question ? (
        <ConfirmDayEnd
          facts={question.facts}
          onPick={(ask) => {
            setAsked(null);
            dayEnd.run(...question.request(ask));
          }}
          onCancel={() => setAsked(null)}
        />
      ) : null}
    </>
  );
}
