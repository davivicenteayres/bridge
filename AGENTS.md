# AGENTS.md

## Nossa filosofia

- O otimismo vence tudo.
- A gente se recusa a confundir "funciona" ou "pronto" com bom.
- Ambição, criatividade, ousadia.

E a mais importante de todas: a gente conserta tudo!

## Código

- Sem comentário no código: o contexto vai no commit e no PR. Uma exceção: um comentário dentro de um `catch`, dizendo por que o erro é ignorado ou tratado daquele jeito. O CI não confere isso; a revisão confere.
- Tudo com tipo estrito, no Swift 6 com concorrência estrita. Proibido: `Any` e `[String: Any]`, `try!`, `as!`, `@unchecked Sendable`, `nonisolated(unsafe)`, `@preconcurrency` e diretivas que calam ferramenta (`// swift-format-ignore`). JSON vira `struct` `Decodable`.
- Formatação pelo `swift format lint --strict`, com o `.swift-format` da raiz.
- Testes com Swift Testing. `swift test` roda sem rede: o Windows, o `kiwi`, o Touch ID e o `ssh` entram por um `CommandRunner` falso. Os testes que falam com o Windows de verdade só rodam com `KIWIBRIDGE_LIVE=1`, na rede de casa (`docs/teste-ao-vivo.md`), nunca no CI. Teste que roda um processo de verdade usa `TestProcess.run`, nunca `waitUntilExit()` direto: ele prende o pool cooperativo e atrasa os outros testes (o `check-forbidden.sh` confere).
- Tela segue o [`DESIGN.md`](DESIGN.md) (vidro, cores, personagens, as palavras da tela). Os textos da tela são em português.
- O que entra pelo app ou pelo `ssh` é tratado como texto de fora: confere antes de pôr numa linha de shell ou num caminho. O que protege a pessoa está no [`SECURITY.md`](SECURITY.md); mudança que mexe nisso atualiza o arquivo no mesmo PR.
- O mapa do código, e como construir e testar, está em [`docs/codigo.md`](docs/codigo.md). Arquivo novo ou que muda de papel atualiza o mapa no mesmo PR.

### A Bridge em Tauri (`tauri/`)

A base nova da Bridge do Windows; o Mac fica com a Bridge em Swift (núcleo em Rust, tela em TypeScript e React). Vale tudo o que está acima que não é do Swift: sem comentário, texto de tela em português, o `DESIGN.md`, texto de fora conferido, o `SECURITY.md` e o mapa no `docs/codigo.md`. E mais:

- **Rust:** `unsafe` é proibido, com uma exceção só: o crate `tauri/win-sys` (#3136), onde ficam as chamadas ao Windows que o Rust não tem de forma segura (o pipe com DACL, o Windows Hello, o Job Object dos processos filhos). Ele tem `[lints]` próprios, sem `workspace = true`: cada bloco `unsafe` faz uma coisa só e leva um comentário `// SAFETY:` dizendo por que está certo (a única outra exceção ao "sem comentário"), e por fora ele só expõe funções seguras, com teste no CI `windows-latest`. O `check-forbidden.sh` recusa `unsafe` em qualquer outra pasta e confere que os lints dele continuam lá. Nada de `unwrap`, `expect`, `panic!`, `todo!`, `unimplemented!` ou `dbg!` fora de teste: o que pode falhar vira `Result`, `Option` ou um resultado que diz o que houve. Nada que cale ferramenta: `#[allow]`, `#[expect]`, `#[rustfmt::skip]`. Os lints moram no `Cargo.toml` do workspace e no `clippy.toml`; ninguém afrouxa um lint pra passar. Formatação pelo `cargo fmt`, sem `rustfmt.toml`. O que vai pra tela ou vem de um arquivo é `struct` ou `enum` com `serde`, nunca `serde_json::Value` solto.
- **TypeScript:** `strict` e as outras opções do `tsconfig.json`. Nada de `any`, de `!` pra tirar o `null` na marra, de `@ts-ignore`, `@ts-expect-error`, `@ts-nocheck`, `oxlint-disable` ou `eslint-disable`. O que chega do núcleo entra como `unknown` e é conferido antes de virar tipo (como o `parseComputer`). Formatação pelo `oxfmt`, lint pelo `oxlint --deny-warnings`. Canto, cor, tamanho de texto e fonte só existem no `tauri/src/design/tokens.css`; o resto do CSS usa os tokens, e o `check-forbidden.sh` recusa valor solto.
- **Testes sem rede e sem janela.** No núcleo, todo processo (`ssh`, `kiwi`, `claude`, PowerShell) entra por um `&dyn CommandRunner`, e o teste passa o `FakeRunner`. Só os testes do próprio `ProcessRunner` rodam processo de verdade, com comandos do sistema. A tela é testada no `bun test`. A lógica mora no `bridge-core`; o crate do app fica fino.
- **A régua de peso (T7191):** todo PR da `tauri/` passa pelo `docs/regua-windows.json`: no CI, o pico de memória e o tamanho (instalador e pasta instalada) vão até a base ×1,25. A CPU fica nos tetos da pesagem, porque varia demais no runner, e o +25% dela se confere no Windows de verdade (W10). Quem mudar a base muda o arquivo, com o motivo no PR.
- **Versões fixas:** o Rust pelo `rust-toolchain.toml`, crates pelo `Cargo.lock`, pacotes com versão exata no `package.json` e o `bun.lock`. O CI roda com `--locked` e `--frozen-lockfile`. Crate ou pacote novo é uma decisão: o PR diz por que precisa. O `cargo deny` do CI (`tauri/deny.toml`) recusa crate com aviso da RustSec e licença fora de MIT, Apache-2.0, BSD, ISC e Unicode. Exceção entra no `deny.toml`, por crate, com o motivo no `SECURITY.md` (licença) ou no `reason` da própria linha (aviso), e a revisão confere.
- **Permissões da janela:** o `capabilities/default.json` começa vazio e a regra de conteúdo (CSP) só deixa a tela falar com o próprio app. Permissão nova, plugin novo ou endereço novo na CSP muda o `SECURITY.md` no mesmo PR.
- **Um `.setup` só no app:** o `tauri::Builder::setup` troca o anterior, então com dois encadeados só o último roda e o estado do outro nunca é registrado. Todo `app.manage(...)` vai no mesmo `.setup`, no `main.rs`. O `check-forbidden.sh` recusa um segundo `.setup(` em `tauri/src-tauri/src`.
- **No Mac de trabalho** rode só o que é rápido e não abre janela (a lista está no `docs/codigo.md`). O build do app e o smoke ficam com o CI, e nada roda no Windows do dono sem o ok dele.

## Branches e CI

- Uma tarefa = um branch = um PR. O branch leva o nome da tarefa (por exemplo `T1195-docs`), sai de um `main` recente, e o PR vai pro `main`. PR pequeno. O CI do PR roda sozinho e o `ci-ok` é a porta: ele depende de `repo / changes`, `repo / static`, `mac / tests and app`, os jobs `tauri / …` (build, checks, smoke e weigh), `host / mac` e `prints / pairs`. Os jobs `tauri / …` só rodam quando o PR mexe em `tauri/`, nos scripts dele ou no `ci.yml` (no `main`, sempre); pulado (ele e o `prints / pairs`, que espera os prints dele), o `ci-ok` aceita, mas só se o `repo / changes` rodou e disse que o PR não mexe nele. O `mac / tests and app` também é pulado quando o PR só muda arquivos que o Mac nunca lê (T13062; a lista e o que vale no `main` estão no `docs/codigo.md`); na dúvida, roda. Antes de instalar no Mac do dono, ele roda nesse sha pelo `workflow_dispatch`. A Bridge em Tauri é só do Windows: o CI não monta ela no macOS. A regra mora no `scripts/ci-ok.sh` e no `scripts/ci-tauri-changed.sh`, e o `scripts/test-ci-rules.sh` (no `repo / static`) prova: quem mudar a regra muda o teste junto. Merge com `scripts/merge-pr.sh <N> <sha completo>`, sempre, e nunca com o `gh pr merge` na mão: ele confere que o head é o sha revisado, monta a mensagem do squash com o `Co-Authored-By:` e o `Agent:` juntos no último parágrafo (sem o `--body`, o GitHub separa os dois e o `Agent:` deixa de ser trailer) e roda o `gh pr merge --squash --auto --match-head-commit`. Entra quando o `ci-ok` fica verde. O `--dry-run` mostra a mensagem sem fazer o merge. O `main` só aceita squash. Se o `main` andou e o PR tem conflito, faça merge do `main` no branch e resolva lá; nunca rebase nem force-push.
  - **Quem aprova um PR que mexe na tela do Tauri** confere o print do `tauri / smoke` daquele sha (o sha está no nome do print).
  - **Se o smoke caiu sem runner**, o dono do PR roda `gh run rerun --failed`, e a revisão espera o print.
- Pessoas trabalham do mesmo jeito: um branch = um PR. Ninguém faz merge local no `main`.
- Commits pequenos. Antes de cada push, rode as checagens da área que você mexeu (`swift format lint --strict --recursive Sources Tests`, `swift build`, `swift test`; na `tauri/`, as do `docs/codigo.md`) e depois um `git push` simples.
- Proibido: force-push, `--no-verify`, `[skip ci]` e merge com o `ci-ok` vermelho. (Os comandos git que a Ponte roda no repo de um agente durante a travessia não contam: rodam lá, não neste repo.)
- Processo longo (build do app, testes, esperar o CI) roda destacado, em segundo plano, pra uma interrupção não matá-lo: pelo modo de fundo da ferramenta do agente ou com `nohup <comando> > arquivo.log 2>&1 &`. Siga o log em vez de travar o turno esperando.
- Toda mudança vem com a checagem dela, como um passo no job da área em `.github/workflows/ci.yml`. Teste novo entra no `mac / tests and app`. As máquinas de Mac quase não têm vaga: no `xcode-27` só fica o `mac / tests and app` (os testes, o app e tudo o que precisa de Swift). Só mais um job pede Mac: o `host / mac`, que corre os testes de Rust do `bridge-host` e do `bridge-core` na `macos-26` comum, quando o PR mexe no tauri ou em `Tests/shared` (T17159). Nunca uma `-large` nem uma `-xlarge`, que são pagas. Script de shell e o `prints / pairs` rodam num Linux. Um job novo só quando a checagem precisa de outro runner ou ficaria muito mais lenta que o resto do job; aí ele se chama `<área> / <checagem>`, tem `timeout-minutes` e entra no `needs` do `ci-ok`. As Actions são fixadas por SHA. A única checagem obrigatória é o `ci-ok`. Fora do `ci.yml` só existe o `advisories.yml`, que roda o `cargo deny` toda semana no `main`: se ele ficar vermelho, saiu um aviso novo sobre uma crate, e quem vir conserta ou avisa no canal.
- O CI nunca fala com o Windows: nada de `ssh`, nada de `KIWIBRIDGE_LIVE`, nenhum segredo.

### Repo público

- Nada de dado pessoal ou do trabalho no repo, em código, testes, docs, imagens, mensagens de commit ou PR: nome de pessoa, e-mail, IP, usuário do Windows, caminho de credencial, nome de empresa ou de projeto de trabalho. Nos testes e exemplos, use nomes genéricos (`/home/dev`, `/Users/dev`, `side-project`, `work/web-server`).
- Não existe lista dessas palavras em lugar nenhum (nem no repo, nem no GitHub, nem nas máquinas): quem escreve confere, e a revisão de cada PR confere de novo, inclusive mensagens, autor e o que aparece nas imagens.
- A máquina se chama "Windows", nunca "PC".

### O que pede o ok do dono

- `kb-mode` muda o estado do Windows (`code` = religar, `game` = liberar): só rode com o ok do dono.
- `scripts/install-build-gate.sh` precisa da senha de admin do dono (cria o usuário `kiwibuild`, a regra do `sudo` e arquivos em `/usr/local`). Não rode sem o ok dele. `--uninstall` desfaz.
- Antes de mexer em qualquer coisa fora deste repo (`~/.zshrc`, o `pc-agents` no WSL, o Windows), explique no canal o que vai mudar. A função `win` do `~/.zshrc` e o `pc-agents` continuam sendo o plano B: o app chama as mesmas peças, não as substitui.
- Nenhuma credencial passa pelo app.

## Autoria

- Só agentes fazem commit; não há commit de pessoa. Todo agente age em nome de uma pessoa e assina como `{modelo} on behalf of {pessoa}`, com o handle do GitHub da pessoa (o nome dela não entra no repo público):
  - commits: o trailer `Agent: {modelo} on behalf of {handle}` é obrigatório em todo commit (o CI recusa commit sem ele), por exemplo `Agent: claude-opus-5-5 on behalf of davivicenteayres`;
  - PRs: a primeira linha da descrição do PR, e de todo comentário, revisão, comentário de linha e resposta.
