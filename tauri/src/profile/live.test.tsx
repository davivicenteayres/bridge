import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import type { Login, LoginFailure } from "../host/accountStore.ts";
import { parseOwner } from "../host/ownerMemory.ts";
import { Enter } from "./LiveProfile.tsx";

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

test("only an owner in shape is read back", () => {
  expect(parseOwner('{"name":"Ana","provider":"google"}')).toEqual({
    name: "Ana",
    provider: "google",
  });
  for (const other of [null, "", "{", "3", '{"name":1,"provider":"github"}', '{"name":"Ana"}'])
    expect(parseOwner(other)).toBeNull();
});
