import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import { Shell } from "../App.tsx";
import type { Here } from "../here.ts";
import { ApprovalCard } from "./ApprovalCard.tsx";
import { leftLine, parseApproval, type Approval } from "./approval.ts";
import { approvalCard } from "../words/hello.ts";

const card: Approval = {
  id: 4,
  action: "mac.park",
  what: "Desligar tudo no Mac",
  summary: ["Estaciona 2 agentes: @b1 e @rev."],
  confirms: [],
  message: null,
  secondsLeft: 108,
  signing: false,
};
const windows: Here = { state: "known", computer: "windows" };

function text(html: string): string {
  return html.replace(/<[^>]+>/g, " ").replace(/\s+/g, " ");
}

test("only a whole card from the core is read", () => {
  expect(parseApproval({ ...card })).toEqual(card);
  expect(parseApproval(null)).toBeNull();
  expect(parseApproval({ ...card, what: "" })).toBeNull();
  expect(parseApproval({ ...card, summary: ["ok", 3] })).toBeNull();
  expect(parseApproval({ ...card, signing: "no" })).toBeNull();
  expect(parseApproval({ ...card, id: "4" })).toBeNull();
  expect(parseApproval({ ...card, message: 3 })).toBeNull();
  expect(parseApproval({ ...card, message: "oi" })?.message).toBe("oi");
});

test("the time left reads as minutes and seconds and never goes below zero", () => {
  expect(leftLine(108)).toBe("Vence em 1:48");
  expect(leftLine(9)).toBe("Vence em 0:09");
  expect(leftLine(-3)).toBe("Vence em 0:00");
});

test("the title is what Windows asked, and the Mac's words come only after it, as detail", () => {
  const lying = { ...card, summary: ["Apaga só um arquivo de log."] };
  const page = text(
    renderToStaticMarkup(<ApprovalCard card={lying} secondsLeft={60} onAnswer={() => {}} />),
  );
  expect(
    renderToStaticMarkup(<ApprovalCard card={lying} secondsLeft={60} onAnswer={() => {}} />),
  ).toContain("<h2>Desligar tudo no Mac</h2>");
  expect(page.indexOf("Desligar tudo no Mac")).toBeLessThan(page.indexOf(approvalCard.macSays()));
  expect(page.indexOf(approvalCard.macSays())).toBeLessThan(
    page.indexOf("Apaga só um arquivo de log."),
  );
  expect(page).toContain("Vence em 1:00");
});

test("the first message shows whole, in its own block, apart from the Mac's words", () => {
  const message = `Preset: outro\n${"linha longa ".repeat(330)}fim`;
  const html = renderToStaticMarkup(
    <ApprovalCard
      card={{ ...card, action: "session.start", message }}
      secondsLeft={60}
      onAnswer={() => {}}
    />,
  );
  expect(html).toContain(`>${message}</pre>`);
  expect(html).toContain(`Mensagem inicial, ${message.length} caracteres:`);
  expect(/<ul>.*<\/ul>/s.exec(html)?.[0]).not.toContain("Preset: outro");
  const later = renderToStaticMarkup(
    <ApprovalCard
      card={{ ...card, action: "session.message", message: "oi" }}
      secondsLeft={60}
      onAnswer={() => {}}
    />,
  );
  expect(later).toContain("Mensagem, 2 caracteres:");
  const none = renderToStaticMarkup(
    <ApprovalCard card={card} secondsLeft={60} onAnswer={() => {}} />,
  );
  expect(none).not.toContain("approval-message");
});

test("while the Hello is open, nothing can be pressed and the card says so", () => {
  const html = renderToStaticMarkup(
    <ApprovalCard card={{ ...card, signing: true }} secondsLeft={60} onAnswer={() => {}} />,
  );
  expect(html).toContain(approvalCard.signing());
  expect(html.match(/disabled=""/g)?.length).toBe(2);
  expect(html).not.toContain("Vence em");
});

test("the card covers the app like the first question does", () => {
  const html = renderToStaticMarkup(
    <Shell
      here={windows}
      over={<ApprovalCard card={card} secondsLeft={108} onAnswer={() => {}} />}
    />,
  );
  expect(html).toContain('role="dialog"');
  expect(html).toContain("Aprovar com o Windows Hello");
  expect(html).toContain('inert=""');
});

test("what the Windows signs besides the action is said apart from what the Mac says", () => {
  const trust = "Confiar na pasta padrão do Mac, daqui em diante";
  const page = (confirms: string[]) =>
    text(
      renderToStaticMarkup(
        <ApprovalCard card={{ ...card, confirms }} secondsLeft={90} onAnswer={() => {}} />,
      ),
    );
  expect(page([trust])).toContain(`${approvalCard.confirms()} ${trust} ${approvalCard.macSays()}`);
  expect(page([])).not.toContain(approvalCard.confirms());
  expect(parseApproval({ ...card, confirms: undefined })).toBeNull();
});
