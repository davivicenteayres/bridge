import { now } from "./language.ts";

export const whereAgentsAre = {
  both: (): string =>
    now() === "pt"
      ? "Seus agentes estão nos dois computadores"
      : "Your agents are on both computers",
  many: ({ count }: { count: number }): string =>
    count === 1
      ? now() === "pt"
        ? `Seus agentes estão em ${count} computador`
        : `Your agents are on ${count} computer`
      : now() === "pt"
        ? `Seus agentes estão em ${count} computadores`
        : `Your agents are on ${count} computers`,
  only: ({ computer }: { computer: string }): string =>
    now() === "pt" ? `Seus agentes estão em ${computer}` : `Your agents are on ${computer}`,
  here: ({ computer }: { computer: string }): string =>
    now() === "pt"
      ? `Seus agentes estão aqui, no ${computer}`
      : `Your agents are here, on ${computer}`,
  there: ({ computer }: { computer: string }): string =>
    now() === "pt" ? `Seus agentes estão no ${computer}` : `Your agents are on ${computer}`,
};
