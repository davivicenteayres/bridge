import { invoke } from "@tauri-apps/api/core";
import { checked, isRecord, isTextOrNull } from "./defaultFolder.ts";
import { settingsFolders } from "../words/settings.ts";

export type ProjectKept = { project: string; folder: string; problem: string | null };

export type ProjectsView = { kept: ProjectKept[]; problem: string | null };

export type ProjectsSource = {
  read: () => Promise<ProjectsView>;
  keep: (before: string | null, project: string, folder: string) => Promise<ProjectsView>;
  forget: (project: string) => Promise<ProjectsView>;
};

export function nameOf(folder: string): string {
  const parts = folder.trim().split(/[\\/]+/);
  const last = parts.filter((part) => part !== "").at(-1) ?? "";
  return last.endsWith(":") ? "" : last;
}

export function parseProjects(value: unknown): ProjectsView | null {
  if (!isRecord(value) || !Array.isArray(value["kept"])) return null;
  const { problem } = value;
  if (!isTextOrNull(problem)) return null;
  const kept: ProjectKept[] = [];
  for (const one of value["kept"] as unknown[]) {
    if (!isRecord(one)) return null;
    const { project, folder, problem: why } = one;
    if (typeof project !== "string" || typeof folder !== "string" || !isTextOrNull(why)) {
      return null;
    }
    kept.push({ project, folder, problem: why });
  }
  return { kept, problem };
}

const seen = (answer: Promise<unknown>) =>
  checked(answer, parseProjects, settingsFolders.strangeProjects());

export const coreProjects: ProjectsSource = {
  read: () => seen(invoke("project_folders")),
  keep: (before, project, folder) =>
    seen(invoke("keep_project_folder", { before, project, folder })),
  forget: (project) => seen(invoke("forget_project_folder", { project })),
};
