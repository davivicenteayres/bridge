# Teste ao vivo: o dia em que o Windows voltar

Roteiro em ordem para provar a Kiwi Bridge 2 (spec #689) com o Windows de verdade. Cada passo diz
o que roda, o que conferir e qual caixa do "Done when" ele prova. A tabela no fim liga as caixas aos
passos. O roteiro é só texto: nada aqui roda sozinho.

Duas partes: os passos 0 a 8 provam o spec #689. A parte **"Sem Rex e sem WSL (spec #1511)"**, no
fim, prova o spec #1511 e usa o passo 0 daqui.

## Regras do dia

- **O ok do dono vem antes**, passo a passo, nos pontos marcados com 🔑. Um ok vale só pro passo
  dele.
- **Agente de teste, canal de teste, projeto de teste.** Nenhum agente de verdade atravessa. Nomes
  usados aqui: canal `kb-teste`, projeto `kb-smoke` (`C:\Users\<você>\code\kb-smoke` no Windows, com uma pasta no Mac
  ligada a ele em Ajustes, T1068), agente `b1` com o preset Builder.
- **Saídas de comando ficam fora do repo** (o repo é público): `/tmp/kb-teste/` no Mac.
- **O log da Bridge fica aberto o teste inteiro** (T3058), em segundo plano, e o relatório leva os
  trechos de cada passo:

  ```sh
  mkdir -p /tmp/kb-teste
  /usr/bin/log stream --level debug --style compact \
    --predicate 'subsystem == "com.kiwiinit.kiwibridge"' > /tmp/kb-teste/bridge-stream.log 2>&1 &
  ```

  Cada comando que a Bridge roda aparece com o que rodou de verdade (`kiwi seat hold --as ‹2› no
  Windows`), o tempo e o código de saída. Cada passo da travessia aparece com o começo, o fim e o
  erro, e o fechamento da Bridge com o motivo. O mesmo vai pro arquivo
  `~/Library/Logs/Bridge/bridge.log`, que fica pra ler depois de um fechamento inesperado. A checagem
  de cada 10 s só entra no arquivo quando dá erro; quando dá certo, aparece só no `log stream`. No `zsh`, o
  `log` sozinho é um comando do próprio shell: use `/usr/bin/log`. O `kb-status`, o `kb-agents` e o
  `kb-mode` escrevem no mesmo log (`KIWIBRIDGE_NO_LOG=1` desliga). A primeira
  linha depois de reabrir diz se a anterior fechou direito. Uma categoria só: `--predicate
  'subsystem == "com.kiwiinit.kiwibridge" AND category == "ponte"'` (as outras são `sessoes`,
  `windows`, `assentos`, `pedidos` e `app`). O `--demo` não escreve log.
- Antes de mexer em qualquer coisa fora do repo (`~/.zshrc`, Windows), **o que vai mudar
  é explicado no canal**.
- Se algo sair do roteiro, **para e avisa no canal** antes de tentar consertar ao vivo.

## O que precisa do ok do dono

| Passo | Por quê |
|---|---|
| 🔑 0.3 Ligar o modo código (pelo app ou `kb-mode code`) | O Windows é dele; pode estar jogando. |
| 🔑 0.4 Criar o canal e o agente de teste | Um agente novo num canal do Channels. |
| 🔑 4.6 Derrubar a rede no meio da travessia | Quebra uma travessia de propósito. |
| 🔑 7.1 Desligar tudo | Para **todos** os agentes do Mac, inclusive o lead e os builders deste canal. |

## 0. Antes de ligar

1. **Retrato do Mac antes de tudo** (prova "nenhuma porta nova" e "o Mac volta a poder dormir"):
   ```sh
   mkdir -p /tmp/kb-teste
   lsof -iTCP -sTCP:LISTEN -P -n > /tmp/kb-teste/lsof-antes.txt
   pmset -g assertions > /tmp/kb-teste/pmset-antes.txt
   ```
2. **Windows sem responder** (com ele ainda desligado ou dormindo): abrir a Bridge. Conferir que ela
   diz que o Windows não responde, que as abas continuam respondendo ao clique, e que "Trazer pra cá"
   e "+ Agente" no Windows dizem por que não dá. Print. → caixa **"Com o Windows sem responder"**.
3. 🔑 **Ligar o modo código** pelo botão da Ponte. Conferir `.build/debug/kb-status` (modo código e a
   memória do Windows).
4. 🔑 **Canal e agente de teste:** criar o canal `kb-teste`. No Windows, abrir o `b1` como sessão em
   segundo plano pela "Nova sessão" da Bridge (nome `b1-kb-smoke`, pasta `C:\Users\<você>\code\kb-smoke`)
   e entrar no canal com ele. Abrir uma task de teste pra ele (`T1 Teste da travessia`), com um
   checkpoint. Na Ponte ele aparece com o preset Builder (o `b1-` do nome).
5. **Versões:** `kiwi --version` no Mac e no Windows
   (`ssh windows '& "$env:USERPROFILE\.kiwi\bin\kiwi.exe" --version'`; a travessia confere, e se não
   baterem ela cai no gêmeo). `claude --version` nos dois.
6. **O `ssh windows` cai no PowerShell** (a Bridge depende disso pra ler o código de saída dos scripts):
   `ssh windows 'exit 5'; echo $?` dá `5`, e
   `ssh windows 'Get-ItemProperty HKLM:\SOFTWARE\OpenSSH -Name DefaultShell | Select-Object -ExpandProperty DefaultShell'`
   mostra o `powershell.exe`. Se der `cmd`, pare: os scripts do Windows não rodam.
7. **Cópias de segurança (fora do repo):** o histórico do modo jogo, se existir.
   ```sh
   cp ~/Library/Application\ Support/KiwiBridge/game-history.json /tmp/kb-teste/ 2>/dev/null; true
   ```
8. **Os testes ao vivo do código** (repo de teste em `.kiwibridge\live-*` no Windows, apagado no fim;
   cada teste confere que a pasta `.kiwibridge` não ficou):
   ```sh
   KIWIBRIDGE_LIVE=1 swift test --filter 'WindowsCommandsLiveTests|WindowsFilesLiveTests|SourceMirrorLiveTests'
   ```
   O `SourceMirrorLiveTests` (T2212) é o build gate buscando o código sem WSL: espelho de um repo de teste,
   a segunda busca sem nada novo, um branch apagado no Windows que sai do espelho sem levar o
   `refs/kb/<sha>`, e a pasta que não existe.

## 1. Ver os agentes (só leitura)

1. Aba **Agentes**: Mac e Windows aparecem com personagem, preset, projeto, tarefa e estado. A tarefa
   e o estado vêm do `kiwi seat list --json` (T965). Se o T965 ainda não estiver no `kiwi` dos dois
   computadores, anotar que essas duas colunas ficam pra depois. → caixa **"abas no topo… com
   personagem, preset, projeto, tarefa e estado"**.
2. `.build/debug/kb-agents` lista as mesmas sessões em segundo plano do Windows que a aba Agentes.

## 2. Sessão nova nos dois computadores

1. **"+ Sessão" no Windows** com um preset **editado no app** (ex.: Builder com esforço médio), numa
   pasta de teste: a sessão aparece na aba Agentes do Windows, em "Em segundo plano", e no
   `kb-agents`. Conferir que o `claude agents --json --all` do Windows mostra a sessão.
2. **"+ Sessão" no Mac** com um preset **criado no app**, numa pasta de teste: a sessão aparece como
   agente na aba Agentes do Mac e no `claude agents --json --all` do Mac. "Abrir no terminal" abre
   o terminal padrão no `claude attach` dela. → caixa **"+ Agente liga… no Mac e no Windows"**.
3. Parar a sessão de teste do passo 1 pela linha dela na aba Agentes e conferir que ela some do
   `claude agents` do Windows.

## 3. O assento (só leitura)

1. Com o `b1` de teste rodando no Windows, o assento dele aparece no `kiwi seat list --all --json`
   do Windows (`ssh windows '& "$env:USERPROFILE\.kiwi\bin\kiwi.exe" seat list --all --json'`) com a
   sessão do Claude dele. O `kiwi.exe` diz `"running": false` até pra sessão viva e, sem `--all`, a
   lista vem vazia (T2709): a Bridge conta o assento como vivo pelo `session`, que é o `sessionId`
   da sessão viva no `claude agents --json --all`. Conferir que os dois batem. A Ponte depende
   disso; se o `kiwi` do Windows não tiver o `seat list`, anotar e parar antes do passo 4.

## 4. Ida: "Trazer pra cá" (T960 + T1037)

Antes, no Windows: `ssh windows 'git -C $env:USERPROFILE\code\kb-smoke status --porcelain'` e
`ssh windows 'git -C $env:USERPROFILE\code\kb-smoke rev-parse HEAD'` (com uma mudança não commitada de
propósito no projeto). Guardar as duas saídas no Mac.

1. Na Ponte, **"Trazer pra cá"** o `b1` de teste. Acompanhar os passos (conferindo → liberando o
   Windows).
2. **Conversa e código:** a primeira mensagem dele no Mac cita a task e o último passo.
   `git status --porcelain` no Mac é igual ao arquivo de antes, e o HEAD é o mesmo. → caixa **"Trazer
   pra cá traz… com a conversa e o código"**.
3. **Canal:** ele posta no `kb-teste` com o mesmo `@nome` e segue a T1. → caixa **"posta no canal com
   o mesmo nome"**.
4. **Nada ficou no Windows:** o `.jsonl` (`%USERPROFILE%\.claude\projects\…`) e a chave
   (`%USERPROFILE%\.kiwi\identities\…`) sumiram de lá, e o `claude agents --json --all` do Windows não
   tem mais a sessão. No Mac, só um: o `claude agents --json --all` do Mac mostra a sessão uma vez.
5. **WIP fora do histórico:** `git log --oneline -5` no Mac e no Windows sem commit WIP no branch;
   `git ls-remote origin` sem a ref de travessia. → caixa **"O commit WIP não aparece no GitHub nem no
   histórico"**.
6. 🔑 **Cair no meio:** trazer de novo (depois de mandar de volta, passo 5) e desligar o Wi-Fi do Mac
   durante "Trazendo o código". Conferir que o agente volta a rodar no Windows (`claude agents` de lá),
   que o Mac não tem a sessão, e que o `.jsonl` existe só no Windows. → caixa **"Se a travessia cair no
   meio…"**.
7. **Modo jogo + modo código** com o agente no Mac: o modo código não retoma o `b1` no Windows. → caixa
   **"Depois de trazer agentes pro Mac…"**.
8. **Não dormir:** `pmset -g assertions | grep "Bridge: "` mostra a trava ("1 agente veio de outro
   computador").
9. ~~**Não cabe:** "Trazer pra cá" com mais agentes do que cabem no Mac.~~ **Retirado pelo dono
   (#2855):** a Ponte não limita mais quantos agentes vêm, e quem está sem tarefa também vem (#2860,
   T2856). No lugar, com 3 agentes de teste no Windows, um deles sem tarefa: "Trazer 3 pra cá" traz os
   três.

## 5. Volta: "Mandar pro Windows" (T1041)

1. **"Mandar pro Windows"** o `b1` de teste. As mesmas conferências do passo 4 ao contrário: conversa,
   `git status`, mesmo nome no canal, nada sobrando no Mac. → caixa **"Mandar pro Windows devolve do
   mesmo jeito"**.
2. O arquivo do token (`600`, fora do repo) foi apagado depois do `seat bind`.
3. **Volta a dormir:** sem agente migrado, `pmset -g assertions` sem a trava da Bridge. → caixa
   **"O Mac não dorme enquanto houver agente migrado…"**.
4. **Nunca sai daqui:** marcar a pasta do Mac de um segundo projeto de teste em Ajustes → "Nunca sai
   daqui". Pôr um agente de teste nele e tentar "Mandar pro Windows". A Bridge recusa e diz por quê.
   No Windows, nenhum arquivo novo desse projeto nem `.jsonl` dessa sessão. → caixa **"Nenhum arquivo nem
   conversa de projeto marcado…"**.

## 6. O "!" na aba Agentes

1. O `b1` de teste roda `kiwi ask-human` com uma pergunta de teste. Na aba Agentes aparece o "!", e o
   clique abre o Channels nessa pergunta. Depende do T965 (`kiwi seat list` e `kiwi://open`). →
   caixa **"Um agente que precisa de você aparece com o !"**.
2. Responder a pergunta e conferir que o "!" some.

## 7. Desligar tudo (por último)

1. 🔑 **Combinar no canal antes:** isso para todas as sessões `--bg` deste Mac, inclusive as da
   equipe que rodam assim. Cada uma grava o checkpoint e para. Anotar as sessões:
   ```sh
   jq -r '[.pid, .sessionId, .status] | @tsv' ~/.claude/sessions/*.json > /tmp/kb-teste/sessoes-antes.tsv
   ```
2. Na Ponte, **"Desligar tudo"**. Conferir:
   - quem estava `busy` terminou o turno antes de parar;
   - `~/Library/Application Support/KiwiBridge/game-mode/mac-parked.json` com modo `600`, uma
     entrada por sessão `--bg` do Mac e o token de quem tem assento; no `kiwi seat list --json` do
     Mac, esses assentos aparecem segurados;
   - nenhuma sessão `--bg` viva no `claude agents` do Mac nem no do Windows, Windows em modo jogo.
     As sessões numa janela de terminal (fora do `--bg`) continuam como estavam, e o cartão diz
     quantas ficaram ligadas;
   - a aba Histórico com uma entrada aberta, com as sessões do Windows esperando.
   → caixa **"Desligar tudo estaciona todos os agentes dos dois computadores num ponto seguro"**.
3. **"Retomar":** cada sessão volta em segundo plano (`claude --resume … --bg`) com a **mesma**
   conversa (o `sessionId` bate com `sessoes-antes.tsv`) e só depois ganha o assento de volta, no
   Mac e no Windows (o do Windows pelo modo código). Os dois diários (`game-mode/mac-parked.json` e
   `game-mode/windows-parked.json`) somem, e a entrada do Histórico fecha com todos de volta.

## 8. Fim

1. **Portas:**
   ```sh
   lsof -iTCP -sTCP:LISTEN -P -n > /tmp/kb-teste/lsof-depois.txt
   diff <(awk '{print $1, $9}' /tmp/kb-teste/lsof-antes.txt | sort -u) \
        <(awk '{print $1, $9}' /tmp/kb-teste/lsof-depois.txt | sort -u)
   ```
   Nenhuma linha nova da Bridge, do `ssh` ou do `kiwi`. → caixa **"Nenhuma porta nova fica aberta no
   Mac"**.
2. Apagar o canal e os agentes de teste (🔑 se o dono quiser guardar algo).
3. Postar no thread do #689 o resultado de cada caixa, com os prints.

## Caixas do "Done when" (#689) e o passo que prova cada uma

| Caixa | Passo |
|---|---|
| Abas no topo… personagem, preset, projeto, tarefa e estado | 1.1 |
| Os 6 presets do `ccd`… (já marcada) | — |
| "+ Agente" liga… no Mac e no Windows | 2.1, 2.2 |
| "Trazer pra cá" traz… conversa e código | 4.2 |
| Depois de mover, posta com o mesmo nome | 4.3 |
| "Mandar pro Windows" devolve do mesmo jeito | 5.1 |
| O commit WIP não aparece no GitHub nem no histórico | 4.5 |
| Se cair no meio, volta na origem, nunca duas cópias | 4.4, 4.6 |
| Modo jogo + modo código não reabre quem veio pro Mac | 4.7 |
| ~~Mais agentes do que cabem: quem vem, quem fica~~ (retirado pelo dono, #2855) | 4.9 vira "traz todos" |
| Windows sem responder: o app diz e não trava | 0.2 |
| O "!" na aba Agentes abre o Channels | 6.1 |
| "Desligar tudo" estaciona todos num ponto seguro | 7.2, 7.3 |
| Nenhuma porta nova no Mac | 8.1 |
| "Nunca sai daqui": recusa e diz por quê | 5.4 |
| O Mac não dorme com agente migrado, e volta a poder dormir | 4.8, 5.3 |

# Sem Rex e sem WSL (spec #1511)

Roteiro do T2304 pras caixas do spec #1511 que só fecham com os dois computadores de verdade. Ele usa
as regras do dia, o 🔑 e o passo 0 do começo deste arquivo. **Ainda não rodou.**

**Antes de começar, as coisas abaixo precisam estar de pé.** Se faltar alguma, o roteiro não começa:
- **O `kiwi` v2026.12.10 ou mais novo, no Mac e no Windows.** O `kiwi-windows-x64.exe` da
  v2026.12.9 sai calado com código 0 em todo comando (#1613, #1651); a v2026.12.10 traz o conserto
  (Channels #2870) e o `kiwi` acordando a sessão (#2872). No Windows, o `kiwi.exe` fica em
  `%USERPROFILE%\.kiwi\bin`, baixado do release e conferido pelo `SHA256SUMS`. Essa pasta não está
  no `PATH` do Windows: todo `kiwi` do Windows neste roteiro vai pelo caminho,
  `& "$env:USERPROFILE\.kiwi\bin\kiwi.exe" …`. Conferir com o passo 0.5: as duas versões são iguais e
  pelo menos 2026.12.10.
- ~~O Windows liberado pelo dono (#2237)~~: liberado (#2435).
- ~~O #18 (T2194, Mac sem Rex) no `main`~~: feito (`6ea7e88`).

Nomes usados aqui: o canal `kb-teste` e o agente `b1` de teste do passo 0.4. As pastas de teste são
`/private/tmp/kb-r-<n>` no Mac e `%TEMP%\kb-r-<n>` no Windows. Saídas vão pra `/tmp/kb-teste/` no Mac.
Sessão de teste nunca é agente de verdade.

## O que precisa do ok do dono (parte #1511)

| Passo | Por quê |
|---|---|
| 🔑 R2 (cada passo) | Abre, mostra e para sessões no Windows dele, e o R2.3 é ele quem faz, no Windows. |
| 🔑 R3.1 "Liberar o Windows" | Muda o estado do Windows (`kb-mode game`). |
| 🔑 R3.4 "Religar o Windows" | Muda o estado do Windows (`kb-mode code`). |
| 🔑 R4.1 e R4.3, as travessias | Movem o `b1` de teste, com a chave dele no Channels, de um computador pro outro. |
| 🔑 R5.1, o app de release | Abre uma janela na tela do dono (#1766). |
| 🔑 R5.2, as 5 sessões | Cinco sessões de teste no Mac, em Haiku, pesam na máquina dele. |

## R1. Mac sem Rex: abrir, ver, abrir no terminal, fechar o terminal

1. **Sem Rex:** o Rex pode continuar aberto (os agentes do canal rodam nele). A prova é que **nenhuma
   aba nova abre no Rex durante o R1**: a sessão roda em segundo plano, e o único terminal que abre é
   o do R1.4, no terminal padrão. Em Ajustes não tem mais a linha "Rex".
2. **"+ Sessão" no Mac**, com o preset Builder, na pasta `/private/tmp/kb-r-1` (criar antes com
   `mkdir -p /private/tmp/kb-r-1`) e nome `b1-kb-r1`. Se o Claude Code ainda não conhece a pasta
   (um repo novo, por exemplo): com o "sim" da pergunta da primeira abertura a sessão abre do mesmo
   jeito, uns 10 s mais devagar; com o "não", a folha mostra "Confiar na pasta e abrir".
3. **Aparece na lista:** a sessão aparece na aba Agentes do Mac, e
   `claude agents --json --all | jq -c 'select(.name=="b1-kb-r1") | {id, pid, state}'` (um JSON por
   linha) mostra o mesmo id, com pid.
4. **Abrir no terminal:** o botão do terminal na linha dela abre o terminal padrão do Mac com
   `claude attach <id>`. Mandar uma mensagem curta e ver a resposta.
5. **Fechar o terminal e a sessão continuar:** fechar a janela (⌘W, sem `/exit`). Depois de 10 s,
   o mesmo `claude agents` ainda mostra a sessão com o **mesmo pid**, e a aba Agentes também.
   Abrir de novo pelo botão: a conversa do passo 4 está lá.
6. **Limpar:** `claude stop <id>`, conferir que ela some do `claude agents`, e apagar a pasta
   `/private/tmp/kb-r-1`. Apagar também a conversa da sessão de teste em `~/.claude/projects/`, na pasta
   com `kb-r-1` no nome, e o `~/.claude/jobs/<id>`.
→ caixa **"No Mac, sem Rex: abrir uma sessão em segundo plano pela Bridge…"**.

## R2. Windows sem WSL e sem Rex: o mesmo (🔑 a cada passo)

1. 🔑 **Sem WSL:** `ssh windows 'wsl --list --running'` não tem nada rodando (ou o WSL nem existe).
   Nenhum comando da Bridge passa pelo WSL.
2. 🔑 **"+ Sessão" no Windows**, com o preset Builder, numa pasta de teste
   (`ssh windows 'New-Item -ItemType Directory -Force "$env:TEMP\kb-r-2" | Select-Object -ExpandProperty FullName'`)
   e nome `b1-kb-r2`. A sessão aparece na aba Agentes do Windows e no
   `ssh windows 'claude agents --json --all'`, com pid. Ela fica viva depois que o `ssh` acaba.
   **Na primeira vez num Windows**, o preset Builder (que age sem pedir confirmação) é recusado pelo
   Claude Code de lá, por causa do aviso do `claude --dangerously-skip-permissions`. Com o "sim" da
   pergunta da primeira abertura, a Bridge aceita o aviso e a sessão abre, uns 15 s mais devagar. Com o
   "não", a folha mostra "Aceitar o modo sem confirmação e abrir", e o dono aperta. Se a Bridge não
   conseguir, a folha mostra o passo de antes: "Copiar o comando pra colar no PowerShell do Windows"
   (colar lá, aceitar, sair com `/exit` e clicar "Tentar de novo"). **Esse aceite só acontece neste
   passo, pelo app, com o dono presente:** vale pra todas as sessões sem confirmação daquele Windows
   e fica; não entra na limpeza, e nenhum teste automático o faz.
3. 🔑 **Abrir no terminal do Windows (o dono, sentado no Windows):** o botão da linha copia
   `claude attach <id>`. O dono cola no terminal padrão do Windows 11 e manda uma mensagem curta.
   Depois fecha a janela sem `/exit`.
4. 🔑 **A sessão continua:** 10 s depois, o `claude agents --json --all` do Windows mostra a sessão
   com o **mesmo pid**. A aba Agentes também.
5. 🔑 **Limpar:** parar pela linha dela na aba Agentes e conferir que ela some do `claude agents` do
   Windows. Apagar a pasta `%TEMP%\kb-r-2`, a conversa da sessão em `%USERPROFILE%\.claude\projects\`, na pasta
   com `kb-r-2` no nome, e o `%USERPROFILE%\.claude\jobs\<id>`.
→ caixa **"No Windows, sem WSL e sem Rex: o mesmo…"**.

## R3. O novo modo jogo: desligar e retomar pela Bridge, sem aviso

Com o `b1` de teste rodando no Windows, em segundo plano e no canal `kb-teste`. O modo jogo **não
avisa** os agentes (o dono, A no #2427, #2436): a Bridge espera o turno acabar, segura o assento e
só então para.

1. **Um turno em andamento:** no `kb-teste`, pedir ao `b1` "rode `Start-Sleep 60` e depois responda
   `pronto` aqui". Conferir que ele está no meio do turno:
   `ssh windows 'claude agents --json --all'` mostra a sessão dele com `"status": "busy"`.
   Logo em seguida, 🔑 na Ponte, **"Liberar o Windows"** (o normal, nunca o "agora"). A confirmação
   diz que os agentes esperam terminar o que estão fazendo (até 3 min), sem prometer aviso.
2. **Sem aviso, esperando o turno:** a lista de passos não tem "Avisar os agentes". Nenhuma mensagem
   chega ao `b1` no `kb-teste`, nem de `@bridge` nem no nome de uma pessoa. O passo "Esperar os
   turnos acabarem" mostra "ainda trabalhando: b1" até o `pronto` dele aparecer no `kb-teste`, e só depois a
   Bridge segura o assento e para a sessão: o `b1` **não** é parado no meio da resposta. (A espera
   tem teto de 3 min; passou disso, a Bridge para assim mesmo e o passo diz quem ainda trabalhava. O
   `Start-Sleep 60` fica abaixo do teto.)
3. **Assento segurado antes do stop:** no `kiwi seat list --all --json` do Windows
   (`ssh windows '& "$env:USERPROFILE\.kiwi\bin\kiwi.exe" seat list --all --json'`), o assento do `b1`
   aparece segurado. O `claude agents --json --all` de lá não tem pid pra ele, e o
   `game-mode/windows-parked.json` do Mac tem a entrada dele com o token (`600`). **A armadilha do
   #1933:** mandar uma mensagem pro `b1` no `kb-teste` e esperar 1 min. Ele **não** acorda (sem pid no
   `claude agents`). A aba Histórico tem uma entrada aberta.
4. 🔑 **"Religar o Windows":** o `b1` volta com `claude --resume <id> --bg`, com o **mesmo** id e o
   preset dele, e só depois o assento é devolvido. O recado do `--resume` conta que ele foi
   estacionado ("O Windows voltou do modo jogo…", no `claude attach` dele). Ele responde à mensagem
   do passo 3 com o mesmo `@nome`. O `windows-parked.json` some e a entrada do Histórico fecha.
5. **O mesmo no Mac:** o "Desligar tudo" e o "Retomar" do passo 7, com as sessões `--bg` do Mac.
→ caixa **"Desligar e retomar as sessões de um dispositivo pela Bridge (o novo modo jogo)…"**.

## R4. Travessia Windows→Mac e volta, sem Rex

Com o `b1` de teste no Windows, em `C:\Users\<você>\code\kb-smoke` (passo 0.4), com uma mudança não
commitada de propósito. Guardar no Mac o `git status --porcelain` e o `git rev-parse HEAD` de lá
(como no passo 4), e o SHA-256 da conversa:
`ssh windows 'Get-FileHash -Algorithm SHA256 "$env:USERPROFILE\.claude\projects\<pasta do kb-smoke>\<sessão>.jsonl"'`.

1. 🔑 Na Ponte, **"Trazer pra cá"** o `b1`. Nada passa pelo Rex nem pelo WSL.
2. **Conferir no Mac:**
   - O `claude agents --json --all` do Mac mostra o `b1` uma vez, com o **mesmo** id e o preset dele.
     O do Windows não tem mais a sessão, e o `%USERPROFILE%\.claude\jobs\<id>` sumiu de lá.
   - A conversa chegou na pasta codificada do Mac com o mesmo SHA-256. O `git status --porcelain` e o
     HEAD batem com os de antes.
   - O `b1` posta no `kb-teste` com o mesmo `@nome` e cita a task.
   - O assento dele está no `kiwi seat list --json` do Mac, e a chave dele no Channels (`.kiwi`) saiu
     do Windows.
3. 🔑 **"Mandar pro Windows":** as mesmas conferências ao contrário. No Mac, a conversa e o
   `~/.claude/jobs/<id>` somem, e o commit WIP fica fora do branch.
4. **Pasta de outro repo (T2180)**, com o `b1` de volta no Windows (depois do R4.3). `P` é a pasta do Mac
   ligada ao `kb-smoke` em Ajustes:
   ```sh
   P="$HOME/code/kb-smoke"   # a pasta ligada em Ajustes
   git -C "$P" rev-parse HEAD > /tmp/kb-teste/r4-head-antes.txt
   mv "$P" "$P.real"
   mkdir "$P" && git -C "$P" init -q -b main && echo outro > "$P/outro.txt"      && git -C "$P" add -A && git -C "$P" -c user.name=dev -c user.email=dev@example.invalid commit -qm outro
   ```
   Tentar **"Trazer pra cá"** o `b1`. A Bridge recusa com "A pasta do Mac é de outro repo", antes de
   segurar o assento, e o `b1` continua rodando no Windows (com pid no `claude agents` de lá). Desfazer:
   ```sh
   rm -rf "$P" && mv "$P.real" "$P"
   [ "$(git -C "$P" rev-parse HEAD)" = "$(cat /tmp/kb-teste/r4-head-antes.txt)" ] && echo "pasta de volta"
   ```
→ caixa **"Passar uma sessão do Windows pro Mac pela Bridge, sem Rex"**.

## R5. O peso da Bridge, em build de release

1. 🔑 **Build de release:** `scripts/build-app.sh` (release é o padrão). **Abrir o `build/Bridge.app`
   põe uma janela na tela do dono** (#1766): avisar no canal antes e só abrir com o ok dele. Fechar a
   Bridge de debug, se estiver aberta.
2. **Medir** a Bridge (o processo `KiwiBridge`, sem contar as sessões do Claude), por 5 min, parado na
   aba Agentes, e de novo com 5 sessões de teste no Mac:
   ```sh
   pid=$(pgrep -x KiwiBridge)
   for i in $(seq 60); do ps -o rss=,%cpu= -p "$pid"; sleep 5; done > /tmp/kb-teste/peso-parado.txt
   awk '{m+=$1; c+=$2} END {printf "%.0f MB, %.2f%% CPU\n", m/NR/1024, c/NR}' /tmp/kb-teste/peso-parado.txt
   ```
   🔑 As 5 sessões: "+ Sessão" 5 vezes, em Haiku, nas pastas `/private/tmp/kb-r-5-1` a `-5`. Repetir a
   medida com `peso-5.txt`. **Teto:** até 150 MB e 1% de CPU de média nas duas medidas.
3. **Limpar:** `claude stop` nas 5 sessões. Apagar as pastas, a conversa de cada uma em
   `~/.claude/projects/` e os `~/.claude/jobs/<id>`. Fechar o app de release.
→ caixa **"CPU e memória do gerenciamento da Bridge abaixo do teto…"**.

## R6. Os testes ao vivo do código

Cada um apaga o que criou e confere no fim que a pasta dele sumiu. As suítes rodam em paralelo, então
nenhuma confere a `.kiwibridge` inteira: quem vê pasta de outra ainda em uso falharia sem motivo (T2574).
A conferência da pasta inteira é a do "Depois" abaixo, com tudo terminado. Rodar com o Windows em modo código. **O `swift test`
compila a suíte inteira no Mac do dono:** leva alguns minutos e esquenta a máquina, então avisar no
canal antes (hoje ninguém roda a suíte inteira nele).
```sh
KIWIBRIDGE_LIVE=1 swift test --filter LiveTests
KIWIBRIDGE_KIWI="$HOME/.kiwi/bin/kiwi" swift test --filter ChannelsLiveTests
```

| Suite | O que prova |
|---|---|
| `LiveTests` | O status real do Windows em menos de 5 s |
| `WindowsCommandsLiveTests` | O git nativo, o bundle só do que falta, o `fetch` do bundle e o `channel` do `kiwi` |
| `WindowsFilesLiveTests` | O `scp` com hash nos dois sentidos, sem cair em cima de outro |
| `BackgroundSessionsLiveTests` | `--bg`, lista, `stop` e `--resume` no Mac e no Windows |
| `AutoAcceptLiveTests` | Um repo novo, com permissões próprias, é recusado sem o sim e abre com ele, no Mac e no Windows (T2642). O aviso do ⚡ fica de fora: é o R2.2 |
| `SourceMirrorLiveTests` | O build gate busca o código do Windows sem WSL (T2212) |
| `ChannelsLiveTests` | Cada assento do Mac aponta pro pid da sessão dele |

Depois: `ssh windows 'Test-Path "$env:USERPROFILE\.kiwibridge"'` dá `False`, e
`ssh windows 'Get-ChildItem $env:TEMP -Filter kb-* -Directory'` não tem nada.

## R7. Fim

1. 🔑 **"Parar" pela linha, com assento (T2498):** com o `b1` de teste de volta no Windows (fim do R4)
   e no `kb-teste`, o botão de parar da linha dele na aba Agentes do Windows. A confirmação diz que o
   assento de `@b1` no canal `kb-teste` fica livre e que o canal não acorda a sessão. Depois de
   "Parar":
   - o `claude agents --json --all` do Windows não tem mais o `b1`;
   - no `kiwi seat list --all --json` do Windows
     (`ssh windows '& "$env:USERPROFILE\.kiwi\bin\kiwi.exe" seat list --all --json'`), o assento do
     `b1` aparece sem sessão, sem pid e sem `hold`;
   - mandar uma mensagem pro `b1` no `kb-teste` e esperar 1 min: ele **não** acorda (continua fora
     do `claude agents`).
   Se a Bridge disser que o assento "ficou segurado", rodar no Windows o comando que ela mostra
   (`& "$env:USERPROFILE\.kiwi\bin\kiwi.exe" -c kb-teste --as b1 seat release --stale --force`, no
   PowerShell: o `kiwi.exe` não está no `PATH` do Windows) e conferir de novo o `seat list`.
2. O passo 8 (portas) e a limpeza do canal e do agente de teste.
3. Postar no thread do #1511 o resultado de cada caixa e os números do R5. Nada do usuário do
   Windows nem caminho com ele.

## Caixas do "Done when" (#1511) e o passo que prova cada uma

| Caixa | Passo |
|---|---|
| Relatório da exploração (T1539) (já marcada) | — |
| Relatório da análise de stack (T1555) (já marcada) | — |
| Escolhas técnicas fechadas, sem nenhum [aberto] | — (edição do spec, não é teste) |
| No Mac, sem Rex: abrir, ver na lista, abrir no terminal, fechar e continuar viva | R1 |
| No Windows, sem WSL e sem Rex: o mesmo, com o ok do dono | R2 |
| Desligar e retomar pela Bridge (o novo modo jogo), sem aviso: espera o turno e segura o assento | R3 |
| Passar uma sessão do Windows pro Mac pela Bridge, sem Rex | R4 |
| CPU e memória abaixo do teto, parado e com 5 sessões | R5 |
| `docs/codigo.md`, `SECURITY.md` e `docs/teste-ao-vivo.md` sem Rex e sem WSL | — (revisão dos docs depois do #18) |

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
- **Ao fechar:** `Fechando: sair.` e depois `Fechou.`. Outros motivos: `sinal SIGTERM` (só no Mac) e, quando ninguém pediu pra sair, `o Windows está desligando ou saindo da conta, ou um instalador pediu pra fechar`.
- **Job Object (só no Windows):** `error app: Não deu pra criar o Job Object dos comandos curtos: …` não pode aparecer num Windows saudável; se aparecer, os comandos curtos deixam de morrer junto com a Bridge.
- **Pânico:** `error app: Pânico: …`. No app instalado o pânico derruba a Bridge, e a abertura seguinte repete a mensagem.

**Pra conferir no primeiro teste (nunca rodou no Windows de verdade):**

1. O comando do `ssh` acima.
2. **Desligar o Windows com a Bridge aberta.** O Tauri (`tao` 0.38) trata o aviso de fim de sessão do Windows chamando o evento de saída e encerrando o processo em seguida; a Bridge escreve o `Fechando: o Windows está desligando…` dentro desse evento. Depois de religar, as duas últimas linhas da abertura anterior têm que ser o `Fechando: …` e o `Fechou.`, e a abertura nova **não** pode dizer "não fechou direito". Se disser, o aviso não chegou a tempo: anote aqui.
3. **Seguir o arquivo com o `Get-Content -Wait` enquanto ele gira.** Quem segura o arquivo aberto pode impedir o giro no Windows. O esperado: a linha `O arquivo do log passou do limite e não deu pra girar…` aparece no máximo uma vez por minuto, nenhuma linha se perde, os `bridge.1.log` a `bridge.3.log` continuam lá, e o giro acontece depois que o `Get-Content` fecha.
4. **O botão "Abrir o log" no Windows.** Tem que abrir a pasta `%LOCALAPPDATA%\Bridge\Logs` no Explorador. A pasta vai entre aspas na linha de comando, pra uma vírgula ou um espaço no nome do usuário não abrir outra pasta; isso só foi conferido pela linha de comando num teste do CI, nunca com o Explorador abrindo de verdade.
5. No Mac, sair com ⌘Q e pelo botão de fechar a janela: os dois têm que deixar `Fechando` e `Fechou.`.

# A bandeja e o "Abrir com o Windows" (T4764)

Nada disto foi rodado no Windows do dono. O CI testa os pedidos do registro com um registro falso e, no runner do Windows, que fechar a janela esconde e que o `--na-bandeja` começa sem janela (`scripts/smoke-tauri.ps1 -Tray`); o ícone, o menu e o registro de verdade ficam pra este teste.

1. **Fechar a janela.** A Bridge some da barra de tarefas e o ícone continua na bandeja. O clique no ícone traz a janela de volta; o menu tem "Abrir a Bridge" e "Sair". O log diz `Janela fechada: a Bridge segue na bandeja.`
2. **"Sair" no menu da bandeja.** A Bridge fecha de verdade, e o log termina com `Fechando: sair.` e `Fechou.`
3. **Ligar "Abrir com o Windows"** nos Ajustes, grupo "Conexão com o Mac". Conferir o valor, sem admin:

```sh
ssh windows 'reg query HKCU\Software\Microsoft\Windows\CurrentVersion\Run /v Bridge'
```

   O dado tem que ser o caminho do `bridge.exe` instalado, entre aspas, com `--na-bandeja`.
4. **Reiniciar o Windows.** Depois de entrar na conta, a Bridge tem que estar na bandeja, sem janela, e o Mac tem que achar o elo sozinho. O log diz `Abriu com o Windows, sem janela: a Bridge está na bandeja.`
5. **Desligar o interruptor.** O `reg query` acima tem que responder que não achou o valor.
6. **O instalador.** Instalar pelo `.exe` do CI não pode pedir admin (instalação por usuário).

