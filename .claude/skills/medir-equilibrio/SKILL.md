---
name: medir-equilibrio
description: Mide el equilibrio de PokéSurvivor antes y después de un cambio de ataques, pasivas, Pokémon, megas o dificultad, con las herramientas del repositorio y la norma de evolución. Úsala tras tocar combate o dificultad, o si el dueño pide medir. Sólo para el proyecto PokéSurvivor.
---

# Medir el equilibrio de PokéSurvivor

Mide siempre **antes contra después** con el mismo método. Sin medición detrás no hay conclusión. Ejecuta los comandos desde la raíz del worktree correspondiente. Guarda los archivos en el bloc temporal de la sesión o en `../pokesurvivor-tmp`, nunca en el repositorio.

## 1. Combate sin azar (rápido, siempre)
`balance.cjs` carga el combate real contra muñecos, con semilla: sale siempre igual.

```bash
# en un worktree de origin/main
node tools/balance.cjs --pasivos --todas --json antes.json
# en el worktree del cambio
node tools/balance.cjs --pasivos --todas --json despues.json
node tools/equilibrio.cjs antes.json despues.json --norma
```

`--norma` sola no sirve: necesita los dos archivos.

**Norma de evolución:** evolución / nivel máximo × 0.74 / 1.08 ≥ 1.2, contra jefe **y** contra horda. Se aceptan ×1.17-1.19 como margen ya conocido (Rueda Fuego, Orbes Espectro, Meteoros, Látigo Cepa, Hierba Lazo, Tóxico). Por debajo de eso, avisa.

Regla de ajuste del dueño: baja lo que esté muy fuerte para dejarlo a la par. No subas lo flojo salvo que se quede muy por debajo y no valga para el final. `tools/equilibrio.cjs --propone antes.json` propone factores.

## 2. Por Pokémon
```bash
node tools/medir-pokemon.cjs despues.json --antes antes.json --json pok.json > informe.md
node tools/medir-mega.cjs pok.json
```

Ojo: `medir-mega` no cuenta habilidades, y su ritmo rápido es 75 s de mega cada 105 s (71 % del tiempo).

## 3. Partidas con bot (lento, sólo si cambia la dificultad o el final)
Usa `curve.cjs` en segundo plano (`run_in_background`), con Chrome sin ventana. Trabajos `dex:mejoras:repeticiones`, con `max` o `zero`.

```bash
# puppeteer-core lo deja el script de entorno en ../pokesurvivor-tmp/pp; Chrome/Chromium en /usr/bin o CHROME=<ruta>
node tools/curve.cjs --par 4 --speed 3 --pp ../pokesurvivor-tmp/pp/node_modules --out ../pokesurvivor-tmp/curva-<tema> 225:max:3 6:max:3 445:max:3 150:max:3 6:zero:3
node tools/curve.cjs --report ../pokesurvivor-tmp/curva-<tema>
```

Referencias: 225 Delibird (flojo), 6 Charizard (medio), 445 Garchomp y 150 Mewtwo (fuertes). `--mega` hace usar las megas. Para un ataque en concreto, `tools/laboratorio.cjs`.

Objetivo del dueño: con mejoras al máximo se llega con esfuerzo al minuto 20-30 y la primera caída va en el 15 o más tarde; sin mejoras se cae hacia el 8-15; los minutos 20-30 son los más duros.

## 4. Leer con honradez
- El bot usa medianas. Con 15 partidas por lado se pueden comparar; con 4-8, di que está dentro del ruido.
- Dos partidas iguales difieren ×1,3 de normal y ×2 a veces. El laboratorio sirve para los extremos, no para un 10 %.
- El bot es inmortal: «primera» es cuándo habría caído de verdad.
- Si cambió una regla después de medir, di que esa medida ya no vale.

## 5. Informar
Tabla corta antes y después, número de partidas, qué ataques o Pokémon se salen, y qué no se midió. Añade lo importante al vault (`03 Estado/Diario.md`) y, si cambia el estado, al resumen de `docs/2.0-ESTADO.md`.
