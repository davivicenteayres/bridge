#!/usr/bin/env bash
set -euo pipefail
version=2.1.358
to="${1:?uso: get-claude.sh PASTA}"
case "$(uname -s)-$(uname -m)" in
  Darwin-arm64) at=darwin-arm64 name=claude sum=82c0947e258f28cc8531d6d37fb367f06f2731c9bc06368a54038250c34b8d89 ;;
  Linux-x86_64) at=linux-x64 name=claude sum=b4867406bbf4053e627d466a46dde08b509962e4f0cd240deefc08ed440617d5 ;;
  MINGW*-x86_64 | MSYS*-x86_64) at=win32-x64 name=claude.exe sum=3aa9da6362ba934b2fd096415918aab8281aa8c9d0fd03341477de9fbfaf5454 ;;
  *) echo "get-claude: não sei que Claude Code serve aqui." >&2; exit 2 ;;
esac
mkdir -p "$to"
is_right() {
  local got
  if command -v sha256sum >/dev/null; then got=$(sha256sum "$to/$name"); else got=$(shasum -a 256 "$to/$name"); fi
  got=${got#\\}
  [ "${got%% *}" = "$sum" ]
}
if ! { [ -s "$to/$name" ] && is_right; }; then
  curl -fsSL --retry 3 -o "$to/$name" "https://downloads.claude.ai/claude-code-releases/$version/$at/$name"
  is_right || { echo "get-claude: o Claude Code $version não tem a soma esperada." >&2; exit 1; }
fi
chmod +x "$to/$name"
echo "$to/$name"
