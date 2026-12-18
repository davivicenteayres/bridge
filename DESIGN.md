# DESIGN.md

A fonte da verdade de como a Bridge parece e fala. O desenho aprovado está em [`docs/design/bridge2/`](docs/design/bridge2/README.md) (protótipos em HTML, 1440×900, com uma imagem de cada tela); este arquivo diz como ele vira SwiftUI. Mudança visual ou de texto que foge daqui atualiza este arquivo no mesmo PR.

Fontes no código: `Sources/KiwiBridge/CharacterFace.swift` (personagens e cores dos papéis), `RootView.swift` (abas e rodapé), `BridgeView.swift` (a Ponte), `AgentsView.swift` (a lista), `BridgeCore/Characters.swift` e `docs/design/bridge2/personagens.json` (os desenhos).

## 1. Identidade numa linha

Um app do macOS 26, com o vidro do sistema (Liquid Glass) e os personagens do Kiwi Channels. Fala do ponto de vista de quem está no Mac, em português, sem termo de máquina. Cor quer dizer estado, nunca enfeite.

## 2. Estrutura

- **Abas no topo**, em cápsula de vidro, sem barra lateral: `Agentes` · `Ponte` · `Presets` · `Pedidos` · `Histórico` · `Ajustes`. O app abre em `Agentes`.
- **Rodapé:** o estado da conexão com o Windows ("Windows · conectado · visto agora"), o selo "Demonstração" no `--demo` e o selo "Channels conectado" quando há Kiwi Channels. Fica direto sobre o fundo, sem faixa nem linha.
- **Sem linha divisória** embaixo das abas nem em cima do rodapé (o dono, #2924): o fundo roxo vai inteiro até as abas, parado ou rolando. O que rola por baixo das abas e do rodapé some num esmaecido de 24 pontos (`EdgeFade`, a máscara da rolagem no `RootView`), no lugar da borda da barra da janela e do efeito de borda da rolagem, que ficam desligados.
- **Menu da barra:** ícone em modelo (preto no transparente, `Resources/menubar.png`), com o estado e os botões "Liberar o Windows" e "Religar o Windows".
- **Um cartão por computador.** Cada um com o desenho do tipo dele, dos SF Symbols (`laptopcomputer`, `desktopcomputer`, `pc`, `server.rack`, `cloud`). Nunca o logo da Apple nem da Microsoft. O computador onde a pessoa está leva o selo "você está aqui".

## 3. Vidro, forma e tipo

- **Vidro:** `glassEffect` do SwiftUI nos cartões e nas cápsulas, nunca um desfoque feito à mão. Cantos: `20` nos cartões grandes, `18` nos cartões de computador, `16` e `12` nos menores; cápsula (`.capsule`) nas abas, selos e botões.
- **Nada de faixa de material na largura toda** (`.ultraThinMaterial` atrás de uma barra): a beirada dela vira linha. Barra e rodapé ficam sobre o fundo; se um texto precisar de apoio, ganha uma cápsula de vidro pequena.
- **Vidro com estado:** `.regular.tint(cor.opacity(…))` só quando o cartão diz um estado (o pedido de build na fase dele, a troca que deu certo ou falhou, o agente selecionado).
- **Botões:** cápsula; o principal da tela é um só e diz quantos agentes vão ("Mandar 3 pro Windows").
- **Tipo:** a fonte do sistema. Título da tela em `.largeTitle`, títulos de cartão em `.title`/`.headline`, texto de apoio em `.callout`, legendas e avisos em `.caption`. `.monospaced` só pra coisa de máquina que a pessoa copia (um comando, um commit).
- **Cores do texto:** as semânticas do sistema (`.primary`, `.secondary`, `.tertiary`), nunca um cinza fixo. O app segue o tema do sistema, claro ou escuro.

## 4. Cor quer dizer estado

| Estado | Cor |
|---|---|
| Certo, ligado, "você está aqui", trabalhando | `.green` |
| Aviso, precisa de você, esperando a pessoa | `.orange` |
| Erro, falhou | `.red` |
| Selo do Kiwi Channels | `#C4B5FD`, fundo na mesma cor a 14% |

Hex fixo só existe em dois lugares: as cores dos papéis (§5) e o selo do Channels. O resto vem do sistema.

## 5. Personagens

São os do Kiwi Channels: os mesmos desenhos (caixa 100×100, olhos recortados no corpo), lidos de `personagens.json`. O papel vem das palavras do `ccd` ou do nome da aba (`b1`, `rev`, `lead`).

| Papel | Personagem | Escuro | Claro |
|---|---|---|---|
| Lead | gato | `#FFD43B` | `#9A7400` |
| Builder | fantasma | `#FF9F43` | `#C75A00` |
| Reviewer | escudo | `#B48CFF` | `#7A4FD6` |
| Bug hunter | aranha | `#FF6B6B` | `#D1342A` |
| Explorer | lupa | `#5B9BFF` | `#2F6FE4` |
| Releaser | foguete | `#38D9A9` | `#0F8A78` |
| Sem papel | balão de conversa | `#A6ADBB` | `#6B7280` |

O fundo da ficha é a cor do papel a 12%. O estado aparece no personagem:

| Estado | No personagem | Na lista |
|---|---|---|
| trabalhando | olhos abertos | "trabalhando" |
| precisa de você | olhos abertos e um **!** laranja ao lado | "precisa de você" |
| descansando | olhos fechados | "descansando" |
| atravessando | contorno tracejado, personagem apagado | "atravessando…" |

Quando o Channels diz onde está o pedido ou a tarefa do agente, a linha ganha um botão de vidro com o balão de conversa (`bubble.left.and.text.bubble.right`): "Abrir a pergunta #57 no Channels" ou "Abrir a tarefa T12 no Channels". O selo "precisa de você" abre o mesmo pedido. Sem essa informação o botão não aparece, e o selo abre só o app.

Embaixo dos agentes de cada computador vem o bloco **"Em segundo plano"**, com as sessões que rodam sem janela: nome, pasta e um selo com o estado ("trabalhando" em verde, "precisa de você" em laranja, "esperando", "dormindo" e "parada" em cinza, "falhou" em vermelho). "Dormindo" é normal, não é erro. No Mac, o botão do terminal abre a sessão no terminal padrão; no Windows, o botão copia o comando pra colar lá. Na Bridge do Windows (T5451), uma sessão com assento no Channels mostra o personagem do papel, o @nome (com o canal ao passar o mouse) e a tarefa, ou "sem tarefa"; quando o Channels diz que ela espera uma decisão da pessoa, o selo vira "precisa de você", em laranja, com a frase de onde ela espera, e o personagem ganha o **!**. Sem o app do Channels no Windows, não há botão de abrir o pedido. Na Bridge do Windows (T5457), cada sessão em segundo plano tem também "Abrir no terminal", antes do "Copiar comando", que abre a sessão no terminal padrão do Windows; uma sessão estacionada não tem o botão. Quando os botões não cabem ao lado do nome, da tarefa e do selo, eles descem juntos pra uma linha só deles, à direita, e nenhum rótulo quebra. O bloco só aparece quando há sessão ou um problema pra contar.

As sessões que alguém abriu numa janela de terminal do Mac ficam no bloco **"Abertas num terminal"**, com o selo cinza **"no terminal"** (ícone `terminal`) do lado do estado. Na Ponte, elas aparecem no cartão do Mac, depois das sessões em segundo plano, com o personagem do papel e o mesmo selo embaixo da tarefa. Não atravessam: a Bridge não move uma sessão presa numa janela sem fechar a janela.

No Mac, cada sessão do bloco **"Abertas num terminal"** ganha o botão de vidro com o ícone `terminal`: **"Ir pro terminal"** (só o ícone quando a linha mostra a tarefa). Ele traz pra frente a janela e a aba onde a sessão roda: no Terminal e no iTerm2, a aba certa (pede a permissão de Automação na primeira vez); no Rex, a sessão e o bloco dela (mudar de sessão pede o Remote Control ligado no app do Rex; desligado, a linha diz isso); em outro terminal, só o app, e a linha diz "Nele eu não sei escolher a aba". Embaixo da linha, em letra pequena e cinza, vai o que deu errado: "Essa sessão fechou." (e a linha some na próxima olhada), a falta da permissão, ou a aba que não achou. No Windows não tem esse botão: lá a Bridge ainda não lista as sessões abertas num terminal, só as de segundo plano.

O botão **"Sessão +"** de cada computador abre a folha "Nova sessão no Mac" (ou "no Windows"): preset, pasta, nome (automático, do atalho do preset e da pasta) e o convite do canal. O botão principal diz "Abrir". O Claude Code pode parar em dois avisos: a pasta que ele ainda não conhece e, num preset com ⚡, o aviso do modo sem confirmação daquele computador. O que a folha faz depende da resposta à pergunta da primeira abertura. Com o sim, a Bridge aceita e abre sem mostrar nada. Com o não, a folha diz o que o aceite libera e oferece **"Confiar na pasta e abrir"** ou **"Aceitar o modo sem confirmação e abrir"** (no do ⚡, lembra que um preset sem o ⚡ não precisa dele). Se a Bridge não conseguir aceitar, a folha diz isso e oferece o passo no terminal: "Abrir no terminal pra aceitar" (no Windows, "Copiar o comando pra colar no PowerShell do Windows"), e o botão principal vira "Tentar de novo". Na pasta pessoal a folha diz que o Claude Code não guarda confiança pra ela e pede a pasta de um projeto. Na Bridge do Windows (Tauri, T5188), que já está no Windows, o passo no terminal mostra a linha do PowerShell na própria folha, selecionável, com o botão **"Copiar o comando"**; se a cópia falhar, a folha pede pra selecionar a linha e colar no PowerShell.

Na **primeira abertura**, antes de qualquer coisa, o app pergunta **"A Bridge pode aceitar sozinha os avisos do Claude Code?"**, explica os dois avisos e o que cada aceite libera, e dá dois botões: "Não, eu decido a cada vez" e "Sim, pode aceitar sozinha". Não fecha sem resposta e nenhum dos dois é o botão padrão do Enter. A mesma escolha fica em Ajustes, em "Sessões", como "Aceitar sozinha os avisos do Claude Code".

## 6. As palavras da tela

- **A máquina se chama "Windows"**, nunca "PC". O Mac é "Mac".
- **Nada de termo de máquina na tela:** sem "WSL", "ssh", "modo jogo" ou "modo código". O Windows está **livre** ou **trabalhando**. Os botões são **"Liberar o Windows"** e **"Religar o Windows"**; as mensagens de fim, "O Windows está livre · 26,6 GB livres de 31,8 GB" e "O Windows voltou ao trabalho: agentes retomados". Num erro, o detalhe técnico vai entre parênteses no fim ("o Windows não respondeu (ssh win, porta 2222)"). Só os Ajustes mostram as conexões como são.
- **Do ponto de vista de quem está no Mac:** "Trazer pra cá" (Windows → Mac) e "Mandar pro Windows" (Mac → Windows).
- **O botão diz quantos vão**, e a linha de baixo diz quem fica e por quê, completando "O b1 fica no Windows: …".
- **No Mac, quem está num terminal fica**, e a Ponte diz do mesmo jeito: "O b1 fica no Mac: está aberto num terminal." Com mais de três, ela conta: "7 agentes ficam no Mac: estão abertos num terminal." O cartão do Mac conta os dois tipos: "2 agentes · 7 no terminal · na tomada · 4,8 GB livres". "Nenhum agente aqui" só quando não há nenhum dos dois.
- **Sem limite de quantos vêm** (o dono, #2855 e #2860): a Ponte traz todos os agentes que podem atravessar, com ou sem tarefa. A memória livre do Mac aparece só como informação ("na tomada · 8,5 GB livres"). Fica no Windows só quem não pode atravessar ("nunca sai daqui", sem canal ou sem preset), com o motivo; com o Mac na bateria, ninguém vem e a Ponte diz por quê.
- **Preset que age sem pedir confirmação leva o selo ⚡**, visível antes de ligar o agente. Preset novo nasce sem ele.
- **Travessia presa** (T3031): um cartão laranja no topo da Ponte, "A travessia do b2 ficou no meio", com o último passo feito, o motivo e o botão de vidro **"Devolver ao Windows"** (com confirmação). A frase embaixo diz o que o botão faz e onde a conversa do Mac fica guardada se ela mudou nos dois lados; depois, uma linha diz como terminou e, se guardou, o caminho do arquivo.
- **Botão que o Windows apagou** (T3528): enquanto a Bridge do Windows mexe nos agentes do Mac pelo elo, "Trazer pra cá" e "Mandar pro Windows" ficam desligados, e a linha de baixo diz o que ele está fazendo e quando os botões voltam: "O Windows está estacionando os agentes do Mac. Os botões voltam quando ele terminar."
- **Erros dizem o que aconteceu e o que fazer**, numa frase, sem culpar a pessoa: "O Mac está na bateria. Ligue na tomada pra trazer agentes."
- Tempos e tamanhos no jeito brasileiro: "26,6 GB", "0,7 s", "há 3 min".

## 7. Demonstração e prints

Toda tela nova tem um caminho no `--demo` que chega nela sem tocar em computador nenhum, e uma parada (`--demo-hold`, `--demo-stall`…) pra tirar o print. As opções estão no [`README.md`](README.md#demonstração).

## 8. Ajustes

- **Um cartão de vidro por grupo**, no molde do Histórico e dos Presets: cantos 20, título do cartão em `.headline`, uma frase de apoio em `.callout` `.secondary` e as linhas separadas por uma divisória fina. Nada do cinza do formulário padrão do macOS. A tela rola inteira, na largura das outras abas, e nada fica atrás do rodapé.
- **Os grupos, nesta ordem:** "Sessões" ("Aceitar sozinha os avisos do Claude Code"), "Ponte" ("Ponte ao vivo (em teste)"), "Nunca sai daqui", "Pastas dos projetos", "Conexão com o Windows", "Elo com o Windows" ("A Bridge do Windows pode pedir coisas a este Mac", desligado de fábrica; ligado, uma frase embaixo diz onde o elo está: conectando, esperando a Bridge do Windows, ligado, ou quando tenta de novo; embaixo, as chaves do Windows Hello registradas, cada uma com "Tirar"), "No terminal" e "Log" (a pasta do log e o botão "Abrir o log", que mostra o arquivo no Finder).
- **Interruptor à direita**, com o nome à esquerda e uma frase embaixo dizendo o que ele liga. A explicação longa não vai na tela: "Saiba mais" abre a mesma da primeira abertura.
- **A conexão aparece como ela é** (`ssh windows`, em monoespaçado): é o único lugar da tela com termo de máquina (§6).
- "No terminal" diz numa frase o que dá pra fazer fora da Bridge (`claude agents`, `claude --resume`). Os textos ficam em `SettingsTexts`, com teste: curtos e sem o `win` de antes. Prints, claro e escuro, em `docs/design/ajustes/`.

## 9. A Bridge em Tauri (`tauri/`)

A mesma tela, no Windows e no Mac, em React (T2974). O que muda por não ser SwiftUI:
- **Vidro:** `backdrop-filter` (desfoque e saturação) com um fundo translúcido e um brilho de 1 px no alto do cartão. É o único desfoque feito à mão, porque a janela web não tem o `glassEffect`. Cantos e cápsulas seguem o §3.
- **Cores:** as do §4 e do §5, claras e escuras pelo `light-dark()` do CSS, seguindo o tema do sistema. O selo do Channels usa o `#C4B5FD` no escuro e o `#6D4FC9` no claro, porque o lilás claro some no fundo claro. Os textos de apoio são a cor do texto a 62% e a 40%, no lugar do `.secondary` e do `.tertiary`.
- **Desenhos dos computadores:** notebook e torre em traço, os mesmos do protótipo, já que no Windows não há SF Symbols. Nunca um logo.
- **Atalhos das abas:** Ctrl+1…6 no Windows, ⌘1…6 no Mac. As setas andam pela faixa das abas.
- **Ponto de vista:** de quem está naquele computador. No Windows, "Trazer pra cá" traz do Mac, e o rodapé fala do Mac.
- **Ajustes** (T3916): os mesmos grupos do §8, com a conexão como um grupo só ("Conexão com o Mac"). O que é do Mac ("Ponte", "Nunca sai daqui", "Pastas dos projetos") aparece sem interruptor, só com "Esse ajuste fica na Bridge do Mac.", porque a travessia e as travas dela rodam lá. Na Bridge do Windows com o elo ligado (T4666), os três grupos mostram o que o Mac tem, ainda sem interruptor. Logo embaixo do título vem uma linha só, "Muda no Mac" (com o dado velho, "Muda no Mac · visto há 3 min"; ao vivo não há idade, T5898); depois, a frase que explica o grupo, dita de um jeito que vale lida no Windows (na Ponte, "Liga de verdade a travessia dos agentes entre o Mac e o Windows, pelos botões da Ponte nas duas Bridges.", sem prometer o que ela faz com o "Só liberar" e o "Desligar tudo"; nas "Pastas dos projetos", "no Mac" em vez de "neste Mac"); depois, a linha "Ponte ao vivo" ("Ligada no Mac…"/"Desligada no Mac…"), uma linha por pasta do "nunca sai daqui" (só o nome) e uma por projeto, com o nome da pasta embaixo. Lista vazia diz em palavras ("Nenhuma pasta marcada no Mac."). A idade é a mesma dos cartões do Mac (§9): a linha fica em terciário e, com o dado velho ou o elo caído, vira o aviso com a idade e o motivo ("Muda no Mac · visto há 3 min · O elo com o Mac caiu."). Um Mac que não anuncia o `mac.settings` deixa a frase de antes. Do lado do Windows não há linha do `ssh`: quem abre a conexão é o Mac. "Saiba mais" abre a explicação da primeira abertura ali mesmo, embaixo da linha. A pergunta da primeira abertura (§5) é o cartão por cima de tudo, com os dois botões em cápsula comum (nenhum é o principal nem o do Enter), e só sai com uma resposta gravada. O grupo "Log" (T4418) mostra a pasta do log como se cola no sistema (`%LOCALAPPDATA%\Bridge\Logs` no Windows, `~/Library/Logs/Bridge` no Mac) e o botão "Abrir o log": no Mac ele mostra o arquivo no Finder, no Windows abre a pasta no Explorador de Arquivos. Se não abrir, o motivo aparece embaixo da pasta.
- **Bandeja do Windows** (T4764): fechar a janela não fecha a Bridge no Windows, como no Mac ela segue na barra de menus. O ícone fica na bandeja; o clique abre a janela, e o menu tem "Abrir a Bridge" e "Sair". No grupo "Conexão com o Mac" dos Ajustes, o interruptor "Abrir com o Windows" vem desligado; desligado, uma segunda frase diz o que se perde ("o Mac perde o elo quando o Windows reinicia") e sugere ligar. Aberta pelo Windows, a Bridge começa sem janela. Abrir a Bridge de novo (pelo menu Iniciar ou pelo atalho) com ela na bandeja traz a mesma janela de volta, sem subir outra. Na bandeja, a página também é escondida (não só a janela): ela sabe que não está à vista, para o que roda de tempo em tempo, e o WebView2 gasta menos; ao voltar, a página volta junto. Um pedido do Windows Hello que chega com a Bridge na bandeja traz a janela e a página de volta, com o cartão na tela. Na demonstração, `--demo --na-bandeja` também começa na bandeja (só esconde e mostra: o "Abrir com o Windows" e o registro seguem fora do `--demo`), e com `--demo-approval` o cartão de exemplo espera uns segundos antes de aparecer. Na Bridge em Tauri do Mac nada disso aparece: fechar a janela fecha.
- **O Mac visto do Windows** (T4590): na Bridge do Windows, o cartão do Mac (na aba Agentes e na Ponte) mostra o que o elo lê do Mac: as sessões com o personagem, o estado e o selo "no terminal"; na Ponte, os agentes com `@nome`, papel e tarefa. No cabeçalho, pílulas cinza com o que o Mac disse: "na tomada"/"na bateria", "tampa aberta"/"tampa fechada". O nome com "· N agentes" nunca quebra; se as pílulas não cabem ao lado, descem juntas pra uma linha só delas. Com o elo ao vivo não há linha de idade embaixo (T5898): um "visto há N s" que muda a cada volta faria o cartão redesenhar por cima do vidro sem parar. Com o dado velho ou o elo caído, aparece a linha de aviso ("visto há 3 min · O elo com o Mac caiu."), nunca o dado velho como se fosse de agora. Sem elo, o cartão diz "As sessões do Mac aparecem aqui quando as duas Bridges estiverem ligadas." e não mostra agente nenhum.
- **Cartão por cima de tudo** (a primeira pergunta, a aprovação do Windows Hello): um painel de vidro no meio, sobre a tela borrada, nunca texto solto por cima dela.
- **Botões que mudam o Mac pelo Windows** (T4864): só aparecem para o que o Mac anunciou e com o elo ao vivo, e cada clique abre o cartão do Windows Hello com o título dito pelo Windows. Na Ponte, "Trazer N pra cá" (com um só, "Trazer o @b1 pra cá") é o mesmo botão principal do Mac: abre um cartão por agente, em sequência, "Trazer @b1 pra cá (1 de 3)"; o primeiro que não vem (recusado, vencido, o Hello que falhou, o Mac que disse não, o elo que caiu) para os que faltam, e os que já vieram ficam. Na aba Agentes, o cartão do Mac tem "Parar" em cada sessão em segundo plano (as de um terminal ficam sem botão) e, no cabeçalho, "Desligar tudo" (com sessões) ou "Religar o Mac" (sem nenhuma); no cartão do Windows, "Mandar pro Mac" em cada sessão em segundo plano. Uma ação por vez: enquanto uma roda, os outros botões ficam desligados e a linha de baixo diz o passo ("2 de 3 · mudando (2/3)"); no fim, o resultado em verde ("Os 3 vieram pra cá.") ou o porquê em vermelho ("1 de 3 vieram pra cá. Recusado no Windows Hello: nada mudou no Mac.").
- **"＋ Sessão" no cartão do Mac** (T4865): na Bridge do Windows, a mesma cápsula "＋ Sessão" do cartão do Windows aparece no cabeçalho do cartão do Mac quando o elo está ao vivo, o Mac deixa abrir de fora algum preset e tem algum projeto; com o "Desligar tudo" ao lado, os dois ficam juntos à direita. Ela abre a folha "Nova sessão no Mac", no molde da do Mac: "Preset" (só os que o Mac abre de fora), "Projeto" (o nome, nunca o caminho), "Nome" ("automático"), "Apelido no canal" ("o do convite") e "Convite do canal", com a nota "É a primeira coisa que a sessão lê. A Bridge não guarda o convite.". O "Abrir" fica desligado até o convite e um nome e um apelido válidos, e passa pelo cartão do Windows Hello com o título "Abrir uma sessão <preset> em <projeto> no Mac", montado no Windows. Se abrir, a folha fecha e a frase do Mac aparece embaixo do cabeçalho; se não, a folha fica com o motivo. `--demo-start` abre a folha na demonstração (print `bridge-windows-start-<sha>.png`).
- **"Desligar tudo" do Mac pelo Windows** (T5733): como no Mac, o botão do cabeçalho do cartão do Mac não desliga direto. Ele abre o cartão vermelho "Desligar todos os agentes do Mac?", com o que para e o que fica ligado, e três botões: "Cancelar", "Desligar tudo" (espera um ponto seguro, pelo tempo que o Mac diz no `mac.status`; sem o número, a frase diz "um tempo") e "Desligar agora, sem esperar". A escolha vai pro cartão do Windows Hello, com o título "Desligar tudo no Mac" ou "Desligar tudo no Mac agora, sem esperar".
- **Liberar e religar o Windows** (T4065): no cartão do Windows da Ponte, só na Bridge do Windows. Com o Windows trabalhando, "Liberar o Windows" (o botão principal quando não há agente pra trazer; senão, "Só liberar o Windows", menor) abre as duas escolhas do Mac, "Estacionar quem está lá e liberar" e "Liberar agora, parando no meio", e uma confirmação com o mesmo texto do Mac, em que "Cancelar" fica com o foco. Com o Windows livre, só "Religar o Windows". Durante a troca, cada passo aparece com o estado e só "Cancelar" fica; no fim, a frase do núcleo, verde ou em vermelho.
- **Os agentes daqui na Ponte** (T5448): o cartão deste computador mostra as sessões de verdade, as mesmas da aba Agentes que estão em segundo plano e no meio do trabalho (trabalhando, esperando ou pedindo você). Uma sessão com assento no Channels (T5451) aparece como no cartão do Mac: o `@nome`, o personagem do papel e a tarefa embaixo ("sem tarefa" quando não tem), com o "!" quando o assento espera uma pessoa. Sem assento, vem o nome da sessão, o personagem que o nome dela diz, e a pasta do projeto embaixo, não "sem tarefa", porque ali não há tarefa nenhuma pra ler. Enquanto o núcleo olha, o cartão diz "Olhando as sessões…"; se não conseguir, diz o motivo em vermelho, e nunca mostra agente de exemplo. O nome do agente fica numa linha só: o boneco alarga até caber e, se ainda não couber, o nome é cortado com reticência e aparece inteiro ao parar o mouse em cima, como o `lineLimit(1)` da Bridge do Mac. Enquanto o cartão ainda olha as sessões, o "Liberar o Windows" fica desligado, porque a pergunta dele diz quantos agentes ficam estacionados; o "Religar o Windows" não depende da conta e segue ligado. Se a leitura falha, o "Liberar" fica ligado (liberar o Windows não pode ficar preso num `claude` que não responde), e a pergunta diz "Não consegui ver os agentes deste Windows. Liberar mesmo assim?", sem número. No `--demo`, as sessões são as da demonstração do núcleo, as mesmas da aba Agentes.
- **Enquanto as abas não têm o núcleo**, mostram dados de demonstração, e o rodapé diz "Demonstração". Os botões que ainda não fazem nada ficam desligados.
