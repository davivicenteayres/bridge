import type { MacView } from "./macView.ts";

export type StartForm = {
  preset: string;
  project: string;
  name: string;
  nick: string;
  invite: string;
};

export const startTexts = {
  button: "＋ Sessão",
  title: "Nova sessão no Mac",
  lead: "Abre em segundo plano no Mac, com um preset que o Mac deixa abrir de fora.",
  preset: "Preset",
  project: "Projeto",
  name: "Nome",
  nameHint: "automático",
  nick: "Apelido no canal",
  nickHint: "o do convite",
  invite: "Convite do canal",
  inviteNote: "É a primeira coisa que a sessão lê. A Bridge não guarda o convite.",
  open: "Abrir",
  cancel: "Cancelar",
  noInvite: "Cole o convite do canal.",
  badName:
    "O nome usa só letras, números, ponto, hífen e sublinhado, até 64, e não começa com - nem com ponto.",
  badNick: "O apelido usa só letras minúsculas, números e hífen, até 32.",
};

export function canStart(mac: MacView | null): boolean {
  return (
    mac !== null &&
    mac.link === "live" &&
    mac.starts.length > 0 &&
    (mac.settings?.projectFolders.length ?? 0) > 0
  );
}

export function firstForm(mac: MacView): StartForm {
  return {
    preset: mac.starts[0]?.id ?? "",
    project: mac.settings?.projectFolders[0]?.project ?? "",
    name: "",
    nick: "",
    invite: "",
  };
}

const namePattern = /^[A-Za-z0-9._-]{1,64}$/;
const nickPattern = /^[a-z0-9-]{1,32}$/;

export function formProblem(form: StartForm): string | null {
  const name = form.name.trim();
  if (name !== "" && (!namePattern.test(name) || name.startsWith("-") || name.startsWith(".")))
    return startTexts.badName;
  const nick = form.nick.trim();
  if (nick !== "" && !nickPattern.test(nick)) return startTexts.badNick;
  if (form.invite.trim() === "") return startTexts.noInvite;
  return null;
}

export function offered(mac: MacView, form: StartForm): boolean {
  return (
    mac.starts.some((preset) => preset.id === form.preset) &&
    (mac.settings?.projectFolders ?? []).some((kept) => kept.project === form.project)
  );
}
