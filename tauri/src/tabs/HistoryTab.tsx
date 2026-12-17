import { hereComputer, type Here } from "../here.ts";
import { HistoryScreen } from "../history/HistoryScreen.tsx";
import { useHistory } from "../history/history.ts";

export function HistoryTab({ here }: { here: Here }) {
  return <HistoryScreen history={useHistory()} onMac={hereComputer(here) === "mac"} />;
}
