import { homeTexts } from "../host/homeRoad.ts";
import type { MacView } from "../mac/macView.ts";
import { agentCount } from "../shell/places.ts";
import { whereAgentsAre, type OtherPlace } from "./whereAgentsAre.ts";

export type PonteHeading = { title: string; line: string };

export type PonteState = {
  mac: MacView | null;
  isAway?: boolean;
  isHomeClosed?: boolean;
  free: boolean;
  bringing: number | null;
  coming: number;
  here: number;
  hereInTerminal?: number;
  there: number;
  others?: readonly OtherPlace[];
};

export const timeLine = (agents: number): string =>
  `${agents === 1 ? "Costuma levar menos de 1 minuto." : "Um de cada vez, cerca de 1 minuto cada um."} Ninguém perde o que estava fazendo.`;

export function ponteHeading({
  mac,
  isAway = false,
  isHomeClosed = false,
  free,
  bringing,
  coming,
  here,
  hereInTerminal = 0,
  there,
  others = [],
}: PonteState): PonteHeading {
  if (bringing !== null) {
    return {
      title: `Trazendo ${agentCount(bringing)} pro Windows…`,
      line: "Cada um continua de onde parou assim que chega. O Mac vai ficando livre.",
    };
  }
  if (free) {
    return {
      title: "O Windows está livre",
      line: "Os agentes daqui estão estacionados e continuam de onde pararam quando ele voltar ao trabalho.",
    };
  }
  if (isHomeClosed) return { title: homeTexts.title, line: homeTexts.line };
  if (isAway) {
    return {
      title: "O Mac está ligado pela internet",
      line: "Ele não responde pela rede de casa. Os agentes dele aparecem aqui embaixo.",
    };
  }
  if (mac === null) {
    return { title: "Procurando o Mac…", line: "Esperando ele responder." };
  }
  if (mac.noAnswer) {
    return { title: "O Mac não respondeu", line: "A Bridge de lá pode estar desatualizada." };
  }
  if (mac.link !== "live") {
    return {
      title: "O Mac não responde",
      line: "Os agentes de lá continuam de onde pararam quando o elo voltar.",
    };
  }
  const hasHere = here + hereInTerminal > 0;
  const title = whereAgentsAre(
    { name: "Windows", has: hasHere },
    { name: "Mac", has: coming + there > 0 },
    others,
  );
  if (hasHere && coming + there > 0) {
    return {
      title,
      line:
        coming > 0
          ? "Traga pra cá os do Mac, ou deixe cada um onde está."
          : "Nenhum dos que estão no Mac pode vir agora: estão num terminal ou parados.",
    };
  }
  if (coming > 0) {
    return {
      title,
      line: "Voltou pro Windows? Traga o trabalho pra cá.",
    };
  }
  if (here > 0) {
    return {
      title,
      line: "Precisa do computador livre? Libere o Windows: quem está aqui fica estacionado.",
    };
  }
  if (there > 0) {
    return {
      title,
      line: "Nenhum deles pode vir agora: estão num terminal ou parados.",
    };
  }
  return {
    title: "Nenhum agente no Mac",
    line: "Ligue um agente pela aba Agentes, ou libere o Windows.",
  };
}
