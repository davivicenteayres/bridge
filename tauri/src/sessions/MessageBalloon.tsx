import { useEffect, useId, useRef, useState } from "react";
import { agentList, sending as words } from "../words/agents.ts";
import { sendsNow, type MessageAnswer, type SendMessage } from "./message.ts";

export function MessageBalloon({
  open,
  label,
  sessionId,
  send,
  onTerminal,
  onClose,
  startAnswer = null,
}: {
  open: boolean;
  label: string;
  sessionId: string;
  send: SendMessage;
  onTerminal: (() => void) | null;
  onClose: () => void;
  startAnswer?: MessageAnswer | null;
}) {
  const [text, setText] = useState("");
  const [sending, setSending] = useState(false);
  const [answer, setAnswer] = useState<MessageAnswer | null>(startAnswer);
  const balloon = useRef<HTMLFormElement>(null);
  const field = useRef<HTMLTextAreaElement>(null);
  const id = useId();
  useEffect(() => {
    if (!open) return;
    field.current?.focus({ preventScroll: true });
    balloon.current?.scrollIntoView({ block: "nearest" });
  }, [open]);
  const canSend = !sending && text.trim() !== "";
  const submit = async () => {
    if (!canSend) return;
    setSending(true);
    setAnswer(null);
    const got = await send(sessionId, text);
    if (!got.keepsText) setText("");
    setAnswer(got);
    setSending(false);
    field.current?.focus();
  };
  return (
    <form
      ref={balloon}
      className="message-balloon"
      hidden={!open}
      onSubmit={(event) => {
        event.preventDefault();
        void submit();
      }}
      onKeyDown={(event) => {
        if (event.key === "Escape" && !sending) onClose();
      }}
    >
      <label htmlFor={id}>{words.messageFor({ name: label })}</label>
      <textarea
        id={id}
        ref={field}
        rows={4}
        value={text}
        readOnly={sending}
        onChange={(event) => {
          setText(event.target.value);
          setAnswer(null);
        }}
        onKeyDown={(event) => {
          if (sendsNow({ ...event, isComposing: event.nativeEvent.isComposing })) {
            event.preventDefault();
            void submit();
          }
        }}
      />
      <p className={`message-answer ${answer?.tone ?? "tertiary"}`} role="status">
        {answer ? answer.says : sending ? words.sendingNow() : ""}
      </p>
      <div className="message-buttons">
        {answer?.needsAnswer && onTerminal ? (
          <button type="button" className="capsule" onClick={onTerminal}>
            {agentList.goToTerminal()}
          </button>
        ) : null}
        <button type="button" className="capsule" disabled={sending} onClick={onClose}>
          {agentList.close()}
        </button>
        <button type="submit" className="capsule primary" disabled={!canSend} title="Ctrl+Enter">
          {words.sendIt()}
        </button>
      </div>
    </form>
  );
}
