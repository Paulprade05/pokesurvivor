# Ideas y pendientes por prioridad

> **Estado:** vivo · **Actualizado: 2026-12-10** · Sale de las respuestas del dueño al cuestionario (vault: `01 Proyecto/Respuestas del cuestionario.md`) y de [../GDD.md](../GDD.md) §14.
> El orden lo decide Claude (el dueño lo pidió: «haz tú esto teniendo en cuenta todo»). Cada punto es un hilo propio con rama y PR; se publica sólo cuando el dueño lo pida.
> Tamaño: S = un archivo o textos · M = varios archivos · L = bloque entero. Criterio de orden: primero lo que arregla algo roto o confuso, luego lo que mide antes de tocar, luego lo que se nota al jugar, y al final lo grande.

## A. Ya (arreglos y medidas, poco riesgo)
| # | Idea | Tamaño | Por qué ahora |
|---|---|---|---|
| 1 | **Réplica**: +4 en normal y +6 en Sin fin, tope de 6 proyectiles; corregir el texto de la Mejora | S | El texto dice 3 y el código permite 8; protege el rendimiento |
| 2 | **Gacha sólo con tickets** (quitar el pago con monedas) | S-M | Decisión firme del dueño; evita medir la economía |
| 3 | **Medir los topes ×2 de las pasivas** (`/medir-equilibrio`, 15 partidas por lado) | M | Se publicaron sin medir |
| 4 | **Medir el rendimiento de Sin fin** (escena `sinfin-30min`, `tools/perf.cjs`) | M | Antes de tocar nada de proyectiles |
| 5 | **Coste real de Kecleon en partida** («te llevarás X menos») | S | Confunde hoy |
| 6 | **Pokémon sin arte no salen** del gacha ni del reparto (59 sin sprite, 8 shinies) | S | Evita pantallas rotas |
| 7 | **Rarezas del gacha reequilibradas** por región (Galar casi vacía) | M | Pedido del dueño |

## B. Pronto (se notan al jugar)
| # | Idea | Tamaño |
|---|---|---|
| 8 | **Cartas más simples** con ajuste «simples / detalladas» y aviso de sinergia («evoluciona X») | M |
| 9 | **Dureza real al elegir dificultad** (vida y daño que lleva cada una) | S |
| 10 | **Números de daño opcionales** (tamaño y densidad) | S-M |
| 11 | **Resaltar los avisos del suelo** (contraste y tamaño) | S-M |
| 12 | **Modo calma con intensidad** de efectos | S-M |
| 13 | **Marca y sonido comunes para encuentros** cercanos (Kecleon, templo, altar) | M |
| 14 | **Aviso «calidad bajada automáticamente»** | S |
| 15 | **Tablón «Ir a…»** en la aldea | M |
| 16 | **Ficha de poder en la Pokédex** (de dónde sale la fuerza de cada Pokémon) | M |
| 17 | **Revisar misiones** con los jefes nuevos y proponer cambios | S-M |

## C. Equilibrio y combate (medir antes y después, `/medir-equilibrio`)
| # | Idea | Tamaño |
|---|---|---|
| 18 | **Objetivos de dificultad**: Pokémon a mitad de Mejoras llega fácil al 15; al máximo, fácil al 23; bot con todo al máximo a ~6 min de mediana (hoy 8,9) | L |
| 19 | **Menos ataques a distancia** de enemigos normales (mezcla de balas y hordas) | M |
| 20 | **Jefes más peligrosos** (fases, ataques firma) sin subir la horda y sin tocar Surf (pulso de 3) | L |
| 21 | **Revisar Dragapult y Phione (Danza Lluvia)**: son los que más tumban | M |
| 22 | **IA de personalidades**: curanderos tras los tanques, tiradores a distancia que huyen, Agua y Fantasma con el terreno | L |
| 23 | Medir (sin tocar) ataques poco usados y Coraza | S |

## D. Cooperativo
| # | Idea | Tamaño |
|---|---|---|
| 24 | **Pasar el anfitrión a otro jugador** si el anfitrión se va | L |
| 25 | **Mensaje «tu red no permite conexión directa»** con consejos | S-M |

## E. Bloque 10: versión nativa de Windows (el dueño: «quiero empezar a hacerla»; no empezar sin que lo pida)
Quiere una **versión nativa**, no la envoltura web actual (`desktop-rust`, 1.13.0). Antes de programar hay que decidir con él:
- Qué significa «nativa»: reescribir el juego (motor, render, sonido, red) o llevar el juego a un motor/ventana propio sin WebView2.
- Qué se reutiliza de la web: datos (`js/data`), sprites, lógica; guardado y cuenta (Firebase) y cooperativo (WebRTC); mando.
- Cómo se actualiza y se publica (hoy: etiqueta `win-v*`, que sólo puede subir el PC del dueño con un hilo Remote Control).
- Alcance de la primera versión (por ejemplo, partida solo + aldea, sin cooperativo).
- Todo gratis, sin librerías de pago. **Primer paso sugerido:** un hilo de diseño (documento corto, sin código) que compare opciones y se las enseñe al dueño.

## F. Descartado o en pausa (por respuesta del dueño)
Primera partida guiada · desbloquear pantallas por progreso · modos con reglas fijas (salvo el Desafío del día) · indicador del director · tope del director por dificultad · victoria sobre la Sentencia · dash · apuntado manual de primera clase · ranking del Desafío del día · cooperativo con Sin fin / Desafío / Fácil · cooperativo local en la misma pantalla · compartir Mejoras entre Pokémon · tienda o garantía de shinies · banner semanal · app de Android · quitar el arte extraído · variación de música · carta maldita · logros nuevos · cambiar cartas de ataque con 4 llenos · cambiar Coraza o curación.

## G. Cosas que prueba el dueño (sin probar en la nube)
iPhone real · Windows con mando físico · cooperativo con dos personas · partida completa · Sin fin largo.
