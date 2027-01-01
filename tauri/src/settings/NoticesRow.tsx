import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";

export type NoticesSource = { areOff: () => Promise<boolean>; openSettings: () => Promise<void> };

const coreNotices: NoticesSource = {
  areOff: async () => (await invoke<unknown>("notices_are_off")) === true,
  openSettings: () => invoke("open_notice_settings"),
};

export const demoNoticesOff: NoticesSource = {
  areOff: async () => true,
  openSettings: async () => {},
};

export function NoticesOff({ problem, onOpen }: { problem: string | null; onOpen: () => void }) {
  return (
    <li>
      <div>
        <span>As notificações da Bridge estão desligadas no Windows</span>
        <small className="secondary">
          Quando um computador espera a sua autorização, só o ícone da bandeja e a janela dizem. O
          pedido acaba em poucos minutos.
        </small>
        {problem === null ? null : (
          <small className="secondary" role="alert">
            {problem}
          </small>
        )}
      </div>
      <button type="button" className="capsule" onClick={onOpen}>
        Abrir as Configurações
      </button>
    </li>
  );
}

export function NoticesRow({ source = coreNotices }: { source?: NoticesSource | undefined }) {
  const [areOff, setOff] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  useEffect(() => {
    let current = true;
    const look = () => {
      source.areOff().then(
        (off) => {
          if (current) setOff(off);
        },
        () => {
          if (current) setOff(false);
        },
      );
    };
    look();
    window.addEventListener("focus", look);
    return () => {
      current = false;
      window.removeEventListener("focus", look);
    };
  }, [source]);
  const open = () => {
    setProblem(null);
    source.openSettings().catch((error: unknown) => {
      setProblem(
        typeof error === "string" ? error : "Não deu pra abrir as Configurações do Windows.",
      );
    });
  };
  return areOff ? <NoticesOff problem={problem} onOpen={open} /> : null;
}
