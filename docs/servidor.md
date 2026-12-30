# O servidor da Bridge: o que só você pode fazer

A Bridge usa um servidor pequeno para os seus computadores se acharem e para passar dados quando eles não conseguem se ligar direto. Ele não lê o que passa. Este guia vai do zero até ele funcionar, e mostra como atualizar e como desfazer.

Os exemplos usam `contas.exemplo.com.br`. Troque pelo seu endereço.

## Antes de começar

- **Tempo:** conte com cerca de uma hora, mais a espera do DNS, que pode ir de minutos a algumas horas. É uma estimativa.
- **Tenha à mão:** um cartão para pagar o servidor, um domínio (ou o cartão para comprar um), o seu gestor de senhas e a conta do GitHub.
- **Você vai criar quatro coisas:** um servidor, um endereço, um app no GitHub e uma cópia de uma chave. O Google fica para depois, e tem a sua parte no fim.
- **Ligue a verificação em duas etapas** no fornecedor do servidor, em quem vende o domínio e no GitHub. Quem tomar uma dessas contas responde pelo servidor.
- **Use a app Terminal do Mac, não o Rex.** No Rex, um agente pode ler e escrever num painel seu, e este abre o servidor como administrador. Escreva `exit` no fim de cada visita.
- **Desligue o Handoff durante estes passos** (Ajustes do Sistema, Geral, AirDrop e Handoff). Com ele ligado, o que você copia passa para o seu iPhone e para os seus outros Macs.
- **Nunca cole um segredo num chat,** no canal ou numa conversa com um agente, e não peça a um agente para fazer estes passos por você. Quem entra no servidor lê os segredos, por isso nenhum agente recebe a chave de entrada dele.
- **Um segredo vai direto da página que o mostra para o instalador.** Ele não aparece na tela, e o instalador responde só com o número de letras.
- **O que é segredo:**

| O quê | É segredo? | Onde fica |
|---|---|---|
| Endereço, IP e Client IDs | não | podem aparecer |
| Client secret do GitHub (e, mais tarde, os dois do Google) | **sim** | só no servidor |
| Chave das contas (`account-key`) | **sim** | no servidor e no seu gestor de senhas |
| Chave da passagem (`relay-key`) | **sim** | só no servidor; não precisa de cópia |
| Chave de entrada (SSH) e a senha dela | **sim** | no seu Mac; a senha, no gestor de senhas |

## 1. O servidor

O servidor tem de ser só para isto: o instalador usa as portas da web e, ao desfazer, apaga o que pôs. Qualquer fornecedor serve, desde que tenha:

- **Sistema:** Ubuntu 26.04 ou 24.04, em x86 (Intel ou AMD, não ARM).
- **Tamanho:** 1 processador, 1 GB de memória, 20 GB de disco. No nosso ensaio de 30 de dezembro de 2026, os três serviços parados usaram perto de 15 MB, e a passagem, medida à parte com 50 ligações, 26 MB. O resto é folga para o sistema e para mais gente.
- **Tráfego:** 20 TB por mês incluídos. O servidor abranda a passagem para ficar por volta disso, mesmo no pior mês.
- **IPv4** próprio. IPv6 é opcional.

Um exemplo que cumpre isto é o CPX02 da Hetzner, em Helsinque: € 5,49 por mês, sem imposto, com IPv4 e 20 TB. Preço visto em 30 de dezembro de 2026.

**Crie primeiro a chave de entrada, no Mac.** Escolha uma senha e guarde-a no gestor de senhas. Não a guarde nas Chaves do Mac: assim nenhum programa entra no servidor sem você.

```sh
ssh-keygen -t ed25519 -f ~/.ssh/bridge-servidor
pbcopy < ~/.ssh/bridge-servidor.pub
```

O segundo comando copia a parte pública, que não é segredo. Cole-a no campo "SSH key" ao criar o servidor.

**No firewall do fornecedor, deixe entrar só isto:**

| Porta | Tipo | Para quê |
|---|---|---|
| 22 | TCP | você entrar |
| 80 | TCP | tirar e renovar o certificado |
| 443 | TCP | o login e a passagem |
| 7842 | **UDP** | dizer a cada computador o endereço dele |

A saída fica livre. Deixe desligadas as cópias automáticas do fornecedor: uma cópia antiga traria de volta contas já apagadas.

## 2. O endereço

Use um domínio seu, ou compre um. Basta um nome dentro dele, só para isto. Ligue a **renovação automática** e esconda os seus dados pessoais no registro: se o domínio caducar, quem o comprar responde pelo seu servidor.

| Registro | Nome | Valor |
|---|---|---|
| A | `contas` | o IPv4 do servidor |
| AAAA | `contas` | o IPv6 do servidor, só se ele tiver um |

Se o DNS for da Cloudflare, deixe em "DNS only" (nuvem cinza). Com a nuvem laranja a porta 7842 não passa.

O endereço fica gravado dentro do app. Mudá-lo depois obriga a lançar uma versão nova, por isso escolha um que você vá manter.

## 3. O app no GitHub

1. No GitHub, abra **Settings**, **Developer settings**, **GitHub Apps**, **New GitHub App**.
2. Preencha assim, e deixe o resto como está:

| Campo | Valor |
|---|---|
| GitHub App name | `Bridge` e algo seu; o nome é único no GitHub e aparece a quem entra |
| Homepage URL | a página do projeto |
| Callback URL | `https://contas.exemplo.com.br/back/github` |
| Expire user authorization tokens | marcado |
| Request user authorization (OAuth) during installation | desmarcado |
| Enable Device Flow | **marcado** |
| Webhook, Active | **desmarcado** |
| Permissions | nenhuma: tudo em "No access" |
| Where can this GitHub App be installed? | **Any account** |

3. Clique em **Create GitHub App**. A página mostra o **Client ID**. Não é o "App ID".
4. **Deixe a página aberta** e só clique em **Generate a new client secret** no passo 4. O GitHub mostra o segredo uma vez.

"Any account" não abre a porta: quem entra é decidido pela lista do servidor. O app não pede acesso a nenhum repositório. Se a página pedir uma "private key", ignore: não usamos.

## 4. Instalar

Entre no servidor, do Terminal do Mac:

```sh
ssh -i ~/.ssh/bridge-servidor -o AddKeysToAgent=no -o UseKeychain=no -o IdentitiesOnly=yes root@contas.exemplo.com.br
```

As três opções impedem o Mac de guardar a chave aberta para outros programas.

**Na primeira vez ele mostra uma impressão digital e pergunta se você confia.** Não responda logo. Abra o servidor na consola do site do fornecedor e compare:

1. **Sem entrar:** no primeiro arranque, o Ubuntu escreve as impressões na consola, debaixo de `SSH HOST KEY FINGERPRINTS`. Procure a linha que acaba em `(ED25519)`.
2. **Se a linha já não estiver à vista:** peça ao fornecedor uma senha nova de root (na Hetzner, em "Rescue", "Reset Root Password"), entre com ela na consola e rode a primeira linha. A segunda desliga a senha outra vez; você continua a entrar com a chave.

```sh
ssh-keygen -lf /etc/ssh/ssh_host_ed25519_key.pub
passwd -l root
```

Só escreva `yes` se as letras depois de `SHA256:` forem iguais. Se não forem, escreva `no` e pare: pode ser outro servidor a fazer-se passar pelo seu.

Baixe o pacote, confira e só então abra. A versão e a soma são as da release:

```sh
curl -fLO https://github.com/davivicenteayres/bridge/releases/download/VERSAO/bridge-servidor.tar.gz
echo "SOMA  bridge-servidor.tar.gz" | sha256sum -c && tar -xzf bridge-servidor.tar.gz
```

Tem de aparecer `bridge-servidor.tar.gz: OK`. Se aparecer `FAILED`, pare: nada foi aberto nem instalado.

```sh
sudo ./bridge-servidor/bridge-servidor instalar
```

| O que ele pede | O que você faz |
|---|---|
| O endereço | escreve `contas.exemplo.com.br` |
| GitHub, Client ID e secret | copia da página do passo 3 |
| Ligar já a entrada com o Google? | `nao` |
| Você já tem uma cópia da chave das contas? | `nao`; só é `sim` quando você troca de máquina |

Nada do que você cola aparece. Ele responde, por exemplo, `Certo: Client ID com 20 letras, Client secret com 40.` As duas chaves ele cria sozinho.

No fim aparecem cinco linhas a começar por `certo` e a palavra `Pronto.`

- **Se parar no meio,** rode o mesmo comando. Ele continua de onde ficou e não pede de novo o que já gravou.
- **Para conferir em qualquer dia, sem mudar nada:** `sudo bridge-servidor ver`
- **Limpe a área de transferência no fim,** no Mac: `pbcopy < /dev/null`. Se você usa um programa que guarda tudo o que copia, apague também lá.

## 5. A cópia da chave das contas

O servidor não guarda o número da sua conta do GitHub ou do Google: guarda-o baralhado com esta chave. **Se o servidor e a chave se perderem, ele deixa de reconhecer todas as contas,** e cada pessoa entra como se fosse a primeira vez. Os computadores já juntados continuam juntados.

A chave sozinha não chega para recuperar as contas de um servidor perdido, porque não fazemos cópia delas. Ela serve quando o disco se salva, ou quando você muda de máquina.

**No Mac,** isto leva a chave direto para a área de transferência, sem a mostrar nem a gravar num arquivo:

```sh
ssh -i ~/.ssh/bridge-servidor -o AddKeysToAgent=no -o UseKeychain=no -o IdentitiesOnly=yes root@contas.exemplo.com.br cat /etc/bridge-accounts/account-key | pbcopy
```

1. Cole-a no gestor de senhas, com o nome "Bridge, chave das contas".
2. Copie-a **a partir do gestor de senhas**.
3. No servidor, rode `sudo bridge-servidor conferir-chave` e cole. Tem de aparecer `É a mesma chave. A cópia está boa.`
4. No Mac: `pbcopy < /dev/null`

**Numa máquina nova,** o instalador pergunta se você já tem a cópia. Se ele já tiver parado a pedir a chave, rode `sudo bridge-servidor repor-chave` (ou `sudo ./bridge-servidor/bridge-servidor repor-chave`) e cole-a. Nunca a escreva num comando: ficaria no histórico. Ele não passa por cima de uma chave que já exista.

Nunca a guarde numa nota, num arquivo solto, numa pasta sincronizada ou no repositório.

## 6. Entrar pela primeira vez

Ninguém entra sem você deixar. No servidor:

```sh
sudo bridge-accounts allow-next
```

A porta fica aberta para **uma** conta, por 10 minutos. Entre na Bridge nesse tempo. Se entrou a conta errada, `sudo bridge-accounts allow-undo` tira-a, durante uma hora.

O login só aparece numa versão da Bridge que já traga o seu endereço. Diga-nos o endereço, que não é segredo.

## Atualizar

Cada versão nova vem com um comando pronto, com a versão e a soma:

```sh
sudo bridge-servidor atualizar VERSAO SOMA
```

Ele baixa, confere a soma antes de abrir e instala. **Se a nova não abrir, volta sozinho à de antes,** com os segredos e as contas como estavam. Se a sua ligação cair a meio, rode o mesmo comando outra vez. Durante a troca, quem estiver usando a passagem perde a ligação por instantes, e ela volta sozinha.

O Ubuntu instala sozinho as correções de segurança. Algumas só valem depois de reiniciar: uma vez por mês, rode `sudo reboot` e depois `sudo bridge-servidor ver`.

## Se um segredo escapar

Troque logo, mesmo na dúvida. Crie o novo, entre uma vez na Bridge com ele, e só então apague o antigo.

| O que escapou | Como trocar | O que para entretanto |
|---|---|---|
| Client secret do GitHub | no app, **Generate a new client secret**; no servidor, `sudo bridge-servidor trocar github`; apague o antigo no GitHub | nada; quem já entrou continua |
| Um dos dois do Google | no cliente, **Add secret**; no servidor, `trocar google` ou `trocar google-codes`; depois **Disable** e apague o antigo | nada; quem já entrou continua |
| Chave da passagem | `sudo bridge-servidor trocar relay-key` | a passagem, por alguns segundos |
| Chave de entrada (SSH) | crie outra, junte-a no servidor e tire a antiga de `~/.ssh/authorized_keys`; se alguém a usou, veja abaixo | nada |
| **Chave das contas** | **não se troca.** Sozinha, não deixa ninguém entrar numa conta. Com uma cópia dos dados do servidor, permite descobrir de que conta do GitHub ou do Google é cada uma | trocá-la seria começar de novo: todas as contas saem e entram outra vez |

**Se alguém entrou no servidor,** trocar os segredos nele não chega: quem foi administrador pode ter deixado qualquer coisa. Apague a máquina, crie outra, instale do zero com segredos novos do GitHub e do Google, e aponte o DNS para ela. Responda `nao` à pergunta da cópia: a chave das contas também foi vista. Todos entram outra vez; os computadores já juntados continuam juntados.

## Desfazer tudo

1. **No DNS, primeiro:** apague os registros A e AAAA. Se ficarem, quem receber esse IP depois responde pelo seu endereço.
2. **No servidor:** `sudo bridge-servidor desfazer`. Ele pede a palavra `apagar` e remove as contas, as chaves e o certificado.
3. **No fornecedor:** apague o servidor. Desligado, ele continua a ser cobrado.
4. **No GitHub:** no app, **Advanced**, **Delete GitHub App**.
5. **No Google, se o ligou:** apague os dois clientes, ou o projeto inteiro.
6. **No Mac:** apague `~/.ssh/bridge-servidor` e `~/.ssh/bridge-servidor.pub`, e a chave das contas no gestor de senhas.

Os computadores já juntados continuam a se ligar direto enquanto souberem o endereço um do outro, até 7 dias depois da última ligação.

## Mais tarde: entrar também com o Google

Sem isto, tudo funciona com o GitHub, e quem escolher o Google lê que ainda não está disponível.

**Por confirmar antes de começar:** se o Google exige uma página de privacidade para publicar o app. Se exigir, falta fazê-la.

1. Abra `console.cloud.google.com/auth` e crie um projeto só para isto.
2. Se ele pedir para configurar, preencha:

| Campo | Valor |
|---|---|
| App name | `Bridge` |
| User support email | um e-mail seu; **aparece a quem entra** |
| Audience | **External** |
| Contact information | um e-mail seu |

3. Em **Branding**, junte o seu domínio (`exemplo.com.br`) em "Authorized domains". Não ponha logotipo: ele obriga a uma revisão do Google.
4. Em **Audience**, clique em **Publish app**. Não junte permissões em "Data access": a Bridge só pede `openid` e `profile`.
5. Em **Clients**, clique em **Create client**, duas vezes:

| | Primeiro | Segundo |
|---|---|---|
| Application type | **Web application** | **TVs and Limited Input devices** |
| Name | `Bridge navegador` | `Bridge código` |
| Authorized redirect URIs | `https://contas.exemplo.com.br/back/google` | não tem |
| Authorized JavaScript origins | vazio | não tem |

6. Cada um mostra um **Client ID** e um **Client secret**. **O segredo só aparece ao criar o cliente,** por isso crie cada um só quando o servidor o pedir:

```sh
sudo bridge-servidor trocar google
```

Na primeira vez, este comando pede os dois clientes. Se parar no meio, não grava nenhum.

São precisos dois porque um computador sem navegador entra com um código, e o Google só aceita isso no segundo tipo.
