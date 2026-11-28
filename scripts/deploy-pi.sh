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
# Fotos dos consoles (domínio público). As do usuário em media/consoles
# têm o mesmo nome e não são sobrescritas se já existirem.
ssh "$HOST" 'mkdir -p ~/retroplay/media/consoles'
rsync -az --ignore-existing assets/consoles/*.png "$HOST":retroplay/media/consoles/
# Artes e anos gerados por `retroplay import` (capas, cartuchos, discos).
if [ -d media ]; then
    rsync -az media/ "$HOST":retroplay/media/
fi
echo "enviado para $HOST:~/retroplay"
