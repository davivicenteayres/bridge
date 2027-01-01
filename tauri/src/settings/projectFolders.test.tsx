import { expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import {
  firstProjects,
  formName,
  ProjectFolderRowsView,
  settled,
  type ProjectsState,
} from "./ProjectFolderRows.tsx";
import { nameOf, parseProjects } from "./projectFolders.ts";
import { settingsFolders } from "../words/settings.ts";

const docs = { project: "docs", folder: "C:\\code\\docs", problem: null };
const view = { kept: [docs], problem: null };
const nothing = () => {};
const acts = { onForm: nothing, onSave: nothing, onForgetting: nothing, onForget: nothing };

const page = (over: Partial<ProjectsState>) =>
  renderToStaticMarkup(
    <ProjectFolderRowsView state={{ ...firstProjects, view, ...over }} acts={acts} />,
  );

test("the project takes the folder's own name, until the person writes another", () => {
  expect(nameOf("C:\\code\\docs")).toBe("docs");
  expect(nameOf(" D:/code/site/ ")).toBe("site");
  expect(nameOf("C:\\")).toBe("");
  expect(formName({ before: null, folder: "C:\\code\\docs", name: null })).toBe("docs");
  expect(formName({ before: null, folder: "C:\\code\\docs", name: "manual" })).toBe("manual");
});

test("the list shows each folder, and forgetting asks first and says the files stay", () => {
  const shown = page({});
  for (const text of ["docs", docs.folder, settingsFolders.change(), settingsFolders.add()]) {
    expect(shown).toContain(text);
  }
  expect(shown).not.toContain(settingsFolders.stays());
  expect(page({ forgetting: "docs" })).toContain(settingsFolders.stays());
  expect(page({ view: { kept: [], problem: null } })).toContain(settingsFolders.noProjects());
  expect(page({ view: null })).toContain(settingsFolders.readingProjects());
});

test("a list that cannot be read says so, and offers nothing that would write over it", () => {
  const unread = page({ view: { kept: [], problem: "Não li." } });
  expect(unread).toContain("Não li.");
  expect(unread).not.toContain(settingsFolders.add());
  expect(unread).not.toContain(settingsFolders.noProjects());
});

test("a taken name keeps what was typed, next to the reason", async () => {
  const form = { before: null, folder: "D:\\outro\\docs", name: null };
  const asked: ProjectsState = { ...firstProjects, view, form, working: true };
  const taken = "Já existe um projeto com esse nome. Dê outro nome a este.";
  const refused = await settled(asked, Promise.reject(taken));
  expect(refused).toEqual({ ...asked, working: false, problem: taken });
  expect(page(refused)).toContain(taken);
  expect(page(refused)).toContain('value="docs"');
  const done = await settled(asked, Promise.resolve(view));
  expect(done).toEqual({ ...firstProjects, view });
});

const save = (folder: string, name: string | null) =>
  page({ form: { before: null, folder, name } });

test("nothing can be saved without a folder and a name", () => {
  const isOff = /disabled=""[^>]*>Guardar</;
  expect(save("", null)).toMatch(isOff);
  expect(save("C:\\code\\docs", " ")).toMatch(isOff);
  expect(save("C:\\code\\docs", null)).not.toMatch(isOff);
});

test("anything off in the list refuses it", () => {
  expect(parseProjects(view)).toEqual(view);
  expect(parseProjects({ kept: [{ ...docs, folder: 1 }], problem: null })).toBeNull();
  expect(parseProjects({ kept: "docs", problem: null })).toBeNull();
  expect(parseProjects({ kept: [] })).toBeNull();
});
