import { createContext, use, type ReactNode } from "react";
import { useMacView, type MacSource, type MacView } from "./macView.ts";

const MacViewContext = createContext<MacView | null>(null);

export function MacViewProvider({ children, source }: { children: ReactNode; source?: MacSource }) {
  const view = useMacView(source);
  return <MacViewContext value={view}>{children}</MacViewContext>;
}

export function useSharedMacView(): MacView | null {
  return use(MacViewContext);
}
