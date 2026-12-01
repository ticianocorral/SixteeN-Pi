#!/usr/bin/env python3
"""Completa o ano e a editora vazios de `crates/domain/data/infos_snes.tsv`
com o libretro-database (por CRC32).

A tabela vem do SixteeN (`scripts/gen_infos_data.py`), que tira ano e editora
só do TOSEC; muita linha fica sem. O libretro-database tem os dois por CRC em
`metadat/releaseyear` e `metadat/publisher`. Só preenche campo vazio: o que
já está na tabela fica.

Uso (baixa os dois DATs do GitHub e regrava a tabela no lugar):

    python3 scripts/fill_infos_libretro.py

ou, com os DATs já baixados:

    python3 scripts/fill_infos_libretro.py releaseyear.dat publisher.dat
"""

from __future__ import annotations

import re
import sys
import urllib.request
from pathlib import Path

TSV = Path(__file__).resolve().parent.parent / "crates/domain/data/infos_snes.tsv"
BASE = "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat"
DAT = "Nintendo%20-%20Super%20Nintendo%20Entertainment%20System.dat"


def read_dat(text: str, key: str) -> dict[str, str]:
    out = {}
    for block in re.findall(r"game \((.*?)\n\)", text, re.S):
        value = re.search(rf'{key} "([^"]*)"', block)
        crc = re.search(r"crc ([0-9A-Fa-f]{8})", block)
        if value and crc and value.group(1).strip():
            out[crc.group(1).upper()] = value.group(1).strip()
    return out


def load(key: str, path: str | None) -> dict[str, str]:
    if path:
        text = Path(path).read_text(encoding="utf-8", errors="replace")
    else:
        with urllib.request.urlopen(f"{BASE}/{key}/{DAT}", timeout=60) as r:
            text = r.read().decode("utf-8", errors="replace")
    return read_dat(text, key)


def main() -> None:
    args = sys.argv[1:]
    years = load("releaseyear", args[0] if len(args) > 0 else None)
    pubs = load("publisher", args[1] if len(args) > 1 else None)

    lines = TSV.read_text(encoding="utf-8").split("\n")
    filled_y = filled_p = 0
    out = []
    for line in lines:
        if not line or line.startswith("#"):
            out.append(line)
            continue
        f = line.split("\t")
        crc = f[0].strip().upper()
        if len(f) > 2 and not f[2].strip():
            y = years.get(crc, "")
            if len(y) == 4 and y.isdigit():
                f[2] = y
                filled_y += 1
        if len(f) > 3 and not f[3].strip() and crc in pubs:
            f[3] = pubs[crc]
            filled_p += 1
        out.append("\t".join(f))
    TSV.write_text("\n".join(out), encoding="utf-8")
    print(f"ano: +{filled_y} · editora: +{filled_p} ({TSV.name})", file=sys.stderr)


if __name__ == "__main__":
    main()
