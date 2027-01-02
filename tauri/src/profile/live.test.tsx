import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import type { Login, LoginFailure, Silent } from "../host/accountStore.ts";
import { nobody } from "../host/accountStore.ts";
import { Away, Enter } from "./LiveProfile.tsx";
import { closedLine } from "./profile.ts";

const nothing = () => undefined;
const shown = (login: Login | null, hasLeftOld: boolean | null = null) =>
  renderToStaticMarkup(
    <Enter
      login={login}
      hasLeftOld={hasLeftOld}
      onEnter={nothing}
      onGiveUp={nothing}
      onSwitch={nothing}
      onOpenLog={nothing}
    />,
  );
const failed = (why: LoginFailure["why"], times = 1) =>
  shown({ at: "failed", with: "github", failure: { why, times } });

test("whoever has not entered may enter, and while the browser is open may give up", () => {
  expect(shown(null)).toContain("Entrar com GitHub");
  const open = shown({ at: "browser", with: "google" });
  expect(open).toContain("Termine de entrar no navegador");
  expect(open).toContain("Cancelar");
  expect(open).not.toContain("Entrar com");
});

test("the log is offered only when the login fails to open twice", () => {
  expect(failed("lost")).toContain("A Bridge não conseguiu abrir o login. Tente de novo.");
  expect(failed("lost")).not.toContain("Abrir o log");
  expect(failed("lost", 2)).toContain("Abrir o log");
  expect(failed("notOpenYet", 2)).not.toContain("Abrir o log");
  expect(failed("notOpenYet")).toContain("A Bridge ainda não está aberta a novas contas.");
});

test("only a computer in another account is offered to switch", () => {
  expect(failed("inAnotherAccount")).toContain("Trocar de conta…");
  expect(failed("expired")).not.toContain("Trocar de conta…");
});

test("after switching it says what is left to do in the other computers", () => {
  for (const hasLeft of [true, false])
    expect(shown(null, hasLeft)).toContain(
      "Nos seus outros computadores ele ainda aparece, sem ligação. Escolha Esquecer nele, em cada um, antes de juntar de novo.",
    );
  expect(shown(null, false)).toContain("ainda aparece na conta antiga");
});

test("a login the server closed is said, and is not offered", () => {
  const page = renderToStaticMarkup(
    <Enter
      login={null}
      logins={["github"]}
      closed={closedLine("google", ["github"])}
      onEnter={nothing}
      onGiveUp={nothing}
      onSwitch={nothing}
      onOpenLog={nothing}
    />,
  );
  expect(page).toContain("Entrar com GitHub");
  expect(page).not.toContain("Entrar com Google");
  expect(page).toContain("e o servidor já não o aceita");
  expect(closedLine("google", null)).toBeNull();
  expect(closedLine("github", ["github"])).toBeNull();
  expect(closedLine(null, ["github"])).toBeNull();
});

const away = (name: string, isLooking = false, silent: Silent = "server") =>
  renderToStaticMarkup(
    <Away owner={{ ...nobody, name }} silent={silent} isLooking={isLooking} onLook={nothing} />,
  );

test("with a silent server the profile says who you are, and never asks to enter", () => {
  const page = away("Ana");
  expect(page).toContain("Ana");
  expect(page).toContain(
    "Sem contato com o servidor. O que é deste computador continua funcionando.",
  );
  expect(page).toContain("Tentar de novo");
  expect(page).not.toContain("Entrar");
  expect(page).not.toContain("disabled");
  expect(away("Ana", true)).toContain("disabled");
  expect(away("")).toContain("A sua conta");
  const here = away("Ana", false, "here");
  expect(here).toContain("Não deu para abrir a sua conta agora.");
  expect(here).not.toContain("servidor");
});
