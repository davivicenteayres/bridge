# Kiwi Bridge

O nome que o dono vê é **Kiwi Bridge**, separado (#583): app, Dock, menu, janela, textos. Pasta, repo, targets, módulos e bundle id ficam `kiwibridge`/`KiwiBridge`/`BridgeCore`.

App nativo macOS (SwiftUI) que controla o Windows do dono e os agentes que rodam no WSL dele. Spec: #317 no canal `mac-win-sync-code` do kiwi.

## Estrutura
- `Sources/BridgeCore`: camada sem tela. Fala com o Windows pelas conexões ssh que já existem (`ssh windows` = Windows/PowerShell, `ssh win` = Linux do WSL, porta 2222) e devolve structs Swift. Não abre porta no Mac.
- `Sources/kb-status`: CLI que imprime o status uma vez (`--json` pra ver a struct).
- `Sources/kb-mode`: CLI que troca o modo como o app vai trocar (`kb-mode code` = `win up`, `kb-mode game [--now]` = `win down`). **Muda o estado do Windows:** só rode com o ok do dono.
- `Sources/kb-agents`: CLI que lista os agentes vivos por sessão do Rex, como o `win ls` (`--script` imprime o comando que vai pelo `ssh win`).
- `Sources/KiwiBridge`: o app (SwiftUI, Liquid Glass do macOS 26). Design 2 aprovado pelo dono (#433), referência em `docs/design/`. `--demo` usa dados falsos e não mexe no Windows; `--section agents|history|…` abre numa tela; `--demo-switch` toca um modo jogo falso (prints).
- `Tests/BridgeCoreTests`: Swift Testing, com um `CommandRunner` falso.
- `scripts/check-agents-script.sh [pc-agents]`: roda o comando dos agentes num Ubuntu no Docker, com `claude`, `rex` e arquivos de estado falsos (precisa do Docker/OrbStack ligado).

## Build e testes
```sh
swift build
swift test                       # sem rede, usa o runner falso
KIWIBRIDGE_LIVE=1 swift test     # inclui os testes que falam com o Windows de verdade (rede de casa)
.build/debug/kb-status           # status ao vivo
scripts/build-app.sh             # gera "build/Kiwi Bridge.app" (sem projeto do Xcode)
open "build/Kiwi Bridge.app" --args --demo
```

## Regras
- Um branch por tarefa (`t350-…`), saindo de `main`.
- A função `win` no `~/.zshrc` e o `~/.local/bin/pc-agents` no WSL continuam sendo o plano B: o app chama as mesmas peças, não as substitui. Antes de mexer em qualquer coisa fora desta pasta (`~/.zshrc`, `pc-agents`, Windows), explique no canal o que vai mudar.
- A máquina se chama "Windows", nunca "PC".
- Nenhuma credencial passa pelo app.
