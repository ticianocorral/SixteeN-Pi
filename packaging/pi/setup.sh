#!/usr/bin/env bash
# Prepara um Pi OS Lite 64-bit recém-gravado para o RetroPlay_OS. Roda UMA vez,
# no Pi, como o usuário normal (usa sudo onde precisa):
#   bash setup.sh
# Também é usado por scripts/build-img.sh dentro de um chroot da imagem
# (RETROPLAY_IMG=1): aí nada é iniciado, só habilitado para o próximo boot.
set -euo pipefail

if [ -n "${RETROPLAY_IMG:-}" ]; then NOW=""; else NOW="--now"; fi

HOME_DIR="$HOME"
APP="$HOME_DIR/retroplay"
# A pasta da rede: roms/, saves/, assets/, bios/ (o sistema fica em $APP).
DADOS="$HOME_DIR/dados"
BUILDBOT="https://buildbot.libretro.com/nightly/linux/aarch64/latest"
CORES=(fceumm snes9x pcsx_rearmed picodrive)

echo "== pacotes"
sudo apt-get update
sudo apt-get install -y --no-install-recommends \
    libdrm2 libgbm1 libegl1 libgles2 libegl-mesa0 libgl1-mesa-dri \
    libasound2 libudev1 \
    unzip curl rsync samba avahi-daemon network-manager rfkill

echo "== pastas"
mkdir -p "$APP/cores" "$DADOS"/{roms,saves}/{nes,snes,psx,genesis} "$DADOS/assets/consoles" "$DADOS/bios"
# assets/<console>/: cover/ (capa), cart/ (cartucho ou CD), infos/ (ano).
mkdir -p "$DADOS"/assets/{nes,snes,psx,genesis}/{cover,cart,infos}
# Layout antigo (~/jogos, ~/retroplay/saves, ~/retroplay/media): move para ~/dados.
if [ -d "$HOME_DIR/jogos" ]; then
    for c in nes snes psx genesis; do
        [ -d "$HOME_DIR/jogos/$c" ] && cp -an "$HOME_DIR/jogos/$c/." "$DADOS/roms/$c/"
    done
    [ -d "$HOME_DIR/jogos/bios" ] && cp -an "$HOME_DIR/jogos/bios/." "$DADOS/bios/"
fi
[ -d "$APP/saves" ] && cp -an "$APP/saves/." "$DADOS/saves/"
[ -d "$APP/media" ] && cp -an "$APP/media/." "$DADOS/assets/"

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
# RetroPlay_OS — editável pela tela de opções ou por SSH.
network = on
aspect = 4:3
resolution = 1280x720
zaparoo_mode = off
show_stats = off
CFG
fi

echo "== pasta na rede (smb://retroplay.local/retroplay: roms, saves, assets, bios)"
# Tira o compartilhamento antigo [jogos], se houver.
sudo sed -i '/^# retroplay: a pasta de jogos/d; /^\[jogos\]/,/^   hosts allow/d' /etc/samba/smb.conf
if ! grep -q "^\[retroplay\]" /etc/samba/smb.conf; then
    sudo tee -a /etc/samba/smb.conf >/dev/null <<SMB

# retroplay: roms, saves, assets e bios abertos só na rede local, sem senha.
[retroplay]
   path = $DADOS
   browseable = yes
   read only = no
   guest ok = yes
   force user = $USER
   hosts allow = 127. 10. 192.168. 172.16.0.0/12
SMB
    grep -q "map to guest = Bad User" /etc/samba/smb.conf || \
        sudo sed -i 's/^\[global\]/[global]\n   map to guest = Bad User\n   server min protocol = SMB2/' /etc/samba/smb.conf
fi
sudo systemctl enable $NOW smbd nmbd avahi-daemon

echo "== rede liga/desliga e desligar pelo app (sudo só para isso)"
sudo install -m 0755 "$APP/retroplay-net" /usr/local/bin/retroplay-net
echo "$USER ALL=(root) NOPASSWD: /usr/local/bin/retroplay-net, /usr/bin/systemctl poweroff, /usr/bin/systemctl restart retroplay.service" \
    | sudo tee /etc/sudoers.d/retroplay >/dev/null
sudo chmod 0440 /etc/sudoers.d/retroplay
sudo visudo -cf /etc/sudoers.d/retroplay

echo "== RetroPlay_OS ligando sozinho no boot"
for unit in retroplay.service retroplay-splash.service; do
    sed "s/@USER@/$USER/g" "$APP/$unit" | sudo tee "/etc/systemd/system/$unit" >/dev/null
done
[ -n "${RETROPLAY_IMG:-}" ] || sudo systemctl daemon-reload
sudo systemctl enable retroplay.service retroplay-splash.service
sudo systemctl disable getty@tty1.service

echo "== boot quieto (sem texto do Linux na TV) e HDMI em 720p"
# "splash" faz o firstboot do Pi OS manter o "quiet" (sem ele, o firstboot
# apaga o quiet). Com o driver KMS, a resolução vai aqui (video=), não no
# hdmi_mode do config.txt.
CMDLINE=/boot/firmware/cmdline.txt
if ! grep -q "logo.nologo" "$CMDLINE"; then
    sudo sed -i 's/$/ quiet splash loglevel=0 logo.nologo vt.global_cursor_default=0 consoleblank=0/' "$CMDLINE"
    sudo sed -i 's/console=tty1/console=tty3/' "$CMDLINE"
fi
grep -q " splash" "$CMDLINE" || sudo sed -i 's/$/ splash/' "$CMDLINE"
grep -q "quiet" "$CMDLINE" || sudo sed -i 's/$/ quiet/' "$CMDLINE"
grep -q "video=HDMI-A-1" "$CMDLINE" || sudo sed -i 's/$/ video=HDMI-A-1:1280x720@60/' "$CMDLINE"

echo "== sem o arco-íris do Pi no boot"
CONFIG=/boot/firmware/config.txt
if ! grep -q "retroplay" "$CONFIG"; then
    sudo tee -a "$CONFIG" >/dev/null <<'TXT'

# retroplay: sem o splash do arco-íris (720p fica no cmdline.txt, video=)
disable_splash=1
TXT
fi

echo "pronto. Reinicie (sudo reboot): o RetroPlay_OS liga sozinho na TV."
