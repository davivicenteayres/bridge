# O elo: como a Bridge do Windows pede coisas pro Mac

Spec #2818, passo 4. Escolha do dono (#2900): **o Windows chega no Mac pelo elo aberto pelo Mac.** Nenhuma porta nova no Mac e nenhuma chave do Mac no Windows. Este arquivo é o contrato entre as duas Bridges; o lado do Mac é Swift (`BridgeCore`), o do Windows é o Tauri (`tauri/`).

## 1. O caminho

```
Bridge do Windows (Tauri)  ⇄  pipe \\.\pipe\kiwibridge-elo  ⇄  relé (PowerShell, na sessão ssh)  ⇄  ssh  ⇄  Bridge do Mac
```

- **Quem abre é o Mac.** Com o elo ligado nos Ajustes do Mac, a Bridge do Mac roda `ssh -T windows` com `BatchMode=yes` e `ServerAliveInterval=15`, e o comando remoto é o relé: um script PowerShell que o Mac manda a cada conexão (`-EncodedCommand`, como os outros scripts de hoje). Nada é instalado no Windows pelo elo.
- **O relé** se conecta ao pipe da Bridge do Windows como cliente (`NamedPipeClientStream`) e copia linhas nos dois sentidos, sem ler nem mudar nada. Sem a Bridge do Windows aberta, ele tenta de novo a cada 5 s. Ele não tem outra função.
  - **Antes de copiar a primeira linha, o relé confere o dono do pipe** (`GetAccessControl().GetOwner(...)`) contra o usuário da sessão (`WindowsIdentity.GetCurrent().User`, o SID do usuário; não o `.Owner`, que numa sessão elevada é o grupo Administradores). Dono diferente: fecha e tenta de novo depois.
  - Não usa `PipeOptions.CurrentUserOnly`: ele confere também a elevação, e o relé roda na sessão `ssh` elevada enquanto a Bridge do Windows não é elevada, então ele recusaria a Bridge certa. Ele também não existe no PowerShell 5.1 (.NET Framework).
- **A Bridge do Windows é a dona do pipe.** Cria com `first_pipe_instance`, `reject_remote_clients` e `max_instances(2)` (T7347: a segunda instância, criada logo depois pela própria Bridge, espera um relé novo enquanto um está ligado), e um DACL só com o usuário dela, sem herança, e o usuário como dono, mesmo quando ela roda elevada (SDDL `O:<SID>D:P(A;;GA;;;<SID>)`). Ela nunca solta o nome: entre um relé e outro, desconecta e espera de novo na mesma instância (`disconnect` e `connect`), pra nenhum programa criar o pipe no intervalo.
  - Se outro programa já criou o nome, a Bridge do Windows não sobe o elo e diz isso na tela, sem tentar outro nome (o mesmo limite do §7).
  - **O relé lê o Mac pelo `$input`, não pelo `[Console]::OpenStandardInput()`.** O PowerShell 5.1, com a entrada redirecionada, já lê o stdin por conta própria (é de onde vem o `$input`). Quem lê o mesmo stdin por fora disputa os bytes com ele: no teste ao vivo, só a primeira linha chegava, e depois o elo travava (T3189). O `$input` entrega linha a linha, sem esperar o fim da entrada, mas decodifica pela página OEM do Windows. Por isso **o Mac manda as linhas em ASCII puro**: todo caractere fora do ASCII vai como `\uXXXX` dentro da string do JSON (o mesmo JSON, escrito de outro jeito), e o relé grava a linha em ASCII no pipe. A Bridge do Windows recebe JSON válido e lê o texto certo. No sentido Windows → Mac, o relé copia bytes, em UTF-8.
  - Conferido ao vivo pelo `ssh` (T3189), com um servidor de pipe falso e o mesmo comando que o app usa: linhas com `ã` e emoji e de 61 KiB nos dois sentidos, linhas que o Windows manda sem pergunta, e o relé saindo sozinho quando o Mac fecha a entrada.
  - Conferido no Windows (#3133): o relé roda no PowerShell 5.1 (o 7 não está instalado), a sessão `ssh` é elevada, e conferir o dono funciona. No Tauri, o DACL e o pipe com atributos de segurança são chamadas `unsafe`: ficam no crate `tauri/win-sys`, o único onde `unsafe` passa (#3140).
- **Caiu, o Mac religa**, esperando 2 s, 4 s, 8 s… até 60 s. A tela do Windows diz "O Mac não está ligado ao Windows" quando o pipe fica sem relé, como o spec pede.
- O Mac em modo jogo continua com o elo: ele é leve e é por ele que o Windows diz "voltei".
- **Esquecer o outro computador na conta fecha o elo** (T15231): o Mac deixa de rodar o `ssh`, e a Bridge do Windows larga o pipe e não o abre de novo até a pessoa escolher "Voltar a usar". As regras estão no §1 do `SECURITY.md`.
- **A porta continua do lado do Mac, mas quem pede passa a ser o Windows.** E fica uma sessão `ssh` de admin aberta no Windows o tempo todo, enquanto o elo estiver ligado (§1 do `SECURITY.md`).

## 2. As mensagens

UTF-8, **um objeto JSON por linha**, no máximo 64 KiB por linha. Linha maior, JSON inválido ou campo com tipo errado: o Mac responde `bad_message` (com o `id`, quando dá pra saber, ou com `"id":null`) e não roda nada. **Uma resposta sem `id` fecha o elo do lado do Windows** (T4309): o Mac só manda isso quando não entendeu a linha, e daí em diante não dá pra saber a qual pedido as respostas pertencem. O Windows entrega o erro ao pedido que esperava, fecha, e o próximo `connect` recomeça. Três linhas inválidas seguidas derrubam a conexão.

Todo objeto tem `"elo": 1` e um `type`.

**Apresentação.** Logo que conecta, o Mac manda a dele, e só atende depois da resposta do Windows:

```json
{"elo":1,"type":"hello","side":"mac","bridge":"0.1.0","actions":["mac.status","mac.sessions"]}
{"elo":1,"type":"hello","side":"windows","bridge":"0.1.0"}
```

`actions` são as ações que este Mac atende. Um `elo` diferente de 1 fecha a conexão com `{"type":"bye","reason":"version"}`.

**Pedido** (Windows → Mac):

```json
{"elo":1,"type":"request","id":"r-0007","action":"session.stop","args":{"session":"5af853de-38d0-483b-94c0-0f58eb87dc79"}}
```

- `id`: de 1 a 64 caracteres `[A-Za-z0-9_-]`, escolhido pelo Windows, único na conexão.
- `args`: um objeto com a forma da ação (§3). Campo a mais ou a menos: `bad_args`.

**Resposta** (Mac → Windows), uma por pedido:

```json
{"elo":1,"type":"response","id":"r-0007","ok":true,"result":{}}
{"elo":1,"type":"response","id":"r-0007","ok":false,"error":{"code":"not_allowed","message":"Esse preset não pode ser aberto pelo Windows."}}
```

`message` é em português, pronta pra tela. Os `code`: `bad_message`, `bad_args`, `unknown_action`, `not_allowed`, `not_found`, `busy`, `needs_person`, `failed`.

**Andamento** (Mac → Windows), só nas ações longas (travessia, estacionar), antes da resposta:

```json
{"elo":1,"type":"event","id":"r-0009","event":{"step":"copiando a conversa","done":2,"of":5}}
```

**Sinal de vida e tempo máximo** (T4309, T4444; #4443): numa ação longa, se 30 s passam sem nenhuma linha do pedido, o Mac repete o último `event` dele, igual. Se ainda não houve nenhum, ele manda `{"step":"trabalhando","done":0,"of":0}`. Enquanto o `mac.park` espera turnos, o `step` diz por quem: `esperando o turno de side-project-b1`, ou `esperando o turno de 2 sessões`. Quando um turno acaba, sai um `event` novo com quem ainda falta, e o sinal passa a repetir esse; quando acabam todos, `desligando as sessões`. Depois da resposta, nenhum `event` sai mais com aquele `id`. O Windows trata qualquer linha do pedido como sinal de vida e dá o pedido por perdido depois de **120 s sem nenhuma linha dele** (resposta ou `event`): mostra que o Mac não respondeu e segue com os próximos. Uma resposta que chega depois, com o `id` desse pedido, é descartada e nunca vai pro pedido seguinte.

**Elo parado** (T4686): sem pedido esperando, o Windows manda um `elo.ping` (§3) a cada 30 s, se o Mac anunciou essa ação no `hello`. Se a resposta não vem em 120 s, o Windows **fecha** o elo, em vez de só dar o pedido por perdido, e volta a esperar um relé novo. Sem isso, um relé preso (o Mac dormindo ou sem rede, sem FIN) seguraria o pipe de instância única por até 2 h, com o rodapé dizendo "conectado" e o relé novo do Mac sem conseguir entrar. Um Mac que não anuncia o `elo.ping` nunca recebe um, e o elo com ele fica como antes. O ping é rotina: não aparece no log.

**Relé novo** (T7347): um Mac sem o `elo.ping` (um build antigo) não é testado, e um relé que ficou vivo no Windows depois que o `ssh` do Mac caiu segurava o pipe. Por isso o pipe tem uma segunda instância: enquanto um relé está ligado, ela espera outro. O relé novo precisa terminar o `hello` em 10 s; sem isso, ou com um `hello` inválido, ele é solto e o elo de antes segue. Com o `hello` válido, e sem pedido esperando no elo de antes, o Windows manda ao relé velho `{"elo":1,"type":"bye","reason":"replaced"}`, fecha ele, escreve uma linha no log e só então atende o novo. Com um pedido em curso no elo de antes (um "Desligar tudo", uma travessia), o Windows não pergunta nada, porque o Mac atende o elo uma linha por vez e uma pergunta ficaria na fila atrás da ação: ele espera 40 s por qualquer linha do Mac de antes (o sinal de vida do §2 sai a cada 30 s numa ação longa, ou a própria resposta). Se uma linha chega, o relé novo é recusado (e o log diz); se nada chega, o velho recebe o `bye` e o novo assume.

**Ordem:** o Mac atende um pedido por vez, na ordem em que chegam. Com 8 na fila, o 9º volta `busy` na hora.

## 3. As ações (lista fechada)

Nada fora desta lista roda. Uma ação nova é uma mudança neste arquivo e no `SECURITY.md`, e entra na lista `actions` do `hello` do Mac que a atende. O Windows só pede uma ação que o Mac anunciou: com um Mac mais velho, que não a conhece, a tela fica como era antes dela (T4666). O `elo` só sobe quando muda a forma das mensagens (§2), e aí os dois lados mudam juntos.

**Nenhum caminho do Mac sai pelo elo, em ação nenhuma (T5289).** As leituras mandam só o nome da pasta (`mac.sessions`, `mac.history`, `mac.settings`), a `mac.stuck` não manda pasta nenhuma, e os `summary`, as `note`, os `problems` e os erros são frases fixas da Bridge do Mac. O que vem do `claude`, do `git`, do `ssh` ou do macOS, que costuma trazer caminho, fica no Mac. Numa travessia pedida pelo Windows, a Ponte do Mac mostra os avisos e as falhas inteiros, como numa travessia feita lá, até a pessoa fechar, e o Windows recebe "Ficaram avisos no Mac: abra a Ponte lá.". O `EloPrivacyTests` passa um caminho por cada fonte e confere a resposta.

**Leituras** (livres):

| Ação | `args` | O que devolve |
|---|---|---|
| `mac.status` | `{}` | O que a Ponte mostra do Mac: tomada, tampa, monitor, memória, versão da Bridge, e quanto o "Desligar tudo" espera um turno acabar (`parkWaitSeconds`, do `MacParker`, T5767; um Mac de antes não manda, e o Windows não diz o número). |
| `mac.sessions` | `{}` | As sessões do Mac (segundo plano e terminal): id, nome, o nome da pasta (nunca o caminho), estado, desde quando. |
| `mac.seats` | `{}` | Quem é cada agente no Channels: canal, @nome, tarefa, estado. **Nunca token nem chave.** |
| `mac.presets` | `{}` | Os presets, cada um com `openFromOutside`. |
| `mac.history` | `{}` | O histórico do modo jogo. |
| `mac.stuck` | `{}` | As travessias presas no meio, as mesmas do cartão da Ponte do Mac (T6627): `crossings`, cada uma com o `agent` (o @nome), a `session`, o `lastStep` (o título fixo do último passo feito, sem o "Conferindo os dois computadores"; ausente se nada foi feito), o `partlyUndone` (a Bridge já desfez parte dela) e os `seconds` desde que ela começou, contados pelo relógio do Mac e nunca negativos. **Nada de caminho, arquivo, código nem os problemas do cartão**, que podem trazer caminho. O "Devolver ao Windows" continua só na Bridge do Mac. |
| `mac.settings` | `{}` | Os Ajustes do Mac que a Bridge do Windows mostra, só pra ver: o "Ponte ao vivo" (`liveCrossing`), o "nunca sai daqui" (`stayHere`, ausente quando a lista não abre) e as "Pastas dos projetos" (`projectFolders`, cada uma com `project` e `folder`), e a pasta padrão dos agentes (`defaultFolder`, T12790; ausente quando o Mac não consegue ler qual é, e numa Bridge do Mac antiga). **Só o nome de cada pasta, nunca o caminho.** O `windowsHello` diz se o Mac tem a chave do Windows Hello e o SHA-256 dela (§5, T7897). |
| `build.pending` | `{}` | O pedido de build que espera a digital no Mac (T5464): `request` (o id que o `build.approve`/`build.deny` usam), `repo`, `commit`, `command`, quem pediu (`from`), o `channel`, a `task` e até quando espera (`until`). Desde o T9012, também o que roda de verdade (`run`, o `argv` do catálogo numa linha, como `swift test`), o `branch`, o assunto do commit (`subject`) e quando o pedido chegou (`asked`), todos opcionais e já limpos pelo Mac (uma linha, até 120 letras); o Windows limpa de novo e mostra só o que chegou. Só nomes e o commit, nunca caminho nem segredo. Lista vazia quando nada espera. |
| `elo.ping` | `{}` | `{}`, na hora. O Windows manda com o elo parado, pra saber que o Mac ainda está lá (§2). |
| `elo.computer` | `{"computer":hex\|null}` | `{"computer":hex}`: cada lado diz ao outro a identidade dele na conta (32 bytes em hexadecimal, não é segredo; `null` se não há; sem a chave se ainda não sabe, e aí o outro fica com a que tinha). O Windows pede antes de cada leitura, só a um Mac que anuncia a ação. **Serve só pra desenhar um computador em vez de dois na roda, nunca pra autorizar nada.** Cada lado guarda a última; cada ligação de casa confirma ou troca, também por nenhuma; uma falha não apaga nada, e um `mac.status` sem esse pedido antes (um Windows antigo) apaga a que o Mac guardou. |
| `elo.challenge` | `{"action","args"}` | Um `nonce` pra aprovar uma ação que muda algo (§5), e o resumo que a tela do Windows mostra. |

**Ações que mudam algo** (escolha do dono, #3144: **cada uma pede o Windows Hello**). O pedido leva, além dos `args`, um `approval` (§5):

| Ação | `args` | O que faz no Mac |
|---|---|---|
| `session.start` | `{"preset","project"?,"name"?,"message"?}` | Abre uma sessão em segundo plano no Mac (§4). |
| `session.stop` | `{"session"}` | O "Parar" da linha (`SessionEnd`, com o assento segurado antes). Só sessão em segundo plano. |
| `session.message` | `{"session","message"}` | O "Enviar mensagem" da linha (T12656): entrega um texto a um agente que já roda ou dorme em segundo plano (§4). |
| `mac.park` | `{}` ou `{"now": bool}` | O "Desligar tudo" do Mac (`MacParker`). Com `"now": true` é o "Desligar agora, sem esperar": ninguém espera o fim do turno (T5733). Sem o `now`, é `false`, como um Windows antigo pede. |
| `mac.resume` | `{}` | Religa o que o "Desligar tudo" estacionou. |
| `crossing.toWindows` | `{"session"}` | A Ponte manda essa sessão do Mac pro Windows (`CrossingEngine`). |
| `crossing.toWindowsBatch` | `{"sessions":[…]}` | O "Trazer N pra cá" com **um** Windows Hello (T6021): de 1 a 16 sessões, sem repetir, na ordem do Windows. O Mac atravessa uma de cada vez, na ordem, e para na primeira que falha. A resposta é `{"agents":[…]}`, um por sessão, na ordem: `crossed` (com `done` e `problems`), `failed` (com `code` e `message`) ou `notTried` (não foi tentado e continua no Mac). |
| `crossing.toMac` | `{"session"}` | A Ponte traz essa sessão do Windows pro Mac (a volta). |
| `build.approve` | `{"request"}` | Aprova um pedido de build, como o Touch ID no Mac. Devolve `{"done": [frase]}`. |
| `build.deny` | `{"request"}` | Recusa um pedido de build. Também pede o Windows Hello (#3144). Devolve `{"done": [frase]}`. |

**Os builds pelo Windows (T5464).** As três ações de build só entram no `hello` quando o portão de builds roda dentro do app e está ligado (o `GateModel` marca o `BuildApprovals.serve` ao começar e ao parar, e o `hello` lê na hora de abrir a conversa: ligar o portão com o elo aberto aparece na próxima conexão); com o `kb-gate` sozinho, o pedido continua só com o Touch ID. Enquanto o Touch ID espera, o mesmo pedido aparece no `build.pending`: o primeiro que decide vale, e o outro fecha (o sim do Windows fecha a caixa do Touch ID, e o Touch ID tira o pedido da lista). Um Touch ID que não consegue perguntar (tampa fechada, travado, tela bloqueada) não decide: o pedido segue esperando o Windows até o prazo de 120 s. Um pedido que já saiu da lista responde `not_found`. Autorizar um agente novo no canal continua só no Mac.

**Registrar a chave** (`elo.pair`, `{"key","publicKey"}`) é a exceção: não tem chave registrada pra assinar, e quem aprova é a pessoa no Mac, com Touch ID (§5).

A travessia pelo elo passa pelas mesmas travas dos botões do Mac: o "Ponte ao vivo" (`LiveCrossingSwitch`, desligado de fábrica) e o "nunca sai daqui" das pastas (`StayHere`). Com qualquer uma fechando, a resposta é `not_allowed` com a frase que a Ponte do Mac mostraria.

Cada `session`/`request` é conferido pelo formato antes de qualquer coisa (id de sessão do Claude, UUID; pedido de build, o id do `kiwi`), e precisa existir no Mac naquela hora (`not_found`).

## 4. Abrir sessão pelo Windows

Regra do spec: **só com preset marcado "pode abrir de fora"**.

- O preset ganha `openFromOutside`, que nasce **desmarcado** em todo preset, inclusive nos 6 de fábrica, e num `presets.json` antigo sem o campo. A aba Presets mostra o interruptor "Pode abrir de outro computador". Este campo vale só para o elo de casa; os computadores da conta precisam do `openFromOthers`, que o elo não lê nem envia. Sem nenhum marcado, `session.start` sempre volta `not_allowed`. A linha do preset no `summary` diz o que ele pode: "(age sem pedir confirmação)" num ⚡ ou "(abre sem pedir qualquer arquivo da sua pasta de usuário no Mac, chaves também)" com o "Pode consultar arquivos fora da pasta" (T12791). O Mac guarda essa linha junto do `nonce`: se o preset mudar antes de o agente abrir, a resposta é `not_allowed`.
- `project` é o **projeto** de uma das **Pastas dos projetos** dos Ajustes do Mac (a mesma lista da travessia): a chave do `project-folders.json`, que o `mac.settings` já mostra ao Windows como `project` (T5250, lead #5247). O Mac acha o caminho na lista dele; projeto fora dela, ou com um caminho que não é absoluto, é `not_allowed`. **Pelo elo não passa caminho do Mac, nem na ida nem na volta:** o arg `folder` não existe (`bad_args`), o `project` só aceita nomes separados por `/` (até 8 partes, cada uma com a regra do `name`, sem `/` no começo nem `..`), o `summary` diz "Pasta do projeto: <projeto>", sem caminho, e o erro de uma sessão que não abre também não leva caminho: a pasta que sumiu vira "A pasta do projeto <projeto> não existe no Mac.", e o texto do `claude` fica no Mac ("O Claude Code não abriu a sessão no Mac.").
- **Sem `project`, o agente abre na pasta padrão do Mac** (T12790, spec #12753). Vazio continua `bad_args`. O Windows só oferece a opção quando o `mac.settings` traz o `defaultFolder`: uma Bridge do Mac antiga não a oferece.
  - A pasta de fábrica é `~/Bridge`, criada pela Bridge na primeira vez. Uma pasta escolhida nos Ajustes do Mac que sumiu não é recriada: a resposta é `failed`, "A pasta padrão do Mac não existe mais. Troque nos Ajustes de lá."
  - O `summary` diz "Pasta padrão do Mac: <nome da pasta>". O caminho não passa pelo elo.
  - **A pasta aprovada é a que abre.** O Mac guarda o caminho junto do `nonce`; se a pasta padrão mudou nos Ajustes entre o challenge e o pedido, a resposta é `not_allowed`, "A pasta padrão do Mac mudou depois do pedido. Peça de novo.", e nada abre.
  - **A confiança, uma vez só.** Quando o Claude Code do Mac ainda não confia na pasta de fábrica, o Windows Hello pode valer como o sim, e só pra ela. O texto assinado ganha a linha do Mac `mac.trust:default-folder` (§5), e é dela, não do `summary` (que não é assinado), que o cartão do Windows tira a frase "Confiar na pasta padrão do Mac, daqui em diante". As condições, conferidas no challenge **e de novo no `run`, antes de aceitar o aviso**:
    - é a pasta de fábrica, e não uma escolhida nos Ajustes;
    - ainda não existe, ou foi a Bridge deste Mac que a criou. Ao criar, ela anota no `default-folder.json` a identidade da pasta (volume, inode e data de criação) e confere essa identidade, não o nome: uma `~/Bridge` que já existia, ou que foi apagada e refeita por outro programa, não herda nada;
    - é uma pasta de verdade (não um atalho) e é do usuário;
    - está vazia (o `.DS_Store` do Finder não conta): nada que já esteja lá ganha poder com a confiança, nem um `.claude`, nem um `.git/config`.
  - Fora disso não há linha, e o aviso segue o caminho de sempre: a resposta da primeira abertura, ou `needs_person`. Sem a linha assinada, o `run` não aceita a confiança por causa do Windows Hello.
  - **O aviso do ⚡ não entra nisso.** Se os dois aparecerem, a pasta é confiada e o ⚡ volta `needs_person`.
- `name` segue a regra de hoje (letras, números, `.`, `-`, `_`; sem repetir o de uma sessão rodando). Sem `name`, o Mac escolhe como a folha do app (atalho do preset e um número, como `b-1`, pulando os agentes que rodam ou dormem), mostra no `summary` e põe no texto assinado como `mac.name` (§5), e a sessão abre com esse nome: o portão passa ao `run` o que aprovou, e o `run` não escolhe outro. Se uma sessão tomou o nome depois do portão, a resposta é `not_allowed` ("Já existe uma sessão rodando com o nome…"), e nada abre.
- **`message` é a mensagem inicial, texto livre e opcional** (T12655; spec #12647, aprovado pelo dono, que substitui a regra de #3132 e #3136, quando o primeiro prompt só podia ser um `kiwi join`). A Bridge não sabe o que é um canal aqui: quem quiser entrar num cola o convite como mensagem.
  - **Ausente**, o agente abre e espera (`claude --bg` sem prompt). **Vazia ou só com espaços é `bad_args`:** quem omite o campo é a tela do Windows.
  - Até 4 000 caracteres (pontos de código Unicode, contados igual em Rust e Swift). O primeiro caractere que não é espaço, tab nem quebra de linha não pode ser `-`, `/` nem `!`: o `claude --bg` lê `-` como opção e executa um comando que começa com `/` (provado no 2.1.358), e `!` é o atalho de shell do Claude Code. As folhas que abrem um agente no próprio computador usam a mesma regra; o recado que a Bridge manda ao retomar, não.
  - **Nada invisível, porque a pessoa aprova o que lê.** `bad_args`, com motivo, pra: caractere de controle (Cc) que não seja `\n` ou `\t`; todo caractere de formato (Cf), como o U+202E, que inverte o texto na tela, o U+200B e os "tags" U+E0020 a U+E007F, menos o U+200D, que junta emojis; U+2028 e U+2029; os seletores U+FE00 a U+FE0D e U+E0100 a U+E01EF (o U+FE0E e o U+FE0F passam: escolhem o desenho de um emoji); e os que não são Cf mas aparecem como nada ou como espaço: U+034F, U+115F, U+1160, U+17B4, U+17B5, U+180B a U+180F, U+2800, U+3164 e U+FFA0. **A lista é fixa, por faixa**, a mesma em Rust e Swift (`tauri/core/src/elo/message-refused.json`, que os testes dos dois comparam com o código), e não a tabela Unicode de cada linguagem, que muda com a versão. O Windows confere antes de mandar e o Mac confere de novo; o arquivo de casos comum é o `tauri/core/src/elo/message-cases.json`, que os testes dos dois lados leem.
  - **Os bytes não mudam.** O Mac não corta espaço nem normaliza: os bytes UTF-8 que chegaram são os do hash (§5) e os que vão pro `claude`.
  - Sem o `join`, o Mac não confere mais se conhece o canal. Quem segura é o Windows Hello, com a mensagem inteira à vista, mais o preset marcado e a pasta da lista.
- **Mandar mensagem a um agente que já existe, `session.message`** (T12656, spec #12647, aprovado pelo dono).
  - A `message` é obrigatória e segue as mesmas regras da mensagem inicial, conferidas nos dois lados, com os mesmos bytes do hash até o `claude`.
  - Só agente em segundo plano: um aberto num terminal volta `not_allowed`. Com o Mac desligando, religando ou atravessando alguém, ou com o agente guardado pelo "Desligar tudo", a resposta é `busy`.
  - **O agente entra no texto assinado pelo id** (`session:`), e o `summary` traz o nome dele, a pasta (só o nome) e o preset, com "(age sem pedir confirmação)" num ⚡. O ⚡ é o de quando ele abriu, anotado no `opened-presets.json`, não o do preset de hoje. O mesmo vale pro aviso de que ele abre arquivos de fora da pasta (T12791). Sem essa anotação, o resumo diz "Não sei se ele pede confirmação antes de agir". O Mac guarda o resumo junto do `nonce`: se ele mudar antes do pedido, a resposta é `not_allowed`, "O agente mudou depois do pedido. Peça de novo."
  - A resposta traz o `delivery`, e nunca adivinha: `delivered`, `queued` (ele lê quando terminar; com `asksPermission: true`, só depois de alguém responder ao pedido de permissão dele, que a mensagem nunca responde), `needsAnswer` (está esperando uma resposta da pessoa, e a mensagem não foi), `notDelivered` e `unsure` (não dá pra saber), os dois últimos com o motivo em `note`. O motivo sai de uma lista fixa de frases da Bridge: nenhum outro texto do Mac passa.
  - Depois da aprovação, um elo que cai ou um Mac que não responde é "Não sei se chegou", nunca "Entregue" nem "Não entregue". A Bridge não reenvia sozinha.
- **Bridge desatualizada de um lado:** a recusa diz o que fazer. Um pedido com `join` (Bridge do Windows antiga) volta `bad_args`: "A Bridge do Windows está desatualizada. Atualize lá pra abrir um agente neste Mac." No sentido contrário, uma Bridge do Mac antiga recusa o `session.start` com a frase genérica "Os dados do pedido não têm a forma dessa ação."; só essa frase vira "A Bridge do Mac está desatualizada. Atualize lá pra abrir um agente daqui." Qualquer outro `bad_args` aparece com o motivo que o Mac deu.
- **Os avisos do Claude Code (pasta não confiada, ⚡) seguem a resposta da primeira abertura** (escolha do dono, #3113). Com o "sim", a Bridge aceita sozinha também pelo elo, o que só chega aqui depois das portas de cima: Windows Hello, preset marcado e pasta da lista. Com o "não", a sessão volta `needs_person`: "Essa sessão precisa de você no Mac pra aceitar o aviso." O botão da folha que aceita um aviso fica só no Mac.

## 5. Aprovar pelo Windows Hello

Escolhas do dono: build aprovado no Mac com Touch ID **ou** no Windows com Windows Hello (#2901), e **toda ação que muda algo no Mac pede o Windows Hello** (#3144). O Mac só aceita um sim assinado pela chave do Windows Hello que ele registrou.

**Registrar a chave (uma vez).** A Bridge do Windows cria uma chave no Windows Hello (`KeyCredentialManager`, RSA 2048) e manda `elo.pair`:
- `key`: o nome da chave, com a regra dos nomes de sessão (letras, números, `.`, `-`, `_`, até 64);
- `publicKey`: a chave pública em SPKI DER, em base64 padrão, pedida explicitamente com `RetrievePublicKey(X509SubjectPublicKeyInfo)`.

Só **depois** de receber a chave, o Mac responde ao `elo.pair` com um `pairNonce` (32 bytes aleatórios, base64url sem `=`). A Bridge do Mac mostra um cartão "A Bridge do Windows quer controlar este Mac" com um código de 6 dígitos; a do Windows mostra o mesmo. **A conta do código:** SHA-256 dos bytes do SPKI DER seguidos dos 32 bytes do `pairNonce`, os 4 primeiros bytes do hash como inteiro sem sinal big-endian, módulo 1 000 000, com zeros à esquerda até 6 dígitos. Como o `pairNonce` só existe depois que a chave chegou, ninguém escolhe uma chave que dê o código de outra. A pessoa confere e aceita **no Mac, com Touch ID** (só biometria, como o build do §3 do `SECURITY.md`). Só então a chave entra em `~/Library/Application Support/KiwiBridge/elo-keys.json` (`600`). Os Ajustes do Mac listam a chave e tiram. Sem chave registrada, toda ação que muda algo volta `not_allowed`.

- **Uma chave pública que não é RSA de 2048 a 4096 bits em SPKI DER** volta `bad_args`, e nenhum cartão aparece.
- **Um cartão por vez, e ele nunca troca de código:** com um cartão aberto, um segundo `elo.pair` fecha os dois e volta `not_allowed`. O cartão diz "Chegaram dois pedidos de registro ao mesmo tempo. Nenhum foi aceito: peça de novo na Bridge do Windows." Qualquer programa da pessoa no Windows fala `elo.pair` (§7), e dois pedidos juntos são o sinal de que tem alguém no meio. Enquanto esse aviso está na tela (até a pessoa clicar em "Fechar"), todo `elo.pair` volta `not_allowed` e não troca o aviso. O cartão vence em 5 minutos; depois disso, aceitar não registra nada, e um pedido novo abre outro cartão.
- **O código também está na caixa do Touch ID** ("registrar a chave do Windows Hello com o código 116 619"), o último lugar que a pessoa lê antes de dizer sim.
- **Uma chave com o nome de outra já registrada** fica no lugar dela, e o cartão diz isso antes ("Substitui a chave \"windows-hello\" registrada em …").
- **O Mac não avisa o Windows** do sim ou do não. A Bridge do Windows sabe que a chave entrou quando o `elo.challenge` deixa de voltar `not_allowed` ("Nenhuma chave do Windows Hello está registrada neste Mac"), ou pelo `windowsHello` do `mac.settings` (T7897):
  - `{"registered":false}`: o Mac não tem chave com o nome `windows-hello`. O campo vai escrito mesmo assim, pra não se confundir com um Mac antigo;
  - `{"registered":true,"sha256":"…"}`: o SHA-256 dos bytes da chave pública em SPKI DER (os mesmos que o `elo.pair` mandou em base64), em hex minúsculo. O Windows faz a mesma conta com a chave dele e compara. O vetor comum é o `tauri/core/src/elo/windows-hello-sha256.txt`, lido pelos testes do Swift e do Rust;
  - **sem o campo:** um Mac de antes. Os Ajustes do Windows dizem o de sempre.

**Aprovar uma ação.**
1. O Windows manda `elo.challenge` com a `action` e os `args` que vai pedir. O Mac confere os `args` como no pedido de verdade (forma, existência, preset, pasta, canal; num build, as portas do §3 do `SECURITY.md`) e devolve:
   - `nonce`: 32 bytes aleatórios em **base64url sem `=`** (43 caracteres), que vale **uma vez, por 2 minutos**, e só pra essa ação com esses `args`;
   - `summary`: as linhas que a Bridge do Windows mostra antes de pedir o Hello, em português (num build: repo, commit e comando, que vêm do Mac).
   - `signed`: as linhas que o Mac põe no texto assinado depois dos args, já prontas (`nome:valor`) e na ordem do texto; `[]` quando não há (T3397). Hoje: `mac.name` num `session.start` sem `name`, `mac.trust` quando o sim vale também pra confiar na pasta padrão (§4), nessa ordem, e `repo`, `commit` e `command` num build.
2. **A Bridge do Windows mostra o `summary` e só então pede o Windows Hello**, porque a caixa do Hello não mostra o que assina. Ela assina este texto, em UTF-8, com `\n` no fim de cada linha:
   ```
   kiwibridge-elo-action-v1
   action:<ação>
   <arg>:<valor>
   nonce:<nonce>
   ```
   - O valor é a string que chegou, **exatamente igual**, sem normalizar (nada de NFC/NFD nem de resolver link). Um valor com `\n` ou outro caractere de controle já é `bad_args` no `elo.challenge`.
   - Uma linha por arg, em **ordem dos bytes do nome** (`folder` < `message.sha256` < `name` < `preset` < `project`), pra Rust e Swift ordenarem igual. Arg opcional ausente não tem linha. O `mac.resume` não tem nenhuma; o `mac.park` só tem a `now:true` ou `now:false` quando o pedido traz o `now` (T5733; o vetor comum é o `tauri/core/src/elo/signed-park-now.txt`, que os testes do Rust e do Swift leem).
   - A `message` entra como `message.sha256:<SHA-256 dos bytes UTF-8 recebidos, 64 hex minúsculos>`, não o texto inteiro. **Sem mensagem, a linha é `message:none`**, em vez de faltar: quem assina "sem mensagem" assina isso. Os vetores comuns são o `signed-start.txt` e o `signed-start-no-message.txt`. No `session.message` a linha é a mesma, junto da `session:` (`signed-message.txt`).
   - **Sem `project`, a linha é `folder:default`** no lugar da `project:`, em vez de faltar. O vetor comum é o `signed-start-default-folder.txt`, com a `mac.name` e a `mac.trust`.
   - **A resposta do `elo.challenge` de um `session.start` ou `session.message` traz a mensagem num campo próprio, `message`**, igual ao que chegou (ausente quando não há), e nunca numa linha do `summary`: o `summary` achata quebra de linha, e uma mensagem com "Preset: …" se passaria por linha do Mac. O Windows compara com o que mandou e, se diferir, não assina. No cartão ela aparece **inteira**, num bloco separado, com título, as quebras de linha, o total de caracteres e rolagem à vista. Nunca é cortada.
   - Depois dos args entram as linhas do `signed` do challenge, cada uma como veio, na ordem em que veio. O Mac monta as dele com a mesma função do texto (`Elo.Line.text`), então as duas pontas não divergem. Num build, são `repo:`, `commit:` (40 hex) e `command:`. Num `session.start` sem `name`, é `mac.name:` com o nome que o Mac escolheu e mostrou no `summary`: se esse nome mudar entre o challenge e o pedido (outra sessão o tomou), o texto não bate e o pedido volta `not_allowed`. A `mac.trust:default-folder` segue a mesma regra: se a pasta deixou de cumprir as condições do §4, o texto não bate.
3. Manda o pedido com `"approval":{"key","nonce","signature"}` (`signature` em base64 padrão). O Mac remonta o texto **com os `args` do pedido conferidos e os dados dele**, nunca com um texto do Windows, confere a assinatura (RSA PKCS#1 v1.5 com SHA-256) com a chave registrada, gasta o `nonce` e só então roda.

**No Windows (T4863), quem pede a digital é o cartão, não o Mac.** O cartão tem como título a ação nas palavras do Windows, montada por quem pediu (`what`, por exemplo "Trazer @b1 pra cá"); o `summary` do Mac vem embaixo, só como detalhe. O texto assinado é sempre o do passo 2, montado no Windows: o `summary` nunca entra nele, então um Mac que mente no `summary` não faz a pessoa assinar outra coisa. O Windows também se recusa a assinar um `challenge` com linha do `signed` cujo nome seja `action`, `nonce` ou o de um arg do pedido: quem lê o que assinou nunca vê, por exemplo, dois `session:` (o Mac só manda o `mac.name` e o `mac.trust`, que não colidem). Uma linha `mac.` que o Windows não conhece também não é assinada (T12790). O Windows dá 110 s pra aprovar (o `nonce` vale 120 s): passou disso, ele larga o pedido de aprovação, o cartão fecha, e nada é mandado. Uma recusa também não manda nada.

O `elo.challenge` é livre, então o Mac guarda **no máximo 8 `nonce` abertos** por conexão (o mais velho sai quando chega o 9º) e apaga todos quando a conexão cai.

Assinatura errada, `nonce` vencido, já usado ou de outra ação ou outros `args`, chave não registrada, ou pedido que muda algo sem `approval`: `not_allowed`, e nada roda.

**O algoritmo ainda é uma suposição:** a documentação do `RequestSignAsync` não diz qual é, e o RSA 2048 com PKCS#1 v1.5 e SHA-256 (o Windows faz o hash dos dados) é o que os exemplos usam. O runner do CI não tem Windows Hello. Antes do PR das chaves, um teste ao vivo de uma linha no Windows, com o ok do dono, confirma o algoritmo.

## 6. O que fica de fora de propósito

- **Comando livre, arquivo livre, ler tela de sessão:** não existem no elo. Mandar texto a uma sessão só existe como `session.message`, com o Windows Hello (T12656).
- **Credenciais:** nada de chave, token ou convite que esteja no Mac sai pelo elo. A única volta é a da mensagem, no `elo.challenge` (§5): é o texto que o próprio Windows acabou de mandar. O `mac.seats` não traz tokens.
- **Mudar Ajustes, presets ou a lista de pastas do Mac:** só no Mac.
- **O Windows chamar o Mac sem a Bridge do Mac aberta:** não dá. É o limite que o spec aceita.

## 7. Em quem o Mac confia

O elo entra no Windows pela mesma sessão `ssh` de admin de hoje (§1 do `SECURITY.md`). Do lado do Windows, **qualquer programa que roda como o usuário do Windows** consegue falar no pipe, criar o pipe antes da Bridge (com ela fechada), ou clicar na Bridge do Windows. **Os agentes do Windows também são programas desse usuário**, e os ⚡ rodam comando sem perguntar (#3118). O `SECURITY.md` diz que agentes pedem, nunca mandam.

Por isso a defesa está no Mac (escolha do dono, #3144):
- as leituras são livres, e não trazem token, chave nem convite;
- **toda ação que muda algo pede o Windows Hello**, com o texto remontado pelo Mac e um `nonce` de uso único: um agente consegue pedir, mas só a pessoa na frente do Windows aprova;
- e, depois disso, as travas de cada ação: a lista fechada, o preset marcado, as pastas dos projetos, o canal que o Mac conhece, o "Ponte ao vivo", o "nunca sai daqui", e o aceite dos avisos só com o "sim" da pessoa.

O que sobra: a caixa do Windows Hello não mostra o que assina, então quem garante o que vai rodar é o `summary` na tela da Bridge do Windows. Um programa que controla a tela do Windows consegue mostrar um resumo e pedir a assinatura de outro; o Hello ainda pede a pessoa, mas ela confia no que vê. E o Windows Hello aceita PIN, não só biometria.

Cada ação que muda algo entra no histórico do Mac com "pelo Windows".

**Log (spec #2988):** uma linha do elo nunca vai inteira pro log, de nenhum dos dois lados. O log leva só o `type`, o `id`, a `action` e o `code` do erro. A mensagem (inicial ou a um agente que já roda) não entra em log nem em disco da Bridge, de nenhum dos dois lados: nem a do pedido, nem a da resposta do `elo.challenge`, nem um erro do `claude` que a repita. Um teste passa um texto marcado pelos caminhos de verdade e o procura nos dois logs.

## 8. O que muda no `SECURITY.md` (no PR que liga o elo)

- §1: a porta continua do lado do Mac, mas o Windows passa a pedir, e uma sessão `ssh` de admin fica aberta enquanto o elo está ligado.
- §3.6: além do Touch ID, o Windows Hello, que aceita PIN e cuja caixa não mostra o que assina.
- §5: os `args` do elo são texto de fora, conferidos como o resto; a mensagem inicial é texto livre, aprovada inteira no Windows Hello.
- §6: o `elo-keys.json` (`600`).
- §8: os limites do §7 deste arquivo.

## 9. Onde está no código

**Lado do Windows** (Bridge em Tauri): `tauri/core/src/elo/` (T3492), o cliente do protocolo, o texto assinado e o código do registro. O `moves.rs` (T4863) é o executor das cinco ações que mudam o Mac pelo Windows (`MacMove`), e o `approver.rs` é a fronteira com o cartão do Windows Hello (`Approver`). Ele monta o texto com as linhas do `signed` do `elo.challenge` copiadas como vieram, antes do `nonce:`, e manda cada linha em ASCII. Ele lê o pipe o tempo todo, mesmo sem pedido aberto, então um elo parado percebe na hora que o relé caiu ou que o Mac mandou `bye`, e a tela deixa de dizer que está ligado (T4309). No app (T4471), o `EloLink` usa o mesmo pipe pra sempre (`connect`, elo, `disconnect`, de novo) e o rodapé mostra o estado: `nao-ligado` ("O Mac não está ligado ao Windows") enquanto o pipe espera o relé, inclusive entre o Mac sair e o próximo relé, `procurando` durante a apresentação e `ligado` depois dela. Se o `connect` ou o `disconnect` do pipe dá erro (por exemplo `ERROR_NO_DATA`, um relé que abriu e fechou antes do `connect`), o elo não para: solta o pipe e tenta de novo depois de 1 s, 2 s, 4 s… até 30 s, e volta a 1 s depois de um elo que ligou. No `--demo` o pipe nunca abre. O registro (T4483) fica nos Ajustes do Windows, no grupo "Conexão com o Mac": o `pairing.rs` reaproveita a chave da Bridge no Windows Hello e só cria uma quando falta ou num "Registrar de novo", manda pelo `elo.pair` com o nome `windows-hello` e mostra o código, que a pessoa confere no cartão do Mac. O "Tirar a chave" (T5454, `remove_key`) apaga a chave do Windows Hello deste Windows, depois de uma confirmação, e funciona com o elo desligado. O elo não tem uma ação pra isso, então o Mac não fica sabendo: a confirmação e o aviso depois dizem que a parte pública que ficou lá sozinha não aprova nada, e que ela sai nos Ajustes do Mac, em "Elo com o Windows". A aprovação (T4487) é o `Approvals`: um cartão por cima do app, com a janela vindo pra frente, o título nas palavras do Windows e o `summary` do Mac só como detalhe; com o sim, o Windows Hello assina o texto que o Windows montou (§5), e o cartão fecha quando o executor desiste, no prazo ou depois da resposta. O pipe com o DACL e o Windows Hello ficam no `tauri/win-sys`.

**Lado do Mac:**

- `BridgeCore/EloProtocol.swift` (T2975): as mensagens que chegam, os limites e a conferência estrita dos `args` de cada ação (campo a mais ou a menos é `bad_args`), inclusive os de dentro do `elo.challenge` e o `approval`.
- `BridgeCore/EloHandler.swift` (T2975): o que o Mac responde. `EloConversation` faz a apresentação, conta as linhas ruins seguidas e atende a lista; `EloOut` são as formas das respostas, sem token, link nem pasta de assento. Atende as leituras (`mac.status`, `mac.sessions`, `mac.seats`, `mac.history`, `mac.stuck`) e, com cada área ligada, as ações dela; só põe no `hello` o que atende. Uma ação sem área volta `unknown_action` ("ainda não atende").
- `BridgeCore/DefaultFolder.swift` (T12790): a pasta padrão que o `session.start` sem `project` usa e a conferência de quando a assinatura vale como confiança (§4). O `EloNonces` guarda o caminho aprovado junto do `nonce`.
- `BridgeCore/EloSessions.swift` e `EloConversation+Sessions.swift` (T3189): o `mac.presets`, o `session.start`, o `session.stop` e o `session.message` (§4). `EloSessionRules` confere as portas na ordem do §4 (preset existe → marcado → pasta da lista → lista de sessões lida → nome livre) e monta o `summary`; as linhas extras do `session.start` no texto assinado são o `mac.name`, quando o pedido vem sem `name` (§5), e a `mac.trust`, na pasta padrão ainda sem confiança (T12790). `LiveEloSessions` lê tudo do disco a cada `check` e de novo no `run`, e abre e para pelo `BackgroundSessions`, como a folha e o "Parar" do app. Os avisos do Claude Code seguem o `AutoAccept` (o "sim" ou "não" da primeira abertura): sem o "sim", um aviso vira `needs_person`.
- `BridgeCore/EloLink.swift` (T3188): o relé (`EloRelay`), o `ssh` de longa duração (`ProcessEloTransport`, que escreve numa fila serial própria, uma linha inteira por vez e em ASCII (`EloRelay.asciiOnly`), e ao fechar espera até 3 s o `ssh` sair sozinho pra não perder a última linha; o `SIGTERM` não passa por essa fila, pra não esperar atrás de uma escrita presa), o leitor de linhas que para de guardar ao passar de 64 KiB (`EloLineReader`), e o `EloLink`, que fala primeiro, atende um pedido por vez na ordem, responde `busy` ao 9º que espera e religa esperando 2 s, 4 s… até 60 s (volta a 2 s depois de uma conexão que chegou ao `hello`). `LiveEloMac` liga as leituras às peças do Mac. Testado com um transporte falso e com `/bin/cat`.
- `BridgeCore/EloMoves.swift` e `EloConversation+Moves.swift` (T3190): `mac.park`, `mac.resume`, `crossing.toWindows` e `crossing.toMac`. O `EloMoves.check` confere sem mudar nada e devolve o `summary`:
  - `mac.park` e `mac.resume` dizem quantas sessões param ou voltam; sem nenhuma, a resposta é `not_found`. Com o `now`, o `summary` diz que param já, sem esperar um ponto seguro, e o `AppEloMoves` roda o `parkMac` com esse `now` (T5733).
  - Na travessia, ele confere a forma do id, o "Ponte ao vivo" (travado: `not_allowed` com a frase da Ponte), a sessão no lado certo (`not_found`) e o "nunca sai daqui" (ou a lista que não abre: ninguém atravessa).
  - O `run` confere de novo e roda. Cada passo vira um `event` (`step`, `done`, `of`) antes da resposta, pelo `emit` que o `EloLink` passa ao `receive`.
  - No app, o `AppEloMoves` chama as mesmas peças dos botões: `MacParker` pelo `parkMac`, `resumeMac`, `cross` e `sendBack` do serviço.
  - O `EloMoves.run` põe o sinal de vida (§2) em volta de toda ação: o `EloHeartbeat` guarda o último `event` e o repete a cada `EloMoves.heartbeat` (30 s) de silêncio. O `sleep` é injetado, e os testes (`EloHeartbeatTests`) avançam o tempo na mão. Depois da resposta, ele não manda mais nada (T4444). O `EloParkProgress` traduz os `ParkEvent` do `MacParker` (inclusive o `.turnEnded`, quando o turno de uma sessão acaba) nos `event` do `mac.park`.
  - A tela e o elo nunca mexem ao mesmo tempo: o `MacBusy` junta a troca de modo, o desligar ou religar, a travessia da tela e o move do elo (`AppModel.eloMove`). O elo recusa com `busy` enquanto a tela mexe, e os botões da Ponte, o "Desligar tudo" e a troca de modo ficam parados enquanto o elo mexe.
  - Toda ação daqui passa antes pelo portão do Windows Hello (T3191): o `checked(_:)` chama o `movesCheck`, e o `summary` é o que o Windows mostra antes de pedir a digital.
  - O `mac.park` pelo elo só estaciona o Mac. Ele não troca o modo do Windows como o "Desligar tudo" da tela, porque quem pede é o próprio Windows.
  - **O lote (`crossing.toWindowsBatch`, T6021):**
    - O texto assinado tem uma linha só pra lista, `sessions:<id1>,<id2>,…`, na ordem (os ids são UUID, sem vírgula). O vetor comum é o `tauri/core/src/elo/signed-batch.txt`.
    - O `EloMoves.check(batch:)` confere cada sessão como uma travessia sozinha e devolve uma linha de `summary` por agente. A primeira que não passa recusa o lote, dizendo qual ("Agente 2 de 3: …").
    - O `nonce` vale só pra aquela lista, naquela ordem. Uma sessão a mais, a menos ou trocada não confere a assinatura, e nada roda.
    - O `EloMoves.run(batch:)` roda uma travessia de cada vez, e cada uma confere de novo. Um `EloHeartbeat` só cobre o lote inteiro, inclusive o intervalo entre uma travessia e a próxima. Cada `event` leva `agent` e `agents` (o primeiro de cada agente é o `trabalhando`).
    - Entre duas travessias, a tela do Mac pode começar uma ação própria. Aí a próxima travessia sai `failed` com o `busy`, e as que faltam saem `notTried`.
- `BridgeCore/EloSettings.swift` (T4666): o `mac.settings`. O `EloMac` devolve os ajustes com os caminhos (`MacSettings`), e o `EloOut.Settings` reduz cada um ao nome da pasta antes de sair, em ordem; o `LiveEloMac` lê o `LiveCrossingSwitch`, o `StayHereStore` e o `ProjectFoldersStore`. O `EloOut.WindowsHello` (T7897) é o resumo da chave `windows-hello` do `EloKeyStore`, que o `EloConversation` põe na resposta.
- `BridgeCore/EloSwitch.swift` (T3188): o interruptor "Elo com o Windows" dos Ajustes (desligado de fábrica) e a frase de cada estado.
- `BridgeCore/EloApproval.swift` (T3191): o texto assinado (`EloApproval.body`/`text`, args em ordem dos bytes do nome, `message.sha256`, as linhas do Mac depois), o `nonce` (32 bytes em base64url) e os `nonce` abertos (`EloNonces`: 8 por conexão, 2 min, presos ao texto, gastos na primeira tentativa, certa ou errada). `Elo.Checked` é o que a área devolve: o `summary` e as linhas extras do texto.
- `BridgeCore/EloKeys.swift` (T3191): o `elo-keys.json` (`EloKeyStore`, `600`; só chave pública) e a conferência RSA (`EloRSA`: só SPKI de RSA de 2048 a 4096 bits, sem byte a mais).
- `BridgeCore/EloPairing.swift` e `EloConversation+Pairing.swift` (T3331): o `elo.pair`. A conta do código (`EloPairCode`), o cartão aberto (`EloPairings`: um por vez, dois juntos fecham os dois, 5 min, `accept` grava a chave, `decline` e `expire` fecham) e a resposta com o `pairNonce`. No app, `AppModel+Pairing.swift` pede o Touch ID e `EloPairSheet.swift` é o cartão; os Ajustes listam e tiram as chaves.
- `BridgeCore/EloConversation+Approval.swift` (T3191): o portão. `checked(_:)` pergunta à área de cada ação (uma linha por área); `challenge` devolve o `nonce` e o `summary`; `approval` roda antes do `switch` de toda ação que muda algo e devolve o `Checked` aprovado, que a área recebe no `run` (o `refusal` é ele, só com a falha) e só deixa passar com `approval`, área concordando de novo, `nonce` certo e assinatura certa.
