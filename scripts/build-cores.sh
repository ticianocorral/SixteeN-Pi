#!/usr/bin/env bash
# Compila os cores libretro para o Pi no mesmo Debian Bookworm do app.
# Saída: target/pi/cores/*_libretro.so
#
# Os binários do buildbot do libretro não servem mais: os de dezembro de 2026
# pedem a glibc 2.38, e o Pi OS Bookworm tem a 2.36 (o jogo não abria). Commits fixos: a imagem
# de uma versão sai sempre com os mesmos cores.
set -euo pipefail
cd "$(dirname "$0")/.."

IMAGE=retroplay-pi-build
docker build --platform linux/arm64 -t "$IMAGE" packaging/pi
mkdir -p target/pi/cores .cache/cores
docker run --rm -i --platform linux/arm64 -v "$PWD":/src -w /src "$IMAGE" bash -s <<'SH'
set -euo pipefail
command -v git >/dev/null || { apt-get -qq update && apt-get -qq install -y --no-install-recommends git >/dev/null; }
git config --global --add safe.directory '*'
# Cortex-A53, como o app (ver build-pi.sh).
export CFLAGS="-mcpu=cortex-a53" CXXFLAGS="-mcpu=cortex-a53"

core() { # nome do .so, repositório, commit, pasta do Makefile, Makefile
    local so=target/pi/cores/$1_libretro.so src=.cache/cores/$1
    if [ -f "$so" ] && [ "$(cat "$so.commit" 2>/dev/null)" = "$3" ]; then
        echo "   $1 já compilado (${3:0:7})"
        return
    fi
    echo "== $1 ${3:0:7}"
    rm -rf "$src"; git init -q "$src"
    git -C "$src" fetch -q --depth 1 "https://github.com/libretro/$2" "$3"
    git -C "$src" checkout -q FETCH_HEAD
    git -C "$src" submodule update -q --init --recursive --depth 1
    make -C "$src/$4" -f "$5" platform=unix -j"$(nproc)" >"$src.log" 2>&1 || { tail -30 "$src.log"; exit 1; }
    strip -o "$so" "$src/$4/$1_libretro.so"
    ldd "$so" | grep -q "not found" && { echo "$1: falta biblioteca"; exit 1; }
    echo "$3" > "$so.commit"
}
core snes9x snes9x af870e0e46e02c64818d02db221040cc06d4aafc libretro Makefile
core fceumm libretro-fceumm 4eba14e0013ae3b6faa58439ea2159f21d7998c9 . Makefile.libretro
core picodrive picodrive dbdec263599e9aed2a845899ee7e2c32ee74ef0c . Makefile.libretro
core gambatte gambatte-libretro 5ab5012179b54dd2f8c142f324d3e714c98cecac . Makefile.libretro
SH
ls -lh target/pi/cores/*.so
