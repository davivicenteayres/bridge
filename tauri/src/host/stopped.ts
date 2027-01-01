import type { Stopped } from "./words.ts";

export type Stop = {
  word: string;
  line: string;
  next: string | null;
  tries: boolean;
};

const runs = "A Bridge parou de falar com ele. Os agentes que estão lá continuam rodando.";
const joins =
  "este computador aqui. Nele, rode `bridge-host start-over` e, em seguida, `bridge-host join`.";
const copied = `Se você fez uma cópia, desligue a que não quer antes de juntar outra vez. Depois esqueça ${joins}`;
const over = { word: "Ponte parada", tries: false };
const waits = { next: null, tries: true };

export function stopOf(stopped: Stopped, there: string): Stop {
  switch (stopped) {
    case "twoOfIt":
      return {
        ...over,
        line: `Há duas cópias deste computador, ou ele voltou a uma versão antiga. ${runs}`,
        next: copied,
      };
    case "oneWentBack":
      return {
        ...over,
        line: `Este computador ou “${there}” voltou a uma versão antiga. ${runs}`,
        next: copied,
      };
    case "unreadable":
      return {
        ...over,
        line: `Não dá para ler o que os dois guardaram sobre esta ponte. ${runs}`,
        next: `Para voltar a usar: esqueça ${joins}`,
      };
    case "olderThere":
      return {
        ...waits,
        word: "Precisa de atualização",
        line: `A Bridge de “${there}” está em uma versão antiga. Atualize a Bridge dele para voltar a usar.`,
      };
    case "noDiskThere":
      return {
        ...waits,
        word: "Disco cheio",
        line: `O disco de “${there}” não deixa gravar. Libere espaço nele.`,
      };
    case "noDiskHere":
      return {
        ...waits,
        word: "Disco cheio aqui",
        line: "O disco deste computador não deixa gravar. Libere espaço nele.",
      };
  }
}
