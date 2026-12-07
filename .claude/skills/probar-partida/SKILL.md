---
name: probar-partida
description: Juega PokéSurvivor en local como invitado para comprobar un cambio de verdad, en móvil (WebKit, perfil iPhone) o en PC, y saca capturas y errores. Úsala tras cambiar algo que se vea o se juegue. Sólo para el proyecto PokéSurvivor.
---

# Probar una partida de PokéSurvivor

Comprueba el comportamiento pedido, no sólo que cargue. Sin cuentas: siempre como invitado. Nada de escribir claves ni datos reales.

## 1. Servidor
Usa el worktree con el cambio y un puerto libre. Con `run_in_background`:

```bash
node <worktree>/tools/serve.cjs <worktree> <PUERTO>
```

- `http://localhost:<PUERTO>/dev.html?dev`: scripts sueltos. `window.G` se puede leer, útil para mirar el estado.
- `http://localhost:<PUERTO>/index.html`: la versión compilada. `G` es privado: se prueba por la interfaz. Úsala también si tocaste la compilación.
- Si cambiaste código, compila antes de probar `index.html`.

## 2. Elegir navegador
| Qué pruebas | Con qué |
|---|---|
| Móvil, iPhone, sin ventana | Playwright MCP (`mcp__playwright__*`): WebKit, iPhone 15 en horizontal, sin ventana y perfil nuevo cada vez |
| PC, o el dueño quiere verlo | Panel del navegador (`mcp__Claude_Browser__*`) |

En la nube no hay panel: usa Playwright (WebKit para móvil; Chromium para PC). En el PC del dueño, `preview_start` lee `.claude/launch.json` del repo. Si el panel está oculto `requestAnimationFrame` no corre: añade `?raf=1` a la dirección (sólo existe en `tools/serve.cjs`).

Si `mcp__playwright__*` no está en la sesión, búscalo con ToolSearch. Si sigue sin estar, usa el panel y dilo en el informe.

## 3. Entrar
«Jugar como invitado» → 8 preguntas → «¡Vamos juntos!» → «Jugar». La primera partida de un perfil nuevo pasa siempre por aquí.

## 4. Probar
1. Lleva la partida hasta el caso del cambio, tocando la interfaz como un jugador. Con `dev.html` puedes forzar estado desde `G`, pero dilo en el informe.
2. Mira errores de consola y peticiones fallidas.
3. Si tocaste pantallas: móvil horizontal, móvil de pie y PC.
4. Saca una captura del resultado y envíasela al dueño con `SendUserFile` si el cambio se ve.

## 5. Informar
Di exactamente qué navegador y qué tamaño usaste, y qué forzaste.

**Límite:** WebKit de Playwright en Windows no es Safari en iPhone, y `navigator.maxTouchPoints` da 0 aunque simule el perfil: si el juego decide por eso, los botones táctiles pueden no salir igual. Sirve para pantallas, botones, toques y fallos de motor. No prueba memoria, pérdida de lienzos ni rendimiento de iOS (por ejemplo, la pantalla negra). Escribe siempre «sin probar en iPhone real».

Al acabar, para el servidor y borra la entrada temporal de `launch.json`.
