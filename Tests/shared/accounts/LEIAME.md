# O contrato entre a Bridge e o servidor das contas

`cases.json` tem bytes fixos, escritos por um programa à parte. O anfitrião do app e o servidor passam os mesmos casos. As chaves são inventadas e só servem aqui.

## Os pedidos

- `GET /v1/nonce` dá um nonce, que vale 60 segundos e uma vez.
- `POST /v1/<ação>` leva o corpo em JSON e três cabeçalhos: `x-bridge-from`, `x-bridge-nonce` e `x-bridge-signature`.
- Assina-se com a chave de identidade (Ed25519) este texto, com uma linha no fim: `kiwibridge-accounts-v1`, `server:`, `from:`, `action:`, `body:` (o SHA-256 do corpo) e `nonce:`.
- O servidor recusa um campo que não conhece.

## O que o app pode concluir

| Resposta | O que quer dizer |
|---|---|
| 200 | Foi feito. |
| 4xx com motivo | Este pedido não fez nada. O app diz porquê. |
| `usedNonce` | **Esta cópia** não fez nada, mas a primeira pode ter feito. É como não ter resposta. |
| 4xx sem um motivo que se leia | **Não se sabe,** como num 5xx. Pode vir de quem está no meio. |
| 5xx, ou sem resposta | **Não se sabe.** O app nunca diz que não foi feito. |

Em cada motivo, `app` é o que o app diz. O servidor só pode dizer os motivos desta lista: os que são só do app, como um número que não bate, não se aceitam dele. Um motivo fora da lista quer dizer que o app é antigo, e ele diz "Atualize a Bridge".

## As respostas boas

O app ignora um campo a mais, em qualquer lugar. Recusa um campo em falta ou de outro tipo, menos os que estão em `mayMiss`, que podem faltar ou vir a `null`.

`newer` tem palavras que o app ainda não conhece. Em `saysItIs`, lê-as como desconhecido e mostra o computador na mesma. O que ele manda é só `mac`, `windows` ou `linux`.

## A volta do navegador

O servidor manda o navegador para `http://127.0.0.1:<porta>/entered?pass=<64 algarismos>` ou `/entered?failed=<motivo>`. O app só aceita essas duas formas, sem mais nada, e só com `Host: 127.0.0.1:<porta>`.

## O servidor imitado

`tauri/fake-accounts` é só para testes. Dá as mesmas respostas, mas simplifica, e o que depender disto só se prova com o servidor a sério:

- `isLoose` e `hasNoOwner` são sempre falsos.
- Esquecer um computador não solta os outros do grupo.
- O login por código entra à primeira pergunta: nunca diz `notYet`.
- `deletedLater` marca a data, mas a conta nunca chega a acabar.
- Não tem limites nem planos.

## Mudar

`/v1` só cresce. O que muda de sentido vai para `/v2`. O servidor sai sempre antes do app.

- **Um "não" pode ganhar campos,** como um limite. O app antigo lê só o motivo.
- **Um `state` novo não nasce em `/v1`** para um pedido que já existe: o app antigo não saberia o que fazer. Vai num pedido novo, ou em `/v2`.
