import { expect, test } from "bun:test";
import link from "../../../Tests/shared/host-link.json";
import { readAccountNews, readComputers, wireOfAccount, type AccountRequest } from "./people.ts";

const ofAccount =
  /"(waitsForOther|waitsForTheirYes|met|entered|account\w*|leftAccount|joined|givenUp|unknown)"|\{"ended":\{"notDone"/;
const news = link.news
  .map(({ news: { what } }): unknown => what)
  .filter((what) => ofAccount.test(JSON.stringify(what)));

test("everything the host says of the account and of joining is read as it was said", () => {
  expect(news.length).toBeGreaterThan(20);
  for (const what of news) expect(readAccountNews(what) as unknown).toEqual(what);
});

test("the list of computers is read as it was said", () => {
  const said = link.others.flatMap((line) => ("computers" in line ? [line.computers] : []));
  expect(said.length).toBe(1);
  for (const all of said) expect(readComputers(all) as unknown).toEqual(all);
});

test("a number, a machine or an ending out of shape is not read", () => {
  const other = { number: 2, since: 5, saysItIs: "linux", enteredByCode: true };
  for (const what of [
    { met: { number: "42917", secondsLeft: 300, with: other } },
    { met: { number: "042917", secondsLeft: -1, with: other } },
    { met: { number: "042917", secondsLeft: 300, with: { ...other, saysItIs: "toaster" } } },
    { ended: { joined: { machine: "02" } } },
    { ended: { notDone: "brandNew" } },
    { ended: "brandNew" },
    "brandNew",
  ]) {
    expect(() => readAccountNews(what)).toThrow();
  }
});

test("requests of the account go out as the host reads them", () => {
  const all: AccountRequest[] = [
    { kind: "login", with: "github" },
    { kind: "login", with: "google" },
    { kind: "logout" },
    { kind: "account" },
    { kind: "wasNotMe", number: 3 },
    { kind: "deleteAccount", with: "google" },
    { kind: "cancelDeletion" },
    { kind: "join" },
  ];
  const known = link.wants.map(({ wants }): unknown => wants.what);
  expect(known.slice(known.length - all.length)).toEqual(all.map(wireOfAccount));
});
