---
name: analizar-partidas
description: Analiza las partidas reales del dueño o de los jugadores de PokéSurvivor (exportadas o de la nube) y saca conclusiones de dificultad, ataques y fallos. Úsala si el dueño dice que ha jugado o pide estudiar datos. Sólo para el proyecto PokéSurvivor.
---

# Analizar partidas de PokéSurvivor

Son datos anónimos de jugadores: no los subas al repositorio público ni a otros servicios. Trabaja en el bloc temporal de la sesión.

## 1. Conseguir los datos
- **Del aparato:** en el juego, Misiones › Perfil › «Historial de partidas» → Exportar. El dueño te da el JSON.
- **De todos (nube):** «Historial de partidas» → botón «Las de todos», sólo el dueño con su cuenta. También se ven en la consola de Firebase, colección `stats`, proyecto `pokesurvivor-paul`, abierta en su Chrome: pídele que inicie sesión él. Sólo lee: nunca cambies nada de Firebase ni actives Identity Platform o Blaze.
- **Sin archivo:** pide que exporte. No inventes conclusiones.

## 2. Resumir
Ejecuta desde la raíz del repo:

```bash
node tools/analizar-partidas.cjs <partidas.json> [más.json] --json resumen.json
```

Filtros: `--ver <huella>` sólo esa versión, `--desde AAAA-MM-DD`, `--modo solo|grupo`, `--min <s>` (por defecto 30), `--top N`. Junta varios archivos sin repetir partidas.

Filtra por la huella actual (`version.json` publicado): lo anterior a un cambio de equilibrio no vale para juzgarlo.

## 3. Qué mirar
- **Dificultad:** duración, primera caída y quién tumba. Objetivo del dueño: con mejoras, llegar con esfuerzo al minuto 20-30; sin mejoras, caer hacia el 8-15.
- **Final de partida:** si las pasivas a 10 lo hicieron más fácil, y si las evoluciones llegan tarde.
- **Ataques:** cuáles pegan mucho o poco contra jefes y horda. Vigilar Bucle Arena, Rayo Aurora, Fuego Fatuo y Rayo Carga.
- **Megas:** cuántas se usan por partida. Sin espera entre megas, ver si está casi siempre puesta al final.
- **Pantalla negra en iPhone:** «Fallos de dibujo» en el detalle de cada partida del «Historial de partidas» y `ps.gfx.log` en el aparato. `analizar-partidas.cjs` todavía no lo resume: búscalo en el JSON exportado. La línea dice en qué capa estaba el fallo: es la pista para encontrar la causa, sin confirmar todavía.
- **Rendimiento:** FPS por aparato.

## 4. Concluir
- Empieza por el resultado, en español sencillo.
- Di siempre cuántas partidas hay, de qué versión y de qué Pokémon. Con 2 o 3 partidas son pistas, no conclusiones.
- Separa lo que se ve en los datos de lo que supones.
- Si propones un cambio, di cómo se mediría con `/medir-equilibrio`. No toques el juego sin que el dueño lo pida.
- Guarda lo descubierto en el vault: entrada en `03 Estado/Diario.md` y nota del tema en `02 Juego/<tema>/` o `04 Técnico/<tema>/` (ver `01 Proyecto/Organización del vault.md`).
