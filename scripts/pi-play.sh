#!/usr/bin/env bash
# Fase 0: roda um jogo na TV do Pi pelo SSH, direto no KMS (sem desktop).
#   scripts/pi-play.sh <console> "<arquivo da rom>" [host]
#   ex.: scripts/pi-play.sh snes "Star Fox (USA).zip"
set -euo pipefail
CONSOLE="$1"
ROM="$2"
# Sem host: o nome novo; se não responder, o antigo (Pis de antes da 1.13).
if [ -n "${3:-}" ]; then HOST="$3"
elif ping -c1 -t3 sixteen-pi.local >/dev/null 2>&1 || ping -c1 -W3 sixteen-pi.local >/dev/null 2>&1; then HOST=retroplay@sixteen-pi.local
else HOST=retroplay@retroplay.local
fi

case "$CONSOLE" in
    nes) CORE=fceumm ;;
    snes) CORE=snes9x ;;
    psx) CORE=pcsx_rearmed ;;
    genesis) CORE=picodrive ;;
    gameboy) CORE=gambatte ;;
    *) echo "console: nes|snes|psx|genesis|gameboy"; exit 1 ;;
esac

# -t: Ctrl+C no Mac fecha o jogo no Pi (salva SRAM e estado).
ssh -t "$HOST" "cd ~/retroplay && SDL_VIDEODRIVER=kmsdrm RUST_LOG=info ./retroplay play \
    --console $CONSOLE \
    --core cores/${CORE}_libretro.so \
    --rom \"\$HOME/dados/roms/$CONSOLE/$ROM\" \
    --system \"\$HOME/dados/bios\" \
    --saves \"\$HOME/dados/saves\" \
    --cfg retroplay.cfg \
    --fullscreen"
