# Documentación de PokéSurvivor

**Estado:** vivo · **Actualizado: 2026-12-10**. Cada documento lleva arriba su estado (vigente, referencia, foto de una fecha, en pausa o archivado) y su fecha. Las normas fijas de trabajo y publicación están en [../CLAUDE.md](../CLAUDE.md).
Lo que cambia cara al jugador va en `js/data/changelog.js`; el «porqué» y las notas largas, en el vault de
Obsidian (repo privado `pokesurvivor-vault`).

## Para empezar
| Documento | Qué es |
|---|---|
| [../README.md](../README.md) | Qué es el juego, cómo se juega, estructura del repo y cómo compilar |
| [../GDD.md](../GDD.md) | Diseño detallado del juego (reescrito el 10-12-2026 con las respuestas del cuestionario) y registro de decisiones |
| [2.0-ESTADO.md](2.0-ESTADO.md) | Estado actual en una página (índice). El diario largo de la 2.0 está en el vault |
| [IDEAS.md](IDEAS.md) | Lista de ideas y pendientes por prioridad (incluye el bloque 10: versión nativa de Windows) |
| [PUBLICAR.md](PUBLICAR.md) | Publicar en GitHub Pages y actualizar |
| [LOCALIZATION.md](LOCALIZATION.md) | Idiomas (sólo español e inglés) y textos nuevos |

## Servidores y red
[FIREBASE.md](FIREBASE.md) (cuentas, nube, reglas) · [MULTIPLAYER_PROTOCOL.md](MULTIPLAYER_PROTOCOL.md) (tramas binarias del cooperativo) ·
[DOMINIO.md](DOMINIO.md) y [SEO.md](SEO.md) (dominio propio y buscadores; esta copia no tiene dominio propio) ·
[../infra/coturn/README.md](../infra/coturn/README.md) (TURN preparado, **no se usa**) · app de Windows: [../desktop-rust/LEEME.md](../desktop-rust/LEEME.md)

## Diseño, arte y rendimiento
[DISENO.md](DISENO.md) (sistema de diseño de la interfaz) · [ESTILO-ARTE.md](ESTILO-ARTE.md) (arte con pxl) ·
[INVENTARIO-ASSETS.md](INVENTARIO-ASSETS.md) · [ANIMACIONES-LEGENDARIOS.md](ANIMACIONES-LEGENDARIOS.md) ·
[RENDIMIENTO.md](RENDIMIENTO.md) y [FPS-TECNOLOGIA.md](FPS-TECNOLOGIA.md)

## Contenido y equilibrio (estudios de referencia)
[MEGAEVOLUCIONES.md](MEGAEVOLUCIONES.md) · [JEFES.md](JEFES.md) · [AUDITORIA-ATAQUES.md](AUDITORIA-ATAQUES.md) y su
[tabla](AUDITORIA-ATAQUES-tabla.md) · [ESTUDIO-ATAQUES.md](ESTUDIO-ATAQUES.md) · [ESTUDIO-POKEMON.md](ESTUDIO-POKEMON.md).
Son fotos de una fecha: para medir de nuevo, skill `medir-equilibrio` (`tools/balance.cjs`, `tools/curve.cjs`).

## Archivo (histórico, ya no se mantiene)
En [archivo/](archivo/): [CUESTIONARIO-IDEAS](archivo/CUESTIONARIO-IDEAS.md) (respondido el 10-12-2026; capturas en `archivo/cuestionario/`), [1.0-MEDIDA-ANTES](archivo/1.0-MEDIDA-ANTES.md), [1.5-MEDIDA-ANTES](archivo/1.5-MEDIDA-ANTES.md),
[PROMPT-2.0](archivo/PROMPT-2.0.md), [ESTUDIO-PARTIDAS-BOT](archivo/ESTUDIO-PARTIDAS-BOT.md),
[REVISION-ATAQUES](archivo/REVISION-ATAQUES.md), [EQUILIBRIO-ATAQUES](archivo/EQUILIBRIO-ATAQUES.md).
Los comentarios de `js/` que citan estas rutas (`docs/PROMPT-2.0.md`, `docs/1.5-MEDIDA-ANTES.md`,
`docs/ESTUDIO-PARTIDAS-BOT.md`) deben leerse con `archivo/` delante.
