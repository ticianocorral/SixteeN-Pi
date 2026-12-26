#!/usr/bin/env bash
# Gera a .img pronta para gravar no cartão do Pi 3 B+: Pi OS Lite 64-bit
# (Bookworm) + SixteeN Pi instalado pelo mesmo setup.sh do Pi.
#   scripts/build-img.sh [base.img.xz]
# Saída: target/img/sixteen-pi-<versão>.img.xz
# Senha padrão do SSH: superpi. Para outra senha e o Wi-Fi, rode
# scripts/personalize-img.sh depois.
set -euo pipefail
cd "$(dirname "$0")/.."

BASE="${1:-$(ls -t .cache/pios/*.img.xz 2>/dev/null | head -1)}"
[ -f "$BASE" ] || { echo "baixe o Pi OS Lite 64-bit (Bookworm) para .cache/pios/"; exit 1; }

echo "== binário do Pi"
scripts/build-pi.sh
echo "== cores"
scripts/build-cores.sh

echo "== arquivos do SixteeN Pi"
STAGE=target/img/stage
rm -rf "$STAGE"; mkdir -p "$STAGE/retroplay/cores" "$STAGE/dados/assets/consoles"
cargo run -q --release -- shot boot target/splash.bmp --at 0.4 --jogos /nonexistent
cargo run -q --release -- shot firstboot target/firstboot.bmp --jogos /nonexistent
cp target/pi/release/retroplay packaging/pi/setup.sh packaging/pi/retroplay-net packaging/pi/rename-net.sh packaging/pi/retroplay-crashlog \
   packaging/pi/retroplay.service packaging/pi/retroplay-splash.service \
   target/splash.bmp target/firstboot.bmp "$STAGE/retroplay/"
cp target/pi/cores/*_libretro.so "$STAGE/retroplay/cores/"
# Capas, cartuchos e logos dos jogos são do usuário (pasta da rede): a
# imagem só leva as fotos e as logos dos consoles. As infos dos jogos vêm
# do banco embutido no binário.
cp -n assets/consoles/*.png "$STAGE/dados/assets/consoles/" 2>/dev/null || true
# As licenças do que vai junto (snes9x e PicoDrive exigem o texto na cópia).
mkdir -p "$STAGE/retroplay/licenses"
cp packaging/pi/licenses/*.txt LICENSE THIRD-PARTY-NOTICES.md crates/app/assets/fonts/OFL.txt "$STAGE/retroplay/licenses/"

VER=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
OUT=target/img/sixteen-pi-$VER.img
docker build -q --platform linux/arm64 -t retroplay-img-build - >/dev/null <<'DOCKER'
FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends \
    parted e2fsprogs xz-utils util-linux fdisk dosfstools && rm -rf /var/lib/apt/lists/*
DOCKER
docker run --rm --privileged --platform linux/arm64 -v "$PWD":/src -w /src \
    retroplay-img-build bash packaging/pi/img/build-inside.sh "/src/$BASE" "/src/$STAGE" "/src/$OUT"

echo "== compactando"
rm -f "$OUT.xz"
xz -T0 -6 "$OUT"
(cd target/img && shasum -a 256 "$(basename "$OUT").xz" > "$(basename "$OUT").xz.sha256")
ls -lh "$OUT.xz"
echo "grave com o Raspberry Pi Imager (Use custom) ou balenaEtcher."
