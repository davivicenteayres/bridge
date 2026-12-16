import { useEffect, useState } from "react";
import { thisComputer } from "./computer.ts";
import { Home, type Here } from "./Home.tsx";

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

  return <Home here={here} />;
}
