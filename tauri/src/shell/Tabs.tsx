import type { KeyboardEvent } from "react";
import type { You } from "../host/people.ts";
import { useSlide } from "../design/useSlide.ts";
import { Face } from "../profile/Face.tsx";
import { nextTab, tabsShown, type TabId } from "./tabs.ts";
import { frame } from "../words/pausing.ts";

export function Tabs({
  selected,
  onSelect,
  profile = null,
}: {
  selected: TabId;
  onSelect: (tab: TabId) => void;
  profile?: Pick<You, "name" | "photo"> | null;
}) {
  const shown = tabsShown(profile !== null);
  const strip = useSlide(shown.findIndex((tab) => tab.id === selected));

  function move(event: KeyboardEvent<HTMLDivElement>) {
    const step = event.key === "ArrowRight" ? 1 : event.key === "ArrowLeft" ? -1 : 0;
    if (step === 0) return;
    event.preventDefault();
    const next = nextTab(selected, step, profile !== null);
    onSelect(next);
    strip.current?.querySelector<HTMLButtonElement>(`[data-tab="${next}"]`)?.focus();
  }

  return (
    <div className="tabs" role="tablist" aria-label={frame.tabs()} ref={strip} onKeyDown={move}>
      {shown.map((tab) => {
        const on = tab.id === selected;
        return (
          <button
            key={tab.id}
            type="button"
            role="tab"
            data-tab={tab.id}
            aria-selected={on}
            tabIndex={on ? 0 : -1}
            className={on ? "tab on" : "tab"}
            onClick={() => onSelect(tab.id)}
          >
            {tab.id === "profile" ? (
              <Face name={profile?.name ?? ""} photo={profile?.photo ?? null} />
            ) : null}
            {tab.title}
          </button>
        );
      })}
    </div>
  );
}
