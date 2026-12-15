#!/usr/bin/env bash
# Deixa o Pi com a mesma biblioteca do SixteeN do Mac, já com o cache de
# miniaturas pronto:
#   1. copia os .sixt do SixteeN para ~/dados/roms/snes/ (rsync -a: mantém
#      tamanho e data, que entram na chave do cache);
#   2. faz aqui no Mac as miniaturas (`retroplay thumbs`, segundos em vez de
#      minutos no Pi 3);
#   3. manda as miniaturas para ~/retroplay/cache/art/.
#
#   scripts/biblioteca-pi.sh [host] [pasta dos .sixt]
#   (padrão: retroplay@sixteen-pi.local e a pasta de ROMs do SixteeN)
set -euo pipefail
cd "$(dirname "$0")/.."

HOST="${1:-retroplay@sixteen-pi.local}"
SIXT="${2:-$HOME/Library/Application Support/SixteeN/roms}"
OUT=target/thumbs

shopt -s nullglob
files=("$SIXT"/*.sixt)
[ ${#files[@]} -gt 0 ] || { echo "nenhum .sixt em $SIXT"; exit 1; }

echo "1/3 copiando ${#files[@]} .sixt para $HOST:dados/roms/snes/"
ssh "$HOST" 'mkdir -p ~/dados/roms/snes ~/retroplay/cache/art'
rsync -a --partial "${files[@]}" "$HOST":dados/roms/snes/

echo "2/3 fazendo as miniaturas"
cargo run -q --release -- thumbs "$SIXT" --out "$OUT"

echo "3/3 mandando as miniaturas para $HOST:retroplay/cache/art/"
rsync -a "$OUT"/ "$HOST":retroplay/cache/art/

echo "pronto. Jogos novos aparecem depois de reindexar (Configurações) ou reiniciar."
