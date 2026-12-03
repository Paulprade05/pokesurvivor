#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
Añade a js/data/pokedex.js las seis estadísticas oficiales de cada Pokémon que ya está
(1.5, bloque E: estadísticas clásicas, G.Classic), sin cambiar nada más ni la lista.

    python tools/fetch_base_stats.py

  st   [PS, Ataque, Defensa, At. Esp., Def. Esp., Velocidad] de los juegos (el mismo orden
       que st en js/data/megas.js). Sólo se enseñan: los números del juego (hp, spd, pa, sa,
       df, sd) no se tocan.

(tools/fetch_pokedex.py ya lo trae también; esto es para no rehacer la Pokédex entera.)
"""
import io
import json
import os
import re
import urllib.request
from concurrent.futures import ThreadPoolExecutor

API = 'https://pokeapi.co/api/v2'
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DEX = os.path.join(ROOT, 'js', 'data', 'pokedex.js')
ORDER = ['hp', 'attack', 'defense', 'special-attack', 'special-defense', 'speed']


def get(url, retries=4):
    for _ in range(retries):
        try:
            req = urllib.request.Request(url, headers={'User-Agent': 'pokesurvivor-tools/1.0'})
            with urllib.request.urlopen(req, timeout=40) as r:
                return json.load(r)
        except Exception:
            pass
    return None


def stats(dex):
    p = get(f'{API}/pokemon/{dex}')
    if not p:
        return dex, None
    b = {st['stat']['name']: int(st['base_stat']) for st in p['stats']}
    return dex, [b[k] for k in ORDER]


def main():
    src = io.open(DEX, encoding='utf-8', newline='').read()
    rows = re.findall(r'^  (\{"dex":.*\}),?\r?$', src, re.M)
    dexes = [json.loads(r)['dex'] for r in rows]
    print(f'Bajando las estadísticas oficiales de {len(dexes)} Pokémon de PokeAPI...')
    got = {}
    with ThreadPoolExecutor(max_workers=8) as ex:
        for i, (d, s) in enumerate(ex.map(stats, dexes), 1):
            if s:
                got[d] = s
            if i % 100 == 0 or i == len(dexes):
                print(f'  {i}/{len(dexes)}')
    miss = [d for d in dexes if d not in got]
    if miss:
        raise SystemExit(f'Faltan {len(miss)} (no se cambia nada): {miss[:20]}')

    bad = []

    def fix(m):
        o = json.loads(m.group(1))
        st = got[o['dex']]
        # Comprobación: las defensas del juego son las oficiales tal cual.
        if o.get('df') != st[2] or o.get('sd') != st[4]:
            bad.append(o['dex'])
        o.pop('st', None)
        out = {}
        for k, v in o.items():
            out[k] = v
            if k == 'sd':
                out['st'] = st
        return '  ' + json.dumps(out, ensure_ascii=False, separators=(',', ':')) + m.group(2)

    src = re.sub(r'^  (\{"dex":.*\})(,?)(?=\r?$)', fix, src, flags=re.M)
    note = ' * st: los oficiales (PS, Ataque, Defensa, At. Esp., Def. Esp., Velocidad): estadísticas clásicas (G.Classic).'
    if note not in src:
        src = re.sub(r'( \* pa/sa: [^\r\n]*)(\r?\n)', lambda m: m.group(1) + m.group(2) + note + m.group(2), src, count=1)
    io.open(DEX, 'w', encoding='utf-8', newline='').write(src)
    print('ok:', len(got), 'Pokémon con st', '· defensas distintas de las oficiales:', bad[:20] if bad else 'ninguna')


if __name__ == '__main__':
    main()
