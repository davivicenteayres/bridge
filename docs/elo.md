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
- **A Bridge do Windows é a dona do pipe.** Cria com `first_pipe_instance`, `reject_remote_clients` e `max_instances(1)`, e um DACL só com o usuário dela, sem herança (SDDL `D:P(A;;GA;;;<SID do usuário>)`).
  - Se outro programa já criou o nome, a Bridge do Windows não sobe o elo e diz isso na tela, sem tentar outro nome (o mesmo limite do §7).
  - Conferido no Windows (#3133): o relé roda no PowerShell 5.1 (o 7 não está instalado), a sessão `ssh` é elevada, e conferir o dono funciona. No Tauri, o DACL e o pipe com atributos de segurança são chamadas `unsafe`: ficam no crate `tauri/win-sys`, o único onde `unsafe` passa (#3140).
- **Caiu, o Mac religa**, esperando 2 s, 4 s, 8 s… até 60 s. A tela do Windows diz "O Mac não está ligado ao Windows" quando o pipe fica sem relé, como o spec pede.
- O Mac em modo jogo continua com o elo: ele é leve e é por ele que o Windows diz "voltei".
- **A porta continua do lado do Mac, mas quem pede passa a ser o Windows.** E fica uma sessão `ssh` de admin aberta no Windows o tempo todo, enquanto o elo estiver ligado (§1 do `SECURITY.md`).

## 2. As mensagens

UTF-8, **um objeto JSON por linha**, no máximo 64 KiB por linha. Linha maior, JSON inválido ou campo com tipo errado: o Mac responde `bad_message` (quando dá pra saber o `id`) e não roda nada. Três linhas inválidas seguidas derrubam a conexão.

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

**Ordem:** o Mac atende um pedido por vez, na ordem em que chegam. Com 8 na fila, o 9º volta `busy` na hora.

## 3. As ações (lista fechada)

Nada fora desta lista roda. Uma ação nova é uma mudança neste arquivo, no `SECURITY.md` e na versão do `hello`.

| Ação | `args` | O que faz no Mac |
|---|---|---|
| `mac.status` | `{}` | O que a Ponte mostra do Mac: tomada, tampa, monitor, memória, modo, versão da Bridge. |
| `mac.sessions` | `{}` | As sessões do Mac (segundo plano e terminal): id, nome, pasta, estado, desde quando. |
| `mac.seats` | `{}` | Quem é cada agente no Channels: canal, @nome, tarefa, estado. **Nunca token nem chave.** |
| `mac.presets` | `{}` | Os presets, cada um com `openFromOutside`. |
| `mac.history` | `{}` | O histórico do modo jogo. |
| `session.start` | `{"preset","folder","name"?,"join"}` | Abre uma sessão em segundo plano no Mac (§4). |
| `session.stop` | `{"session"}` | O "Parar" da linha (`SessionEnd`, com o assento segurado antes). Só sessão em segundo plano. |
| `mac.park` | `{}` | O "Desligar tudo" do Mac (`MacParker`). |
| `mac.resume` | `{}` | Religa o que o "Desligar tudo" estacionou. |
| `crossing.toWindows` | `{"session"}` | A Ponte manda essa sessão do Mac pro Windows (`CrossingEngine`). |
| `crossing.toMac` | `{"session"}` | A Ponte traz essa sessão do Windows pro Mac (a volta). |
| `build.challenge` | `{"request"}` | Começa a aprovação de um pedido de build pelo Windows Hello (§5). |
| `build.approve` | `{"request","nonce","key","signature"}` | O sim assinado (§5). |
| `build.deny` | `{"request"}` | Recusa o pedido. Recusar não precisa de assinatura. |
| `elo.pair` | `{"key","publicKey"}` | Pede pra registrar a chave do Windows Hello (§5). |

A travessia pelo elo passa pelas mesmas travas dos botões do Mac: o "Ponte ao vivo" (`LiveCrossingSwitch`, desligado de fábrica) e o "nunca sai daqui" das pastas (`StayHere`). Com qualquer uma fechando, a resposta é `not_allowed` com a frase que a Ponte do Mac mostraria.

Cada `session`/`request` é conferido pelo formato antes de qualquer coisa (id de sessão do Claude, UUID; pedido de build, o id do `kiwi`), e precisa existir no Mac naquela hora (`not_found`).

## 4. Abrir sessão pelo Windows

Regra do spec: **só com preset marcado "pode abrir de fora"**.

- O preset ganha `openFromOutside`, que nasce **desmarcado** em todo preset, inclusive nos 6 de fábrica, e num `presets.json` antigo sem o campo. A aba Presets mostra o interruptor "Pode abrir pelo Windows". Sem nenhum marcado, `session.start` sempre volta `not_allowed`.
- `folder` tem que ser uma das **Pastas dos projetos** dos Ajustes do Mac (a mesma lista da travessia). Pasta fora dela: `not_allowed`.
- `name` segue a regra de hoje (letras, números, `.`, `-`, `_`; sem repetir o de uma sessão rodando).
- **O convite não é texto livre** (#3132, #3136). Pelo elo, o primeiro prompt de uma sessão é sempre um convite do Kiwi, que o Mac monta. O Windows manda só as partes, em `join`: `{"room","nick","invite"}`.
  - `room`: 32 hexadecimais minúsculos, e **uma sala que o `kiwi` do Mac já conhece** (a Bridge já lê as salas). Senão um agente do Windows poria uma sessão do Mac num canal que ele mesmo criou e daria as instruções lá (#3139).
  - `nick`: letras minúsculas, números e `-`, até 32.
  - `invite`: o convite assinado, só `[A-Za-z0-9_-]`, até 4 096.
  - O Mac monta a linha `kiwi join <room> --nick <nick> --invite <invite>` e ela é o prompt inteiro. Parte fora da forma: `bad_args`. Sala que o `kiwi` do Mac não conhece: `not_allowed`. Como no convite colado no Mac (§5 do `SECURITY.md`), ele não é gravado nem vai pro log.
- **Os avisos do Claude Code (pasta não confiada, ⚡) seguem a resposta da primeira abertura** (escolha do dono, #3113). Com o "sim", a Bridge aceita sozinha também pelo elo, o que só chega aqui depois das duas portas de cima: preset marcado e pasta da lista. Com o "não", a sessão volta `needs_person`: "Essa sessão precisa de você no Mac pra aceitar o aviso." O botão da folha que aceita um aviso fica só no Mac.

## 5. Builds aprovados pelo Windows Hello

Escolha do dono (#2901): aprovar no Mac com Touch ID **ou** no Windows com Windows Hello. O Mac só aceita um sim assinado pela chave do Windows Hello que ele registrou.

**Registrar a chave (uma vez).** A Bridge do Windows cria uma chave no Windows Hello (`KeyCredentialManager`, RSA 2048) e manda `elo.pair`:
- `key`: o nome da chave, com a regra dos nomes de sessão (letras, números, `.`, `-`, `_`, até 64);
- `publicKey`: a chave pública em SPKI DER, em base64 padrão, pedida explicitamente com `RetrievePublicKey(X509SubjectPublicKeyInfo)`.

Só **depois** de receber a chave, o Mac responde ao `elo.pair` com um `pairNonce` (32 bytes aleatórios, base64url sem `=`). A Bridge do Mac mostra um cartão "A Bridge do Windows quer aprovar builds" com um código de 6 dígitos; a do Windows mostra o mesmo. **A conta do código:** SHA-256 dos bytes do SPKI DER seguidos dos 32 bytes do `pairNonce`, os 4 primeiros bytes do hash como inteiro sem sinal big-endian, módulo 1 000 000, com zeros à esquerda até 6 dígitos. Como o `pairNonce` só existe depois que a chave chegou, ninguém escolhe uma chave que dê o código de outra. A pessoa confere e aceita **no Mac, com Touch ID**. Só então a chave entra em `~/Library/Application Support/KiwiBridge/elo-keys.json` (`600`). Os Ajustes do Mac listam a chave e tiram.

**Aprovar.**
1. O Windows manda `build.challenge` com o pedido. O Mac confere o pedido pelas mesmas portas do §3 do `SECURITY.md` (assinatura do `kiwi`, validade, quem pede, lista fechada) e devolve o resumo (repo, commit, comando) e um `nonce` de 32 bytes aleatórios, em **base64url sem `=`** (43 caracteres), que vale **uma vez, por 2 minutos**. É essa mesma forma que entra no texto assinado.
2. A Bridge do Windows mostra o resumo e pede o Windows Hello pra assinar este texto (UTF-8, `\n` no fim de cada linha):
   ```
   kiwibridge-elo-build-approve-v1
   request:<id do pedido>
   repo:<repo>
   commit:<40 hex>
   command:<nome do comando>
   nonce:<nonce>
   ```
3. Manda `build.approve`. O Mac remonta o texto **com os dados dele**, não com os do Windows, confere a assinatura (RSA PKCS#1 v1.5 com SHA-256) com a chave registrada, gasta o `nonce` e segue pro build como se fosse o Touch ID.

A `signature` vem em base64 padrão. Assinatura errada, `nonce` vencido ou já usado, chave não registrada: `not_allowed`, e nada roda.

**O algoritmo ainda é uma suposição:** a documentação do `RequestSignAsync` não diz qual é, e o RSA 2048 com PKCS#1 v1.5 e SHA-256 (o Windows faz o hash dos dados) é o que os exemplos usam. O runner do CI não tem Windows Hello. Antes do PR das chaves, um teste ao vivo de uma linha no Windows, com o ok do dono, confirma o algoritmo.

## 6. O que fica de fora de propósito

- **Comando livre, arquivo livre, ler tela de sessão, mandar texto pra sessão:** não existem no elo.
- **Credenciais:** nada de chave, token ou convite volta pelo elo. O `mac.seats` não traz tokens.
- **Mudar Ajustes, presets ou a lista de pastas do Mac:** só no Mac.
- **O Windows chamar o Mac sem a Bridge do Mac aberta:** não dá. É o limite que o spec aceita.

## 7. Em quem o Mac confia

O elo entra no Windows pela mesma sessão `ssh` de admin de hoje (§1 do `SECURITY.md`). Do lado do Windows, **qualquer programa que roda como o usuário do Windows** consegue falar no pipe, ou clicar na Bridge do Windows. Por isso a defesa está no Mac: a lista fechada, o preset marcado, as pastas dos projetos, o aceite dos avisos só com o "sim" da pessoa, e o build só com a assinatura do Windows Hello, que pede a pessoa na frente do Windows. A caixa do Windows Hello não mostra o que assina; quem garante o que vai rodar é o resumo na tela da Bridge do Windows e o Mac remontando o texto com os dados dele.

Cada ação que muda algo (§3, da `session.start` pra baixo) entra no histórico do Mac com "pelo Windows".

**Log (spec #2988):** uma linha do elo nunca vai inteira pro log, de nenhum dos dois lados. O log leva só o `type`, o `id`, a `action` e o `code` do erro. O `session.start` leva o convite, e o convite não entra em log.

**[aberto] Um agente do Windows também é um programa desse usuário** (revisão #3118). Os agentes ⚡ do Windows rodam comando sem perguntar, então um agente com prompt injection consegue falar no pipe (ou criar o pipe antes da Bridge, com ela fechada) e pedir `session.stop`, `mac.park` ou uma travessia, que hoje só passam pela lista fechada. E pedir um `session.start` num preset ⚡ marcado, que com o "sim" da primeira abertura roda sem perguntar; o convite montado pelo Mac, numa sala que o Mac já conhece (§4), é o que impede que esse primeiro prompt seja qualquer coisa. O `SECURITY.md` diz que agentes pedem, nunca mandam. Decisão do dono:
- **A:** toda ação que muda algo no Mac pede o Windows Hello, pelo mesmo `challenge` → assinatura → `approve` do build, com o texto remontado pelo Mac (ação, sessão, `nonce`). As leituras ficam livres.
- **C:** um Windows Hello libera as ações que mudam algo por 15 minutos; depois disso, pede de novo.
- **B:** fica como está, e o §8 do `SECURITY.md` diz o que isso libera: um programa ou agente do Windows pode parar, estacionar e mover sessões do Mac, e abrir uma sessão ⚡ (num canal que o Mac já conhece) que roda sem perguntar.

## 8. O que muda no `SECURITY.md` (no PR que liga o elo)

- §1: a porta continua do lado do Mac, mas o Windows passa a pedir, e uma sessão `ssh` de admin fica aberta enquanto o elo está ligado.
- §3.6: além do Touch ID, o Windows Hello, que aceita PIN e cuja caixa não mostra o que assina.
- §5: os `args` do elo são texto de fora, conferidos como o resto.
- §6: o `elo-keys.json` (`600`).
- §8: os limites deste arquivo (§7): mesmo usuário no Windows, a caixa do Hello, a escolha A ou B.

## 9. Onde está no código (lado do Mac)

- `BridgeCore/EloProtocol.swift`: as mensagens (`Decodable`/`Encodable`), os limites e a conferência dos `args` de cada ação.
- `BridgeCore/EloLink.swift`: o `ssh` de longa duração, o relé e a religação. Testado com um transporte falso de linhas.
- `BridgeCore/EloHandler.swift`: a lista fechada, chamando as peças que já existem (`BackgroundSessions`, `SessionEnd`, `MacParker`, `CrossingEngine`, o portão de build).
- `BridgeCore/EloKeys.swift`: as chaves do Windows Hello, o `nonce` e a conferência da assinatura.
