import type { KeyboardEvent } from "react";
import { useSlide } from "../design/useSlide.ts";
import { nextTab, tabs, type TabId } from "./tabs.ts";

export function Tabs({
  selected,
  onSelect,
  badges,
}: {
  selected: TabId;
  onSelect: (tab: TabId) => void;
  badges: Partial<Record<TabId, number>>;
}) {
  const strip = useSlide(tabs.findIndex((tab) => tab.id === selected));

  function move(event: KeyboardEvent<HTMLDivElement>) {
    const step = event.key === "ArrowRight" ? 1 : event.key === "ArrowLeft" ? -1 : 0;
    if (step === 0) return;
    event.preventDefault();
    const next = nextTab(selected, step);
    onSelect(next);
    strip.current?.querySelector<HTMLButtonElement>(`[data-tab="${next}"]`)?.focus();
  }

  return (
    <div className="tabs" role="tablist" aria-label="Abas" ref={strip} onKeyDown={move}>
      {tabs.map((tab) => {
        const count = badges[tab.id] ?? 0;
        const on = tab.id === selected;
        return (
          <button
            key={tab.id}
            type="button"
            role="tab"
            data-tab={tab.id}
            aria-selected={on}
            tabIndex={on ? 0 : -1}
            aria-label={count > 0 ? `${tab.title}, ${count}` : undefined}
            className={on ? "tab on" : "tab"}
            onClick={() => onSelect(tab.id)}
          >
            {tab.title}
            {count > 0 ? <span className="count">{count}</span> : null}
          </button>
        );
      })}
    </div>
  );
}
