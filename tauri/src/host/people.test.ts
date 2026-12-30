import { expect, test } from "bun:test";
import link from "../../../Tests/shared/host-link.json";
import { readAccountNews, readYou, wireOfAccount, type AccountRequest } from "./people.ts";

const ofAccount =
  /"(waitsForOther|waitsForTheirYes|met|entered|account\w*|leftAccount|joined|givenUp|unknown|forgot|notForgot|startAgain|youChanged)"|\{"ended":\{"notDone"/;
const news = link.news
  .map(({ news: { what } }): unknown => what)
  .filter((what) => ofAccount.test(JSON.stringify(what)));

test("everything the host says of the account and of joining is read as it was said", () => {
  expect(news.length).toBeGreaterThan(20);
  for (const what of news) expect(readAccountNews(what) as unknown).toEqual(what);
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
    { kind: "forget", machine: "02".repeat(32) },
    { kind: "startAgain" },
    { kind: "switchAccount" },
    { kind: "renameMe", name: "Meu" },
    { kind: "choosePhoto", pixels: "PHOTO" },
    { kind: "useAccountPhoto" },
    { kind: "removePhoto" },
    { kind: "nameComputer", machine: "02".repeat(32), name: "Sala" },
    { kind: "vouch", request: 4, typed: "042917" },
    { kind: "vouch", request: 4, typed: null },
  ];
  const known = link.wants.map(({ wants }): unknown => wants.what);
  expect(known.slice(known.length - all.length)).toEqual(all.map(wireOfAccount));
});

test("the name and the photo are read as the host says them, and a photo out of shape is not", () => {
  const photo = "BwcH".repeat(16_384);
  const said = link.others.flatMap((one) => ("you" in one && one.you ? [one.you] : []));
  expect(said.map((you) => readYou({ ...you, photo: you.photo && photo }))).toEqual([
    {
      machine: "02".repeat(32),
      name: "Meu",
      provider: "github",
      photo,
      hasAccountPhoto: true,
      usesAccountPhoto: false,
    },
    {
      machine: "02".repeat(32),
      name: "",
      provider: null,
      photo: null,
      hasAccountPhoto: false,
      usesAccountPhoto: false,
    },
  ]);
  for (const wrong of ["PHOTO", photo.slice(4), 3])
    expect(() => readYou({ ...said[0], photo: wrong })).toThrow();
});
