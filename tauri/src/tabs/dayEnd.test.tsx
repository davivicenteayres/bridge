import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import { ConfirmDayEnd, DayEndCard } from "./DayEndCard.tsx";
import {
  advanceDayEnd,
  canTurnOff,
  confirmMessage,
  confirmTitle,
  dayEndDetail,
  dayEndHeadline,
  offButton,
  parseDayEnd,
  questionOf,
  runningLine,
  startDayEnd,
  type DayEnd,
  type DayEndFacts,
} from "./dayEnd.ts";

const both: DayEndFacts = {
  mac: ["@exp"],
  macTerminal: ["notas"],
  windows: ["@b1", "@b2", "web-server-rev"],
  windowsFree: false,
  windowsParked: 0,
  withMac: true,
};

const macDown: DayEndFacts = { ...both, mac: [], macTerminal: [], withMac: false };

const idle: DayEnd = {
  running: null,
  progress: null,
  message: null,
  ok: false,
  asks: null,
  run: () => {},
  forget: () => {},
};

function plain(html: string): string {
  return html
    .replaceAll(/<[^>]+>/g, " ")
    .replaceAll("&quot;", '"')
    .replaceAll(/\s+/g, " ")
    .trim();
}

test("the card counts both sides and says the terminal ones stay", () => {
  expect(dayEndHeadline(both)).toBe("4 agentes rodando");
  expect(dayEndDetail(both)).toBe(
    'Mac: 1 · Windows: 3. "Desligar tudo" estaciona cada um num ponto seguro, e "Retomar" traz de volta. O aberto num terminal fica como está.',
  );
  expect(offButton(both)).toBe("Desligar tudo");
  expect(canTurnOff(both)).toBe(true);
});

test("with the Mac down the button and the line say only the Windows goes, before the click", () => {
  expect(offButton(macDown)).toBe("Liberar só o Windows");
  expect(dayEndDetail(macDown)).toBe(
    'Mac sem resposta · Windows: 3. O Mac não responde: "Liberar só o Windows" desliga só os daqui, e o Mac fica como está.',
  );
  const text = plain(
    renderToStaticMarkup(<DayEndCard facts={macDown} dayEnd={idle} busy={false} />),
  );
  expect(text).toContain("Liberar só o Windows");
  expect(text).not.toContain("Desligar tudo");
});

test("a free Windows offers Retomar and does not offer to turn off again", () => {
  const free = { ...both, windows: [], windowsFree: true, windowsParked: 3 };
  expect(dayEndHeadline(free)).toBe("3 agentes estacionados no Windows");
  expect(canTurnOff(free)).toBe(false);
  const html = renderToStaticMarkup(<DayEndCard facts={free} dayEnd={idle} busy={false} />);
  expect(plain(html)).toContain("Retomar");
  expect(html).toMatch(/<button type="button" class="capsule danger" disabled="">Desligar tudo/);
});

test("the confirmation names each side, warns about the Hello and has Cancelar in focus", () => {
  expect(confirmMessage(both)).toBe(
    [
      "No Mac: @exp.",
      "No Windows: @b1, @b2, web-server-rev, e o Windows fica livre.",
      "São os agentes em segundo plano (claude --bg).",
      "Ficam ligados os abertos num terminal: notas.",
      'O "Retomar" traz cada um de volta de onde parou.',
      "Primeiro o Mac pede o Windows Hello. Se você recusar, ou se o Mac disser não, nada muda em lado nenhum.",
    ].join("\n\n"),
  );
  const html = renderToStaticMarkup(
    <ConfirmDayEnd facts={both} onPick={() => {}} onCancel={() => {}} />,
  );
  expect(html).toContain('<button type="button" class="capsule" autofocus="">Cancelar</button>');
  expect(plain(html)).toContain("Desligar agora, sem esperar");
  expect(html.match(/<p class="ask-message">/g)?.length).toBe(6);
});

test("the answer from the core is read and anything else is refused", () => {
  expect(parseDayEnd({ mac: { is: "refused" }, windows: null, message: "Nada mudou." })).toEqual({
    windows: null,
    message: "Nada mudou.",
    asks: null,
    done: false,
  });
  expect(parseDayEnd({ windows: true, message: "O Mac desligou." })).toEqual({
    windows: true,
    message: "O Mac desligou.",
    asks: null,
    done: true,
  });
  expect(parseDayEnd({ windows: "sim", message: "x" })).toBeNull();
  expect(parseDayEnd({ windows: true })).toBeNull();
  expect(parseDayEnd(null)).toBeNull();
});

test("while it runs the buttons wait and the line says the Mac goes first", () => {
  const running: DayEnd = { ...idle, running: "park" };
  const html = renderToStaticMarkup(<DayEndCard facts={both} dayEnd={running} busy={false} />);
  expect(plain(html)).toContain("Desligando: o Mac primeiro, depois o Windows…");
  expect(html).toMatch(/class="capsule danger" disabled="">Desligar tudo/);
});

test("each side gets its own line while it runs: the Hello, the Mac's steps and the Windows' steps", () => {
  let progress = startDayEnd(true);
  expect(progress.mac).toBe("Esperando o Windows Hello pro pedido ao Mac…");
  progress = advanceDayEnd(progress, {
    side: "mac",
    event: { agent: 1, agents: 1, step: "Estacionando @exp", done: 0, of: 1 },
  });
  expect(progress.mac).toBe("Estacionando @exp (0/1)");
  progress = advanceDayEnd(progress, {
    side: "windows",
    event: { kind: "plan", steps: ["listSessions", "waitTurns"] },
  });
  progress = advanceDayEnd(progress, {
    side: "windows",
    event: {
      kind: "waiting",
      step: "waitTurns",
      text: "ainda trabalhando: @b1 · esperando há 40 s",
    },
  });
  expect(progress.windows.lines.map((line) => line.step)).toEqual(["listSessions", "waitTurns"]);
  expect(advanceDayEnd(progress, { side: "other", event: {} })).toBe(progress);
  expect(advanceDayEnd(progress, { side: "mac", event: { step: 3 } })).toBe(progress);

  const running: DayEnd = { ...idle, running: "park", progress };
  const text = plain(
    renderToStaticMarkup(<DayEndCard facts={both} dayEnd={running} busy={false} />),
  );
  expect(text).toContain("Mac: Estacionando @exp (0/1)");
  expect(text).toContain("ainda trabalhando: @b1 · esperando há 40 s");
});

test("without the Mac there is no Hello line, and the first Windows step says the Mac accepted", () => {
  expect(startDayEnd(false).mac).toBeNull();
  const accepted = advanceDayEnd(startDayEnd(true), {
    side: "windows",
    event: { kind: "plan", steps: ["listSessions"] },
  });
  expect(accepted.mac).toBe("O Mac aceitou.");
});

test("the last line is green only when the Windows side ended well", () => {
  const nothing = { ...idle, message: "Você recusou o pedido. Nada mudou no Mac nem no Windows." };
  expect(renderToStaticMarkup(<DayEndCard facts={both} dayEnd={nothing} busy={false} />)).toContain(
    'class="problem small"',
  );
  const done = { ...idle, message: "O Mac desligou. O Windows está livre.", ok: true };
  expect(renderToStaticMarkup(<DayEndCard facts={both} dayEnd={done} busy={false} />)).toContain(
    'class="done-line small"',
  );
});

test("a Mac linked only through the account is not said to be silent", () => {
  const away: DayEndFacts = { ...macDown, isMacAway: true };
  expect(dayEndHeadline({ ...away, windows: [] })).toBe("Nenhum agente rodando neste Windows");
  expect(dayEndHeadline({ ...away, windows: ["b1"] })).toBe("1 agente rodando neste Windows");
  for (const words of [dayEndDetail(away), confirmMessage(away)]) {
    expect(words).toContain("ligado pela internet");
    expect(words).not.toMatch(/não responde|sem resposta/);
  }
});

test("a Windows that never had a Mac pauses everything, and says nothing of a Mac", () => {
  for (const hasOthers of [false, true]) {
    const alone: DayEndFacts = { ...macDown, alone: { hasOthers } };
    const all = [
      dayEndHeadline(alone),
      dayEndDetail(alone),
      offButton(alone),
      confirmTitle(alone),
      confirmMessage(alone),
      runningLine("park", false, true),
    ];
    for (const words of all) expect(words).not.toContain("Mac");
    expect(offButton(alone)).toBe("Desligar tudo");
    for (const words of [dayEndDetail(alone), confirmMessage(alone)])
      expect(words.includes("outros computadores continuam")).toBe(hasOthers);
  }
});

test("only the Windows going does not speak of the Mac", () => {
  const running: DayEnd = { ...idle, running: "park", progress: startDayEnd(false) };
  const card = <DayEndCard facts={macDown} dayEnd={running} busy={false} />;
  expect(plain(renderToStaticMarkup(card))).toContain("Liberando só o Windows…");
});

test("what was asked is what is done, even when the Mac comes back or leaves meanwhile", () => {
  const away: DayEndFacts = { ...macDown, isMacAway: true };
  for (const only of [away, macDown]) {
    const question = questionOf(only, both);
    expect(question && confirmTitle(question.facts)).toBe("Liberar só o Windows?");
    expect(question?.request("park")).toEqual(["park", false]);
    expect(question?.request("parkNow")).toEqual(["parkNow", false]);
  }
  const all = questionOf(both, away);
  expect(all && confirmTitle(all.facts)).toBe("Desligar todos os agentes?");
  expect(all?.request("park")).toEqual(["park", true]);
  expect(questionOf(null, both)).toBeNull();
});

const done = (is: string, windows: boolean | null, asks?: object) =>
  parseDayEnd({ mac: { is }, windows, message: "m", asks })?.done;

test("only what was really done reads as done", () => {
  expect(done("refused", null)).toBe(false);
  expect(done("expired", null)).toBe(false);
  expect(done("failed", null)).toBe(false);
  expect(done("done", null)).toBe(true);
  expect(done("done", false)).toBe(false);
  expect(done("left", true)).toBe(true);
  expect(done("settled", true)).toBe(true);
  expect(done("asks", true, { mac: true, windows: null })).toBe(false);
});
