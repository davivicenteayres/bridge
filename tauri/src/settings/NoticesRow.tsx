import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { settingsWindows } from "../words/settings.ts";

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
        <span>{settingsWindows.noticesOff()}</span>
        <small className="secondary">{settingsWindows.noticesSay()}</small>
        {problem === null ? null : (
          <small className="secondary" role="alert">
            {problem}
          </small>
        )}
      </div>
      <button type="button" className="capsule" onClick={onOpen}>
        {settingsWindows.noticesOpen()}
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
      setProblem(typeof error === "string" ? error : settingsWindows.noticesFailed());
    });
  };
  return areOff ? <NoticesOff problem={problem} onOpen={open} /> : null;
}
