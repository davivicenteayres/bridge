import { useEffect, useState } from "react";
import type { Saved, SettingsSource } from "../settings/settings.ts";
import { Glass } from "../shell/Glass.tsx";
import { useHost } from "./HostPanel.tsx";
import type { HostListed } from "./words.ts";
import type { HostStore } from "./store.ts";

export const askedKey = "askedToOpenAtLogin";

export function asksToOpen(
  computers: readonly Pick<HostListed, "waiting">[],
  saved: Pick<Saved, "opensWithWindows"> | null,
  wasAsked: boolean,
): boolean {
  return saved?.opensWithWindows === null && !wasAsked && computers.some(({ waiting }) => !waiting);
}

export function OpensQuestion({
  problem,
  isSaving,
  onYes,
  onNo,
}: {
  problem: string | null;
  isSaving: boolean;
  onYes: () => void;
  onNo: () => void;
}) {
  return (
    <div className="host-notices">
      <Glass className="host-errand">
        <div>
          <p>
            <strong>Abrir a Bridge quando este computador ligar?</strong>
          </p>
          <p className="secondary">
            Os seus outros computadores só veem este enquanto a Bridge estiver aberta. Ela abre na
            bandeja, sem janela.
          </p>
          {problem === null ? null : <p role="alert">{problem}</p>}
        </div>
        <div className="host-choices">
          <button type="button" className="capsule primary" disabled={isSaving} onClick={onYes}>
            Abrir com o Windows
          </button>
          <button type="button" className="capsule" disabled={isSaving} onClick={onNo}>
            Agora não
          </button>
        </div>
      </Glass>
    </div>
  );
}

export function OpensAtLogin({ hosts, source }: { hosts: HostStore; source: SettingsSource }) {
  const { computers } = useHost(hosts);
  const [saved, setSaved] = useState<Saved | null>(null);
  const [wasAsked, setAsked] = useState(() => localStorage.getItem(askedKey) !== null);
  const [isSaving, setSaving] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const hasJoined = computers.some(({ waiting }) => !waiting);
  useEffect(() => {
    if (!hasJoined || wasAsked) return;
    let current = true;
    source.read().then(
      (read) => {
        if (current) setSaved(read);
      },
      () => {
        if (current) setSaved(null);
      },
    );
    return () => {
      current = false;
    };
  }, [hasJoined, wasAsked, source]);
  const done = () => {
    localStorage.setItem(askedKey, "1");
    setAsked(true);
  };
  const turnOn = () => {
    setSaving(true);
    source.setOpensWithWindows(true).then(done, () => {
      setSaving(false);
      setProblem("O Windows não deixou mudar isto agora. Tente de novo.");
    });
  };
  return asksToOpen(computers, saved, wasAsked) ? (
    <OpensQuestion problem={problem} isSaving={isSaving} onYes={turnOn} onNo={done} />
  ) : null;
}
