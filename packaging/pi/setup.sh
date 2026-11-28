#!/usr/bin/env bash
# Prepara um Pi OS Lite 64-bit recém-gravado para o RetroPlay_OS. Roda UMA vez,
# no Pi, como o usuário normal (usa sudo onde precisa):
#   bash setup.sh
set -euo pipefail

HOME_DIR="$HOME"
APP="$HOME_DIR/retroplay"
JOGOS="$HOME_DIR/jogos"
BUILDBOT="https://buildbot.libretro.com/nightly/linux/aarch64/latest"
CORES=(fceumm snes9x pcsx_rearmed picodrive)

echo "== pacotes"
sudo apt-get update
sudo apt-get install -y --no-install-recommends \
    libdrm2 libgbm1 libegl1 libgles2 libasound2 libudev1 \
    unzip curl rsync

echo "== pastas"
mkdir -p "$APP/cores" "$APP/saves" "$JOGOS"/{nes,snes,psx,genesis,bios}

echo "== cores libretro (aarch64, buildbot oficial)"
for c in "${CORES[@]}"; do
    so="$APP/cores/${c}_libretro.so"
    if [ ! -f "$so" ]; then
        curl -fsSL "$BUILDBOT/${c}_libretro.so.zip" -o "/tmp/${c}.zip"
        unzip -o -q "/tmp/${c}.zip" -d "$APP/cores"
        rm -f "/tmp/${c}.zip"
    fi
    echo "   $c ok"
done

echo "== acesso ao vídeo, som e controles sem root"
sudo usermod -aG video,render,audio,input "$USER"

echo "== config padrão"
if [ ! -f "$APP/retroplay.cfg" ]; then
    cat > "$APP/retroplay.cfg" <<'CFG'
# RetroPlay_OS — editável pela tela de opções, por SSH ou tirando o SD.
network = on
aspect = 4:3
resolution = 1280x720
zaparoo_mode = off
CFG
fi

echo "== HDMI em 720p"
CONFIG=/boot/firmware/config.txt
if ! grep -q "retroplay" "$CONFIG"; then
    sudo tee -a "$CONFIG" >/dev/null <<'TXT'

# retroplay: 720p no HDMI, sem o splash do arco-íris
hdmi_group=1
hdmi_mode=4
disable_splash=1
TXT
fi

echo "pronto. Faça logout/login (ou reboot) para os grupos valerem."
