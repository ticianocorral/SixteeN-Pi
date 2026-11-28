# Ambiente de build do RetroMachine_OS para o Pi: Debian Bookworm arm64, a mesma
# base (e a mesma glibc) do Pi OS Lite 64-bit. Num Mac Apple Silicon o Docker
# roda arm64 nativo, então o build é rápido e o binário sai pronto para o Pi.
#
# O SDL3 é compilado do fonte e ligado estático (feature `vendored-sdl`) só
# com kmsdrm + GLES2 + ALSA + udev. Base slim de propósito: sem headers de
# X11/Wayland o SDL3 nem tenta esses backends (a imagem `rust:bookworm` traz
# X11 pela metade e o cmake do SDL3 falha procurando o Xcursor).
FROM debian:bookworm-slim

RUN apt-get update && apt-get install -y --no-install-recommends \
        ca-certificates curl build-essential cmake ninja-build pkg-config \
        libdrm-dev libgbm-dev libegl-dev libgles-dev \
        libasound2-dev libudev-dev \
    && rm -rf /var/lib/apt/lists/*

ENV RUSTUP_HOME=/usr/local/rustup CARGO_HOME=/usr/local/cargo PATH=/usr/local/cargo/bin:$PATH
RUN curl -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain stable \
    && rustup --version

WORKDIR /src
