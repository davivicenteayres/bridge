import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import { Shell } from "../App.tsx";
import type { Here } from "../here.ts";
import { ApprovalCard } from "./ApprovalCard.tsx";
import { approvalTexts, leftLine, parseApproval, type Approval } from "./approval.ts";

const card: Approval = {
  id: 4,
  action: "mac.park",
  what: "Desligar tudo no Mac",
  summary: ["Estaciona 2 sessões: @b1 e @rev."],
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
  expect(page.indexOf("Desligar tudo no Mac")).toBeLessThan(page.indexOf(approvalTexts.macSays));
  expect(page.indexOf(approvalTexts.macSays)).toBeLessThan(
    page.indexOf("Apaga só um arquivo de log."),
  );
  expect(page).toContain("Vence em 1:00");
});

test("while the Hello is open, nothing can be pressed and the card says so", () => {
  const html = renderToStaticMarkup(
    <ApprovalCard card={{ ...card, signing: true }} secondsLeft={60} onAnswer={() => {}} />,
  );
  expect(html).toContain(approvalTexts.signing);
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

test("whatever covers the app sits on the same glass card as the other cards", () => {
  const html = renderToStaticMarkup(
    <Shell
      here={windows}
      over={<ApprovalCard card={card} secondsLeft={108} onAnswer={() => {}} />}
    />,
  );
  const dialog = html.slice(html.indexOf('role="dialog"'));
  expect(dialog).toContain('<section class="glass card">');
  expect(dialog.indexOf('class="glass card"')).toBeLessThan(dialog.indexOf("Desligar tudo no Mac"));
});
