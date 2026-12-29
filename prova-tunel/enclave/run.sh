#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
work=$(mktemp -d -t prova-tunel-enclave)
trap 'rm -f "$work/chave.bin" "$work/estragada.bin"; ls "$work"/*.bin 2>/dev/null || echo "chave de teste apagada"; rm -rf "$work"' EXIT
bundle() {
  app="$work/$1.app"
  mkdir -p "$app/Contents/MacOS"
  swiftc -O $3 main.swift -o "$app/Contents/MacOS/enclave"
  cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>$2</string>
<key>CFBundleExecutable</key><string>enclave</string>
<key>CFBundlePackageType</key><string>APPL</string>
</dict></plist>
PLIST
  codesign --force --sign - "$app" 2>/dev/null
  codesign -dvvv "$app" 2>&1 | grep -E '^(Identifier|Signature|CDHash)='
}
echo "== app de teste, assinado ad hoc"
bundle um com.kiwiinit.kiwibridge.prova-tunel ""
"$work/um.app/Contents/MacOS/enclave" create "$work/chave.bin"
echo "== reabre, outro processo"
"$work/um.app/Contents/MacOS/enclave" sign "$work/chave.bin"
echo "== montado de novo, outra assinatura ad hoc"
bundle dois com.kiwiinit.kiwibridge.prova-tunel "-D OUTRO -Onone"
"$work/dois.app/Contents/MacOS/enclave" sign "$work/chave.bin"
echo "== outro app, neste mesmo Mac"
bundle outro com.example.outro "-Osize"
"$work/outro.app/Contents/MacOS/enclave" sign "$work/chave.bin" || echo "recusado, saida $?"
echo "== arquivo com um byte trocado"
python3 -I -c 'import sys; b=bytearray(open(sys.argv[1],"rb").read()); b[len(b)//2]^=1; open(sys.argv[2],"wb").write(b)' "$work/chave.bin" "$work/estragada.bin"
"$work/um.app/Contents/MacOS/enclave" sign "$work/estragada.bin" || echo "recusado, saida $?"
