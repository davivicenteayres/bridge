import { useState } from "react";
import { commandIn } from "./words.ts";
import { buttons } from "../words/shared.ts";

export function WithCommand({ line }: { line: string }) {
  const command = commandIn(line);
  if (command === null) return line;
  const at = line.lastIndexOf(command);
  return (
    <>
      {line.slice(0, at)}
      <code className="host-command">{command}</code>
      {line.slice(at + command.length)}
    </>
  );
}

const says = { ready: buttons.copy, copied: buttons.copied, failed: buttons.notCopied };

export function CopyCommand({ line }: { line: string }) {
  const [at, setAt] = useState<keyof typeof says>("ready");
  const command = commandIn(line);
  if (command === null) return null;
  return (
    <button
      type="button"
      className="capsule"
      title={buttons.copyThis({ command })}
      onClick={() =>
        void navigator.clipboard.writeText(command).then(
          () => setAt("copied"),
          () => setAt("failed"),
        )
      }
    >
      <span aria-live="polite">{says[at]()}</span>
    </button>
  );
}
