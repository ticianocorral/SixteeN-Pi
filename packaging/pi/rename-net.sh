#!/usr/bin/env bash
# O nome do SixteeN Pi na rede: hostname `sixteen-pi` (sixteen-pi.local) e a
# pasta `[sixteen-pi]` no Samba. Troca o nome antigo (`retroplay`) dos Pis
# instalados antes da 1.13; num Pi que já está com o nome novo, não faz nada.
# Chamado pelo setup.sh e pelo scripts/deploy-pi.sh. Usa sudo.
#   bash rename-net.sh
set -euo pipefail
NEW=sixteen-pi
OLD=retroplay
changed=""

cur=$(tr -d '[:space:]' < /etc/hostname 2>/dev/null || true)
if [ "$cur" = "$OLD" ]; then
    echo "== nome na rede: $OLD.local vira $NEW.local"
    echo "$NEW" | sudo tee /etc/hostname >/dev/null
    if grep -q '^127\.0\.1\.1' /etc/hosts; then
        sudo sed -i "s/^127\.0\.1\.1[[:space:]].*/127.0.1.1\t$NEW/" /etc/hosts
    else
        printf '127.0.1.1\t%s\n' "$NEW" | sudo tee -a /etc/hosts >/dev/null
    fi
    [ -n "${RETROPLAY_IMG:-}" ] || sudo hostname "$NEW"
    changed=1
fi

SMB=/etc/samba/smb.conf
if [ -f "$SMB" ] && grep -q "^\[$OLD\]" "$SMB"; then
    echo "== pasta na rede: smb://.../$OLD vira smb://$NEW.local/$NEW"
    sudo sed -i "s/^\[$OLD\]/[$NEW]/; s/^# $OLD: roms, saves/# $NEW: roms, saves/" "$SMB"
    changed=1
fi

# Fora da imagem, avisa a rede do nome novo na hora (sem reiniciar o Pi).
if [ -n "$changed" ] && [ -z "${RETROPLAY_IMG:-}" ]; then
    for svc in avahi-daemon smbd nmbd; do
        systemctl is-active --quiet "$svc" && sudo systemctl restart "$svc" || true
    done
fi
