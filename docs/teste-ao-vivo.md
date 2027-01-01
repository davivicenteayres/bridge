# Teste ao vivo com um Windows de verdade

O que só se prova com os dois computadores. Cada passo diz o que roda e o que conferir. O caminho
principal é a `kb-prova` com `--real` (no fim): ela faz sozinha a mudança nos dois sentidos, o
"Liberar", o "Parar" e o "Retomar". Os roteiros à mão das specs #689 e #1511 saíram (T17238).

## Regras do dia

- **O ok do dono vem antes**, passo a passo, nos pontos marcados com 🔑. Um ok vale só pro passo
  dele.
- **Agente de teste, projeto de teste.** Nenhum agente de verdade atravessa.
- **Saídas de comando ficam fora do repo** (o repo é público): `/tmp/kb-teste/` no Mac.
- **O log da Bridge fica aberto o teste inteiro** (T3058), em segundo plano, e o relatório leva os
  trechos de cada passo:

  ```sh
  mkdir -p /tmp/kb-teste
  /usr/bin/log stream --level debug --style compact \
    --predicate 'subsystem == "com.kiwiinit.kiwibridge"' > /tmp/kb-teste/bridge-stream.log 2>&1 &
  ```

  Cada comando que a Bridge roda aparece com o que rodou de verdade (`claude stop` no Windows), o tempo e o código de saída. Cada passo da travessia aparece com o começo, o fim e o
  erro, e o fechamento da Bridge com o motivo. O mesmo vai pro arquivo
  `~/Library/Logs/Bridge/bridge.log`, que fica pra ler depois de um fechamento inesperado. A checagem
  de cada 10 s só entra no arquivo quando dá erro; quando dá certo, aparece só no `log stream`. No `zsh`, o
  `log` sozinho é um comando do próprio shell: use `/usr/bin/log`. O `kb-status`, o `kb-agents` e o
  `kb-mode` escrevem no mesmo log (`KIWIBRIDGE_NO_LOG=1` desliga). A primeira
  linha depois de reabrir diz se a anterior fechou direito. Uma categoria só: `--predicate
  'subsystem == "com.kiwiinit.kiwibridge" AND category == "ponte"'` (as outras são `sessoes`,
  `windows`, `assentos`, `app` e `elo`). O `--demo` não escreve log.
- Antes de mexer em qualquer coisa fora do repo (`~/.zshrc`, Windows), diz-se o que vai mudar.
- Se algo sair do roteiro, **para e avisa** antes de tentar consertar ao vivo.

## Os testes ao vivo do código

Cada um apaga o que criou e confere no fim que a pasta dele sumiu. As suítes rodam em paralelo, então
nenhuma confere a `.kiwibridge` inteira: quem vê pasta de outra ainda em uso falharia sem motivo (T2574).
A conferência da pasta inteira é a do "Depois" abaixo, com tudo terminado. Rodar com o Windows em modo código. **O `swift test`
compila a suíte inteira no Mac:** leva alguns minutos e esquenta a máquina.

```sh
KIWIBRIDGE_LIVE=1 swift test --filter LiveTests
```

| Suite | O que prova |
|---|---|
| `LiveTests` | O status real do Windows em menos de 5 s |
| `WindowsCommandsLiveTests` | O git nativo, o bundle só do que falta e o `fetch` do bundle |
| `WindowsFilesLiveTests` | O `scp` com hash nos dois sentidos, sem cair em cima de outro |
| `BackgroundSessionsLiveTests` | `--bg`, lista, `stop` e `--resume` no Mac e no Windows |
| `AutoAcceptLiveTests` | Um repo novo, com permissões próprias, é recusado sem o sim e abre com ele, no Mac e no Windows (T2642). O aviso do ⚡ fica de fora |

Depois: `ssh windows 'Test-Path "$env:USERPROFILE\.kiwibridge"'` dá `False`, e
`ssh windows 'Get-ChildItem $env:TEMP -Filter kb-* -Directory'` não tem nada.

# Bridge do Windows (Tauri, spec #2818)

Roteiro do T5132 pras caixas do spec #2818 que só fecham com o Windows de verdade. **Ainda não rodou:**
o Windows está fechado pra testes até o dono liberar. Ele usa as regras do dia e o 🔑 do
começo deste arquivo, os agentes de teste `b1`, `b2` e `b3`, as
pastas `%TEMP%\kb-w-<n>` no Windows e `/private/tmp/kb-w-<n>` no Mac, e as saídas em `/tmp/kb-teste/`
no Mac. Sessão de teste nunca é agente de verdade.

**Quem faz o quê:** o agente que roda o roteiro fica no Mac e confere pelo `ssh windows` e pelo log. O
que é clique na tela do Windows (instalar, a bandeja, o Windows Hello, os botões da Bridge de lá) é o
dono quem faz, sentado no Windows, e o agente diz antes qual clique e o que esperar.

**Todo passo que roda no Windows, com ou sem 🔑, é avisado antes**, como pede a regra do dia: o que vai rodar, onde e o que se espera ver. O 🔑 é o ok do
dono em cima do aviso, nunca no lugar dele.

**O log da Bridge do Windows fica aberto o teste inteiro**, no Mac, em segundo plano. Cada passo
abaixo diz a linha que tem que aparecer. A seção "O log da Bridge em Tauri" diz o que cada linha quer
dizer.

```sh
ssh windows 'powershell -NoProfile -Command "[Console]::OutputEncoding = [Text.Encoding]::UTF8; Get-Content -Wait -Tail 50 -Encoding UTF8 $env:LOCALAPPDATA\Bridge\Logs\bridge.log"' > /tmp/kb-teste/bridge-windows.log 2>&1 &
```

Sem o `OutputEncoding`, o PowerShell do outro lado escreve na página de código do console, e os
acentos chegam quebrados no Mac ("A pgina carregou").

**Antes de começar, o que precisa estar no `main`.** Um passo cujo pré-requisito falta fica pra
depois; os outros rodam.

| Passo | Precisa |
|---|---|
| W1 | O instalador NSIS como artefato do CI, com o `sha256` (T5145) |
| W2 | O "＋ Agente" da Bridge do Windows (T5151 e T5188) e o "Abrir no terminal" (T5457) |
| W3 | A bandeja e o "Abrir com o Windows" (#105, T4764) |
| W4 | O log ligado no app (#91, T4418) |
| W5 | O rodapé do elo por `Channel` (#113, T5042) e os cartões do Mac (#99, T4590) |
| W6 | O cartão de aprovação do Windows Hello (#109, T4487) e uma ação do W7 (#111) |
| W7 | Os botões que mudam o Mac (#111, T4864) e os cartões do Mac (#99, T4590) |
| W8 | Nada além do `main` de hoje |
| W10 | O peso no Windows (#104, T4725) |

**A Bridge do Mac também é do `main`.** W5, W6 e W7 falam com a Bridge do Mac pelo elo, e ela tem que
ser do mesmo `main` do instalador. Com uma mais velha (em 18/12, uma de dois dias antes), o elo liga
e o rodapé diz "Mac · conectado", mas o cartão do Mac não lê, e o "Registrar no Mac" diz "A Bridge
do Mac ainda não aceita registro". Pra trocar, com o ok do dono:
1. Montar a nova num worktree limpo do `main`, com `scripts/build-app.sh`.
2. Fechar a Bridge do Mac aberta **pelo pid**, nunca pelo AppleScript.
3. Trocar o `/Applications/Bridge.app` pelo `build/app.noindex/Bridge.app` e abrir.

O "Elo com o Windows" continua como estava, porque é ajuste salvo.

## O que precisa do ok do dono (parte #2818)

| Passo | Por quê |
|---|---|
| 🔑 W1.2 Instalar | Instala um programa no Windows dele, sem assinatura. |
| 🔑 W3: o passo 4 da seção da bandeja (reiniciar o Windows) | Fecha tudo o que ele tem aberto lá. |
| 🔑 W3: o passo 9 da seção da bandeja (liberar e religar pela bandeja) | Muda o estado do Windows. |
| 🔑 W4: o passo 2 da seção do log (desligar o Windows com a Bridge aberta) | O mesmo. |
| 🔑 W5.3 Pôr o Mac pra dormir | Para os agentes do Mac enquanto ele dorme. |
| 🔑 W6.1 Registrar a chave do Windows Hello | Cria uma chave no Windows Hello dele e registra no Mac com Touch ID. |
| 🔑 W7 cada ação no Mac | Cada uma muda o Mac, com o Windows Hello dele. |
| 🔑 W7.4 "Desligar tudo" | Para **todos** os agentes do Mac. Pede um ok à parte: só num momento sem agentes no Mac, com o dono dizendo a hora. |
| 🔑 W8.1 e W8.4 Liberar e religar o Windows | Muda o estado do Windows. |
| 🔑 W10.1 e W10.2 | Abre a Bridge instalada e 5 sessões de teste no Windows dele. |
| 🔑 W11 cada vidro | Fecha e abre a Bridge instalada no Windows dele e mede a CPU com ela aberta. |

## W1. Instalação

1. **Baixar o instalador** do run do `main` que vai pro teste (artefato do T5145). Conferir o
   `sha256` do `.exe` com o publicado junto, no Windows:
   `Get-FileHash -Algorithm SHA256 .\Bridge_*_x64-setup.exe`. Diferente: para.
2. 🔑 **Instalar** com dois cliques. **O instalador não é assinado:** o SmartScreen mostra "O Windows
   protegeu o computador". "Mais informações" e "Executar assim mesmo" seguem. Nenhuma caixa do
   controle de conta (UAC) aparece: a instalação é por usuário, o padrão do Tauri (`installMode`
   `currentUser`), sem admin. O SmartScreen só aparece pra arquivo marcado como baixado da internet.
   O `.exe` que vem pelo navegador já tem a marca. Se ele chegou por `scp`, marcar antes, no
   PowerShell do Windows:
   `Set-Content -Path .\Bridge_0.1.0_x64-setup.exe -Stream Zone.Identifier -Value '[ZoneTransfer]','ZoneId=3'`.
3. **Conferir onde entrou**, sem admin:
   ```sh
   ssh windows 'Test-Path "$env:LOCALAPPDATA\Bridge\bridge.exe"'
   ssh windows 'Get-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\* | Where-Object DisplayName -eq Bridge | Select-Object DisplayName, DisplayVersion, InstallLocation'
   ```
   O primeiro dá `True`. O segundo mostra a Bridge no `HKCU`, nunca no `HKLM`.
→ parte da caixa **"Bridge no Windows abre, lista as sessões `--bg` de lá e abre uma nova, sem o
Mac"**.

## W2. Primeira abertura, sem o Mac

Com o elo **desligado** nos Ajustes da Bridge do Mac (ou com a Bridge do Mac fechada).

1. **Abrir a Bridge** pelo menu Iniciar. O log diz `Bridge 0.1.0 no Windows abriu (pid N).` A
   primeira tela é a pergunta "A Bridge pode aceitar sozinha os avisos do Claude Code?", com "Sim,
   pode aceitar sozinha" e "Não, eu decido a cada vez". O dono responde **"Não"** (o "sim" é dele,
   depois do teste). Os Ajustes mostram "Aceitar sozinha os avisos do Claude Code" desligado, e a
   resposta fica em `%APPDATA%\KiwiBridge\settings.json`:
   `ssh windows 'Get-Content "$env:APPDATA\KiwiBridge\settings.json"'`.
2. **Reabrir:** a pergunta não volta.
   **Quanto a página leva pra carregar (T6479):** anotar o tempo entre `abriu (pid N)` e
   `A página carregou (http://tauri.localhost/).` no log, nas duas aberturas. A do passo 1 é a
   primeira depois do boot, se o Windows acabou de ligar; a deste passo já acha o WebView2 quente:
   ```sh
   ssh windows 'Select-String -Path "$env:LOCALAPPDATA\Bridge\Logs\bridge.log" -Pattern "abriu \(pid", "A p.gina" | Select-Object -Last 6 | ForEach-Object Line'
   ```
   No runner do CI, a página respondeu 11,2 s depois de abrir (#144), e o smoke antigo desistia em
   ~10 s. Se no Windows de verdade a primeira abertura passar de 10 s, isso vai no T6479.
3. **Listar sem o Mac:** com uma sessão de teste aberta antes, num lugar à parte, **na sessão do
   dono**, num PowerShell aberto por ele:
   ```powershell
   New-Item -ItemType Directory -Force "$env:TEMP\kb-w-2" | Out-Null; Set-Location "$env:TEMP\kb-w-2"; claude --bg --name kb-w2 --model haiku
   ```
   Nunca pelo `ssh`: ele roda como admin, na sessão 0, e a Bridge mostra a sessão aberta por ele
   como "falhou". Ler a lista pelo `ssh` pode:
   ```sh
   ssh windows 'claude agents --json --all'
   ```
   A aba Agentes mostra a `kb-w2` em "Em segundo plano", com o mesmo id do `claude agents`. O rodapé
   diz "O Mac não está ligado ao Windows", e as abas respondem ao clique.
4. **Abrir uma nova sem o Mac:** "＋ Agente" na aba Agentes, preset Builder, pasta `%TEMP%\kb-w-2`,
   nome `kb-w2b`. Com o "não" do passo 1, se o Claude Code perguntar se confia na pasta, a Bridge
   mostra o botão pra aceitar, e o dono decide. A sessão aparece na lista e no `claude agents`, com
   pid.
5. **Abrir no terminal (T5457):** "Abrir no terminal" na linha da `kb-w2`. O terminal padrão do
   Windows abre com o `claude attach` dela, mostrando a conversa, e a linha diz "Abri a sessão kb-w2
   no terminal do Windows." Fechar o terminal não para a sessão: ela continua no `claude agents`.
6. **Abrir no terminal uma sessão dormindo:** fechar o processo da `kb-w2` sem parar a sessão, com o
   pid dela no `claude agents --json --all`:
   ```sh
   ssh windows 'Stop-Process -Id <pid>'
   ```
   A linha da `kb-w2` vira "dormindo", com "Retomar" e, como no Mac, "Abrir no terminal". O botão
   abre o terminal padrão com o `claude attach` dela; anotar o que ele mostra (a conversa, ou o
   recado do `claude`).
   **Em 18/12 este passo não deu:** com o `claude` 2.1.352, o serviço de fundo sobe a sessão de
   novo logo depois do `Stop-Process`, e a linha nunca vira "dormindo". Até achar outro jeito de
   deixar uma sessão dormindo sem pará-la, o passo fica de fora. Anotar a versão do `claude` e se
   ela ainda sobe sozinha.
7. 🔑 **Ir pro terminal (T5740):** o dono abre o Windows Terminal, entra em `%TEMP%\kb-w-2` e roda
   `claude --model haiku` numa aba; abre uma segunda aba qualquer e deixa ela selecionada; minimiza a
   janela. Na Bridge, a sessão aparece em "Abertas num terminal" com o botão "Ir pro terminal". O
   clique traz a janela do Terminal de volta da barra de tarefas, na frente das outras, e a linha diz
   "Trouxe o terminal de …". A aba que aparece é a que estava selecionada (a Bridge não escolhe a
   aba). Com uma segunda janela do Terminal aberta, o clique traz a janela da sessão ou diz "Não achei
   a janela…", **nunca a outra**. Repetir com o `claude` num `cmd` aberto pelo `conhost.exe` (sem o
   Windows Terminal): vem a janela do `cmd`. Depois, com o Windows Terminal como **terminal padrão**,
   abrir um `cmd` pelo Iniciar e rodar o `claude` nele: anotar o que acontece (o esperado é "Não achei
   a janela…", com o aviso do Iniciar; se for sempre assim, a decisão fica pro dono). Por último, num
   Terminal aberto **como administrador**, com o `claude` dentro: anotar se a janela vem ou se a linha
   diz que o Windows não deixou. Fechar todos antes de limpar.
8. **Limpar:** "Parar" ou "Tirar da lista" nas duas, conferir que somem do `claude agents`, e apagar
   a pasta, a conversa de cada uma em `%USERPROFILE%\.claude\projects\` (na pasta com `kb-w-2` no
   nome) e os `%USERPROFILE%\.claude\jobs\<id>`.
→ caixa **"Bridge no Windows abre, lista as sessões `--bg` de lá e abre uma nova, sem o Mac"**.

## W3. Bandeja e "Abrir com o Windows"

Os passos 1 a 5 da seção **"A bandeja e o 'Abrir com o Windows' (T4764)"** (#105), como estão lá, com o
dono no Windows. **Onde está o interruptor:** em Ajustes → "Neste Windows", o primeiro cartão → "Abrir
com o Windows" (T8092). Em 18/12, quando ele ficava na "Conexão com o Mac", o dono não achou de
primeira, porque não esperava esse ajuste ali. No passo de desligar, é o dono quem procura o interruptor: anotar se ele achou sozinho,
porque é isso que o passo testa. O passo 6 de lá, o instalador, é o W1. Este roteiro só acrescenta, no passo 4 de lá
(reiniciar o Windows), com o elo ligado no Mac: **o elo volta sozinho**, com o rodapé do W5.1, sem
ninguém abrir a Bridge.
→ parte da caixa **"As mesmas funções da Bridge do Mac, pela Bridge do Windows…"**.

## W4. O log

Os passos 1 a 4 da seção **"O log da Bridge em Tauri"** (#91), como estão lá, com o dono no Windows. O
passo 5 de lá é do Mac e fica fora desta parte. Este roteiro só acrescenta que o `Get-Content -Wait`
do passo 1 de lá é o que fica aberto desde o começo desta parte.
→ parte da caixa **"As mesmas funções da Bridge do Mac…"**.

## W5. O elo

1. **O Mac liga:** "Elo com o Windows" nos Ajustes da Bridge do Mac. O rodapé da Bridge do Windows
   passa de "O Mac não está ligado ao Windows" a "Falando com o Mac…" e a "Mac · conectado". Anotar
   quanto tempo leva (em 18/12, ~2 s). Ligar **pelo interruptor**, nunca com
   `defaults write com.kiwiinit.kiwibridge eloComWindows`: a Bridge do Mac lê o ajuste só ao abrir
   e quando o interruptor muda, então o `defaults` sozinho não liga nada.
2. **Ver o Mac:** as abas Agentes e Ponte do Windows mostram as sessões do Mac, sem pedir o Windows
   Hello (ver é livre).
3. 🔑 **O Mac dorme** (menu Apple, Repouso). **Em até 150 s** (o `elo.ping` a cada 30 s e 120 s sem
   resposta, §2 do `docs/elo.md`), o rodapé do Windows volta a "O Mac não está ligado ao Windows", e
   os botões que mudam o Mac ficam desligados. Anotar o tempo do Repouso até o rodapé mudar.
4. **O Mac acorda:** o elo volta sozinho (o Mac religa esperando 2 s, 4 s… até 60 s), e o rodapé
   volta a "Mac · conectado".
5. **Atualizar** (T6626): com o elo de volta, apertar a seta à direita das abas da Bridge do Windows.
   Ela fica apagada enquanto olha os dois computadores e volta em poucos segundos, e o cartão do Mac
   segue ao vivo. Anotar quanto tempo ela ficou apagada.
→ caixa **"O caminho Windows→Mac escolhido pelo dono e provado ao vivo"**.

## W6. Windows Hello

1. 🔑 **Registrar:** nos Ajustes do Windows, "Registrar no Mac". O Windows Hello pede o PIN. Os dois
   cartões, no Mac e no Windows, mostram o **mesmo código de 6 dígitos**, e a caixa do Touch ID no Mac
   também ("registrar a chave do Windows Hello com o código …"). Aceitar no Mac com Touch ID.
   Conferir no Mac: `jq 'length' ~/Library/Application\ Support/KiwiBridge/elo-keys.json` dá `1`, e
   `stat -f %Lp` do arquivo dá `600`.
2. **Aprovar:** uma ação do W7 (o "Parar" numa sessão de teste do Mac). O cartão abre na frente, com
   o título, "O que o Mac diz que vai acontecer:" e "Pedido pelo elo. Aprove só se foi você que
   pediu.". "Aprovar com o Windows Hello", o PIN, e a ação acontece no Mac.
3. **Recusar:** o mesmo, com "Recusar" no cartão (e de novo cancelando o PIN do Windows Hello). A
   linha embaixo diz "Você recusou o pedido: nada mudou no Mac." (com o PIN cancelado, "Você cancelou o
   Windows Hello: nada mudou no Mac."), e a sessão continua no `claude
   agents` do Mac.
4. **Deixar vencer com o PIN aberto** (nota do #5068): pedir a ação, clicar "Aprovar com o Windows
   Hello" e deixar a caixa do PIN aberta até o cartão vencer (o tempo dele aparece no cartão, "Vence
   em…"). O cartão some com "O pedido venceu antes da aprovação: nada mudou no Mac.", e nada muda no
   Mac. **Conferir se a caixa do Windows Hello fica na tela** depois de o cartão sumir; se ficar,
   digitar o PIN nela não pode mudar nada no Mac. Anotar o que aconteceu: se a caixa sobra, a linha
   entra neste roteiro, como o #5068 pede.
→ parte da caixa **"O caminho Windows→Mac…"** e da **"As mesmas funções…"**.

## W7. Ações no Mac pela Bridge do Windows (🔑 cada uma)

Com três sessões de teste no Mac, em segundo plano, nas pastas `/private/tmp/kb-w-7-1` a `-3`, nomes
`b1`, `b2` e `b3`, numa das Pastas dos projetos do Mac (a travessia só aceita pasta da lista).

1. **"Trazer 3 pra cá"** na Ponte do Windows. Abre **um cartão por agente, em sequência**, com
   "(1 de 3)", "(2 de 3)" e "(3 de 3)" no título. Aprovar o 1º, **recusar o 2º**, aprovar o 3º. No
   fim: `b1` e `b3` no `claude agents` do Windows, com o mesmo id, e `b2` continua no do Mac. A linha
   de baixo diz o resultado de cada um ("Veio pra cá." e "Você recusou o pedido: nada mudou no
   Mac.").
2. **"Mandar pro Mac"** no cartão do Windows, na aba Agentes, pro `b1`. Um cartão, aprovar: o `b1`
   volta pro `claude agents` do Mac, com o mesmo id ("Foi pro Mac.").
3. **"Parar"** no cartão do Mac, pro `b2`: aprovar, e ele some do `claude agents` do Mac ("Parou no
   Mac.").
4. **"Desligar tudo"** no cabeçalho do cartão do Mac: aprovar. As sessões do Mac ficam estacionadas
   ("O Mac desligou tudo."). Depois, **"Religar"**: aprovar, e elas voltam com o mesmo id ("O Mac
   religou."). **Só num momento sem agentes no Mac, com o dono dizendo a hora.** O passo para
   **todos** os agentes do Mac, e o ok do dono pros 🔑 do Windows não cobre isso (#8074). Sem esse
   momento, o passo fica pra outro dia.
5. **Limpar:** parar o `b3` (no Windows) e o `b1` (no Mac), e apagar as pastas, as conversas e os
   `jobs/<id>` nos dois.
→ caixa **"As mesmas funções da Bridge do Mac, pela Bridge do Windows, controlando os dois
computadores"**.

## W8. Modo jogo pelo próprio Windows (🔑)

Com duas sessões de teste no Windows, `kb-w8a` (com um turno em andamento) e `kb-w8b`.

1. 🔑 **Estacionar e liberar:** na Ponte do Windows, "Liberar o Windows", "Estacionar quem está lá e
   liberar". A confirmação diz "2 agentes ficam estacionados: eles esperam terminar o que estão
   fazendo (até 3 min) e retomam quando o Windows voltar ao trabalho. Se alguém não terminar, a Bridge pergunta antes de parar." Os passos aparecem em ordem
   ("Esperar os turnos acabarem", "Parar as sessões", "Liberar a
   memória do Windows"), e o `kb-w8a` termina o turno antes de parar. No fim: "O Windows está livre ·
   2 sessões guardadas.", e o `claude agents --all` do Windows não tem as duas.
2. **O diário mora no Windows** (#82): `ssh windows 'Get-Content
   "$env:APPDATA\KiwiBridge\game-mode\windows-parked.json"'` tem as duas, e a Bridge do Mac mostra as
   duas como estacionadas, lendo o diário de lá. Na aba Agentes do Windows, as duas têm a pílula
   "estacionado" e nenhum "Retomar" nem "Parar" (#94).
3. **"Retomar" não acorda as estacionadas** (nota 2 do #94): com uma terceira sessão parada que
   **não** foi estacionada (`kb-w8c`, aberta e parada antes do passo 1), "Retomar" nela. Só a `kb-w8c`
   volta; as duas estacionadas continuam fora do `claude agents`, e o diário não muda.
4. 🔑 **Religar:** "Religar o Windows". As duas voltam com o **mesmo** id (`claude --resume <id>
   --bg`) e com o modelo e as permissões que tinham, e o `windows-parked.json` some. Se
   uma ficar `failed` no `claude agents`, a linha dela diz "não voltou: …", o resumo conta "1 de 2
   retomadas" e ela continua no diário.
5. **Limpar:** parar as três e apagar as pastas, as conversas e os `jobs/<id>`.
→ caixa **"Modo jogo pelo próprio Windows: estaciona, libera e retoma"**.

## W10. Memória e CPU

O CI já pesa a demonstração (`scripts/weigh-tauri.ps1`, no `tauri / weigh`, #104, T4725). Aqui o peso é o da Bridge instalada, com
sessões de verdade.

1. 🔑 **Parada:** a Bridge instalada aberta na aba Agentes, sem sessão de teste. No PowerShell, com o
   `scripts\weigh-tauri.ps1` deste repo:
   ```powershell
   .\scripts\weigh-tauri.ps1 -Running (Get-Process bridge | Sort-Object StartTime | Select-Object -First 1).Id
   ```
   Ele soma o `bridge.exe` e os processos do WebView2 que nascem dele por 60 s, três vezes seguidas,
   imprime a média e o pico de cada vez, e sai com erro se a mediana da CPU ou o maior pico de
   memória passar do teto.
2. 🔑 **Com 5 sessões:** "+ Sessão" 5 vezes, em Haiku, em pastas de teste. Repetir o comando.
   **Teto:** até 150 MB de pico e 1% de CPU de média (a mediana das três medidas), nas duas pesagens.
3. 🔑 **Na bandeja (T6590):** com as 5 sessões, fechar a janela da Bridge (ela vai pra bandeja), esperar
   15 s e repetir o comando com `-Tray -TrayMaxCpu 0.2`. Ele pesa contra o teto da bandeja, **100 MB de pico e 0,2% de CPU**. No CI
   a CPU da bandeja só cai em 1%, porque lá o processo principal do WebView2 sozinho passa de 0,2%:
   as olhadas da tela param com a janela escondida (T5664), então a CPU fica abaixo da pesagem à vista.
4. **Limpar:** parar as 5 sessões pela Bridge, apagar as pastas e as conversas delas.
→ caixa **"Memória e CPU abaixo do teto, parado e com 5 sessões"**.

**A régua da CPU (T7191):** a CPU não entra na régua do CI, porque varia demais no runner. O +25% dela
se confere aqui, a cada fase da "cara do Mac" (spec #2818) que entrar: a Bridge instalada **parada** (passo
1) vai até **0,09%**, os 0,07% do W10 de 18/12 (#6901, `docs/regua-windows.json`, `cpuAoVivo`) ×1,25.

**A fonte (T7567):** com a Bridge instalada aberta (passo 1), o `bridge.log` tem que dizer
`A página usa a fonte Segoe UI Variable Text.`, uma vez por abertura. Se disser "a Segoe UI antiga"
ou "a fonte do sistema", a tela do Windows não está com a fonte do Mac. A prova a olho é um print
com e sem o #168, nas letras que mudam entre as duas fontes (o "a", o "g" e os números).

## W11. O vidro da janela (T7711)

O CI já pesa e mede a fluidez de cada vidro na demonstração (`tauri / weigh glass` e `tauri / smoke`: "weigh the demo with
each window glass" e "trace the smoothness with the Mica/Acrylic glass", com os números no log e o
`numeros.json` de cada um no artefato `tauri-windows-trace-<sha>`), e monta o Mac ao lado de cada vidro
(`pair-glass-<vidro>-<aba>-<tema>-<sha>.png`, no artefato `prints-pairs-<sha>`). Aqui é o Windows de
verdade, com o papel de parede e as janelas dele por trás, e é aqui que o dono escolhe.

Antes: no Windows, **Configurações › Personalização › Cores › Efeitos de transparência** ligado. Sem
isso, o Mica e o Acrylic aparecem desligados nos Ajustes, com o motivo embaixo.

Para cada vidro, nesta ordem: **Mica**, **Acrylic** e **Nenhum**:

1. 🔑 **Escolher:** na Bridge instalada, Ajustes › "Neste Windows" › "Vidro da janela", escolher o vidro. A
   frase "Vale quando a Bridge abrir de novo." aparece. "Sair" pela bandeja e abrir a Bridge de novo.
   No `bridge.log`, a linha `A janela foi criada N ms depois do começo do .setup (<vidro>).` diz o vidro
   que a janela pegou; com "sem vidro" no Mica ou no Acrylic, o Windows não tem o efeito, e o passo
   para aqui.
2. **Olhar:** um print da aba Agentes e um dos Ajustes, com a janela no meio da tela e outra janela
   colorida atrás, no tema claro e no escuro do Windows. O texto tem que continuar legível sobre o vidro.
3. **Arrastar e redimensionar:** arrastar a janela pela tela por uns 10 s e redimensionar pelo canto
   por outros 10 s. Anotar se a janela engasga, pisca ou deixa rastro. A doc do Tauri avisa que o
   Acrylic fica lento pra arrastar e redimensionar no Windows 11 22000.
4. 🔑 **CPU parada:** com a Bridge na aba Agentes, sem mexer, o comando do W10.1:
   ```powershell
   .\scripts\weigh-tauri.ps1 -Running (Get-Process bridge | Sort-Object StartTime | Select-Object -First 1).Id
   ```
   Anotar a mediana da CPU e o pico de memória. O Nenhum é a base: os outros dois vão até ×1,25
   dela na memória (a régua, T7191), e a CPU parada até 0,09% (a mesma do W10).

**A escolha:** uma tabela com os três vidros (o print, o arrastar e redimensionar, a CPU e a
memória) vai pra conversa da spec, e o dono escolhe. O vidro escolhido vira o padrão de fábrica numa
tarefa à parte; até lá, o padrão segue Nenhum. Depois, deixar nos Ajustes o vidro que o dono quiser.

## Caixas do "Done when" (#2818) e o passo que prova cada uma

| Caixa | Passo |
|---|---|
| Comparação Livewire × Rust/Tauri (já marcada) | — |
| Stack escolhida e escopo fechado (já marcada) | — |
| Bridge no Windows abre, lista as sessões `--bg` de lá e abre uma nova, sem o Mac | W1, W2 |
| As mesmas funções da Bridge do Mac, pela Bridge do Windows, controlando os dois | W3, W4, W6, W7 |
| O caminho Windows→Mac escolhido pelo dono e provado ao vivo | W5, W6 |
| Modo jogo pelo próprio Windows: estaciona, libera e retoma | W8 |
| Memória e CPU abaixo do teto, parado e com 5 sessões | W10 |
| A janela do Windows tem o efeito escolhido pelo dono entre Mica, Acrylic e nenhum, comparados lado a lado e medidos | W11 |

# O log da Bridge em Tauri (T4236, T4418)

A Bridge em Tauri escreve o que faz num arquivo, sem segredo dentro (as regras estão no `SECURITY.md`, §8). É o primeiro lugar pra olhar quando um passo do teste dá errado.

- **No Windows:** `%LOCALAPPDATA%\Bridge\Logs\bridge.log` (e `bridge.1.log` a `bridge.3.log`, os anteriores).
- **No Mac:** `~/Library/Logs/Bridge/bridge-tauri.log`. O `bridge.log` da mesma pasta é o da Bridge em Swift.
- **No `--demo`:** dentro da pasta da demonstração, nunca no arquivo de verdade.

Seguir o arquivo enquanto o teste roda:

```sh
tail -F ~/Library/Logs/Bridge/bridge-tauri.log
ssh windows 'powershell -NoProfile -Command "Get-Content -Wait -Tail 50 -Encoding UTF8 $env:LOCALAPPDATA\Bridge\Logs\bridge.log"'
```

O que procurar:

- **Uma linha por comando**, com a forma dele, o tempo e o código de saída: `error sessoes: claude.exe --bg --name ‹15› ‹17› → saiu com 1 em 2.3 s: …`. Só erro e o que não é rotina aparecem; a lista de sessões que dá certo não é escrita.
- **Ao abrir:** `Bridge 0.1.0 no Windows abriu (pid N).` Se a abertura anterior deixou o registro dela pra trás (travou, foi morta, o computador desligou sem avisar), a linha de cima diz isso, com o pid e a hora dela.
- **Ao fechar:** `Fechando: sair.` assim que alguém pede e, quando o WebView2 termina de sair, `Fechou em N ms.` (T13323). Outros motivos: `sinal SIGTERM` (só no Mac) e, quando ninguém pediu pra sair, `o Windows está desligando ou saindo da conta, ou um instalador pediu pra fechar`.
- **Job Object (só no Windows):** `error app: Não deu pra criar o Job Object dos comandos curtos: …` não pode aparecer num Windows saudável; se aparecer, os comandos curtos deixam de morrer junto com a Bridge.
- **Pânico:** `error app: Pânico: …`. No app instalado o pânico derruba a Bridge, e a abertura seguinte repete a mensagem.

**Pra conferir no primeiro teste (nunca rodou no Windows de verdade):**

1. O comando do `ssh` acima.
2. **Desligar o Windows com a Bridge aberta.** O Tauri (`tao` 0.38) trata o aviso de fim de sessão do Windows chamando o evento de saída e encerrando o processo em seguida; a Bridge escreve o `Fechando: o Windows está desligando…` dentro desse evento. Depois de religar, as duas últimas linhas da abertura anterior têm que ser o `Fechando: …` e o `Fechou em N ms.`, e a abertura nova **não** pode dizer "não fechou direito". Se disser, o aviso não chegou a tempo: anote aqui.
3. **Seguir o arquivo com o `Get-Content -Wait` enquanto ele gira.** Quem segura o arquivo aberto pode impedir o giro no Windows. O esperado: a linha `O arquivo do log passou do limite e não deu pra girar…` aparece no máximo uma vez por minuto, nenhuma linha se perde, os `bridge.1.log` a `bridge.3.log` continuam lá, e o giro acontece depois que o `Get-Content` fecha.
4. **O botão "Abrir o log" no Windows.** Tem que abrir a pasta `%LOCALAPPDATA%\Bridge\Logs` no Explorador. A pasta vai entre aspas na linha de comando, pra uma vírgula ou um espaço no nome do usuário não abrir outra pasta; isso só foi conferido pela linha de comando num teste do CI, nunca com o Explorador abrindo de verdade.
5. No Mac, sair com ⌘Q e pelo botão de fechar a janela: os dois têm que deixar `Fechando` e `Fechou.`.

# A bandeja e o "Abrir com o Windows" (T4764)

Nada disto foi rodado no Windows do dono. O CI testa os pedidos do registro com um registro falso e, no runner do Windows, que fechar a janela esconde, que abrir de novo traz a mesma janela sem subir outra Bridge e que o `--na-bandeja` começa sem janela (`scripts/smoke-tauri.ps1 -Tray`), e, na demonstração, que o pedido do item do modo abre a Ponte com as duas escolhas (`--demo-tray-ask`); um teste grava o valor numa chave descartável do registro do runner e confere as aspas. O ícone, o menu e a chave `Run` de verdade ficam pra este teste.

1. **Fechar a janela.** A Bridge some da barra de tarefas e o ícone continua na bandeja. O clique no ícone traz a janela de volta; o menu tem "Abrir a Bridge" e "Sair". O log diz `Janela fechada: a Bridge segue na bandeja.` e, logo depois, `A página parou: a janela não está à vista.`; ao voltar, `A página voltou: a janela está à vista.` No Gerenciador de Tarefas, o uso de CPU dos processos do WebView2 da Bridge tem que cair com ela na bandeja.
2. **"Sair" no menu da bandeja.** A Bridge fecha de verdade, e o log termina com `Fechando: sair.` e `Fechou em N ms.` Abrir de novo logo a seguir abre a Bridge: a nova espera a antiga sair (até 15 s) e, se passar disso, mostra uma mensagem (T13323; o smoke faz isto com dois cliques seguidos).
3. **Ligar "Abrir com o Windows"** nos Ajustes, no cartão "Neste Windows", o primeiro (T8092; antes ficava na "Conexão com o Mac"; veja o W3). Conferir o valor, sem admin:

```sh
ssh windows 'reg query HKCU\Software\Microsoft\Windows\CurrentVersion\Run /v Bridge'
```

   O dado tem que ser o caminho do `bridge.exe` instalado, entre aspas, com `--na-bandeja`.
4. **Reiniciar o Windows.** Depois de entrar na conta, a Bridge tem que estar na bandeja, sem janela, e o Mac tem que achar o elo sozinho. O log diz `Abriu com o Windows, sem janela: a Bridge está na bandeja.`
5. **Desligar o interruptor.** O `reg query` acima tem que responder que não achou o valor.
6. **O instalador.** Instalar pelo `.exe` do CI não pode pedir admin (instalação por usuário).
7. **Abrir de novo com a Bridge na bandeja.** Fechar a janela e abrir a Bridge pelo menu Iniciar: a mesma janela volta, pra frente das outras, e o Gerenciador de Tarefas mostra um `bridge.exe` só. O log ganha `Abriram a Bridge de novo: a janela desta voltou.` e **não** ganha outra linha de `abriu (pid N)`. O ícone da bandeja continua um só.
8. **Um pedido do Windows Hello com a Bridge na bandeja.** Com dois agentes no Mac, clicar em "Trazer 2 pra cá" na Ponte, aprovar o primeiro cartão e fechar a janela na hora. O cartão do segundo agente tem que trazer a janela de volta sozinho, com o cartão do Windows Hello na tela, e o log ganha `A página voltou: a janela está à vista.`
9. 🔑 **Liberar e religar pela bandeja (T5456).** Com o Windows trabalhando, o menu da bandeja tem "Liberar o Windows" e não tem "Religar". Com a janela fechada, clicar no item: a janela volta na aba Ponte, com "Estacionar quem está lá e liberar" e "Liberar agora, parando no meio" abertos, e nada muda até o "Liberar o Windows" da pergunta. Escolher "Estacionar quem está lá e liberar" e confirmar. Com o Windows livre, o menu passa a ter "Religar o Windows"; clicar traz a janela na Ponte e começa a religar, com os passos à vista. O log ganha `Pela bandeja: Liberar o Windows.` e `Pela bandeja: Religar o Windows.`

# A prova final com os dois computadores (T12801)

O `kb-prova` com `--real`: o mesmo roteiro do CI, com o Mac e o Windows de verdade, por `ssh`, e o Claude Code dos dois. 🔑 Precisa do ok do dono e dos dois computadores na mesma rede. **Nunca rodou assim:** o CI só prova o modo de mentira e que, sem Windows, o modo real não abre nada.

1. Baixar o `kb-prova.exe` do CI do commit a provar (artefato `kb-prova-windows-<sha>`) e pôr em `C:\Users\<você>\kb-prova\kb-prova.exe`.
2. **No Windows,** o lado dele sozinho, com a caixinha de ler fora da pasta:

   ```powershell
   & "$HOME\kb-prova\kb-prova.exe" --real --data "$HOME\kb-prova\sozinho"
   ```
3. **No Mac,** com o repo no mesmo commit:

   ```sh
   swift build --product kb-prova
   .build/debug/kb-prova --real --data ~/kb-prova --windows 'C:\Users\<você>\kb-prova'
   ```

- **Antes de abrir seja o que for** ela confere a rede, as versões do Claude Code. Para, diz porquê e escreve `nada foi aberto` se a Bridge do Mac tem uma travessia por voltar, se há um agente que ela não abriu nas pastas da prova, ou se há outra prova a correr no mesmo computador. O lado do Windows sozinho não vê as travessias: quem as guarda é o Mac.
- **Uma de cada vez:** primeiro o passo 2, depois o 3. A trava é por computador, e uma prova só dá pela do outro lado se ela tiver um agente aberto nesse momento.
- **Os agentes alheios podem estar a trabalhar.** Ela nunca lhes toca. No fim, se um saiu ou parou, há duas respostas: `FALHOU`, se foi ela que mandou; `AVISO`, se não deu ordem nenhuma. Num `AVISO`, confirma com quem o usa. Uma janela de terminal que se fecha ou recomeça a conversa também dá `AVISO`.
- **Um passo que falha não esconde os outros:** ela fecha o agente dele e segue. Os que dependiam dele saem com `não`, e a corrida acaba com erro.
- **Os três passos da caixinha abrem o agente com `--permission-mode manual`,** e não no modo do computador. Em `auto`, o Claude Code lê fora da pasta sem perguntar mesmo com a caixinha desligada: é um limite conhecido, e esta prova não o cobre.
- **Um agente dela que ficou por anotar** faz falhar, com o id e o computador escritos. Ela não o fecha: fecha-o tu.
- **O que ela usa:** agentes em Haiku, nas pastas `kb-prova`. A regra de ler fora da pasta vale só pra pasta da prova, nunca pra pessoal inteira. A chave do elo é de teste e não pede Windows Hello nem Touch ID.
- **O que fica:** se tudo passar, só a pasta `kb-prova` de cada lado, que se pode apagar, e a confiança que o Claude Code guardou nela. Se algo falhar, ficam também os arquivos do passo que falhou, pra se ver.
- **O Claude de verdade pode não obedecer à frase** (por exemplo, não usar o subagente). O passo falha e diz isso: lê o motivo antes de culpar a Bridge.
