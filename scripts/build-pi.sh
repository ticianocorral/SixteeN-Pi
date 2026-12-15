#!/usr/bin/env bash
# Compila o binário `retroplay` para o Pi (aarch64, Pi OS Lite 64-bit) dentro
# de um container Debian Bookworm arm64. Saída: target/pi/release/retroplay
set -euo pipefail
cd "$(dirname "$0")/.."

IMAGE=retroplay-pi-build
docker build --platform linux/arm64 -t "$IMAGE" packaging/pi

# Caches do cargo fora do container: o segundo build só recompila o que mudou.
mkdir -p target/pi .cache/cargo-registry .cache/cargo-git
# Código para o Cortex-A53 do Pi 3 (em ordem: o agendamento das instruções
# conta). Sem aes/sha2: o rustc supõe que todo A53 tem, mas o chip do Pi 3
# não tem, e o app morria com SIGILL ao abrir.
docker run --rm --platform linux/arm64 \
    -v "$PWD":/src \
    -v "$PWD/.cache/cargo-registry":/usr/local/cargo/registry \
    -v "$PWD/.cache/cargo-git":/usr/local/cargo/git \
    -e RUSTFLAGS="-C target-cpu=cortex-a53 -C target-feature=-aes,-sha2" \
    -e CARGO_TARGET_DIR=/src/target/pi \
    -e CMAKE_TOOLCHAIN_FILE=/src/packaging/pi/sdl-pi.cmake \
    "$IMAGE" \
    cargo build --release -p retroplay-app --features vendored-sdl

ls -lh target/pi/release/retroplay
