import { firstPage } from "../words/firstOpen.ts";
import type { Side } from "./film.ts";

export const filmTold = (here: Side): string =>
  firstPage.filmTold({
    locks: here === "mac" ? firstPage.macFirst() : firstPage.windowsFirst(),
  });
