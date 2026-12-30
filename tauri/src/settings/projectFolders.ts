import { invoke } from "@tauri-apps/api/core";
import { checked, isRecord, isTextOrNull } from "./defaultFolder.ts";

export type ProjectKept = { project: string; folder: string; problem: string | null };

export type ProjectsView = { kept: ProjectKept[]; problem: string | null };

export type ProjectsSource = {
  read: () => Promise<ProjectsView>;
  keep: (before: string | null, project: string, folder: string) => Promise<ProjectsView>;
  forget: (project: string) => Promise<ProjectsView>;
};

export const projectTexts = {
  about:
    "Onde fica, neste Windows, cada projeto dos outros computadores. Sem pasta aqui, o agente desse projeto não vem.",
  none: "Nenhuma pasta ainda.",
  reading: "Lendo as pastas dos projetos…",
  strange: "O núcleo mandou as pastas dos projetos numa forma que a tela não conhece.",
  add: "Adicionar pasta…",
  change: "Trocar…",
  forget: "Esquecer",
  stays: "A pasta e os arquivos continuam no computador.",
  cancel: "Cancelar",
  save: "Guardar",
  saving: "Guardando…",
  folder: "Caminho da pasta",
  name: "Nome do projeto",
  sameName: "Use o mesmo nome que o projeto tem no outro computador.",
} as const;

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

const seen = (answer: Promise<unknown>) => checked(answer, parseProjects, projectTexts.strange);

export const coreProjects: ProjectsSource = {
  read: () => seen(invoke("project_folders")),
  keep: (before, project, folder) =>
    seen(invoke("keep_project_folder", { before, project, folder })),
  forget: (project) => seen(invoke("forget_project_folder", { project })),
};
