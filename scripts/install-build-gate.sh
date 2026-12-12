#!/bin/bash
# Instala o porteiro de builds do Kiwi Bridge (T356). Precisa da senha de admin.
#
#   swift build -c release --product kb-run-build      (sem sudo, antes)
#   sudo scripts/install-build-gate.sh                 instala ou confere (pode rodar de novo)
#   sudo scripts/install-build-gate.sh --commands F    idem, e põe o arquivo F como a lista de comandos
#   sudo scripts/install-build-gate.sh --uninstall     desfaz tudo
#
# O que faz:
#   1. grupo e usuário `kiwibuild`: comum, sem admin, escondido do login, sem shell, grupo só dele
#      (fora do `staff`, então não lê nada da pasta pessoal de quem roda o script)
#   2. /Users/Shared/kiwibridge/mirrors: do teu usuário, grupo kiwibuild, 750 (o kiwibuild só lê)
#   3. /usr/local/libexec/kiwibridge/kb-run-build: dono root, 755
#   4. /usr/local/etc/kiwibridge/commands.json: dono root, 644 (a do --commands; senão, vazia se ainda não existir)
#   5. /etc/sudoers.d/kiwibridge: o teu usuário roda SÓ o kb-run-build, como kiwibuild, sem argumentos
set -euo pipefail

USER_NAME=kiwibuild
GROUP_NAME=kiwibuild
SHARED=/Users/Shared/kiwibridge
LIBEXEC=/usr/local/libexec/kiwibridge
RUNNER=$LIBEXEC/kb-run-build
ETC=/usr/local/etc/kiwibridge
CATALOG=$ETC/commands.json
SUDOERS=/etc/sudoers.d/kiwibridge

say() { printf '▸ %s\n' "$*"; }
die() { printf 'erro: %s\n' "$*" >&2; exit 1; }

[ "$(id -u)" = 0 ] || die "rode com sudo"
OWNER=${SUDO_USER:-}
[ -n "$OWNER" ] && [ "$OWNER" != root ] || die "rode com sudo a partir do teu usuário (não como root direto)"

if [ "${1:-}" = "--uninstall" ]; then
  rm -f "$SUDOERS" && say "regra do sudo removida"
  rm -rf "$LIBEXEC" && say "kb-run-build removido"
  if [ -f "$CATALOG" ]; then
    cp "$CATALOG" "/Users/$OWNER/Desktop/kiwibridge-commands.json.bak" && chown "$OWNER" "/Users/$OWNER/Desktop/kiwibridge-commands.json.bak"
    rm -rf "$ETC" && say "lista de comandos removida (cópia na tua Mesa: kiwibridge-commands.json.bak)"
  fi
  rm -rf "$SHARED" && say "espelhos removidos"
  if id "$USER_NAME" >/dev/null 2>&1; then sysadminctl -deleteUser "$USER_NAME" >/dev/null 2>&1 && say "usuário $USER_NAME removido"; fi
  if dscl . -read "/Groups/$GROUP_NAME" >/dev/null 2>&1; then dseditgroup -o delete "$GROUP_NAME" && say "grupo $GROUP_NAME removido"; fi
  exit 0
fi

COMMANDS=
if [ "${1:-}" = "--commands" ]; then
  [ -n "${2:-}" ] || die "--commands precisa do arquivo"
  COMMANDS=$(cd "$(dirname "$2")" && pwd)/$(basename "$2")
  [ -f "$COMMANDS" ] && [ ! -L "$COMMANDS" ] || die "não achei o arquivo $2"
  plutil -convert json -o /dev/null "$COMMANDS" >/dev/null 2>&1 || die "$2 não é um JSON válido"
  grep -q '"repos"' "$COMMANDS" || die "$2 não tem \"repos\""
elif [ -n "${1:-}" ]; then
  die "uso: sudo $0 [--commands ARQUIVO | --uninstall]"
fi

REPO=$(cd "$(dirname "$0")/.." && pwd)
BIN="$REPO/.build/release/kb-run-build"
[ -x "$BIN" ] || die "falta o build. Rode antes, sem sudo: swift build -c release --product kb-run-build"

# 1. grupo e usuário
if ! dscl . -read "/Groups/$GROUP_NAME" >/dev/null 2>&1; then
  dseditgroup -o create -r "Kiwi Bridge build" "$GROUP_NAME"
  say "grupo $GROUP_NAME criado"
fi
GID=$(dscl . -read "/Groups/$GROUP_NAME" PrimaryGroupID | awk '{print $2}')
[ -n "$GID" ] || die "não achei o gid do grupo $GROUP_NAME"

if ! id "$USER_NAME" >/dev/null 2>&1; then
  # A senha é aleatória e nunca é usada: ninguém entra como kiwibuild, só o sudo.
  # Já nasce com o grupo próprio (-GID): nunca passa pelo staff.
  sysadminctl -addUser "$USER_NAME" -fullName "Kiwi Bridge build" -GID "$GID" -shell /usr/bin/false \
    -home "/Users/$USER_NAME" -password "$(openssl rand -base64 33)" >/dev/null 2>&1 || true
  # O sysadminctl às vezes sai 0 sem criar: confere de verdade.
  dsmemberutil flushcache
  id "$USER_NAME" >/dev/null 2>&1 || die "sysadminctl não criou o usuário $USER_NAME"
  say "usuário $USER_NAME criado"
fi
dscl . -create "/Users/$USER_NAME" PrimaryGroupID "$GID"
dscl . -create "/Users/$USER_NAME" UserShell /usr/bin/false
dscl . -create "/Users/$USER_NAME" IsHidden 1
for g in admin staff; do dseditgroup -o edit -d "$USER_NAME" -t user "$g" >/dev/null 2>&1 || true; done
# Sem isso a checagem abaixo pode ler a resposta antiga, do cache.
dsmemberutil flushcache
for g in admin staff; do
  if dsmemberutil checkmembership -U "$USER_NAME" -G "$g" | grep -q 'is a member'; then
    die "$USER_NAME ainda está no grupo $g; parei sem instalar o resto"
  fi
done
mkdir -p "/Users/$USER_NAME/work" "/Users/$USER_NAME/tmp"
chown -R "$USER_NAME:$GROUP_NAME" "/Users/$USER_NAME"
chmod 700 "/Users/$USER_NAME"
say "usuário $USER_NAME: sem admin, fora do staff, escondido, sem shell, pasta 700"

# Confere que o kiwibuild não entra na pasta pessoal de quem instalou (vale mesmo sem .zshrc).
if sudo -u "$USER_NAME" /bin/test -x "/Users/$OWNER" 2>/dev/null \
  || sudo -u "$USER_NAME" /bin/test -r "/Users/$OWNER/.zshrc" 2>/dev/null; then
  die "o $USER_NAME consegue entrar em /Users/$OWNER; parei"
fi
say "conferido: o $USER_NAME não lê a tua pasta pessoal"

# 2. espelhos (o app grava como $OWNER; o kiwibuild só lê)
if [ -e "$SHARED" ] && { [ -L "$SHARED" ] || [ ! -d "$SHARED" ] || [ "$(stat -f %Su "$SHARED")" != "$OWNER" ]; }; then
  die "$SHARED já existe e não é uma pasta tua; confira antes"
fi
mkdir -p "$SHARED/mirrors"
chown "$OWNER:$GROUP_NAME" "$SHARED" "$SHARED/mirrors"
chmod 750 "$SHARED" "$SHARED/mirrors"
say "espelhos em $SHARED/mirrors ($OWNER:$GROUP_NAME, 750)"

# 3. o runner, dono root
install -d -o root -g wheel -m 755 "$LIBEXEC"
install -o root -g wheel -m 755 "$BIN" "$RUNNER"
say "kb-run-build instalado em $RUNNER (root, 755)"

# 4. a lista de comandos, dono root
install -d -o root -g wheel -m 755 "$ETC"
if [ -n "$COMMANDS" ]; then
  [ -f "$CATALOG" ] && cp "$CATALOG" "$CATALOG.bak"
  install -o root -g wheel -m 644 "$COMMANDS" "$CATALOG"
  say "lista de comandos instalada em $CATALOG (de $COMMANDS)"
elif [ ! -f "$CATALOG" ]; then
  printf '{\n  "version": 1,\n  "repos": {}\n}\n' > "$CATALOG"
  say "lista de comandos vazia criada em $CATALOG (edite com: sudo nano $CATALOG; exemplo em scripts/commands.example.json)"
fi
chown root:wheel "$CATALOG"
chmod 644 "$CATALOG"

# 5. a regra do sudo: só esse programa, só como kiwibuild, sem argumento ("" = nenhum)
TMP=$(mktemp)
printf '%s ALL=(%s) NOPASSWD: %s ""\n' "$OWNER" "$USER_NAME" "$RUNNER" > "$TMP"
visudo -cf "$TMP" >/dev/null || { rm -f "$TMP"; die "a regra do sudo não passou no visudo"; }
install -o root -g wheel -m 440 "$TMP" "$SUDOERS"
rm -f "$TMP"
grep -Eq '^[#@]includedir /(private/)?etc/sudoers.d' /etc/sudoers || die "o /etc/sudoers não lê /etc/sudoers.d"
say "regra do sudo em $SUDOERS: $(cat "$SUDOERS")"

# Prova final: o runner roda como kiwibuild e recusa um pedido inválido (sai 64).
set +e
echo '{}' | sudo -u "$OWNER" sudo -n -u "$USER_NAME" "$RUNNER" >/dev/null 2>&1
code=$?
set -e
[ "$code" = 64 ] || die "o teste do runner saiu com $code (esperava 64)"
say "conferido: $OWNER roda o kb-run-build como $USER_NAME sem senha, e ele recusa pedido inválido"
say "pronto"
