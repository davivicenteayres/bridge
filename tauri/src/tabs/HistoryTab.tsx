import { HistoryScreen } from "../history/HistoryScreen.tsx";
import { useHistory } from "../history/history.ts";

export function HistoryTab() {
  return <HistoryScreen history={useHistory()} />;
}
