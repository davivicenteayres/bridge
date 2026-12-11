# kiwibridge-gate

Protótipo do porteiro de build da KiwiBridge (T361, item 5 do spec #317, caminho decidido no T28/#348).

Mostra o Touch ID do macOS com o texto de um pedido e devolve aprovado ou negado.
Sem interface própria: só o diálogo do sistema.

## Uso

```sh
swift build -c release
.build/release/kiwibridge-gate "repo: kiwinotes · branch: t12-fix · task: T12 · comando: xcodebuild build"
echo "texto do pedido" | .build/release/kiwibridge-gate -
```

| Saída | Quando |
|---|---|
| `0` | aprovado (digital ou senha do Mac) |
| `1` | negado: cancelou, não conferiu, tempo esgotado, Touch ID travado/indisponível, sem tela |
| `2` | chamada errada (sem texto, opção desconhecida, texto vazio depois de limpo) |

Opções: `--timeout SEG` (1 a 600, padrão 120; depois disso nega sozinho), `--biometrics-only`
(sem a opção de senha), `--json` (`{"approved":false,"reason":"user_cancel",…}`), `-h`.

## Como funciona

- `LAContext.evaluatePolicy` com `.deviceOwnerAuthentication` (digital, com a senha do Mac como
  alternativa) ou `.deviceOwnerAuthenticationWithBiometrics` com `--biometrics-only`.
- **Fecha por padrão:** qualquer coisa que não seja uma aprovação explícita sai com 1.
- **Tempo:** ao estourar o `--timeout`, o contexto é invalidado e o diálogo some.
- **Texto limpo:** o pedido vem de um agente do Windows, então não é de confiança. Antes de ir pra
  tela, tira caracteres de controle e de formatação (inclusive U+202E, que inverte o texto, e os de
  largura zero), junta linhas em branco e corta em 12 linhas / 600 caracteres.
- No macOS o diálogo mostra "<programa> quer aprovar este pedido de build: …".

## Limites deste protótipo

- **Não é a barreira de segurança sozinho.** Quem roda o build (o app, no usuário `kiwibuild`) é que
  tem que chamar o porteiro e só seguir com saída 0; o agente que pede não pode ter como pular essa
  etapa. Isso é o T356.
- O texto mostrado é o que o chamador passou. No app, ele vai ser montado pelo próprio app a partir
  dos campos do pedido (repo, branch, commit, task, comando da lista fechada), não copiado do agente.
- Precisa rodar na sessão gráfica do dono; por `ssh` sem tela o resultado é `not_interactive` (1).
- O usuário `kiwibuild` fica fora daqui (precisa do admin do dono).

## Estrutura

- `Sources/KiwiBridgeGate`: biblioteca que o app vai reusar (`Gate`, `LocalAuthenticator`,
  `RequestText`, `ArgumentParser`).
- `Sources/kiwibridge-gate`: o executável, só lê argumentos/stdin e escreve a saída.
- `Tests/KiwiBridgeGateTests`: testes com um autenticador falso, sem abrir o Touch ID
  (`swift test`).
