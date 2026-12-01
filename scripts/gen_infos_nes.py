#!/usr/bin/env python3
"""Gera `crates/domain/data/infos_nes.tsv`, o banco de infos do NES, das
mesmas fontes do SNES (SixteeN):

1. DAT No-Intro do NES (libretro-database, `metadat/no-intro`): nome
   canônico e região por CRC32.
2. Ano e editora por CRC32 (libretro-database, `metadat/releaseyear` e
   `metadat/publisher`).
3. Nota da IGDB (plataforma 18), do espelho GameDB do LizardByte no GitHub
   (`gh-pages/platforms/18.json` e um `games/<id>.json` por jogo).
4. Tempos do HowLongToBeat (história principal e com extras), do dataset
   comunitário `johagan94/hltb-dataset-plugin`, linhas com plataforma "NES".

IGDB e HLTB casam pelo nome normalizado (sem os "(...)", artigo no lugar,
só letras e números), igual ao `gen_infos_data.py` do SixteeN.

Formato (o mesmo do SNES): `CRC32\\tnome\\tano\\teditora\\tregião\\tnota\\t\\tmain\\textra`
(minutos; campo vazio = sem dado).

Uso (baixa tudo e guarda em cache na pasta dada, padrão `.cache/infos_nes`):

    python3 scripts/gen_infos_nes.py [pasta-de-cache]
"""

from __future__ import annotations

import csv
import json
import re
import sys
import unicodedata
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "crates/domain/data/infos_nes.tsv"
LIBRETRO = "https://raw.githubusercontent.com/libretro/libretro-database/master/metadat"
DAT = "Nintendo%20-%20Nintendo%20Entertainment%20System.dat"
GAMEDB = "https://raw.githubusercontent.com/LizardByte/GameDB/gh-pages"
HLTB = "https://raw.githubusercontent.com/johagan94/hltb-dataset-plugin/main/dataset/hltb_dataset_filtered.csv"

ARTIGO = re.compile(r"^(.*?),\s*(The|A|An)\b(.*)$", re.I)
PARENTESE = re.compile(r"\([^)]*\)|\[[^\]]*\]")


def fetch(url: str, cache: Path) -> Path:
    if not cache.exists():
        cache.parent.mkdir(parents=True, exist_ok=True)
        with urllib.request.urlopen(url, timeout=120) as r:
            cache.write_bytes(r.read())
    return cache


def normaliza(s: str) -> str:
    s = PARENTESE.sub(" ", s).strip()
    m = ARTIGO.match(s)
    if m:
        s = f"{m.group(2)} {m.group(1)} {m.group(3)}"
    s = unicodedata.normalize("NFKD", s)
    s = "".join(c for c in s if not unicodedata.combining(c)).lower().replace("&", " and ")
    return "".join(c for c in s if c.isalnum())


def blocks(text: str) -> list[str]:
    return re.findall(r"game \((.*?)\n\)", text, re.S)


def de_nointro(text: str) -> dict[str, tuple[str, str]]:
    out = {}
    for b in blocks(text):
        name = re.search(r'name "([^"]*)"', b)
        crc = re.search(r"crc ([0-9A-Fa-f]{8})", b)
        if not (name and crc):
            continue
        region = re.search(r'region "([^"]*)"', b)
        out.setdefault(crc.group(1).upper(), (name.group(1), region.group(1) if region else ""))
    return out


def de_meta(text: str, key: str) -> dict[str, str]:
    out = {}
    for b in blocks(text):
        v = re.search(rf'{key} "([^"]*)"', b)
        crc = re.search(r"crc ([0-9A-Fa-f]{8})", b)
        if v and crc and v.group(1).strip():
            out[crc.group(1).upper()] = v.group(1).strip()
    return out


def de_igdb(cache: Path) -> dict[str, int]:
    """nome normalizado → nota (0..100)."""
    idx_file = cache / "igdb_nes.json"
    if idx_file.exists():
        return json.loads(idx_file.read_text())
    plat = json.loads(fetch(f"{GAMEDB}/platforms/18.json", cache / "p18.json").read_text())
    games = plat["games"]

    def one(g):
        try:
            with urllib.request.urlopen(f"{GAMEDB}/games/{g['id']}.json", timeout=60) as r:
                d = json.load(r)
        except Exception:
            return None
        nota = d.get("total_rating") or d.get("rating") or d.get("aggregated_rating")
        return (g["name"], round(nota)) if nota else None

    idx: dict[str, int] = {}
    with ThreadPoolExecutor(16) as ex:
        for r in ex.map(one, games):
            if r:
                idx.setdefault(normaliza(r[0]), r[1])
    idx_file.write_text(json.dumps(idx, ensure_ascii=False))
    return idx


def de_hltb(path: Path) -> dict[str, tuple[str, str]]:
    """nome normalizado → (principal, extras) em minutos; empate: o mais votado."""
    best: dict[str, tuple[int, str, str]] = {}
    with open(path, encoding="utf-8") as f:
        for r in csv.DictReader(f):
            if "NES" not in [p.strip() for p in r["platform"].split(",")]:
                continue
            mins = lambda v: str(round(float(v) * 60)) if v else ""
            main, extra = mins(r["main_story"]), mins(r["main_plus_sides"])
            if not (main or extra):
                continue
            votes = int(r["main_story_polled"] or 0)
            k = normaliza(r["name"])
            if k not in best or votes > best[k][0]:
                best[k] = (votes, main, extra)
    return {k: (v[1], v[2]) for k, v in best.items()}


def main() -> None:
    cache = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / ".cache/infos_nes"
    nointro = de_nointro(fetch(f"{LIBRETRO}/no-intro/{DAT}", cache / "no-intro.dat").read_text(errors="replace"))
    years = de_meta(fetch(f"{LIBRETRO}/releaseyear/{DAT}", cache / "releaseyear.dat").read_text(errors="replace"), "releaseyear")
    pubs = de_meta(fetch(f"{LIBRETRO}/publisher/{DAT}", cache / "publisher.dat").read_text(errors="replace"), "publisher")
    igdb = de_igdb(cache)
    hltb = de_hltb(fetch(HLTB, cache / "hltb.csv"))

    lines = [
        "# gerado por scripts/gen_infos_nes.py — não editar à mão",
        "# infos unificadas por CRC32: nome\\tano\\teditora\\tregião\\tnota (IGDB)\\t\\tHLTB main\\tHLTB extra (minutos)",
    ]
    # O DAT tem dois CRCs por jogo (com e sem o cabeçalho iNES) e o ano e a
    # editora às vezes só estão num deles: vale o que houver pelo nome.
    by_name: dict[str, tuple[str, str]] = {}
    for crc, (name, _) in nointro.items():
        y = years.get(crc, "")
        y = y if len(y) == 4 and y.isdigit() else ""
        old = by_name.get(name, ("", ""))
        by_name[name] = (old[0] or y, old[1] or pubs.get(crc, ""))
    n = {"ano": 0, "editora": 0, "nota": 0, "hltb": 0}
    for crc, (name, region) in sorted(nointro.items(), key=lambda kv: kv[1][0].lower()):
        y, p = by_name[name]
        k = normaliza(name)
        nota = str(igdb.get(k, "")) if k in igdb else ""
        main_, extra = hltb.get(k, ("", ""))
        n["ano"] += bool(y)
        n["editora"] += bool(p)
        n["nota"] += bool(nota)
        n["hltb"] += bool(main_ or extra)
        lines.append("\t".join([crc, name, y, p, region, nota, "", main_, extra]))
    OUT.write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"{len(nointro)} jogos · " + " · ".join(f"{k} {v}" for k, v in n.items()), file=sys.stderr)


if __name__ == "__main__":
    main()
