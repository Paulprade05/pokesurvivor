# PokéSurvivor — cómo se trabaja y se publica

Normas fijas del dueño del proyecto. Se aplican SIEMPRE.

## Publicar una versión
1. Se edita `dev.html` (nunca `index.html`, que se genera).
2. `node tools/build.js && node tools/export_data.js && python tools/make_seo_pages.py`
   - `build.js` genera `index.html`, `js/app.min.js` y **`version.json`** (la huella de esta versión).
3. Commit (sin "Co-Authored-By" ni ninguna firma de IA) y `git push origin main` sólo cuando el dueño lo pida.

## Actualización automática de los jugadores (obligatorio)
Al publicar, todos los jugadores deben pasar a la versión nueva sin perder nada
(`js/core/updater.js`, mira `version.json` cada 5 min):
- **Fuera de partida** (menú, sala de cooperativo incluida): aviso de 5 s y la página se recarga.
  Si está en el gacha, la tienda de mejoras, los ajustes o escribiendo en un campo, espera a que termine.
- **En partida**: no se toca. Al acabar, la run se guarda como siempre y, al volver al menú, se recarga.
- Antes de recargar se sube a la nube lo pendiente.
No quitar `updater.js` ni la escritura de `version.json` en `tools/build.js`.

## Novedades (changelog)
Cada cambio de juego o arreglo de fallos va también en `js/data/changelog.js`
(español e inglés, en `new` / `chg` / `fix` de la fecha de hoy). Los cambios de
servidores, base de datos o costes NO van ahí.

## Idiomas
El juego está sólo en español e inglés (desde el 05-11-2026). Los textos nuevos van en
español y en `js/data/lang-en.js`; no se añaden otros idiomas.

## Servidores
Esta copia (repositorio Paulprade05/pokesurvivor) se publica en GitHub Pages:
https://paulprade05.github.io/pokesurvivor/ (sin dominio propio).
- Firebase: proyecto **pokesurvivor-paul** (desde el 23-10-2026, plan Spark gratis; autenticación
  normal: cuentas gratis sin límite). Cuentas con correo/contraseña y Google, Firestore en eur3,
  Realtime Database en europe-west1, reglas de `firestore.rules` y `database.rules.json`, clave de la
  web limitada a paulprade05.github.io, el dominio firebaseapp.com, localhost y 127.0.0.1.
  **Nunca** activar "Identity Platform" ni nada que lo active (funciones de bloqueo, MFA,
  "Actualizar para habilitar"): cobra por usuario. Nunca pasar al plan Blaze.
  (El juego original usa pokesurvivor-free, que sólo acepta su web.)
- Sin TURN ni Worker: el cooperativo va sólo con conexión directa (STUN gratis de Google;
  `G.TURN_API = ''` en `js/core/firebase-config.js`). No añadir nada de pago.
- Mantenimiento: `MAINTENANCE` en `js/main.js` (con `?dev` se puede entrar para probar).
## Trabajo con Claude (proyecto en la nube)
- Skills del proyecto en `.claude/skills/`:
  - `publicar`: sólo si el dueño lo pide en su último mensaje.
  - `probar-partida`
  - `medir-equilibrio`
  - `analizar-partidas`
- Segundo cerebro: vault de Obsidian en el repo privado `Paulprade05/pokesurvivor-vault`, clonado en `../pokesurvivor-vault`. Cada tarea añade una entrada a `03 Estado/Diario.md` y actualiza la nota del tema. Después ejecuta `python3 -I comprobar-vault.py .` y hace commit y push del vault.
- Un hilo por bloque o tarea, en modo caveman (respuestas cortas, resultado primero).
- Juego sólo en español e inglés.
- Arte con pxl y `docs/ESTILO-ARTE.md`, nunca PixelLab.
- Siempre como invitado; nunca crear cuentas.
- Nunca `--force` ni `--no-verify`.
