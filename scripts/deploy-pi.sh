#!/usr/bin/env bash
# Manda o binário (e o setup) para o Pi por SSH.
#   scripts/deploy-pi.sh [host]          (padrão: pi@retroplay.local)
set -euo pipefail
cd "$(dirname "$0")/.."
HOST="${1:-pi@retroplay.local}"

BIN=target/pi/release/retroplay
[ -x "$BIN" ] || { echo "rode scripts/build-pi.sh antes"; exit 1; }

ssh "$HOST" 'mkdir -p ~/retroplay'
rsync -az --info=progress2 "$BIN" packaging/pi/setup.sh "$HOST":retroplay/
echo "enviado para $HOST:~/retroplay"
