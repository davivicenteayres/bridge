import { useState } from "react";
import { commandIn } from "./words.ts";

export function WithCommand({ line, also = null }: { line: string; also?: string | null }) {
  const command = commandIn(line, also);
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

const says = { ready: "Copiar", copied: "Copiado", failed: "Não consegui copiar" };

export function CopyCommand({ line, also = null }: { line: string; also?: string | null }) {
  const [at, setAt] = useState<keyof typeof says>("ready");
  const command = commandIn(line, also);
  if (command === null) return null;
  return (
    <button
      type="button"
      className="capsule"
      title={`Copiar ${command}`}
      onClick={() =>
        void navigator.clipboard.writeText(command).then(
          () => setAt("copied"),
          () => setAt("failed"),
        )
      }
    >
      <span aria-live="polite">{says[at]}</span>
    </button>
  );
}
