import { useEffect, useState } from "react";
import { thisComputer } from "./computer.ts";
import { demo } from "./demo.ts";
import { hereComputer, type Here } from "./here.ts";
import { Footer } from "./shell/Footer.tsx";
import { Tabs } from "./shell/Tabs.tsx";
import { firstTab, tabForKeys, tabs, type TabId } from "./shell/tabs.ts";
import { AgentsTab } from "./tabs/AgentsTab.tsx";
import { BridgeTab } from "./tabs/BridgeTab.tsx";
import { HistoryTab } from "./tabs/HistoryTab.tsx";
import { PresetsTab } from "./tabs/PresetsTab.tsx";
import { RequestsTab } from "./tabs/RequestsTab.tsx";
import { SettingsTab } from "./tabs/SettingsTab.tsx";

function Content({ tab, here }: { tab: TabId; here: Here }) {
  switch (tab) {
    case "agents":
      return <AgentsTab here={here} demo={demo} />;
    case "bridge":
      return <BridgeTab here={here} demo={demo} />;
    case "presets":
      return <PresetsTab demo={demo} />;
    case "requests":
      return <RequestsTab demo={demo} />;
    case "history":
      return <HistoryTab demo={demo} />;
    case "settings":
      return <SettingsTab here={here} />;
  }
}

export function Shell({ here, start = firstTab }: { here: Here; start?: TabId }) {
  const [tab, setTab] = useState<TabId>(start);
  const mac = hereComputer(here) === "mac";

  useEffect(() => {
    function onKey(event: KeyboardEvent) {
      const next = tabForKeys(event, mac);
      if (!next) return;
      event.preventDefault();
      setTab(next);
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [mac]);

  const title = tabs.find((item) => item.id === tab)?.title;
  return (
    <div className="shell">
      <nav className="top">
        <Tabs selected={tab} onSelect={setTab} badges={{ requests: demo.requests.length }} />
      </nav>
      <main className="scroll" role="tabpanel" aria-label={title}>
        <Content tab={tab} here={here} />
      </main>
      <Footer here={here} demo channels />
    </div>
  );
}

export function App() {
  const [here, setHere] = useState<Here>({ state: "asking" });

  useEffect(() => {
    let current = true;
    thisComputer().then(
      (computer) => {
        if (current) setHere(computer ? { state: "known", computer } : { state: "unknown" });
      },
      () => {
        if (current) setHere({ state: "unknown" });
      },
    );
    return () => {
      current = false;
    };
  }, []);

  return <Shell here={here} />;
}
