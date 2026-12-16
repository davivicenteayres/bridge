# SECURITY.md: o modelo de confiança da Bridge

A Bridge roda no Mac de uma pessoa e mexe em dois computadores dela: o Mac e um Windows. Ela liga e desliga agentes, troca o estado do Windows, roda builds que um agente pede e leva agentes de um computador pro outro. Este arquivo diz o que ela promete, como cumpre, e onde estão os limites. Mudança que mexe numa dessas promessas atualiza este arquivo no mesmo PR.

## Quem é quem

- **A pessoa** (o dono): a única que decide. Os passos que mudam os computadores dela pedem o ok dela, e os builds pedidos por agentes pedem a digital.
- **O Mac:** onde o app roda, como o usuário da pessoa.
- **O Windows:** alcançado por `ssh`, que cai no PowerShell. Os agentes de lá são sessões `claude --bg` do Windows mesmo, sem WSL. Pra Bridge, o que vem de lá é texto de fora.
- **Os agentes:** sessões do Claude Code, no Mac ou no Windows, membros de canais do Kiwi Channels. Pedem coisas; nunca mandam.
- **O Kiwi Channels:** por onde os agentes conversam e pedem builds. A Bridge lê pelo CLI `kiwi`, que confere as assinaturas.

## 1. Nenhuma porta aberta no Mac

O Mac sempre chama o Windows, nunca o contrário. Tudo vai pela conexão `ssh windows` que a pessoa já configurou, com `BatchMode=yes`: sem senha digitada, sem chave nova, sem servidor no Mac. O código que vai e volta numa travessia, e o que o build pedido por agente busca (§3), também anda assim: num `git bundle` por `scp`, nunca pelo GitHub.

**Essa conexão entra no Windows como administrador** (decisão do dono no T2143; levantamento no #2156 do Channels). O OpenSSH do Windows dá o token completo a quem é admin, e a chave do Mac está no `administrators_authorized_keys`. Então quem tiver a chave do Mac tem admin no Windows, e a travessia move a chave dos agentes no Channels (`.kiwi`) e a conversa (`.claude`) por essa sessão de admin. Guardar a chave do Mac é guardar o Windows. Pra mudar isso, uma conta só dos agentes, sem admin, é o caminho que o levantamento recomenda.

## 2. Nenhuma credencial passa pelo app

- O app não guarda nem pede senha, chave de `ssh`, token de nuvem ou chave de API.
- Do `kiwi` do Windows saem só o assento do agente, o código e a sala do canal: o script do Windows lê o `config.json` do `kiwi` **lá** e imprime só esses dois campos do canal pedido (nem um erro ecoa o arquivo), e as chaves do canal ao lado deles não chegam ao Mac. O Mac confere os dois pelo formato antes de usar.
- Do `kiwi` do Mac, o app lê só os apelidos dos canais, as salas e os assentos.
- A única chave que anda é a identidade de um agente numa travessia (§4), e ela é movida, nunca copiada.

## 3. Builds pedidos por agentes: digital, usuário à parte e lista fechada

Um agente pode pedir pelo Channels que o Mac rode um build. Nada roda sem passar por todas as portas abaixo, e o executor confere tudo de novo, porque roda como outro usuário.

1. **Assinatura:** o pedido precisa vir assinado e conferido pelo `kiwi` (`sigOk` e `trust: verified`). Pedido sem assinatura válida é recusado sem rodar nada.
2. **Validade:** pedido com mais de 30 minutos é recusado.
3. **Quem pede:** só agentes autorizados por canal e por chave. A primeira vez de um agente num canal pede a digital da pessoa pra entrar na lista.
4. **O quê:** só os comandos de uma lista fechada por repo, em `/usr/local/etc/kiwibridge/commands.json`, com dono `root`. Mudar a lista pede a senha de admin; ela nunca fica no repo.
5. **Qual código:** um commit exato, num espelho em `/Users/Shared/kiwibridge/mirrors`, que o executor só lê. **Quem baixa e quem confere é o processo do dono** (o app ou o `kb-gate`), nunca o `kiwibuild`: o Windows nativo empacota num `git bundle` só os commits que faltam no espelho, o bundle vem por `scp` e só fica se o hash bater, e entra com `transfer.fsckObjects`, sem hooks, num lugar à parte (`refs/kb-incoming`). A lista de branches que vem do Windows é texto de fora: só nomes de branch limpos e shas de 40 hex passam, e só `refs/heads/*` muda, numa transação. Os `refs/kb/<sha>` de builds antigos nunca saem. Que o commit está num branch se confere no espelho do Mac, não pela palavra do Windows. O `kb-run-build`, que roda como `kiwibuild`, só depende do `BuildGateCore` (sem `ssh`, sem código do Windows), e o `repo / static` confere isso.
6. **A digital:** Touch ID só por biometria (sem cair pra senha), com o que vai rodar escrito no pedido: repo, commit e comando.
7. **Como roda:** pelo `sudo`, como o usuário `kiwibuild`, que não é admin, não tem shell, fica fora do grupo `staff` e não lê a pasta pessoal da pessoa. A regra do `sudo` deixa rodar **só** o `/usr/local/libexec/kiwibridge/kb-run-build`, com dono `root` e sem argumentos (o pedido entra pela entrada padrão).
8. **Isolado:** clone novo do commit a cada build (nada que um build deixa, nem hook do git, chega no próximo), `PATH` fixo, grupo de processos próprio, tempo máximo por repo, um build por vez no Mac.

A instalação (`scripts/install-build-gate.sh`) pede a senha de admin da pessoa, e `--uninstall` desfaz tudo.

## 4. Um agente que muda de computador

A Ponte leva um agente do Windows pro Mac e de volta. O agente continua sendo o mesmo membro do canal, com a mesma chave. Por isso a regra é: **movido, nunca copiado**.

- **Arquivos (conversa, chave, cursor):** cada um é lido na origem com o hash, gravado no destino com permissão `600`, conferido pelo hash, apagado na origem e conferido de novo que sumiu. Se a origem não apagar, a cópia do destino é apagada. Chave ou conversa nunca caem em cima de outra que já exista.
- **Nunca dois Claudes na mesma conversa:** antes de mover, o Claude da origem é fechado e o app espera ele sair. Isso inclui um que a pessoa reabriu sem `--resume`, achado pelo arquivo de sessão do Claude Code, conferindo que o processo ainda é um `claude`.
- **O assento:** antes da chave sair do Windows, o assento lá fica segurado (`kiwi seat hold`), pra nada ler pelo agente enquanto ele está fora. O token que devolve o assento fica num diário em `~/Library/Application Support/KiwiBridge/crossings/` (arquivo `600`, pasta `700`, fora de qualquer repo). Ele vai pro Windows pela entrada do `ssh`, nunca na linha de comando (o `ps` mostraria), e o diário é apagado quando o agente volta.
- **Tudo ou nada:** cada passo tem o seu desfazer. Uma falha, um Cancelar ou o app fechando no meio desfazem o que foi feito (no próximo início, pelo diário), e o agente volta a rodar onde estava.
- **O código:** as mudanças sem commit vão num commit local temporário, que viaja e é desfeito na chegada. Arquivos ignorados pelo git (`.env` e afins) não viajam. Branch com commits que o outro lado não tem é recusado, pra nenhum commit sumir.
- **Sessões `claude --bg` (T2009; desde o T1812 a única travessia):** a mesma regra, com uma ordem a mais. A chave e o cursor saem do Windows assim que chegam ao Mac com o hash conferido. A **conversa** é copiada e só é apagada no Windows depois que o `claude --resume` abriu no Mac e o assento voltou lá; junto sai o `~\.claude\jobs\<id>`, pra o Windows não reabrir a sessão. Antes de mover, o `claude stop` roda e a Ponte confere que o processo sumiu. O token do assento vai pela entrada do `ssh`, dentro do pedido, e chega ao `kiwi.exe` como variável de ambiente. O código vem num `git bundle` só com o que falta, por `scp`, e é conferido pelo `git fetch` com `transfer.fsckObjects`. A volta (T2010) faz o mesmo ao contrário: o assento do Mac é segurado antes do `claude stop` (o `kiwi` acorda uma sessão parada, então sem isso uma mensagem reabriria a sessão no Mac no meio da volta), a conversa só sai do Mac depois que a sessão abriu no Windows, e a volta é recusada se o Windows já tem a chave ou a conversa do agente. **O que o desfazer da volta apaga no Windows:** ele põe o repo como estava com `git reset --hard` e `git clean -fd`. A volta só começa, e o código só é posto, com o `git status` limpo; ainda assim, um arquivo que alguém criar no repo do Windows durante a volta some se ela for desfeita.
- **O mesmo repo dos dois lados (T2180):** antes de segurar o assento, a ida e a volta conferem que as duas pastas são do mesmo repo (algum commit inicial em comum). Pasta de outro repo com o mesmo nome é recusada, e um clone raso também, porque nele não dá pra conferir. Assim a travessia nunca troca o histórico de um repo pelo de outro.
- **"Nunca sai daqui":** pastas do Mac marcadas nos Ajustes nunca mandam agente pro Windows. Se a lista não puder ser lida, **ninguém** muda de computador.
- **Versão do `kiwi`:** igual nos dois lados e numa versão conhecida. Senão a Ponte não move a chave e oferece um gêmeo (um agente novo no Mac).

## 5. Texto de fora é conferido antes de virar comando

Tudo que vem do Windows, de um pedido no Channels ou de um arquivo de configuração passa por validação antes de entrar numa linha de shell ou num caminho: ids de sessão, nomes de projeto, de aba e de branch, commits (40 hexadecimais) e apelidos de canal. O resto vai entre aspas simples. O que aparece na caixa do Touch ID também é limpo, porque o assunto e o autor de um commit vêm do repo.

As sessões em segundo plano (`BackgroundSessions`) seguem a mesma regra. Nome, pasta, recado e opções do preset são conferidos antes de qualquer comando: o nome só tem letras, números, `.`, `-` e `_`; a pasta é absoluta e sem `..`; o recado não começa com `-`; nenhum dos três tem caractere de controle (no recado e nas opções, só quebra de linha e tab); e as opções da própria Bridge (`--bg`, `--resume`, `--name`, `-p`) não vêm do preset. No Mac, cada palavra vai como um argumento separado, sem passar por uma linha de shell. No Windows, a linha vai em base64 pela entrada do `ssh` até o script do PowerShell e chega no `claude.exe` com as aspas da regra do Windows, sem `cmd` no meio. Sem `claude.exe`, nada roda. A sessão abre com a entrada padrão fechada. Uma sessão viva nunca é retomada, porque retomar criaria uma cópia. No modo jogo e no "Desligar tudo" do Mac, a Bridge segura o assento de cada sessão antes de parar, pra o canal não acordar uma sessão parada de propósito; se não consegue segurar, a sessão fica ligada. O "Parar" da linha de uma sessão (T2498) faz igual: com assento, segura antes do `claude stop` (sem conseguir segurar, ou sem ler os assentos, a sessão não para), tira a sessão da lista e só então solta o assento (`kiwi seat release`); se o `stop` falha, o assento volta pra sessão. Esse token não é gravado: vive só durante o "Parar". O `claude rm` vai sem `--discard-unpushed`, então nunca descarta commit fora do `push`. No Windows, o token do assento vai e volta pela entrada do `ssh` e chega no `kiwi.exe` como variável de ambiente. No Mac, o `kiwi` recebe o token pela entrada e também como variável de ambiente (`KIWI_SEAT_TOKEN`). Nos dois, nunca na linha de comando. O token fica no diário de cada computador (`game-mode/windows-parked.json` e `game-mode/mac-parked.json`, `600`, pasta `700`) até a sessão voltar. O histórico do modo jogo (`game-history.json`, gravado já com `600`, sem mexer na pasta) guarda só o id, o nome e a pasta de cada sessão, nunca token.

Os arquivos que vão e vêm do Windows nativo (`WindowsFiles`, pra travessia sem WSL) também. O caminho é sempre relativo à pasta do usuário no Windows, e cada parte só tem letras, números, `.`, `_`, `-`, `~`, `+` e `@`: nada de `..`, `:`, `\`, espaço, aspas ou curinga, e nenhuma parte começa com `-` ou `~`. Os bytes vão por `scp` (SFTP), sem passar por uma linha de shell nem pelo console do PowerShell. No Windows o arquivo chega com um nome temporário e só ganha o nome final se o `Get-FileHash` bater com o do Mac; sem pedir pra substituir, nunca cai em cima de outro. No Mac ele chega com `600`, só fica se o hash bater com o que o Windows informou, e também nunca cai em cima de outro sem pedir (troca de nome exclusiva).

O link que o `kiwi seat list` traz pra abrir o Channels num pedido ou numa tarefa também é texto de fora, e no Windows chega pelo `ssh`. A Bridge nunca monta esse link nem muda nada nele. Só abre o que tem exatamente a forma `kiwi://open/<32 hexadecimais>`, com no máximo um `?ask=N` ou `?task=T7`, e entrega ao app do Channels pelo identificador dele, não a quem estiver registrado pro esquema `kiwi`. Qualquer outro texto fica sem botão.

O id de uma sessão em segundo plano também vem de fora (o do Windows chega pelo `ssh`) e entra num arquivo de shell: o `.command` que abre a sessão no terminal do Mac. Só vale um id com exatamente 8 hexadecimais; com qualquer outro texto o botão fica apagado e nenhum arquivo é gravado. O arquivo fica em `~/Library/Application Support/KiwiBridge/abrir/` (pasta `700`, arquivo `700`), tem uma linha só (`claude attach <id>`, com o caminho do `claude` entre aspas simples) e some depois de um dia. Pra uma sessão do Windows a Bridge não abre nada lá: só copia o comando pra pessoa colar no terminal dela.

Uma sessão nova em segundo plano recebe o convite do canal como primeiro prompt. Quem cola o convite é a pessoa; a Bridge não guarda, não grava em arquivo e não põe em log, só passa como argumento do `claude` daquela sessão (no Windows, dentro da linha que vai pelo `ssh`). **Mas o convite fica em outros lugares, e vale até expirar ou ser usado:** na conversa da sessão (`~/.claude/projects/<pasta>/<id>.jsonl`, no computador onde ela roda), no histórico de prompts do Claude Code de lá, e na linha de comando do processo enquanto o `claude --bg` sobe, onde outros programas do computador podem ler (no Mac, o `ps` mostra os argumentos de qualquer processo). Quem quiser tirar depois usa o `claude purge` daquela pasta. A Bridge recusa abrir uma sessão com o nome de outra que está rodando no mesmo computador.

**Os dois avisos do Claude Code que a Bridge pode aceitar (T2642 e T2672, decisão do dono).** Antes de abrir uma sessão em segundo plano, o Claude Code pode parar em dois avisos, e nos dois a resposta é da pessoa:

- **Confiar na pasta.** Ele só abre numa pasta em que a pessoa confiou. Confiar libera, sem perguntar de novo, o que a própria pasta traz: as regras `permissions.allow` e as pastas extras do `.claude/settings.json` dela, o `headersHelper` (um comando de shell) dos servidores do `.mcp.json`, os hooks de subagente e os plugins do repo. Uma pasta de outra pessoa passa a poder rodar programa sem ninguém ler antes.
- **O modo sem confirmação (⚡).** Um preset com ⚡ só abre depois que o aviso do `claude --dangerously-skip-permissions` foi aceito uma vez naquele computador. O aceite vale pra **todas** as sessões ⚡ de lá, pra sempre: elas rodam comandos e mexem em arquivos sem perguntar. O próprio aviso diz que o modo é pra um ambiente isolado, que dê pra restaurar.

A Bridge pode dar essas respostas no lugar da pessoa, de dois jeitos:

- Na primeira abertura o app pergunta "A Bridge pode aceitar sozinha os avisos do Claude Code?", explica os dois e guarda a resposta (dá pra trocar em Ajustes). Com o **sim**, toda pasta que a pessoa mandar abrir ou retomar é aceita sem outra pergunta, e o aviso do ⚡ também, no Mac e no Windows. Isso inclui um repo que ela acabou de clonar de um estranho: quem diz sim fica com a tarefa de olhar a pasta antes de mandar abrir.
- Com o **não**, nada é aceito sozinho. A folha diz o que o aceite libera e mostra um botão ("Confiar na pasta e abrir" ou "Aceitar o modo sem confirmação e abrir"); a Bridge só aceita quando a pessoa aperta. O botão da pasta vale só pra pasta que está na folha naquela hora.

Como ela aceita: a Bridge **não** escreve no `~/.claude.json`. Ela abre um `claude` naquela pasta num terminal sem janela (o `screen` que vem no macOS; no Windows, por cima de `ssh -tt`), com os hooks desligados (`--settings '{"disableAllHooks":true}'`), lê a tela, leva a marca até o "Yes" daquele aviso ("Yes, I trust this folder" ou "Yes, I accept"), só confirma quando a marca fica lá em duas leituras seguidas, e fecha esse `claude`. Quem grava a resposta é o próprio Claude Code. Os dois avisos abrem com "No, exit" marcado, então um Enter no lugar errado só pode cair no "No", que não grava nada; e se a Bridge não consegue dizer qual opção está marcada, ela desiste sem dar Enter. Por esse terminal passa só o caminho da pasta, conferido como toda pasta (e entre aspas simples no PowerShell); o convite nunca passa por ele. A cópia da tela fica num arquivo temporário `600`, apagado no fim. Depois a Bridge tenta abrir a sessão de novo; cada aviso é aceito no máximo uma vez por tentativa. Se o aceite falhar, ou se o Claude Code ainda recusar, sobra o passo de antes: no Mac abre um `claude` naquela pasta no terminal (um `.command` em `abrir/`, com a pasta entre aspas simples), no Windows copia o comando, e é a pessoa que aceita. A pasta pessoal (home) nunca é aceita: o Claude Code não guarda confiança pra ela, e a tela diz isso.

O comando que a Bridge copia pro PowerShell leva a pasta entre aspas simples. O PowerShell lê cinco caracteres como aspa simples (`'` e as tipográficas `‘ ’ ‚ ‛`, que o macOS pode pôr sozinho no lugar do `'`), e a Bridge dobra os cinco, pra uma pasta com qualquer um deles não fechar a string e virar outro comando na linha que a pessoa cola. O mesmo cuidado vale pro `zsh` do Mac (as opções do preset, o `cd` e os arquivos `.command`): a aspa é trocada caractere Unicode por caractere Unicode, não por letra inteira, porque uma aspa seguida de um acento combinante conta como uma letra só pro Swift, mas o shell continua lendo a aspa. Pasta vazia ou com caractere de controle não vira comando.

## 6. O que fica no Mac

Em `~/Library/Application Support/KiwiBridge/`: presets, a lista "nunca sai daqui", as pastas de cada projeto, os últimos pedidos de build (`600`), os diários das travessias (`600`, pasta `700`), os diários do modo jogo e do "Desligar tudo" do Mac (`game-mode/windows-parked.json` e `game-mode/mac-parked.json`, `600`, numa pasta própria que a Bridge deixa em `700` a cada gravação, com o token de cada assento segurado, apagado quando a sessão volta) e a trava que impede o app e o `kb-gate` de atenderem pedidos juntos. Nenhum desses arquivos tem senha ou chave, a não ser o token do assento enquanto o agente está fora.

## 7. O repo é público

Nada de dado pessoal ou do trabalho entra no repo: nome de pessoa, e-mail, IP, usuário do Windows, caminho de credencial, nome de empresa ou de projeto de trabalho. Não existe uma lista dessas palavras em lugar nenhum: quem escreve confere, e a revisão de cada PR confere de novo (linhas, mensagens, autor e o que aparece nas imagens). O CI nunca fala com o Windows e não recebe segredo nenhum.

## 8. A Bridge em Tauri (base nova, `tauri/`)

A base que vai rodar no Windows e no Mac ainda só abre uma janela. O que já vale nela:

- **A tela só fala com o próprio app.** A regra de conteúdo (CSP) do `tauri.conf.json` só deixa carregar o que veio dentro do app e só deixa a tela chamar o núcleo dele. Nenhuma página de fora, nenhum script de fora.
- **Nenhuma permissão de plugin.** O `capabilities/default.json` não dá à janela acesso a arquivo, a shell, a rede nem a nada do sistema. A tela só chama os comandos que o `main.rs` registra, e cada um deles é código nosso, revisado.
- **Nenhuma porta aberta e nenhuma credencial**, como na Bridge do Mac (§1 e §2).
- **O que a tela recebe do núcleo é conferido** antes de virar tipo, e o que o núcleo recebe de fora segue a §5.
- **Processos sem janela e com tempo limite.** O `ProcessRunner` não abre console no Windows e mata o processo que passa do tempo.

Permissão nova, plugin novo ou endereço novo na CSP muda esta seção no mesmo PR. O instalador ainda não é assinado; assinatura e atualização entram com a tarefa do instalador.

## 9. Limites conhecidos

- **Revogar o Windows no Channels** pode cortar um agente que foi pro Mac: a chave dele nasceu lá.
- **O código de entrada do canal** aparece na linha de comando do Claude no Mac durante a chegada (na mensagem que diz pro agente rodar `kiwi join`). Sozinho ele não abre nada sem a chave do membro.
- **Depois da volta**, o `kiwi` do Mac guarda um registro velho do assento do agente. Ele não serve pra nada sem a chave, e a Bridge não limpa porque a limpeza do `kiwi` soltaria os de outros agentes também.
- **O `ssh`** confia nas chaves e no `known_hosts` que a pessoa configurou. A Bridge não muda nenhum dos dois.

## Achou um problema?

Não abra uma issue pública. Use o **Report a vulnerability** da aba Security do repo no GitHub, com o que viu e como repetir.
