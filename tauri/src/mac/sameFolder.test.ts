import { expect, test } from "bun:test";
import shared from "../../../Tests/shared/same-folder.json";
import { sameFolderLines, sameFolderTexts } from "./sameFolder.ts";

test("both apps warn about the same folder with the same words", () => {
  expect(shared.title).toBe(sameFolderTexts.title);
  expect(shared.cases.length).toBe(4);
  for (const one of shared.cases) {
    expect(sameFolderLines(one.moving, one.others, one.from, one.comes)).toEqual(one.lines);
  }
});
