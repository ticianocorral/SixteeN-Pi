#!/usr/bin/env bash
# Prepara um Pi OS Lite 64-bit recém-gravado para o SixteeN Pi. Roda UMA vez,
# no Pi, como o usuário normal (usa sudo onde precisa):
#   bash setup.sh
# Também é usado por scripts/build-img.sh dentro de um chroot da imagem
# (RETROPLAY_IMG=1): aí nada é iniciado, só habilitado para o próximo boot.
set -euo pipefail

if [ -n "${RETROPLAY_IMG:-}" ]; then NOW=""; else NOW="--now"; fi

HOME_DIR="$HOME"
APP="$HOME_DIR/retroplay"
# A pasta da rede: roms/, saves/, states/, screenshots/, assets/, bios/ (o sistema fica em $APP).
DADOS="$HOME_DIR/dados"
CORES=(snes9x)

echo "== pacotes"
sudo apt-get update
sudo apt-get install -y --no-install-recommends \
    libdrm2 libgbm1 libegl1 libgles2 libegl-mesa0 libgl1-mesa-dri \
    libasound2 libudev1 \
    unzip curl rsync samba avahi-daemon network-manager rfkill

echo "== pastas"
mkdir -p "$APP/cores" "$DADOS"/{roms,saves}/snes "$DADOS"/{states,screenshots,bios} "$DADOS/assets/consoles"
# assets/snes/: cover/ (capa), cart/ (cartucho), infos/ (ano).
mkdir -p "$DADOS"/assets/snes/{cover,cart,infos}
# Layout antigo (~/jogos, ~/retroplay/saves, ~/retroplay/media): move para ~/dados.
if [ -d "$HOME_DIR/jogos" ]; then
    [ -d "$HOME_DIR/jogos/snes" ] && cp -an "$HOME_DIR/jogos/snes/." "$DADOS/roms/snes/"
    [ -d "$HOME_DIR/jogos/bios" ] && cp -an "$HOME_DIR/jogos/bios/." "$DADOS/bios/"
fi
[ -d "$APP/saves" ] && cp -an "$APP/saves/." "$DADOS/saves/"
[ -d "$APP/media" ] && cp -an "$APP/media/." "$DADOS/assets/"

echo "== cores libretro (compilados no Mac por scripts/build-cores.sh)"
for c in "${CORES[@]}"; do
    so="$APP/cores/${c}_libretro.so"
    [ -f "$so" ] || { echo "falta $so: rode scripts/build-cores.sh e scripts/deploy-pi.sh no Mac"; exit 1; }
    # Um core feito para um sistema mais novo só falharia ao abrir o jogo.
    if ldd "$so" 2>&1 | grep "not found"; then
        echo "o core $c não serve neste sistema"
        exit 1
    fi
    echo "   $c ok"
done

echo "== acesso ao vídeo, som, controles e leitor NFC sem root"
sudo usermod -aG video,render,audio,input,dialout "$USER"

echo "== Zaparoo Core (cartões NFC), serviço do usuário"
# Versão fixa. A 2.24.0 é a primeira com que o app do celular pareia (PIN):
# no Linux o Core recusa conexão remota sem pareamento.
ZAP_VER=2.24.0
ZAP_DIR="$HOME_DIR/zaparoo"
if [ ! -x "$ZAP_DIR/zaparoo" ]; then
    tmp=$(mktemp -d)
    curl -fsSL "https://github.com/ZaparooProject/zaparoo-core/releases/download/v$ZAP_VER/zaparoo-linux_arm64-$ZAP_VER.tar.gz" -o "$tmp/z.tgz"
    tar -xzf "$tmp/z.tgz" -C "$tmp"
    mkdir -p "$ZAP_DIR"
    install -m 0755 "$(find "$tmp" -type f -name zaparoo | head -1)" "$ZAP_DIR/zaparoo"
    rm -rf "$tmp"
fi
echo "   zaparoo $("$ZAP_DIR/zaparoo" -version 2>/dev/null || echo "$ZAP_VER")"
# Regras de udev dos leitores (PN532 serial, ACR122U) e o blacklist do ACR122U.
sudo "$ZAP_DIR/zaparoo" -install hardware || echo "   aviso: zaparoo -install hardware falhou (refaça no Pi)"
# O launcher do SixteeN Pi: retroplay-ctl é o próprio binário.
sudo ln -sf "$APP/retroplay" /usr/local/bin/retroplay-ctl
# O launcher custom do SNES, apontando para ~/dados/roms/snes.
mkdir -p "$HOME_DIR/.local/share/zaparoo/launchers"
"$APP/retroplay" zaparoo-launchers "$DADOS/roms" /usr/local/bin/retroplay-ctl \
    > "$HOME_DIR/.local/share/zaparoo/launchers/retroplay.toml"
# Serviço do usuário (o Core não roda como root), ligado no boot sem login.
mkdir -p "$HOME_DIR/.config/systemd/user/default.target.wants"
cat > "$HOME_DIR/.config/systemd/user/zaparoo.service" <<UNIT
[Unit]
Description=Zaparoo Core

[Service]
ExecStart=$ZAP_DIR/zaparoo -daemon
Restart=on-failure
RestartSec=3

[Install]
WantedBy=default.target
UNIT
ln -sf ../zaparoo.service "$HOME_DIR/.config/systemd/user/default.target.wants/zaparoo.service"
sudo mkdir -p /var/lib/systemd/linger
sudo touch "/var/lib/systemd/linger/$USER"

echo "== som no HDMI (a TV)"
# Sem PulseAudio/PipeWire, o "default" do ALSA é a placa 0: no Pi 3 é a
# saída de fone (P2), e o jogo ficava mudo na TV. O HDMI (vc4hdmi) só aceita
# IEC958: o "hdmi:" do alsa-lib converte, e o plug ajusta taxa e formato.
sudo tee /etc/asound.conf >/dev/null <<'ASOUND'
# retroplay: som do sistema e dos jogos no HDMI.
pcm.!default {
    type plug
    slave.pcm "hdmi:CARD=vc4hdmi,DEV=0"
}
ctl.!default {
    type hw
    card vc4hdmi
}
ASOUND

echo "== config padrão"
if [ ! -f "$APP/retroplay.cfg" ]; then
    cat > "$APP/retroplay.cfg" <<'CFG'
# SixteeN Pi — editável pela tela de opções ou por SSH.
network = on
aspect = 4:3
resolution = 1920x1080
zaparoo_mode = off
show_stats = off
CFG
fi

echo "== pasta na rede (smb://sixteen-pi.local/sixteen-pi: roms, saves, states, screenshots, assets, bios)"
# Tira o compartilhamento antigo [jogos], se houver.
sudo sed -i '/^# retroplay: a pasta de jogos/d; /^\[jogos\]/,/^   hosts allow/d' /etc/samba/smb.conf
# Pi de antes da 1.13: hostname e pasta retroplay viram sixteen-pi.
bash "$APP/rename-net.sh"
if ! grep -q "^\[sixteen-pi\]" /etc/samba/smb.conf; then
    sudo tee -a /etc/samba/smb.conf >/dev/null <<SMB

# sixteen-pi: roms, saves, states, screenshots, assets e bios abertos só na rede local, sem senha.
[sixteen-pi]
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

echo "== SixteeN Pi ligando sozinho no boot"
chmod 0755 "$APP/retroplay-crashlog"
for unit in retroplay.service retroplay-splash.service; do
    sed "s/@USER@/$USER/g" "$APP/$unit" | sudo tee "/etc/systemd/system/$unit" >/dev/null
done
[ -n "${RETROPLAY_IMG:-}" ] || sudo systemctl daemon-reload
sudo systemctl enable retroplay.service retroplay-splash.service
sudo systemctl disable getty@tty1.service

echo "== boot quieto (sem texto do Linux na TV) e HDMI em 720p"
# O boot fica em 720p, que toda TV tem; quem troca para 1080p é o app, e só
# se a TV tiver esse modo.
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

echo "== 720p desde o firmware, sem o arco-íris do Pi no boot"
# O firmware liga a TV antes do Linux: sem hdmi_mode ele usa a resolução
# preferida da TV (1080p) e o driver KMS troca para 720p (video= no
# cmdline.txt) segundos depois. Com os dois, é 720p desde o início.
CONFIG=/boot/firmware/config.txt
if ! grep -q "retroplay" "$CONFIG"; then
    sudo tee -a "$CONFIG" >/dev/null <<'TXT'

# retroplay: sem o splash do arco-íris
disable_splash=1
TXT
fi
if ! grep -q "^hdmi_mode=4" "$CONFIG"; then
    sudo tee -a "$CONFIG" >/dev/null <<'TXT'
# retroplay: 720p60 (CEA) já no firmware, igual ao video= do cmdline.txt
hdmi_group=1
hdmi_mode=4
TXT
fi

echo "== CPU a 1100 MHz"
# Em vez dos 1400 do Pi 3 B+: tudo segue a 60 fps (Yoshi's Island com o
# Super FX 2 no snes9x leva ~9,5 ms por quadro) e o Pi puxa menos corrente,
# longe da subtensão que rebaixa o clock para 600 MHz com fonte fraca.
if ! grep -q "^arm_freq=" "$CONFIG"; then
    sudo tee -a "$CONFIG" >/dev/null <<'TXT'
# retroplay: CPU limitada a 1100 MHz (puxa menos corrente da fonte)
arm_freq=1100
TXT
fi

echo "== serviços que o SixteeN Pi não usa"
# Cada um acorda a CPU no boot, quando a corrente já está no pico. Nada aqui
# é do SixteeN Pi: modem 3G, atalhos de teclado e montagem de pendrive.
# Para voltar: sudo systemctl enable --now <serviço>.
for unit in ModemManager.service triggerhappy.service triggerhappy.socket udisks2.service; do
    sudo systemctl disable $NOW "$unit" 2>/dev/null || true
done
# Bluetooth: o rádio só fica ligado se já houver um aparelho pareado.
if [ -z "$(sudo find /var/lib/bluetooth -mindepth 2 -maxdepth 2 -type d -name '*:*' 2>/dev/null)" ]; then
    sudo systemctl disable $NOW bluetooth.service 2>/dev/null || true
    [ -n "${RETROPLAY_IMG:-}" ] || sudo rfkill block bluetooth 2>/dev/null || true
fi

echo "pronto. Reinicie (sudo reboot): o SixteeN Pi liga sozinho na TV."
