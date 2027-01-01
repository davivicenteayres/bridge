import { now } from "./language.ts";

export const eraseAsk = {
  title: (): string =>
    now() === "pt"
      ? "Apagar os dados da Bridge neste computador"
      : "Erase Bridge's data on this computer",
  about: (): string =>
    now() === "pt"
      ? "Para vender, dar ou começar de novo. O que é seu fica: os agentes, as conversas e o código."
      : "For selling it, giving it away or starting over. What's yours stays: agents, conversations and code.",
  button: (): string => (now() === "pt" ? "Apagar…" : "Erase…"),
  question: (): string =>
    now() === "pt"
      ? "Apagar os dados da Bridge neste computador?"
      : "Erase Bridge's data on this computer?",
  goesTitle: (): string => (now() === "pt" ? "O que sai" : "What goes"),
  goesLinks: (): string =>
    now() === "pt"
      ? "As ligações com os seus outros computadores. Este sai da sua conta."
      : "The links with your other computers. This one is signed out of your account.",
  goesSettings: (): string =>
    now() === "pt"
      ? "As chaves, os presets, os ajustes, o histórico e o log."
      : "Keys, presets, settings, history and the log.",
  goesOpens: (): string =>
    now() === "pt"
      ? "Abrir a Bridge com o computador."
      : "Opening Bridge when the computer starts.",
  staysTitle: (): string => (now() === "pt" ? "O que fica" : "What stays"),
  staysAgents: (): string =>
    now() === "pt"
      ? "Os agentes abertos, as conversas e o código."
      : "Running agents, conversations and code.",
  staysProgram: (): string =>
    now() === "pt" ? "O programa. Ele fecha no fim." : "The app. It closes at the end.",
  warning: (): string => (now() === "pt" ? "Não dá para desfazer." : "This can't be undone."),
  confirm: (): string => (now() === "pt" ? "Apagar" : "Erase"),
  busy: (): string => (now() === "pt" ? "Apagando…" : "Erasing…"),
};

export const eraseTold = {
  notOpened: (): string =>
    now() === "pt"
      ? "Não consegui abrir o programa que apaga os dados. Nada foi apagado."
      : "Bridge couldn't open the program that erases the data. Nothing was erased.",
  notSure: (): string =>
    now() === "pt"
      ? "Não sei se os dados foram todos apagados. Feche a Bridge, abra de novo e confira."
      : "Bridge can't tell whether all the data was erased. Quit Bridge, open it again and check.",
  stillOpens: (): string =>
    now() === "pt"
      ? "O Mac ainda abre a Bridge sozinho. Tire-a em Ajustes do Sistema, Geral, Itens de Início."
      : "Your Mac still opens Bridge by itself. Remove it in System Settings, General, Login Items.",
  closes: (): string => (now() === "pt" ? "A Bridge fecha agora." : "Bridge closes now."),
};

export const eraseDone = {
  hadNone: (): string =>
    now() === "pt"
      ? "A Bridge não tinha dados neste computador."
      : "Bridge had no data on this computer.",
  erased: (): string =>
    now() === "pt"
      ? "Os dados da Bridge foram apagados deste computador."
      : "Bridge's data was erased from this computer.",
  stillInTheAccount: (): string =>
    now() === "pt"
      ? "O servidor não respondeu: este computador ainda aparece na conta. Tire-o dela em outro computador seu."
      : "The server didn't answer: this computer still shows in your account. Remove it from another computer of yours.",
  othersShowIt: (): string =>
    now() === "pt"
      ? "Nos seus outros computadores ele ainda aparece, sem ligação, até você escolher Esquecer."
      : "Your other computers still show it, not linked, until you choose Forget.",
  keyLeft: (): string =>
    now() === "pt"
      ? "Uma chave deste computador não saiu. A Bridge tenta de novo quando for aberta."
      : "One of this computer's keys wasn't deleted. Bridge tries again the next time it opens.",
  logLeft: ({ place }: { place: string }): string =>
    now() === "pt" ? `O log ficou em ${place}.` : `The log is still in ${place}.`,
};

export const eraseNot = {
  nothing: (): string => (now() === "pt" ? "Nada foi apagado." : "Nothing was erased."),
  administrator: (): string =>
    now() === "pt"
      ? "A Bridge não apaga os dados como administrador. Nada foi apagado."
      : "Bridge doesn't erase its data as administrator. Nothing was erased.",
  shortcut: ({ place }: { place: string }): string =>
    now() === "pt"
      ? `A pasta de dados da Bridge é um atalho para ${place}, e eu não apago o que está em outro lugar.`
      : `Bridge's data folder is a shortcut to ${place}, and Bridge doesn't erase what's somewhere else.`,
  openTerminal: (): string =>
    now() === "pt"
      ? "A Bridge ainda está aberta em outro terminal. Feche-a e tente de novo."
      : "Bridge is still open in another terminal. Close it and try again.",
  openHere: (): string =>
    now() === "pt"
      ? "A Bridge ainda está aberta neste computador, ou outro programa usa os arquivos dela. Feche-os e tente de novo."
      : "Bridge is still open on this computer, or another program is using its files. Close them and try again.",
  updating: (): string =>
    now() === "pt"
      ? "Uma atualização da Bridge ficou pela metade. Rode antes: bridge-host install"
      : "A Bridge update was left unfinished. First run: bridge-host install",
  disk: (): string =>
    now() === "pt"
      ? "O disco não deixou mexer nos dados da Bridge. Tente de novo."
      : "The disk didn't let Bridge change its data. Try again.",
  halfway: (): string =>
    now() === "pt"
      ? "Comecei a apagar os dados da Bridge e não acabei. Tente de novo, ou abra a Bridge: ela acaba sozinha."
      : "Bridge started erasing its data and didn't finish. Try again, or open Bridge: it finishes by itself.",
  movingTerminal: (): string =>
    now() === "pt"
      ? "Espere acabar, ou recomece antes: bridge-host start-over"
      : "Wait for it to finish, or start over first: bridge-host start-over",
  movingHere: (): string =>
    now() === "pt"
      ? "Espere acabar, ou resolva no cartão do agente, na aba Ponte."
      : "Wait for it to finish, or sort it out on the agent's card, in the Computers tab.",
  unreadTerminal: (): string =>
    now() === "pt"
      ? "Não consigo ler o registro de uma mudança de agente. Ponha-o de lado antes: bridge-host install --set-aside"
      : "Bridge can't read the record of an agent's move. Set it aside first: bridge-host install --set-aside",
  unreadHere: (): string =>
    now() === "pt"
      ? "Não consigo ler o registro de uma mudança de agente. Ponha-o de lado na aba Ponte e tente de novo."
      : "Bridge can't read the record of an agent's move. Set it aside in the Computers tab and try again.",
  fromWindows: ({ place }: { place: string }): string =>
    now() === "pt"
      ? `Há agentes que vieram do Windows e não voltaram. Devolva-os, ou tire os arquivos deles daqui: ${place}`
      : `Some agents came from Windows and haven't gone back. Send them back, or move their files out of here: ${place}`,
  parked: ({ place }: { place: string }): string =>
    now() === "pt"
      ? `Há agentes parados à espera de voltar. Traga-os de volta, ou tire a lista deles daqui: ${place}`
      : `Some agents are paused, waiting to come back. Bring them back, or move their list out of here: ${place}`,
  work: ({ place }: { place: string }): string =>
    now() === "pt"
      ? `Há trabalho seu guardado aqui. Mude a pasta de lugar, ou apague-a, e tente de novo: ${place}`
      : `Some of your work is kept here. Move the folder somewhere else, or delete it, and try again: ${place}`,
};

export const eraseLeaves = {
  kept: (): string =>
    now() === "pt"
      ? "Os dados da Bridge ficaram neste computador."
      : "Bridge's data is still on this computer.",
  administrator: (): string =>
    now() === "pt"
      ? "Os dados da Bridge ficaram neste computador: ela não os apaga como administrador."
      : "Bridge's data is still on this computer: Bridge doesn't erase it as administrator.",
  shortcut: (): string =>
    now() === "pt"
      ? "Os dados da Bridge ficaram neste computador, porque a pasta deles é um atalho para outro lugar:"
      : "Bridge's data is still on this computer, because its folder is a shortcut to somewhere else:",
  open: (): string =>
    now() === "pt"
      ? "Os dados da Bridge ficaram neste computador, porque a Bridge ou outro programa ainda usa os arquivos dela."
      : "Bridge's data is still on this computer, because Bridge or another program is using its files.",
  updating: (): string =>
    now() === "pt"
      ? "Os dados da Bridge ficaram neste computador, porque uma atualização ficou pela metade."
      : "Bridge's data is still on this computer, because an update was left unfinished.",
  disk: (): string =>
    now() === "pt"
      ? "Os dados da Bridge ficaram neste computador, porque o disco não deixou mexer neles."
      : "Bridge's data is still on this computer, because the disk didn't let Bridge change it.",
  workInOne: (): string =>
    now() === "pt"
      ? "Os dados da Bridge ficaram neste computador, porque há trabalho seu guardado aqui:"
      : "Bridge's data is still on this computer, because some of your work is kept here:",
  workInMany: (): string =>
    now() === "pt"
      ? "Os dados da Bridge ficaram neste computador, porque há trabalho seu guardado nestas pastas:"
      : "Bridge's data is still on this computer, because some of your work is kept in these folders:",
  halfway: (): string =>
    now() === "pt"
      ? "Comecei a apagar os dados da Bridge e não acabei."
      : "Bridge started erasing its data and didn't finish.",
  unread: (): string =>
    now() === "pt"
      ? "Não consigo ler o registro de uma mudança de agente."
      : "Bridge can't read the record of an agent's move.",
  fromWindows: (): string =>
    now() === "pt"
      ? "Há agentes que vieram do Windows e não voltaram."
      : "Some agents came from Windows and haven't gone back.",
  parked: (): string =>
    now() === "pt"
      ? "Há agentes parados à espera de voltar."
      : "Some agents are paused, waiting to come back.",
  work: (): string =>
    now() === "pt" ? "Há trabalho seu guardado aqui:" : "Some of your work is kept here:",
  later: (): string =>
    now() === "pt"
      ? "O programa sai agora. Para apagar os dados depois, instale a Bridge de novo e abra os Ajustes."
      : "The app is removed now. To erase the data later, install Bridge again and open Settings.",
  laterMovesOne: (): string =>
    now() === "pt"
      ? "O programa sai agora. Para apagar os dados depois, mude essa pasta de lugar, instale a Bridge de novo e abra os Ajustes."
      : "The app is removed now. To erase the data later, move that folder somewhere else, install Bridge again and open Settings.",
  laterMovesMany: (): string =>
    now() === "pt"
      ? "O programa sai agora. Para apagar os dados depois, mude essas pastas de lugar, instale a Bridge de novo e abra os Ajustes."
      : "The app is removed now. To erase the data later, move those folders somewhere else, install Bridge again and open Settings.",
  laterSolves: (): string =>
    now() === "pt"
      ? "O programa sai agora. Para apagar os dados depois, instale a Bridge de novo, resolva isto e abra os Ajustes."
      : "The app is removed now. To erase the data later, install Bridge again, sort this out and open Settings.",
  finishes: (): string =>
    now() === "pt"
      ? "O programa sai agora. Para acabar, instale a Bridge de novo e abra-a: ela acaba sozinha."
      : "The app is removed now. To finish, install Bridge again and open it: it finishes by itself.",
};

export const eraseTerminal = {
  goes: (): string =>
    now() === "pt"
      ? "Sai deste computador: as pontes, as chaves, a conta, os ajustes e o serviço da Bridge."
      : "What goes from this computer: links, keys, the account, settings and the Bridge service.",
  stays: (): string =>
    now() === "pt"
      ? "Fica: os agentes, as conversas, o código e este programa."
      : "What stays: agents, conversations, code and this program.",
  typeYes: (): string => (now() === "pt" ? "Para apagar, escreva sim:" : "To erase, type yes:"),
};
