#!/usr/bin/env bash
# Fase 0: roda um jogo na TV do Pi pelo SSH, direto no KMS (sem desktop).
#   scripts/pi-play.sh "<arquivo da rom>" [host]
#   ex.: scripts/pi-play.sh "Star Fox (USA).zip"
set -euo pipefail
ROM="$1"
# Sem host: o nome novo; se não responder, o antigo (Pis de antes da 1.13).
if [ -n "${2:-}" ]; then HOST="$2"
elif ping -c1 -t3 sixteen-pi.local >/dev/null 2>&1 || ping -c1 -W3 sixteen-pi.local >/dev/null 2>&1; then HOST=retroplay@sixteen-pi.local
else HOST=retroplay@retroplay.local
fi

# -t: Ctrl+C no Mac fecha o jogo no Pi (salva a SRAM).
ssh -t "$HOST" "cd ~/retroplay && SDL_VIDEODRIVER=kmsdrm RUST_LOG=info ./retroplay play \
    --core cores/snes9x_libretro.so \
    --rom \"\$HOME/dados/roms/snes/$ROM\" \
    --system \"\$HOME/dados/bios\" \
    --saves \"\$HOME/dados/saves\" \
    --states \"\$HOME/dados/states\" \
    --shots \"\$HOME/dados/screenshots\" \
    --cfg retroplay.cfg \
    --fullscreen"
