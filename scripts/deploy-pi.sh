#!/usr/bin/env bash
# Manda o binário (e o setup) para o Pi por SSH.
#   scripts/deploy-pi.sh [host] [--media]  (padrão: retroplay@sixteen-pi.local,
#   ou retroplay@retroplay.local nos Pis instalados antes do nome novo)
set -euo pipefail
cd "$(dirname "$0")/.."
# Sem host: o nome novo; se não responder, o antigo (Pis de antes da 1.13).
if [ -n "${1:-}" ]; then HOST="$1"
elif ping -c1 -t3 sixteen-pi.local >/dev/null 2>&1 || ping -c1 -W3 sixteen-pi.local >/dev/null 2>&1; then HOST=retroplay@sixteen-pi.local
else HOST=retroplay@retroplay.local
fi

BIN=target/pi/release/retroplay
[ -x "$BIN" ] || { echo "rode scripts/build-pi.sh antes"; exit 1; }

ssh "$HOST" 'mkdir -p ~/retroplay/cores'
# A tela de boot: o boot do próprio SixteeN Pi, já com o logo inteiro,
# capturada aqui no Mac (o splash do Pi mostra este quadro).
cargo run -q --release -- shot boot target/splash.bmp --at 0.4 --jogos /nonexistent

rsync -az "$BIN" packaging/pi/setup.sh packaging/pi/retroplay-net packaging/pi/rename-net.sh packaging/pi/retroplay-crashlog \
    packaging/pi/retroplay.service packaging/pi/retroplay-splash.service \
    target/splash.bmp "$HOST":retroplay/
# Os cores que o Pi ainda não tem (os que já estão lá ficam).
if ls target/pi/cores/*_libretro.so >/dev/null 2>&1; then
    rsync -az --ignore-existing target/pi/cores/*_libretro.so "$HOST":retroplay/cores/
fi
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

# Pi de antes da 1.13: troca retroplay.local e a pasta retroplay pelo nome
# novo (sixteen-pi). Num Pi que já tem o nome novo, não faz nada. Vai por
# último porque depois dele o nome antigo some da rede. -t: se o sudo pedir
# senha, ela é digitada aqui.
ssh -t "$HOST" 'bash ~/retroplay/rename-net.sh'
