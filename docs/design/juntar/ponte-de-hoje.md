# O que a Ponte faz hoje, e onde fica com a roda

**Regra: nada fica a mais cliques do que hoje.** A roda entra em cima. Por baixo fica sempre aberta a ponte com um computador, a do escolhido na roda. Ao abrir a aba, o escolhido é o outro computador de casa, e a parte de baixo é a Ponte de hoje, inteira.

**E nada sai da vista:** com a janela a 900 na altura mínima, no texto padrão e no Máximo, a ação principal da ponte de casa ("Trazer", "Mandar", "Liberar") vê-se sem rolar. Se não couber, a roda encolhe primeiro.

Sem nenhum computador juntado, a roda mostra os dois de casa e um lugar vazio com "Juntar computador".

## Fica por cima da roda, à vista sem clicar

Vale para todos os computadores, seja qual for o escolhido.

| Hoje | Mac | Windows |
|---|---|---|
| Título e frase do momento ("Seus agentes estão no Windows") | sim | sim |
| Problemas de uma recuperação ou de um cancelamento | sim | não existe |
| Passagem presa no meio | com "Devolver ao Windows" e a pergunta | só o aviso: devolve-se no Mac |
| Resultado de devolver uma passagem presa, com "Ok" | sim | não existe |

## Fica por baixo, na ponte de casa, aberta por padrão

| Hoje | Mac | Windows | Cliques hoje e depois |
|---|---|---|---|
| Os dois cartões, com estado, memória livre e agentes | sim | sim | 0 e 0 |
| Marca "no terminal" em quem não atravessa | sim | sim | 0 e 0 |
| Trazer os agentes para cá | sim, com Touch ID | sim, com Windows Hello | 1 e 1 |
| Mandar para o Windows quem veio de lá | sim | não existe | 1 e 1 |
| Quem fica, porquê, e que os arquivos não vão | sim | só quem fica | 0 e 0 |
| Passagem a meio: quem vai, quantos chegaram | com "Cancelar" e "Ver detalhes" | uma linha | 0 e 0 |
| Fim da passagem, com o motivo se falhou | com "Ok" | uma linha | 0 e 0 |
| Liberar o Windows, estacionando ou já, com pergunta | sim | sim | 3 e 3 |
| Religar o Windows | sim | sim | 1 e 1 |
| Andamento de liberar e religar | painel com passos | junto do botão | 0 e 0 |
| "Tentar de novo" sem resposta do outro | sim | não existe | 1 e 1 |
| Avisos: ponte desligada nos Ajustes, elo a trabalhar, tampa do Mac | sim | não existe | 0 e 0 |
| Fim do dia: "Desligar tudo" e "Retomar" | sim | sim | 2 e 2, 1 e 1 |
| Problemas lidos no Windows | sim | não existe | 0 e 0 |

"Automático: desligado. Fica pra uma fase seguinte." sai: não faz nada.

## Quando se escolhe outro computador na roda

A parte de baixo troca para os agentes dele (`HostPanel`): parar, mensagem, abrir, trazer pra cá e levar daqui. Liberar, religar e o fim do dia são só dos dois de casa e não aparecem ali.

**Com uma passagem de casa a correr,** escolher outro computador não a esconde: ela fica numa linha por cima, com quantos chegaram, "Cancelar" (no Mac) e "Ver".

## Quem chega à Ponte por outro caminho

O ícone da barra de menus, o ícone da bandeja e o fim do dia abrem a ponte de casa, mesmo que o escolhido fosse outro. A pergunta "Liberar o Windows?" pedida pela bandeja também.
