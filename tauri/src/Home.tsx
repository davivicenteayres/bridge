import { computerName, type Computer } from "./computer.ts";

export type Here =
  | { state: "asking" }
  | { state: "known"; computer: Computer }
  | { state: "unknown" };

function line(here: Here): string {
  switch (here.state) {
    case "asking":
      return "";
    case "known":
      return `Você está no ${computerName(here.computer)}.`;
    case "unknown":
      return "A Bridge não conseguiu saber em que computador está. Feche e abra de novo.";
  }
}

export function Home({ here }: { here: Here }) {
  return (
    <main className="home">
      <h1>Bridge</h1>
      <p className={here.state === "unknown" ? "problem" : undefined}>{line(here)}</p>
    </main>
  );
}
