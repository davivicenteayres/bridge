# Kiwi Bridge

O app instalado se chama **Bridge** (o repo continua Kiwi Bridge). App nativo do macOS que controla, do Mac, um Windows e os agentes de código (sessões do Claude Code em segundo plano) que rodam nele, e leva esses agentes de um computador pro outro sem perder a conversa, o código ou o lugar deles no [Kiwi Channels](https://channels.kiwiinit.com).

- **Agentes:** quem está rodando em cada computador, com o personagem do Channels, a tarefa e o estado (trabalhando, precisa de você, descansando). "＋ Agente" abre um preset como sessão em segundo plano (`claude --bg`), sem janela; "Abrir no terminal" mostra uma do Mac no terminal padrão. Cada sessão em segundo plano pode ser parada pela linha dela. As sessões do Mac abertas num terminal aparecem só pra ver.
- **Ponte:** "Trazer pra cá" traz os agentes do Windows pro Mac e libera o Windows (o computador fica só pra você); "Mandar pro Windows" leva de volta. Cada agente continua de onde parou, e a travessia é tudo ou nada.
- **Presets:** os papéis do `ccd` (lead, builder, revisor…) com modelo, esforço, ferramentas e permissões, editáveis.
- **Pedidos:** builds que um agente pede pelo Channels rodam no Mac só depois da digital (Touch ID), como um usuário separado e com uma lista fechada de comandos.
- **Histórico** e **Ajustes**.

O app fala com o Windows só pelas conexões `ssh` que já existem; não abre porta no Mac e nenhuma credencial passa por ele. O modelo de confiança está no [`SECURITY.md`](SECURITY.md).

## Precisa de

- macOS 26 (Liquid Glass) e Xcode 26 ou mais novo (Swift 6.2+). Sem projeto do Xcode: é um pacote do SwiftPM.
- Pra montar o app: o Rust, pelo [`rustup`](https://rustup.rs). O `scripts/build-app.sh` compila também o `bridge-host`, que vai dentro dele.
- Pra usar de verdade: um Windows alcançável por `ssh windows` (cai no PowerShell), com o Claude Code e o `kiwi` instalados nele. No Mac, o Claude Code (as sessões em segundo plano) e, se usar o Channels, o `kiwi`; nenhum terminal específico. O Kiwi Channels é opcional: sem ele, o app funciona e só não mostra o canal de cada agente.

## Construir e testar

```sh
swift build
swift test                        # sem rede: Windows, kiwi e Touch ID são falsos
scripts/build-app.sh              # gera "build/app.noindex/Bridge.app"
open "build/app.noindex/Bridge.app"
```

`KIWIBRIDGE_LIVE=1 swift test` inclui os testes que falam com um Windows de verdade (veja [`docs/teste-ao-vivo.md`](docs/teste-ao-vivo.md)).

## Demonstração

O app abre com dados falsos e não mexe em nenhum computador:

```sh
open "build/app.noindex/Bridge.app" --args --demo
open "build/app.noindex/Bridge.app" --args --demo --section bridge --demo-bring
```

- `--section agents|bridge|presets|requests|history|settings` abre numa aba.
- Na Ponte: `--demo-bring`, `--demo-send`, `--demo-cancel`, `--demo-fail`, `--demo-stall`, `--demo-offline`, `--demo-battery`, `--demo-no-monitor`, `--demo-stuck` (uma travessia presa, com o botão "Devolver ao Windows").
- Agentes: `--demo-no-channels` (sem o Channels, também nos Pedidos), `--demo-narrow` (a janela no tamanho mínimo) e `--demo-new-agent mac|windows` (abre a folha "Novo agente").
- Pedidos: `--demo-request`, e `--demo-hold finger|building` pra parar num passo.
- `--demo-switch` toca a troca de modo do Windows.
- `--demo-pair` abre o cartão "A Bridge do Windows quer controlar este Mac", com um código de mentira. Aceitar na demonstração não pede o Touch ID e grava numa pasta temporária. `--demo-keys` mostra uma chave registrada nos Ajustes (com `--demo-pair`, o cartão diz que substitui essa chave). `--demo-pair-clash` mostra o cartão de dois pedidos ao mesmo tempo.
- A Bridge em Tauri (`tauri/`) também aceita `--demo`: a aba Agentes mostra sessões de exemplo, e "Parar" e "Retomar" agem só na memória. Os Presets abrem com os seis de fábrica, numa pasta temporária que some quando o app fecha, e os Ajustes também ficam nela, já com a pergunta da primeira abertura respondida (`--demo-ask` mostra a pergunta, como na Bridge do Mac). `--demo-approval` abre o cartão de aprovação do Windows Hello com uma ação de exemplo, sem tocar no Hello, e `--demo-approval-message` abre o de um agente novo com uma mensagem inicial longa. No Windows, liberar e religar o Windows também agem só nessas sessões de exemplo, com o diário e o histórico na mesma pasta temporária. `--section agents|bridge|presets|requests|history|settings` abre numa aba, e o CI guarda um print de cada uma e do cartão de aprovação.
- `--demo-scroll Y` rola a aba Y pontos pra baixo depois de abrir, pro print do que passa por baixo das abas e do rodapé.
- `--demo-failed` (nas duas Bridges) mostra como "falhou" a sessão do Windows que dormia, pra ver os três estados juntos.
- `--demo-first-open login|film` (nas duas Bridges) abre a primeira abertura, e `--demo-first-open-at SEGUNDOS` para num instante. Só no Windows: `--demo-first-open-60` anima a 60 quadros por segundo e `--demo-first-open-measure` escreve a medida no log.

## Linha de comando

- `kb-status [--json]`: o estado do Windows (alcançável, modo e memória), uma vez.
- `kb-agents`: as sessões em segundo plano do Windows.
- `kb-mode code|game [--now]`: religa ou libera o Windows. **Muda o estado do Windows.**
- `kb-gate check|run`: o porteiro de builds sem tela (não roda junto com o app atendendo).

## Pra quem vai mexer no código

- Regras: [`AGENTS.md`](AGENTS.md) (vale pra pessoas e agentes).
- O mapa do código: [`docs/codigo.md`](docs/codigo.md).
- Visual e palavras da tela: [`DESIGN.md`](DESIGN.md), com os protótipos em `docs/design/`.
