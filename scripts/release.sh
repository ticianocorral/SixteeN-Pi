#!/usr/bin/env bash
# Gera o pacote de atualização da versão do Cargo.toml e o manifesto que o
# RetroMachine_OS lê pela rede (`update_url` no retroplay.cfg).
#   scripts/release.sh [endereço-base]
#
# Saída em target/release-pkg/: retroplay-X.Y.Z-aarch64.tar.gz e
# manifest.json. Sem endereço-base, o "url" do manifesto é relativo (o
# pacote fica ao lado do manifesto). Para servir pela rede local, do Mac:
#   (cd target/release-pkg && python3 -m http.server 8000)
# e no Pi: update_url = http://<nome-do-mac>.local:8000/manifest.json
set -euo pipefail
cd "$(dirname "$0")/.."

VER=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
[ -n "$VER" ] || { echo "sem versão no Cargo.toml"; exit 1; }
grep -q "^## \[$VER\]" CHANGELOG.md || { echo "falta a seção [$VER] no CHANGELOG.md"; exit 1; }

scripts/build-pi.sh

OUT=target/release-pkg
rm -rf "$OUT"
mkdir -p "$OUT/pkg"
cp target/pi/release/retroplay "$OUT/pkg/"
PKG="retroplay-$VER-aarch64.tar.gz"
tar -czf "$OUT/$PKG" -C "$OUT" pkg
rm -rf "$OUT/pkg"
SHA=$(shasum -a 256 "$OUT/$PKG" | cut -d' ' -f1)
URL="${1:+${1%/}/}$PKG"
# As notas: a primeira linha de texto da seção da versão no CHANGELOG.
NOTES=$(awk -v v="## [$VER]" 'index($0,v)==1{f=1;next} f&&/^## \[/{exit} f&&NF{print;exit}' CHANGELOG.md | sed 's/"/\\"/g')
cat > "$OUT/manifest.json" <<JSON
{
  "version": "$VER",
  "url": "$URL",
  "sha256": "$SHA",
  "notes": "$NOTES"
}
JSON
ls -lh "$OUT"
cat "$OUT/manifest.json"
