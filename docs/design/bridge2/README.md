# Kiwi Bridge 2: referência de design

O desenho aprovado pelo dono pro spec #689 (aprovação no #783 do canal `mac-win-sync-code`), no visual do macOS e visto do Mac, que é o app da fase 1. Serve pra copiar medida, cor e texto. Não é código do app.

Abra qualquer `.html` no navegador (1440×900). Cada tela tem uma imagem `.webp` com o mesmo nome.

## Telas

| Arquivo | O que mostra |
|---|---|
| `agentes.html` | A aba em que o app abre. Um grupo por computador, cada um com **＋ Agente**. |
| `novo-agente.html` | A folha do **＋ Agente**: onde, projeto, preset, quantos, nomes e o canal do Channels. |
| `presets.html` | Os 6 presets do `ccd` e o editor: modelo, esforço, janela de contexto, ferramentas, permissões, instruções extras. |
| `ponte.html` | Os agentes estão no Windows. Botão **Trazer 3 pra cá**. |
| `ponte-atravessando.html` | A travessia: quem já chegou, quem está na ponte, e o que o **Cancelar** faz. |
| `ponte-no-mac.html` | Os agentes estão no Mac. Botão **Mandar 3 pro Windows**. |
| `ponte-nao-cabe.html` | ~~Não cabe todo mundo: quantos cabem, quem vem, e quem fica estacionado.~~ Retirado pelo dono (#2855): a Ponte não limita mais quantos vêm. |
| `ponte-sem-resposta.html` | O Windows não responde: o app diz isso e oferece **Tentar de novo**. |

As abas `Pedidos`, `Histórico` e `Ajustes` não foram redesenhadas: seguem o app de hoje, só mudando da barra lateral pras abas no topo.

## Regras do desenho

- **Abas no topo**, em cápsula, sem barra lateral: `Agentes` · `Ponte` · `Presets` · `Pedidos` · `Histórico` · `Ajustes`. O app abre em `Agentes`.
- **Tudo é dito do ponto de vista de onde a pessoa está.** No Mac: "Trazer pra cá" (Windows → Mac) e "Mandar pro Windows" (Mac → Windows). O computador onde ela está leva o selo "você está aqui".
- **O botão diz quantos agentes vão**, e a linha de baixo diz quem fica e por quê.
- **Nada de termo de máquina na tela:** sem WSL, "modo código" ou ssh.
- **A máquina se chama "Windows", nunca "PC".**
- ~~**Capacidade é estimativa:** "cabem ~3".~~ Retirado pelo dono (#2855): sem limite de quantos vêm; a memória livre do Mac aparece só como informação.
- **Sem logo da Apple nem da Microsoft.** Cada computador aparece com o desenho do tipo dele (notebook, de mesa, torre, servidor, nuvem). No app, os desenhos vêm dos SF Symbols (`laptopcomputer`, `desktopcomputer`, `pc`, `server.rack`, `cloud`); os deste protótipo são só pra marcar o lugar.
- **Preset que age sem pedir confirmação leva o selo ⚡**, visível antes de ligar o agente. Em preset novo, essa chave nasce desligada.
- **Fora da fase 1:** "＋ Computador", o Automático e mais de dois computadores. O Automático aparece desligado só pra marcar o lugar.

## Personagens

São os do Channels (`ui/src/kit/characters.ts` no repo `kiwi-channels`), lidos de lá: os mesmos desenhos, com os olhos recortados no corpo. `personagens.json` traz, por papel, o caminho SVG do corpo (caixa 100×100), a posição dos olhos e a cor.

| Preset | Personagem | Cor |
|---|---|---|
| Lead | gato | `#ffd43b` |
| Builder | fantasma | `#ff9f43` |
| Reviewer | escudo | `#b48cff` |
| Bug hunter | aranha | `#ff6b6b` |
| Explorer | lupa | `#5b9bff` |
| Releaser | foguete | `#38d9a9` |
| Preset novo | balão de conversa | escolhida pela pessoa |

O fundo da ficha é a cor do personagem a 12% de opacidade. As cores são as do tema escuro do Channels (`ui/src/styles/tokens.css`).

O estado aparece no personagem, como no Channels (`ui/src/kit/role-face.tsx`):

| Estado | No personagem | Na lista |
|---|---|---|
| trabalhando | olhos abertos (elipse 4,3 × 5,3) | selo verde "trabalhando" |
| precisa de você | olhos abertos e um **!** âmbar ao lado | selo âmbar "precisa de você" |
| descansando | olhos fechados (um traço curvo) | selo cinza "descansando" |
| vaga (chegando ou saindo) | contorno tracejado, personagem apagado | "atravessando…" |

O logo da ferramenta (Claude, Codex) no canto do personagem, que o Channels mostra, fica pra quando houver mais de uma ferramenta.

## Medidas e cores

| O quê | Valor |
|---|---|
| Janela | 1140 × 790, canto 24, vidro escuro (`rgba(30,32,44,.52)` com desfoque) |
| Cartão de computador | 400 × 312, canto 18 |
| Ficha do agente na Ponte | 58 × 58, canto 16 |
| Avatar na lista | 28 × 28, canto 7 |
| Cartão de preset | canto 14, ícone 34 × 34 com canto 9 |
| Botão | cápsula; o principal tem 50 de altura |
| Título da tela | 27, peso 700 |
| Texto de apoio | 14; listas em 13; legendas em 11,5 |
| Destaque (ação, "você está aqui") | `#6ee787` |
| Aviso | `#ffb340` · erro `#ff7b72` |
| Texto | `#f3f3f3` · secundário `rgba(255,255,255,.58)` |
| Mac | `#d5d8df` · Windows `#4cc2ff` |
| Selo do Channels | `#c4b5fd` |

O protótipo está só no tema escuro. No claro, o app segue o sistema, como hoje.

`bridge2.css` tem todos os estilos das telas. O ícone do app vem de `Resources/AppIcon-flat.png`.
