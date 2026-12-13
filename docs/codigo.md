# O código da Kiwi Bridge

O mapa do repo: o que cada pasta e cada arquivo principal faz, e como construir e testar. As regras de como trabalhar aqui estão no [`AGENTS.md`](../AGENTS.md); o que é o app, no [`README.md`](../README.md).

O nome que a pessoa vê é **Kiwi Bridge** (app, Dock, menu, janela, textos). Pasta, repo, targets, módulos e bundle id ficam `kiwibridge`/`KiwiBridge`/`BridgeCore`.

## Pastas e arquivos
- `Sources/BridgeCore`: camada sem tela. Fala com o Windows pelas conexões ssh que já existem (`ssh windows` = Windows/PowerShell, `ssh win` = Linux do WSL, porta 2222) e devolve structs Swift. Não abre porta no Mac.
  - `Presets.swift`: os presets (os 6 do `ccd` com os mesmos valores, editar/duplicar/criar em `~/Library/Application Support/KiwiBridge/presets.json`) e o comando completo do `claude` que eles montam. Preset novo ou duplicado nasce sem "agir sem confirmação".
  - `LocalAgents.swift`: os agentes que rodam neste Mac (o lado local do `agents()` do Windows): processos `claude` em abas do Rex, com pasta, tempo e nomes da sessão e da aba. Só lê.
  - `MacParker.swift` (T1062): o "Desligar tudo" do Mac. Lê o `~/.claude/sessions/<pid>.json` de cada agente (sessão e `busy`/`idle`). Quem está `busy` recebe um aviso de uma linha pelo Rex, e a Bridge espera ficar `idle` (até 3 min). Grava o `parked.json` (600) antes do `kill -TERM` e fecha o bloco. Sem sessão conhecida, o agente não é desligado; se não sair, ele sai do retrato. "Retomar" reabre na mesma sessão e aba, com o preset e `--resume`, e pula quem já está rodando. Na Ponte, o cartão "Fim do dia" faz isso e põe o Windows em modo jogo (o caminho do `win down`).
  - `StayHere.swift` (T962): as pastas do Mac marcadas "nunca sai daqui" (Ajustes, `stay-here.json` em Application Support). `refusal(handle:macFolder:)` diz por que a Ponte não move um agente; vale pra pasta marcada e pra tudo dentro dela, sem diferenciar maiúscula e com symlink resolvido. Arquivo ilegível é erro, e aí a Ponte não move ninguém.
  - `AgentRole.swift` e `Characters.swift`: o papel de um agente pelas palavras do `ccd` ou pelo nome da aba (`b1`, `rev`, `lead`) e o personagem do Channels de cada papel. `SVGPath.swift` lê o desenho. Os desenhos vêm de `docs/design/bridge2/personagens.json`.
  - `ChannelsSeats.swift`: quem é cada agente no Kiwi Channels e o que está fazendo (canal, @nome, tarefa, estado, se espera uma pessoa). Lê o `kiwi seat list --json` no Mac e, pelo `ssh win`, no WSL, e casa com os agentes pelo pid (no Windows, também pela sessão do Claude). Só lê. Sem `kiwi`, com `kiwi` antigo ou formato desconhecido devolve nada, sem erro: a Bridge funciona sem o Channels. `KIWIBRIDGE_KIWI=/caminho/do/kiwi swift test` confere com um `kiwi` de verdade.
- `Sources/kb-status`: CLI que imprime o status uma vez (`--json` pra ver a struct).
- `Sources/kb-mode`: CLI que troca o modo como o app vai trocar (`kb-mode code` = `win up`, `kb-mode game [--now]` = `win down`). **Muda o estado do Windows:** só rode com o ok do dono.
- `Sources/kb-agents`: CLI que lista os agentes vivos por sessão do Rex, como o `win ls` (`--script` imprime o comando que vai pelo `ssh win`).
- `Sources/KiwiBridge`: o app (SwiftUI, Liquid Glass do macOS 26). Design 2 aprovado pelo dono (#433), referência em `docs/design/`. O desenho da Kiwi Bridge 2 (spec #689, aprovado no #783) está em `docs/design/bridge2/`: abas no topo, personagens do Channels, Ponte. Já no app (T823): as abas `Agentes · Ponte · Presets · Pedidos · Histórico · Ajustes` (abre em Agentes) e a aba Agentes por computador (Mac e Windows) com os personagens. O "+ Agente" do Mac (T964, `MacLauncher`) abre o preset numa aba nova do Rex, na sessão com o nome da pasta do projeto (sem Rex, no Terminal), e guarda em `launched.json` de qual preset veio cada aba. A aba Ponte (T1037) segue `docs/design/bridge2/ponte*.html`: os dois computadores como lugares e um botão, "Trazer N pra cá", que atravessa quem o plano diz (`CrossingPlan` em `BridgeCore`: quem vem, quem fica e por quê), um de cada vez, e **só libera o Windows se todos chegarem** (pela troca de modo que já existia, que estaciona quem ficou). **A travessia nasce desligada:** só roda com Ajustes → "Ponte ao vivo (em teste)" ligado (`LiveCrossingSwitch` em `BridgeCore`, com teste do padrão desligado); desligado, "Trazer pra cá" e "Mandar pro Windows" ficam travados dizendo por quê, e o serviço recusa mesmo se alguém chamar. "Só liberar o Windows" e "Desligar tudo" não dependem disso. **Mesmo ligado, os botões mudam o estado dos dois computadores: só clique ao vivo com o ok do dono.** Falha ou "Cancelar": quem está na ponte volta, quem chegou fica, o Windows não é liberado. "Mandar N pro Windows" religa o Windows se ele estava livre e devolve, um de cada vez, quem veio de lá (`CrossingEngine.sendBack`, T1041). No `--demo` o motor é falso: `--demo-bring` clica o botão, `--demo-send` manda todos de volta depois, `--demo-locked` mostra os botões travados, `--demo-stall` para o terceiro agente na ponte, `--demo-cancel` cancela ali, `--demo-fail` faz o segundo falhar, `--demo-fits N` muda quantos cabem, `--demo-battery` tira o Mac da tomada, `--demo-no-monitor` deixa o Mac sem monitor externo (com agentes que vieram, a Ponte avisa que fechar a tampa faz ele dormir), `--demo-offline` deixa o Windows sem resposta. Com o Kiwi Channels (T903), a aba Agentes mostra a tarefa e o estado de cada agente (trabalhando, precisa de você, descansando), o `!` abre o app do Channels e o rodapé leva o selo "Channels conectado"; sem ele, fica como antes (`--demo-no-channels` mostra assim). `--demo` usa dados falsos e não mexe no Windows; `--section agents|bridge|presets|requests|history|settings` abre numa aba; `--demo-switch` toca um modo jogo falso (prints); `--demo-add-agent` abre o "+ Agente" (prints).
  - **Pedidos (T598):** o app é o próprio porteiro quando existe o `gate.json` (as mesmas peças do `kb-gate run`). Só um dos dois atende por vez: trava em `~/Library/Application Support/KiwiBridge/gate.lock` (`GateLock`); "Atender pedidos" desliga no app. A tela mostra o pedido de agora num cartão grande (como o rascunho 5) e os últimos 30 (`requests.json`, `GateActivity`). `--demo --section requests --demo-request` toca um pedido falso (digital → build → passou); `--demo-hold finger|building` para ali, pra print. Sem Touch ID e sem kiwi no demo.
- `Sources/BridgeCore/CrossingAgentBuilder.swift` (T1068): de um agente do Windows pro `CrossingAgent` da Ponte (`LiveCrossingResolver`). Do kiwi do Windows saem só o código e a sala do canal e o assento do agente (o `jq` escolhe no WSL; nenhuma chave passa pelo app). A pasta do mesmo repo no Mac vem de `project-folders.json` (Ajustes → "Pastas no Mac").
- `Tests/BridgeCoreTests`: Swift Testing, com um `CommandRunner` falso.
  - `TestProcess.swift` (T1404): o teste que roda um processo de verdade (git, bash, osascript) usa `try await TestProcess.run(...)`, que espera numa thread do Dispatch, como o `ProcessRunner`. Nunca `Process.waitUntilExit()` direto no teste: ele prende uma thread do pool cooperativo, e no runner do CI, com poucas, os outros testes ficam parados esperando. `ScratchRepo` (o repo git de mentira dos testes dos scripts) vai pelo mesmo caminho. No máximo um processo por núcleo roda de cada vez (`ProcessSlots`, a espera fica suspensa, sem prender thread); o teste que entrega processos ao motor usa `LimitedRunner` no lugar do `ProcessRunner`, com o mesmo limite. Os testes do próprio `ProcessRunner` (tempo, cancelamento) não passam pelo limite.
- **Pedidos de build com Touch ID (T356, spec #317 item 5):**
  - `Sources/BuildGateCore`: o que roda como o usuário `kiwibuild` (validação do pedido, lista de comandos com dono root, checkout limpo do commit exato, `posix_spawn` em grupo próprio). Fica pequeno de propósito: sem Touch ID, sem kiwi.
  - `Sources/BuildGate`: o lado do app (dono): lê os canais pelo `kiwi`, confere assinatura (`trust`/`sigOk`) e a lista de agentes por canal+chave, baixa o commit do WSL pelo `ssh win` pra `/Users/Shared/kiwibridge/mirrors`, pede a digital (`--biometrics-only`) e roda pelo `sudo`.
  - `Sources/kb-run-build`: o runner, instalado com dono root em `/usr/local/libexec/kiwibridge/`. Sem argumentos; o pedido vem em JSON pela entrada padrão.
  - `Sources/kb-gate`: o porteiro sem tela (`kb-gate check`, `kb-gate run`), com as mesmas peças do app. Não roda junto com o app atendendo (trava `gate.lock`).
  - `scripts/install-build-gate.sh`: **precisa do admin do dono** (usuário/grupo `kiwibuild`, regra do `sudo`, `/usr/local/...`). Não rode sem o ok dele. `--uninstall` desfaz.
  - `scripts/commands.example.json`: exemplo da lista de comandos (a de verdade fica em `/usr/local/etc/kiwibridge/commands.json`, dono root).
  - `Tests/BuildGateTests`: git e processos de verdade onde dá; kiwi, Touch ID e Windows falsos.
- `scripts/check-agents-script.sh [pc-agents]`: roda o comando dos agentes num Ubuntu no Docker, com `claude`, `rex` e arquivos de estado falsos (precisa do Docker/OrbStack ligado).
- `scripts/check-forbidden.sh` (T1196): o passo `forbidden` do `repo / static`. Recusa em `Sources` e `Tests` o que o `AGENTS.md` proíbe (`Any`, `try!`, `as!`, `@unchecked Sendable`, `nonisolated(unsafe)`, `@preconcurrency`, `swift-format-ignore`) e diz arquivo e linha.
- `scripts/check-agent-trailer.sh BASE [HEAD]` (T1194): confere o trailer `Agent:` em cada commit de `BASE..HEAD` (merges também), pelo `git interpret-trailers --parse`, e diz qual commit falhou. Aceita qualquer pessoa no formato; `--person NOME` (ou `AGENT_TRAILER_PERSON`) exige uma. O CI roda só no intervalo do PR: a história de antes não tem o trailer. `-h` mostra o uso.
- `scripts/changelog.sh [--write]` (T1197): o `CHANGELOG.md` a partir dos PRs que entraram no `main` (`gh pr list`), com título e link, agrupados pelo dia do merge, o mais novo em cima. Só conta o PR cujo commit está no `HEAD`. Sem PR, fica só o cabeçalho. Se o `gh` falha, não mexe no arquivo. `--write` grava; sem ele, imprime.

## Build e testes
```sh
swift build
swift test                       # sem rede, usa o runner falso
KIWIBRIDGE_LIVE=1 swift test     # inclui os testes que falam com o Windows de verdade (rede de casa)
.build/debug/kb-status           # status ao vivo
scripts/build-app.sh             # gera "build/Kiwi Bridge.app" (sem projeto do Xcode)
open "build/Kiwi Bridge.app" --args --demo
```

## O que o CI roda

`.github/workflows/ci.yml` (T1192). Cada linha dá pra rodar igual aqui antes de mandar:
```sh
swift format lint --strict -r Sources Tests   # repo / static: formatação (.swift-format); `swift format -i -r Sources Tests` conserta
scripts/check-action-pins.sh                  # repo / static: toda Action fixada num commit de 40 letras, com `# vN` ao lado
scripts/check-agent-trailer.sh BASE HEAD      # repo / static, só em PR: a linha `Agent:` em cada commit (T1194)
swift build && swift test                     # test / unit
scripts/smoke-app.sh                          # build / app: monta o app, abre no --demo, 10 s de pé, fecha pelo pid
```
- Runner `xcode-27` com o **Xcode 27.2 fixo** (`DEVELOPER_DIR` no topo do `ci.yml`): o mesmo Swift e o mesmo `swift format` dos Macs. Subir de Xcode é mudar essa linha, num PR. `scripts/ci-toolchain.sh` imprime as versões e falha se esse Xcode não existir na máquina.
- O `ci-ok` só passa com `repo / static`, `test / unit` e `build / app` em `success`.
- `git config blame.ignoreRevsFile .git-blame-ignore-revs` faz o `git blame` pular o commit que só formatou.
