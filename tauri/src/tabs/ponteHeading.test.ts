import { expect, test } from "bun:test";
import { unlinked, type MacView } from "../mac/macView.ts";
import { ponteHeading, type PonteState, timeLine } from "./ponteHeading.ts";

const live: MacView = { ...unlinked, link: "live", seen: "agora" };

const calm: PonteState = { mac: live, free: false, bringing: null, coming: 0, here: 0, there: 0 };

function title(over: Partial<PonteState>): string {
  return ponteHeading({ ...calm, ...over }).title;
}

test("each state of the Ponte has its own title and line, as the Mac's does", () => {
  const rows: [Partial<PonteState>, string, string][] = [
    [{ mac: null }, "Procurando o Mac…", "Esperando ele responder."],
    [
      { mac: unlinked },
      "O Mac não responde",
      "Os agentes de lá continuam de onde pararam quando o elo voltar.",
    ],
    [
      { mac: { ...live, link: "stale", problem: "O elo com o Mac caiu." } },
      "O Mac não responde",
      "Os agentes de lá continuam de onde pararam quando o elo voltar.",
    ],
    [
      { mac: { ...unlinked, noAnswer: true } },
      "O Mac não respondeu",
      "A Bridge de lá pode estar desatualizada.",
    ],
    [
      { mac: { ...live, link: "stale", noAnswer: true } },
      "O Mac não respondeu",
      "A Bridge de lá pode estar desatualizada.",
    ],
    [
      { coming: 2, there: 2 },
      "Seus agentes estão no Mac",
      "Voltou pro Windows? Traga o trabalho pra cá.",
    ],
    [
      { coming: 2, there: 2, here: 1 },
      "Seus agentes estão nos dois computadores",
      "Traga pra cá os do Mac, ou deixe cada um onde está.",
    ],
    [
      { coming: 1, there: 1, hereInTerminal: 1 },
      "Seus agentes estão nos dois computadores",
      "Traga pra cá os do Mac, ou deixe cada um onde está.",
    ],
    [
      { bringing: 2, coming: 2 },
      "Trazendo 2 agentes pro Windows…",
      "Cada um continua de onde parou assim que chega. O Mac vai ficando livre.",
    ],
    [
      { here: 2 },
      "Seus agentes estão aqui, no Windows",
      "Precisa do computador livre? Libere o Windows: quem está aqui fica estacionado.",
    ],
    [
      { here: 2, there: 3 },
      "Seus agentes estão nos dois computadores",
      "Nenhum dos que estão no Mac pode vir agora: estão num terminal ou parados.",
    ],
    [
      { there: 2 },
      "Seus agentes estão no Mac",
      "Nenhum deles pode vir agora: estão num terminal ou parados.",
    ],
    [{}, "Nenhum agente no Mac", "Ligue um agente pela aba Agentes, ou libere o Windows."],
    [
      { free: true },
      "O Windows está livre",
      "Os agentes daqui estão estacionados e continuam de onde pararam quando ele voltar ao trabalho.",
    ],
  ];
  for (const [over, wantedTitle, wantedLine] of rows) {
    expect(ponteHeading({ ...calm, ...over })).toEqual({ title: wantedTitle, line: wantedLine });
  }
  expect(title({ bringing: 1, coming: 1 })).toBe("Trazendo 1 agente pro Windows…");
});

test("a crossing under way wins over everything, and a free Windows over what the Mac says", () => {
  expect(title({ bringing: 1, free: true, mac: null })).toBe("Trazendo 1 agente pro Windows…");
  expect(title({ free: true, mac: null })).toBe("O Windows está livre");
  expect(title({ free: true, coming: 3 })).toBe("O Windows está livre");
});

test("a Mac that is linked but silent is never told to wait for the link, and a stale one never shows its agents as here", () => {
  expect(title({ mac: { ...live, noAnswer: true }, coming: 2 })).toBe("O Mac não respondeu");
  expect(title({ mac: { ...live, link: "stale" }, coming: 2 })).toBe("O Mac não responde");
  expect(ponteHeading({ ...calm, mac: { ...unlinked, noAnswer: true } }).line).not.toContain(
    "quando o elo voltar",
  );
});

test("the time it promises is about what a real crossing took, one agent after the other", () => {
  expect(timeLine(1)).toBe("Costuma levar menos de 1 minuto. Ninguém perde o que estava fazendo.");
  expect(timeLine(2)).toContain("Um de cada vez, cerca de 1 minuto cada um.");
});
