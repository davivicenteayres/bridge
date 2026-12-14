# Teste ao vivo: o dia em que o Windows voltar

Roteiro em ordem para provar a Kiwi Bridge 2 (spec #689) com o Windows de verdade. Cada passo diz
o que roda, o que conferir e qual caixa do "Done when" ele prova. A tabela no fim liga as caixas aos
passos. O roteiro é só texto: nada aqui roda sozinho.

## Regras do dia

- **O ok do dono vem antes**, passo a passo, nos pontos marcados com 🔑. Um ok vale só pro passo
  dele.
- **Agente de teste, canal de teste, projeto de teste.** Nenhum agente de verdade atravessa. Nomes
  usados aqui: canal `kb-teste`, projeto `kb-smoke` (`C:\Users\<você>\code\kb-smoke` no Windows, com uma pasta no Mac
  ligada a ele em Ajustes, T1068), agente `b1` com o preset Builder.
- **Saídas de comando ficam fora do repo** (o repo é público): `/tmp/kb-teste/` no Mac.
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

1. Com o `b1` de teste rodando no Windows, o assento dele aparece no `kiwi seat list --json` do
   Windows (`ssh windows '& "$env:USERPROFILE\.kiwi\bin\kiwi.exe" seat list --json'`) com a sessão
   do Claude dele. A Ponte depende disso; se o `kiwi` do Windows não tiver o `seat list`, anotar e
   parar antes do passo 4.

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
8. **Não dormir:** `pmset -g assertions | grep "Kiwi Bridge"` mostra a trava ("1 agente veio de outro
   computador").
9. **Não cabe:** com 3 agentes de teste no Windows, "Trazer pra cá" quando o Mac diz que cabe menos.
   A tela mostra quem vem e quem fica; quem fica fica estacionado no Windows e retoma depois. Se a
   memória livre do Mac não deixar provocar isso de verdade, provar na demo e anotar. → caixa **"Trazer
   mais agentes do que cabem…"**.

## 5. Volta: "Mandar pro Windows" (T1041)

1. **"Mandar pro Windows"** o `b1` de teste. As mesmas conferências do passo 4 ao contrário: conversa,
   `git status`, mesmo nome no canal, nada sobrando no Mac. → caixa **"Mandar pro Windows devolve do
   mesmo jeito"**.
2. O arquivo do token (`600`, fora do repo) foi apagado depois do `seat bind`.
3. **Volta a dormir:** sem agente migrado, `pmset -g assertions` sem a trava da Kiwi Bridge. → caixa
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
| Mais agentes do que cabem: quem vem, quem fica | 4.9 |
| Windows sem responder: o app diz e não trava | 0.2 |
| O "!" na aba Agentes abre o Channels | 6.1 |
| "Desligar tudo" estaciona todos num ponto seguro | 7.2, 7.3 |
| Nenhuma porta nova no Mac | 8.1 |
| "Nunca sai daqui": recusa e diz por quê | 5.4 |
| O Mac não dorme com agente migrado, e volta a poder dormir | 4.8, 5.3 |
