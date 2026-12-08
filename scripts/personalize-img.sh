#!/usr/bin/env bash
# Põe outra senha do SSH (a padrão é superpi) e o Wi-Fi numa .img já gerada.
# Os dois também dá para fazer na TV: Opções → Wi-Fi / Trocar a senha do SSH.
# Rode no SEU terminal: ele pergunta tudo, e a senha não aparece na tela.
#   scripts/personalize-img.sh [target/img/sixteen-pi-*.img.xz]
# Grava /boot/firmware/retroplay.txt; no primeiro boot o Pi aplica e apaga.
set -euo pipefail
cd "$(dirname "$0")/.."
# (aceita também as .img de antes do nome novo, retromachine-os-*.)
IMG="${1:-$(ls -t target/img/sixteen-pi-*.img.xz target/img/retromachine-os-*.img.xz 2>/dev/null | head -1)}"
[ -f "$IMG" ] || { echo "rode scripts/build-img.sh antes"; exit 1; }

read -r -s -p "nova senha do SSH (vazio = fica a padrão, superpi): " P1; echo
if [ -n "$P1" ]; then
    read -r -s -p "repita: " P2; echo
    [ "$P1" = "$P2" ] || { echo "senhas diferentes"; exit 1; }
    [ ${#P1} -ge 6 ] || { echo "pelo menos 6 caracteres"; exit 1; }
fi
read -r -p "Wi-Fi, nome da rede (vazio = só cabo): " SSID
PSK=""
if [ -n "$SSID" ]; then read -r -s -p "senha do Wi-Fi: " PSK; echo; fi
read -r -p "país do Wi-Fi [BR]: " COUNTRY; COUNTRY=${COUNTRY:-BR}

HASH=""
[ -z "$P1" ] || HASH=$(printf '%s' "$P1" | docker run --rm -i --platform linux/arm64 retroplay-img-build \
    sh -c 'apt-get -qq update >/dev/null && apt-get -qq install -y openssl >/dev/null && openssl passwd -6 -stdin')
TXT=$(mktemp); trap 'rm -f "$TXT"' EXIT
{
    [ -n "$HASH" ] && echo "password_hash=$HASH"
    echo "wifi_country=$COUNTRY"
    [ -n "$SSID" ] && echo "wifi_ssid=$SSID" && echo "wifi_psk=$PSK"
} > "$TXT"

OUT="${IMG%.img.xz}-pessoal.img"
echo "== descompactando"
xz -dc -T0 "$IMG" > "$OUT"
docker run --rm --platform linux/arm64 -v "$PWD":/src -v "$TXT":/retroplay.txt:ro -w /src \
    retroplay-img-build bash -c '
set -e
apt-get -qq update >/dev/null && apt-get -qq install -y mtools >/dev/null
OFF=$(parted -sm "$1" unit B print | awk -F: "\$1==1 {gsub(\"B\",\"\",\$2); print \$2}")
mcopy -o -i "$1@@$OFF" /retroplay.txt ::retroplay.txt
mdir -i "$1@@$OFF" ::retroplay.txt' _ "/src/$OUT"
echo "pronto: $OUT (tem a senha do Wi-Fi: não compartilhe este arquivo)"
