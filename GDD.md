# GDD — PokéSurvivor · Mundo Misterioso

> **Estado:** vivo · **Reescrito el 2026-12-10** con las respuestas del dueño al cuestionario (vault: `01 Proyecto/Respuestas del cuestionario.md`; texto original en [docs/archivo/CUESTIONARIO-IDEAS.md](docs/archivo/CUESTIONARIO-IDEAS.md)).
> Describe el juego **como está hoy** (web publicada, huella `32f61f57c1`) y, aparte y marcado como **Planificado**, lo que el dueño ha pedido y aún no está hecho.
> Los números exactos viven en `js/data/` (la fuente de verdad); aquí van las reglas y el porqué. Qué cambió cada día: `js/data/changelog.js` y el diario del vault.
> Estado del proyecto: [docs/2.0-ESTADO.md](docs/2.0-ESTADO.md) · Ideas por prioridad: [docs/IDEAS.md](docs/IDEAS.md) · Índice de documentos: [docs/README.md](docs/README.md).

## 0. Resumen en diez líneas

1. Bullet-heaven con roguelike y gacha: eres un Pokémon, ataques solo y esquivas hordas y balas.
2. 974 Pokémon de las 9 generaciones, 62 megas, shinies, naturalezas, habilidades legendarias y movimientos Z.
3. Partida de 30 minutos hasta la **Sentencia de Arceus** (no se gana: es el final por diseño), o **Sin fin**, o **Desafío del día**.
4. Dificultad Fácil / Normal / Difícil; un director de dificultad ajusta a los enemigos según tu poder.
5. Mejoras permanentes **por Pokémon**, objetos, pasivas y cartas con rareza.
6. Gacha por región, **sólo con tickets** (no con monedas).
7. Mapa de 250 × 250 con biomas, lugares fijos y encuentros; grietas con legendarios.
8. Cooperativo de hasta 4 por conexión directa, sin servidores de pago.
9. Web (PC, móvil, tablet, mando) y app de Windows (envoltura web, 1.13.0); **bloque 10: versión nativa de Windows** (por empezar).
10. Sólo español e inglés. Todo gratis: GitHub Pages y Firebase Spark.

## 1. Principios (decididos por el dueño)

- **Todo gratis.** Nada de pago: ni TURN, ni Worker, ni plan Blaze, ni Identity Platform.
- **Sólo español e inglés.** Los textos nuevos van en español y en `js/data/lang-en.js`.
- **Sin librerías nuevas** sin preguntar. Hoy: JavaScript vanilla; `three.js` (en `js/vendor/three`) sólo para los gráficos Ultra y Máxima.
- **Siempre como invitado** al probar; nunca crear cuentas.
- **Jugar no necesita internet.** Sólo hacen peticiones la cuenta en la nube, el cooperativo, el ranking, el desafío y la comprobación de versión.
- **Actualización automática:** cada 5 minutos se mira `version.json`; fuera de partida se avisa 5 s y se recarga; en partida no se toca. Nada se pierde (`js/core/updater.js`).
- **No se tocan por ahora** (respuestas del cuestionario): curación por comida, ataques poco usados, Coraza, 4 ataques y 4 pasivas, mejoras por Pokémon, arte extraído de los juegos, mezcla de estéticas (interfaz vectorial + mundo pixel art + 3D), música sintetizada, PWA sin app de Android, carga en móvil, sin tutorial ni pantallas ocultas, sin dash, sin modos locales ni cooperativo de Sin fin / Desafío / Fácil.

## 2. Plataformas y técnica

- **Web** en GitHub Pages: <https://paulprade05.github.io/pokesurvivor/> (sin dominio propio). PWA instalable. Se edita `dev.html` y `js/`; `tools/build.js` genera `index.html`, `js/app.min.js` y `version.json` (nunca se editan a mano).
- **Motor:** Canvas 2D y WebGL2 (`js/core/gl2d.js`), calidad auto / baja / media / alta / ultra / máxima. Ultra y Máxima usan `three.js` para muros, rocas, cofres y templos en 3D; el móvil sigue en 2D (medido: el 3D costaba 27-31 ms por fotograma en WebKit). Hay aviso planificado de «calidad bajada automáticamente» (§14).
- **Controles:** teclado (`WASD`/flechas, `1`–`4` y `Q`/`E` para el movimiento activo, `Esc` pausa, `M` mapa), pantalla táctil (joystick fijo o flotante) y **mando** en toda la interfaz y la partida (remapeable).
- **App de Windows:** Rust + WebView2 (`desktop-rust`, 1.13.0), instalador y parches. Envoltura de la web. La **versión nativa** es el bloque 10 (§15).
- **Datos:** sprites de [SpriteCollab](https://github.com/PMDCollab/SpriteCollab) (CC BY-NC 4.0, atribución en `CREDITS.md`), 76 MB; stats y nombres de PokeAPI bajados una vez; fuente de la interfaz Grenze y Alegreya Sans, y Pixelify Sans para pixel art (OFL). 59 Pokémon sin sprite (sobre todo gen 5, 8 y 9) y 8 shinies sin arte.
- **Rendimiento (medido en el PC del dueño):** 59 FPS de media con calidad máxima. El rendimiento de Sin fin con muchos proyectiles **no se ha medido**: planificado con la escena de prueba `sinfin-30min` (§14).

## 3. Flujo de pantallas

```
Entrar / Crear cuenta / Invitado
   └─ (primera vez) Test de personalidad → compañero (29 iniciales; se puede elegir otro)
Aldea 3D (menú principal; se camina) o menú clásico (el jugador elige cuál usar)
   ├─ Jugar     → ventana: dificultad (arriba) y modo (debajo) → partida → Resumen + Repaso
   ├─ Pokémon / Pokédex → colección por región, compañero normal o shiny
   ├─ Mejoras   → permanentes del Pokémon elegido
   ├─ Gacha     → 9 banners (tickets)
   ├─ Tienda    → Kecleon (MT diarias, mentas, cápsulas, cristales y pulseras Z)
   ├─ Mochila, builds, misiones, logros, perfil, amigos, ranking, novedades, ajustes
   └─ Pausa en partida: ataques, mapa, compendio
```

- La aldea es 3D y se entra a la partida por el **Altar Portal**; el menú clásico (`menu.js`) sigue existiendo y el dueño quiere **las dos entradas**.
- El dueño no cree que el jugador nuevo se pierda: **sin tutorial ni pantallas ocultas**.
- **Ajustes** por apartados: Juego, Sonido, Gráficos, Interfaz, Controles, Accesibilidad, Cuenta, Acerca de (fecha de la última novedad y huella de la versión).
- **Accesibilidad:** modo daltónico, modo calma (menos sacudidas), números de daño, calidad gráfica; el mando funciona en todo.

## 4. Modos de juego y dificultad

| Modo | Reglas |
|---|---|
| **Normal** | 30 minutos; en el 30 llega la Sentencia de Arceus. Cuenta para el ranking (en Normal y Difícil). |
| **Sin fin** | Sin Sentencia, dificultad creciente, jefes cada vez más fuertes, **sin ningún tope** de pasivas ni de reducción de daño. Récord aparte; no cuenta para el ranking. |
| **Desafío del día** | La misma partida para todos ese día (mapa, inicial, suerte) con un giro; siempre Normal; sin Mejoras. +300 monedas la primera vez al día que aguantas 10 min. Sin ranking. |

- **Dificultad:** Fácil, Normal, Difícil. Fácil, Sin fin y desafío no cuentan para el ranking. La elige el anfitrión en cooperativo.
- **Director de dificultad:** ajusta vida y daño de los enemigos según tu DPS y nivel. El dueño pide: progresión **«algo», como ahora** (las Mejoras se notan, sin trivializar), y **sin tope del director por dificultad**.
- **La Sentencia no se gana**: Arceus invencible y un legendario cada 5 s con el doble de vida y daño que el anterior. No habrá victoria por sobrevivir ni derrotar a Arceus.
- **Cooperativo:** siempre Normal; por ahora no se quiere Sin fin, Desafío ni Fácil en cooperativo.

### 4.1 Objetivos de dificultad (palabras del dueño, 10-12-2026)
- **Normal:** con un buen Pokémon (p. ej. Garchomp) al máximo de Mejoras se llega a la Sentencia. Está bien así. **Difícil: como está.**
- Un jugador con el Pokémon **a la mitad de Mejoras** debería llegar **fácil al minuto 15**; con el Pokémon **al máximo**, **fácil al minuto 23**.
- Después de eso depende de una **build con sinergia** y de **esquivar al milímetro** los proyectiles; sin build planeada se complica, y se puede morir mucho antes.
- **Bot** (jugador automático del laboratorio, con todas las Mejoras): hoy cae en una mediana de 8,9 min; el dueño lo quiere en **unos 6 min** (un bot que casi no ve el juego no debe durar tanto).
- Datos del dueño (21 partidas, 09-12): Garchomp llegó a la Sentencia 2 veces en Normal; las 2 partidas en Difícil acabaron en 10:06 y 12:24. La horda hace el 78 % del daño recibido; los jefes sólo el 9 %.

## 5. Combate

- El Pokémon **ataca solo** con el **movimiento activo** (1 de hasta 4), o con todos los de un **vínculo** (cada legendario vencido deja fusionar movimientos para lanzarlos a la vez desde un solo hueco, hasta 4). Se cambia con `1`–`4`, `Q`/`E` o tocando el ataque.
- **Apuntado automático:** lo que te toca > el jefe si está a tiro > el enemigo más cercano > (sin enemigos) roca o cofre. El apuntado manual existe pero es **sólo un extra** (no una opción de primera clase). **Sin dash ni esquive**: se esquiva moviéndose.
- **Ataques:** unos 98 en 7 familias (proyectil, cuerpo a cuerpo, rayo, orbes, nova, aura, potenciador), 5 niveles cada uno; cubren los 18 tipos. El pool de cada Pokémon sale de sus tipos y de su familia. Máximo **4 ataques distintos**; fusionar no libera hueco. Los potenciadores no hacen daño y nunca salen más de 2.
- **Evolución de movimientos:** un ataque al nivel máximo evoluciona si cogiste la pasiva de su condición (Ascuas + Propulsión → Llamarada…): carta dorada.
- **Pasivas:** 16, máximo **4 distintas**. Tienen **tope ×2** por rareza (en Sin fin, sin topes). Los topes ×2 se publicaron sin medir: el dueño pide medirlos (§14).
- **Cartas de nivel:** 1 de 3; rareza común 55 % · rara 30 % · épica 12 % · legendaria 3 %. Rara ×1,2, épica ×1,5, legendaria ×2; la **suerte** mejora las probabilidades y la **maldición** las empeora. Descartes, rerrolls y Veto. La **Sobrefusión** da +8 % hasta ×8.
- **Réplica** (copias de proyectil): máximo **+4 en partidas normales y +6 en Sin fin**, y **tope de 6 proyectiles**. Hoy el código permite +8 y el texto decía 3: se corrige (§14).
- **Tabla de tipos suavizada:** ×1,6 / ×0,6 / ×0,3 en vez de ×2 / ×0,5 / ×0; dos tipos se multiplican, tope ×0,3–×2,4. Número amarillo si es muy eficaz, gris si no.
- **Curación:** viene casi toda de la **comida** y la regeneración; el dueño está de acuerdo así (no hacen falta más cartas de curar).

## 6. Mundo

- Mapa de **250 × 250** con 3 biomas que rotan cada 4 minutos (Bosque Umbrío, Cueva Cristal, Volcán Ceniza), cada uno con su música; fundido de 2,6 s. **Lugares fijos desde el minuto 0**, niebla del mapa y **mapa grande** a pantalla completa (zoom con M / Y) y en la pausa.
- Terreno: rocas (bloquean y se rompen), agua (frena ×0,6 / ×0,55), lava (quema, también a enemigos), árboles y cristales (bloquean disparos), cofres, hierba alta.
- Extras: **altar de poder** (25 s de Furia, Rayo, Imán o Prisa), **manantial** (cura, se recarga en ~45 s), **cofre con candado** (3,5 s a su lado: monedas, tickets, nivel), **trampas** (veneno, pegajosa, explosiva).
- **Encuentros** por todo el mapa: templos y santuarios (3D en Ultra), **Kecleon con su tienda**, huevos, Smeargle y la máquina (salen poco), maldiciones. En la tienda de partida se gastan unas 2.500 monedas por partida (vitaminas y suerte).
- **Grietas legendarias** (5; desde el minuto 4, cada 30 s con 20 % creciente, 45 s abiertas): llevan a la arena de un legendario (2 min). Premio: ticket ×10 extra, 3 tickets y monedas, y logro. Perder: vuelves con el 30 % de vida y sin premio.
- **Arenas por tipo** (18): cada una con paleta, decoración, terreno, clima y tema musical propios; el legendario elige la arena de uno de sus dos tipos. Inmunidades: Fuego a la lava, Veneno/Acero al veneno, Eléctrico/Tierra a la descarga, Hielo al hielo.

| Tipo | Arena | Terreno | Clima |
|---|---|---|---|
| Normal | Pradera Eterna | columnas | — |
| Fuego | Volcán Ígneo | ríos de lava | sol |
| Agua | Gruta Marina | charcos (frenan) | lluvia |
| Planta | Selva Esmeralda | ciénaga, árboles | — |
| Eléctrico | Central Voltio | charcos con descarga | lluvia |
| Hielo | Glaciar Eterno | placas de hielo | nieve |
| Lucha | Dojo Ancestral | muchas columnas | — |
| Veneno | Ciénaga Tóxica | charcos de veneno | — |
| Tierra | Desierto Rojo | arenas movedizas | arena |
| Volador | Pico Celeste | árboles-nube | — |
| Psíquico | Templo Mental | cristales, columnas | — |
| Bicho | Bosque Colmena | ciénaga, hierba | — |
| Roca | Cantera Antigua | columnas y rocas | arena |
| Fantasma | Cementerio Sombrío | árboles muertos | niebla |
| Dragón | Santuario Dragón | llamas dracónicas | — |
| Siniestro | Callejón Oscuro | columnas | — |
| Acero | Fortaleza de Acero | columnas | — |
| Hada | Bosque Encantado | árboles rosas, fuentes | — |

- **Climas** (evento raro; desde el minuto 2, 18 % por minuto, ~1 min): Sol (Fuego ×1,5, Agua ×0,5), Lluvia (Agua ×1,5, Eléctrico ×1,2, Fuego ×0,5), Tormenta de arena (Roca/Tierra/Acero ×1,3; el resto pierde vida sin llegar a KO), Nevada (Hielo ×1,5; el resto más lento) y Niebla (Fantasma/Hada/Psíquico ×1,3). Afecta a todos; en grupo lo decide el anfitrión.

## 7. Enemigos y jefes

- **Enemigos:** de todas las generaciones, 6 tramos por estadísticas base; en cada partida se sortean 7 Pokémon por tramo. Mareas cada ~45 s. Tope de enemigos a la vez: 28 → 50 (min 6) → 64 (min 15) → 78, más 20 en oleadas; los que sobran salen **élite** (×1,6 vida y experiencia, ×1,25 daño).
- **Jefes:** 13 (uno cada 2:30), Pokémon fuertes no legendarios con una variación aleatoria de ±22,5 s; cada uno suelta un ticket ×10 y un objeto. Durante el combate las oleadas bajan al 25 %. Los más duros hoy: Dragapult (se gana 1 de cada 3), Kommo-o, Koraidon, Deoxys.
- **Lo que pide el dueño:** jefes **más peligrosos** (más fases o ataques firma, un «momento de peligro») **sin subir el daño de la horda**, pero **sin romper** los ataques difíciles de esquivar tipo Surf (pulso de 3): esos se quedan como están. Revisar **Dragapult** y **Phione (Danza Lluvia)**, que son los que más tumban.
- **Estilo de combate enemigo:** mezcla de balas y hordas, pero **con menos ataques a distancia que ahora**.
- **Personalidades** (cada tramo trae al menos 2): curandero (cura 15 % cada 3,5 s), escudo (35 % a 6 compañeros), invocador, kamikaze (explota con aviso de 1 s), rayo, zonas, abanico, saltador. Los ataques con aviso se ven antes en el suelo.
- **IA que quiere el dueño (planificado, §14):** cada personalidad usa su habilidad con sentido; los **curanderos se colocan detrás de los tanques** y los curan; los **tiradores mantienen la distancia y huyen** si te acercas; **Agua y Fantasma aprovechan el terreno** (hoy ya: Agua nada, Tierra excava, Volador salta, Fantasma atraviesa paredes).
- **Pathfinding:** campo de distancias (BFS) alrededor de cada jugador; sólo vuelan los que flotan en su sprite.
- **Sentencia de Arceus** (min 30): final de Normal, no se gana (§4).

## 8. Pokémon, shinies y compañeros

- 974 Pokémon (966 con sprite de SpriteCollab) y 29 iniciales elegidos por un test de personalidad (8 preguntas; el rasgo dominante decide).
- **Naturalezas** (25), **habilidades legendarias**, **megaevoluciones** (62; Mega-Aro y megapiedras; para comprar la piedra hace falta la versión con mega del gacha; [docs/MEGAEVOLUCIONES.md](docs/MEGAEVOLUCIONES.md)) y movimientos **Z**.
- **Shinies:** salvaje 1/4096 (si lo derrotas te lo quedas; brilla, doble vida, ×5 experiencia); gacha 1 %. Repetido: monedas. Compañero normal o shiny. **El dueño no quiere otra forma** de conseguirlos (ni garantía ni tienda).
- **Pokémon sin arte:** no deben salir hasta tener el arte (planificado, §14: ahora pueden salir los 59 sin sprite y 8 shinies).
- **Qué hace fuerte a un Pokémon** es difícil de ver (naturaleza, mega, habilidad, Z, objetos): el dueño pide **una ficha de «poder» en la Pokédex** que lo explique, y no recortar sistemas.

## 9. Progresión y economía

- **Monedas** al acabar: tiempo/5 + derrotados/4 + 80 por jefe + recogidas, por Fortuna. Cuenta nueva: 500.
- **Mejoras permanentes por Pokémon** (23, p. ej. Vitalidad, Fuerza, Zancada, Reflejos, Coraza, Síntesis, Imán, Sabiduría, Fortuna, Repertorio, Réplica…): sólo cuentan al jugar con él. **El dueño quiere que haya que invertir en cada Pokémon** (sin compartir ni descuentos).
- **Objetos equipables** (uno por partida, 31 en total entre equipables y de tienda): los sueltan los jefes, los cofres con candado y a veces los normales.
- **Tickets del gacha:** 1 cada 100 s de partida y 1 por jefe (ticket ×10), con tope por partida; también por misiones, logros y cofres con candado. En grupo son del equipo.
- **Gacha por región** (Kanto, Johto, Hoenn, Sinnoh, Teselia, Kalos, Alola, Galar, Paldea), cada banner con sus Pokémon, 3 destacados y su pity (70 tiradas sin legendaria). Rarezas 45 / 30 / 17 / 6,5 / 1,5 %; ×10 garantiza al menos una épica; tragaperras pixel art. **Decisión del dueño: sólo con tickets, no con monedas** (se revierte el cambio de 25 monedas por entrada). Hay que **reequilibrar las rarezas** de las regiones casi vacías (Galar sólo tiene 4 poco comunes).
- **Tienda de Kecleon** (aldea): 8 MT diarias, mentas, cápsulas, cristales y pulseras Z. **Kecleon en partida:** hoy cuesta lo que te llevarías a casa y confunde; el dueño pide mostrar el **coste real** («te llevarás X menos»).
- **Misiones** (3 diarias, 2 semanales, una diaria cambiable), **46 logros** con medalla y título, perfil público. Las misiones no se han revisado con los jefes nuevos: el dueño pide revisarlas y proponer cambios. No echa de menos ningún logro.
- **Ranking** (Solo/Grupo; día, semana, mes, año, histórico; amigos; por Pokémon). Sin ranking del Desafío del día de momento.

## 10. Cooperativo y cuentas

- Hasta 4 jugadores por **WebRTC en estrella** al anfitrión, **sólo conexión directa** (STUN de Google; sin TURN ni relevo, por coste). El anfitrión lleva enemigos, experiencia y reloj; cada uno su Pokémon. La partida se pausa mientras todos eligen carta; revivir tarda 3 s; flechas hacia los compañeros.
- Escalado: ×(1 + 0,75·(n−1)) enemigos, ×(1 + 0,3·(n−1)) vida; la experiencia se divide entre (1 + 0,6·(n−1)).
- **El dueño acepta** que sin TURN no conecten todas las redes (NAT simétrico, datos móviles) si el juego lo explica: mensaje «tu red no permite conexión directa» con consejos (planificado).
- **Si el anfitrión se va**, la partida **pasa a otro jugador** en vez de acabar (planificado).
- **Cuentas** con Firebase `pokesurvivor-paul` (Spark): correo/contraseña y Google; guardado local + nube con fusión; amigos por apodo; ranking. Invitado: no se guarda nada.
- Sin probar con dos personas reales: el dueño lo prueba «de vez en cuando».

## 11. Interfaz y arte

- **Interfaz vectorial «Raíces vivas»** (Grenze y Alegreya Sans, musgo y corteza; [docs/DISENO.md](docs/DISENO.md)) sobre un **mundo en pixel art** y 3D opcional en Ultra. El dueño **mantiene la mezcla**.
- Sin emojis como iconos: iconos pixel art (tipo y familia de cada movimiento).
- **Cartas de nivel más simples** (planificado): ajuste «cartas simples / detalladas» y aviso de sinergia en la carta («evoluciona X»).
- **Tablón «Ir a…»** en la aldea (atajos a cualquier pantalla), planificado.
- Arte nuevo sólo con **pxl** y [docs/ESTILO-ARTE.md](docs/ESTILO-ARTE.md); **nunca PixelLab**. El arte extraído de los juegos (CHUNSOFT, tilesets de Exploradores del Cielo) **no se quita por ahora**.

## 12. Música y sonido

- Música compuesta en código y tocada por un sintetizador Web Audio (cero ficheros): aldea, un tema por bioma, jefe, grietas y Sentencia. **El dueño: basta como está.** Efectos por familia de ataque, golpes, monedas, nivel, gacha…
- Volumen de música y efectos y silencio en la barra y en la pausa.
- **Planificado:** marca y sonido comunes para los encuentros cercanos (Kecleon, templo, altar).

## 13. Avisos, efectos y accesibilidad (planificado)

- **Números de daño opcionales** con tamaño y densidad ajustables.
- **Modo calma** ampliado con intensidad de efectos.
- **Resaltar los avisos del suelo** (contraste y tamaño).
- **Aviso de «calidad bajada automáticamente».**
- **Dureza real al elegir dificultad** (vida y daño que lleva cada una).
- No se quiere indicador de amenaza del director, ni densidad de balas separada de la dificultad, ni variación musical.

## 14. Lo que el dueño pidió y aún no está hecho

Detalle y orden en [docs/IDEAS.md](docs/IDEAS.md).
- Medir los topes ×2 de las pasivas y el rendimiento de Sin fin (escena `sinfin-30min`).
- Réplica: +4 / +6 y tope de 6 proyectiles; corregir el texto.
- Cartas simples/detalladas con aviso de sinergia.
- Gacha sólo con tickets; reequilibrar rarezas vacías (Galar); que no salgan Pokémon sin arte.
- Ficha de poder en la Pokédex; dureza real en la ventana de dificultad; tablón «Ir a…»; coste real de Kecleon en partida.
- Números de daño opcionales; modo calma con intensidad; avisos del suelo resaltados; marca y sonido para encuentros; aviso de calidad bajada.
- Jefes con más peligro; revisar Dragapult y Phione; revisar misiones; IA de personalidades; menos ataques a distancia; bot a ~6 min.
- Cooperativo: pasar el anfitrión a otro jugador; mensaje de red sin conexión directa.

## 15. Bloque 10: versión nativa de Windows (por empezar)

El dueño dijo «quiero empezar a hacerla» y aclaró (10-12) que quiere una **versión nativa** (no la envoltura web actual). No se empieza hasta que lo pida. Preguntas abiertas para ese bloque (motor, qué se reutiliza de la web, datos y guardado, actualización, mando, publicación con etiqueta `win-v*`) están en [docs/IDEAS.md](docs/IDEAS.md).

## 16. Lo que la nube no puede probar

iPhone real, la app de Windows con mando físico, el cooperativo con dos personas, una partida completa de principio a fin y un Sin fin largo (rendimiento). El dueño probará iPhone, mando y cooperativo más adelante. En los informes se escribe siempre «sin probar».

## Registro de decisiones

**2026-10-07 · inicio.** Stack vanilla + Canvas. Todo en local (sin API en ejecución). Sprites de Mundo Misterioso. Mapa de arena abierta con obstáculos. Todas las generaciones; gacha por región; shinies; música compuesta en código; sin emojis. Firebase para cuentas y guardado; código abierto.

**2026-10-23.** Se pasa al proyecto Firebase `pokesurvivor-paul` en plan Spark. Nunca Identity Platform ni Blaze.

**2026-10-31 / 11-01 (2.0).** Escalado de enemigos por fuerza real y por nivel; ataques recortados y luego a la par; sin protección del principiante; tickets sólo por reloj y jefes; ranking con tablas nuevas; vínculos y fusiones como están; three.js sólo para el modo Ultra.

**2026-11-05.** Sólo español e inglés.

**2026-11-13.** Interfaz «Raíces vivas» elegida entre seis maquetas.

**2026-11-21.** Cada publicación de la web saca versión de escritorio con etiqueta `win-v*`.

**2026-11-22.** Sólo existe la app de Rust para Windows (fuera Electron).

**2026-12-04.** Mapa de 250 × 250 (1.5, bloque L).

**2026-12-08/09.** Sin fin sin topes; Desafío del día; dificultad Fácil/Normal/Difícil; Repaso; mapa grande; pasivas con rareza y topes ×2; daltónico; Tienda Kecleon; Ajustes por apartados.

**2026-12-10 · cuestionario.** Respuestas del dueño volcadas en este documento: Normal se pasa con un buen Pokémon y Difícil queda; objetivos 15 / 23 min y bot a ~6 min; progresión «algo»; sin tope del director; la Sentencia no se gana; jefes más peligrosos sin tocar Surf; menos ataques a distancia; sin dash; apuntado manual sólo extra; curación por comida; 4 ataques y 4 pasivas; Réplica +4 / +6 con tope de 6; gacha sólo con tickets; Kecleon con coste real; cartas más simples; mezcla de estéticas; arte extraído se queda; PWA sin Android; cooperativo con relevo de anfitrión; documentación (este GDD detallado, ESTADO como índice y diario en el vault, archivar lo viejo, lista de ideas). Bloque 10: versión nativa de Windows.
