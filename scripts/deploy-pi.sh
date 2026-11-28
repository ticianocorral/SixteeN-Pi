#!/usr/bin/env bash
# Manda o binário (e o setup) para o Pi por SSH.
#   scripts/deploy-pi.sh [host] [--media]  (padrão: retroplay@retroplay.local)
set -euo pipefail
cd "$(dirname "$0")/.."
HOST="${1:-retroplay@retroplay.local}"

BIN=target/pi/release/retroplay
[ -x "$BIN" ] || { echo "rode scripts/build-pi.sh antes"; exit 1; }

ssh "$HOST" 'mkdir -p ~/retroplay'
# A tela de boot: o boot do próprio RetroMachine_OS, já com o logo inteiro,
# capturada aqui no Mac (o splash do Pi mostra este quadro).
cargo run -q --release -- shot boot target/splash.bmp --at 2.0 --jogos /nonexistent

rsync -az --info=progress2 "$BIN" packaging/pi/setup.sh packaging/pi/retroplay-net \
    packaging/pi/retroplay.service packaging/pi/retroplay-splash.service \
    target/splash.bmp "$HOST":retroplay/
# Fotos dos consoles (domínio público). As do usuário em media/consoles
# têm o mesmo nome e não são sobrescritas se já existirem.
ssh "$HOST" 'mkdir -p ~/dados/assets/consoles'
rsync -az --ignore-existing assets/consoles/*.png "$HOST":dados/assets/consoles/
# As artes dos jogos são do usuário (copiadas pela rede para assets/); com
# --media, manda também a pasta media/ gerada por `retroplay import` no Mac.
if [ "${2:-}" = "--media" ] && [ -d media ]; then
    rsync -az media/ "$HOST":dados/assets/
fi
echo "enviado para $HOST:~/retroplay"

# Se o serviço já está instalado, reinicia para usar o binário novo.
ssh "$HOST" 'systemctl is-enabled retroplay.service >/dev/null 2>&1 && sudo -n systemctl restart retroplay.service || true'
