# PokéSurvivor · Mundo Misterioso

Bullet-heaven con Pokémon al estilo de Survivor.io y Megabonk, con sprites de
*Pokémon Mundo Misterioso*, capa roguelike, **974 Pokémon de las 9 generaciones**,
shinies y gacha por región. Música y efectos compuestos para el juego.
Está en **español e inglés**. Se juega en el navegador (ordenador, móvil y tablet),
con teclado, pantalla táctil o mando, y hay **app para Windows**.

HTML + CSS + JavaScript vanilla sobre Canvas 2D, sin librerías ni frameworks. El
juego se edita en `dev.html` y `js/`, y un script (`tools/build.js`) genera el
`index.html` y `js/app.min.js` que se publican. Jugar no necesita internet (la
cuenta, el cooperativo y el ranking sí).

**Jugar ahora:** <https://paulprade05.github.io/pokesurvivor/> · **Versión actual:**
la que sale en Ajustes › Acerca de (cambia sola con cada publicación) · **Novedades:**
botón «Novedades» del juego (`js/data/changelog.js`).

> **Autoría / Authorship**
>
> PokéSurvivor (su código y su música original) lo ha escrito y es de
> **Jonathan Piera Torregrosa**, dueño de esta cuenta (JPTER78) y de pokesurvivor.com.
> The source code and original music of PokéSurvivor are written and owned by
> **Jonathan Piera Torregrosa**, owner of this GitHub account (JPTER78) and of
> pokesurvivor.com. Google copyright removal request **4-2352000042234**
> (against pokesurvivor.co) was submitted by me.

> **Aviso sobre criptomonedas / Crypto disclaimer**
>
> PokéSurvivor **no tiene ninguna criptomoneda, token ni NFT oficial**, y yo no
> he creado ninguno. Cualquier token que use el nombre del juego lo han creado
> terceros. **No me hago cargo de ninguna compra, venta o inversión** que hagas
> con ellos y nada de lo que hay aquí es una recomendación de inversión. El
> juego es gratis y lo seguirá siendo.
>
> PokéSurvivor has **no official cryptocurrency, token or NFT**, and I have not
> created any. Any token using the game's name was created by third parties.
> **I take no responsibility for any purchase, sale or investment** you make
> with them, and nothing here is investment advice. The game is free and will
> stay free.

## Jugar

Abre la web (o `index.html` en local, con `node tools/serve.cjs` si el navegador
bloquea algo). Crea una cuenta o entra como invitado, haz el test de personalidad
y a la mazmorra.

Al pulsar **Jugar** eliges, en una sola ventana, la **dificultad** (Fácil, Normal,
Difícil) y el **modo**: **Normal** (30 min hasta la Sentencia de Arceus), **Sin fin**
(sin Sentencia, sin ningún tope, récord aparte) o **Desafío del día** (la misma
partida para todos ese día, con un giro, siempre en Normal). Sin fin y desafío no
cuentan para el ranking.

| Tecla | Acción |
|---|---|
| `W` `A` `S` `D` / flechas | Moverse |
| `1` `2` `3` `4` | Elegir el movimiento activo |
| `Q` / `E` | Ciclar movimientos |
| `Esc` / `P` | Pausa |
| `M` | Mapa grande (con zoom) |

**Con mando** (Xbox, PlayStation…): todos los menús, la partida, el mapa grande, la
tienda y el gacha se llevan con el mando (A aceptar, B volver, Y «ver todos» / mapa,
LB / RB cambian de pestaña). Los botones que se muestran son los del mando conectado.

**En móvil o tablet** (en horizontal): pon el dedo en cualquier sitio y arrastra
para moverte (el joystick aparece donde tocas), toca un ataque de abajo para
cambiarlo y el botón de arriba a la derecha para pausar. Se puede instalar como
app ("Añadir a pantalla de inicio"). En **Ajustes** (el engranaje de arriba) hay
sonido, calidad gráfica (con modo automático), números de daño, menos sacudidas,
FPS y la cuenta. En el **Compendio** (menú principal) se ve qué hace cada ataque
(cómo sube por niveles y en qué evoluciona), cada pasiva y cada objeto, y qué
ataques puede llevar cada Pokémon.

El Pokémon ataca solo con el movimiento activo (o con todos los de un
**vínculo**: cada legendario vencido deja fusionar movimientos para lanzarlos a
la vez desde un solo hueco, hasta 4). Las rocas, cofres y la hierba
alta se rompen; las paredes y los árboles bloquean los disparos enemigos; el
agua frena y la lava quema (también a los enemigos).

En el mapa hay **altares de poder**, **manantiales** que curan, **cofres con
candado** (quédate a su lado unos segundos) y **trampas** que también dañan a
los enemigos. A veces se abre una **grieta**: entra y lucharás contra un
**legendario** en una arena aparte.

Hay **tabla de tipos** (un Rayo Burbuja le quita más a un Charmander) y,
de vez en cuando, **climas** (sol, lluvia, arena, nieve, niebla) que potencian
unos tipos y debilitan otros.

Cada día hay **misiones** (y semanales) que dan tickets y monedas; los
**logros** dan medallas y títulos, y tu **perfil** enseña tus 3 Pokémon
favoritos, tus marcas y tus medallas. En las runs encuentras **objetos** (Restos,
Cinta Elección...) y tus movimientos **evolucionan** al máximo nivel. Los
enemigos tienen personalidad: curan, ponen escudos, llaman a su manada o atacan
con aviso en el suelo.

Las **mejoras** son de cada Pokémon. El **gacha** va con **tickets** que se
ganan jugando (1 cada 100 s de partida y 1 por jefe, hasta 30 por partida; también
con misiones y logros), y se tira
en una tragaperras pixel art.

**Megaevoluciones:** dentro de la partida con Mega-Aro y megapiedras; el diseño, la lista
de las 97 megas (y las 2 regresiones primigenias) y el equilibrio, en
[docs/MEGAEVOLUCIONES.md](docs/MEGAEVOLUCIONES.md).

**Más cosas del juego:**
- **Rareza** en los ataques, las pasivas y los objetos (común, rara, épica, legendaria; con
  **suerte** y **maldición**). La rareza agranda la mejora y sube el tope de cada pasiva
  (en Sin fin no hay topes). **Modo daltónico** en Ajustes › Accesibilidad.
- **Encuentros y lugares por todo el mapa** (250 × 250): templos, santuarios, Kecleon con su
  **tienda**, huevos… Hay **mapa grande** a pantalla completa y mapa en la pausa.
- **Repaso de la partida** en el resumen y en el historial: daño por minuto, nivel, vida y
  momentos clave.
- **Ajustes por apartados** (Juego, Sonido, Gráficos, Interfaz, Controles, Accesibilidad,
  Cuenta, Acerca de), menús animados y pensados para pantalla y mando.

Cada enemigo tiene 1/4096 de salir **shiny**: brilla, una flecha en el borde de
la pantalla te dice dónde está, y si lo derrotas te lo quedas. En el gacha sale
shiny 1 de cada 100 tiradas. En la colección eliges tu compañero en versión
normal o shiny.

La música suena tras el primer clic (los navegadores no dejan reproducir sonido
antes). Volumen y silencio: botón del altavoz arriba a la derecha, o en la pausa.

El guardado vive en el `localStorage` del navegador: si borras los datos del
sitio, se pierde.

## Guardado en la nube y publicación

- **Base de datos (Firebase):** cuentas con nombre + contraseña o Google, y la
  partida se sigue en cualquier ordenador. Pasos en [docs/FIREBASE.md](docs/FIREBASE.md).
  Sin configurar, el juego guarda sólo en el navegador, como antes. La partida
  se sube sola a la nube a los pocos segundos de cada cambio y al cerrar el
  juego (no hace falta pulsar nada; por si acaso, hay **Guardar** en Ajustes → Cuenta).
- **Esta copia:** código en <https://github.com/Paulprade05/pokesurvivor>, se
  juega en <https://paulprade05.github.io/pokesurvivor/>.
- **Jugar con amigos (hasta 4) y ranking:** con cuenta en la nube, menú
  **Amigos** (añadir por apodo, invitar a tu sala) y **Ranking** (tiempo
  aguantado: solo o grupo, de hoy a histórico, amigos, por Pokémon).
- **Publicar gratis en GitHub Pages:** [docs/PUBLICAR.md](docs/PUBLICAR.md). Todos
  los jugadores pasan solos a la versión nueva sin perder nada (`js/core/updater.js`
  mira `version.json`; en partida espera a que acabe).
- **App de Windows** (Rust + WebView2, se actualiza sola): [desktop-rust/LEEME.md](desktop-rust/LEEME.md).
  Cada publicación de la web saca versión de escritorio (`win-vX.Y.Z`).
- Si se juega en dos ordenadores a la vez o sin conexión, las partidas se
  **fusionan**: las colecciones se unen (nunca se pierde un Pokémon ni un
  shiny), mejoras y estadísticas se quedan con el máximo, y monedas y
  compañero con la versión más reciente. Los cambios de otro ordenador llegan
  en directo.

## Licencia

Código bajo [PolyForm Noncommercial 1.0.0](LICENSE-NONCOMMERCIAL.md) desde el
14-10-2026: se puede usar, estudiar y modificar, pero **no con fines
comerciales** (ni vender el juego ni cobrar nada dentro de él). Las versiones
hasta el commit `b297089` se publicaron bajo MIT. Los sprites (CC BY-NC 4.0),
la fuente (OFL) y las marcas de Pokémon tienen sus propias condiciones: ver
[LICENSE](LICENSE) y [CREDITS.md](CREDITS.md). Proyecto de fan sin ánimo de
lucro.

**La única web oficial es [pokesurvivor.com](https://pokesurvivor.com).** El
juego es y será gratis: si alguien te pide pagar, no somos nosotros.

## Estructura

```
dev.html                fuente de la página (se edita ésta)
index.html *            página publicada, generada por tools/build.js
version.json *          huella de la versión (la mira js/core/updater.js)
css/style.css           interfaz estilo Mundo Misterioso
assets/                 pokemon/ (hojas PMD, normal y shiny en s/), tiles-pmd/, objects-*, items/,
                        vfx/, ui/, fonts/ (Pixelify Sans, OFL), splash/, icons/
js/
  main.js, boot.js, game.js   arranque, pantalla de carga, flujo y bucle principal
  app.min.js *                todo el JS junto (lo genera tools/build.js)
  core/     util, db (guardado), audio, input, gamepad, touch, settings, i18n/locales,
            updater (actualización automática), sprites, camera, gl2d (modo gráfico)
  data/     pokedex, moves, upgrades, items, enemies, megas, changelog, lang-en (inglés), music…
  world/    terreno, tiles, tilesets PMD, objetos y colisiones
  entities/ player, enemy, projectile, pickup, fx, vfx
  systems/  combat, spawner, levelup, gacha, rift (grietas), tickets, weather, encuentros…
  net/      social, net (WebRTC), coop (partida en grupo), ranking
  ui/       menú, hud, partida y resumen, gacha, tienda, mejoras, ajustes, mapa…
en/ pokedex/ movimientos/ objetos/ tipos/ ... *   páginas para buscadores y en inglés
                        (tools/make_seo_pages.py y tools/export_data.js)
tests/                  node --test "tests/*.test.cjs"
tools/                  build, datos, medidas de equilibrio, capturas, arte (pxl)
desktop-rust/           app de Windows (Rust + WebView2)
infra/                  restos del servidor TURN (no se usa: el cooperativo va directo)
docs/                   documentación (índice en docs/README.md)
.claude/skills/         publicar, probar-partida, medir-equilibrio, analizar-partidas
```

`*` = generado: nunca se edita a mano. Para compilar y probar:

```
node tools/build.js && node tools/export_data.js && python3 tools/make_seo_pages.py
node --test "tests/*.test.cjs"
```

Datos descargados una sola vez (necesita Python 3 + Pillow e internet):

```
python tools/fetch_sprites.py    # sprites normal y shiny + js/data/sprites-meta.js
                                 # (~20 min; se puede cortar y relanzar: usa tools/cache/)
python tools/fetch_pokedex.py    # js/data/pokedex.js
python tools/fetch_credits.py    # CREDITS.md
```

## Documentación

Índice en [docs/README.md](docs/README.md). Las normas de trabajo y publicación están
en [CLAUDE.md](CLAUDE.md); el diseño del juego, en [GDD.md](GDD.md); el estado de la
versión 2.0 y los bloques posteriores, en [docs/2.0-ESTADO.md](docs/2.0-ESTADO.md) (índice; el diario largo está en el vault).

## Notas de implementación

- **Sprites PMD.** Columnas = fotogramas, filas = 8 direcciones (Down, DownRight,
  Right, UpRight, Up, UpLeft, Left, DownLeft — verificado con los `-Offsets.png`).
  Cada animación tiene su propio tamaño de fotograma, así que se alinean por el
  **ancla al suelo** sacada del `-Shadow.png`; sin eso el sprite saltaría al atacar.
- **Coordenadas.** `(x, y)` de una entidad son sus **pies**. Las colisiones
  ocurren en el plano del suelo; los proyectiles vuelan en ese plano y se dibujan
  elevados con su sombra debajo.
- **Mundo.** Chunks de 16×16 tiles: los *datos* (terreno, objetos) son baratos y
  se generan siempre; la *imagen* se hornea a resolución de arte escribiendo en un
  `ImageData` (~4 ms por chunk en Chrome) y sólo para los visibles.
- **Rendimiento.** Rejilla espacial de enemigos reconstruida cada frame. Con 420
  enemigos, simulación + render completo ≈ 3 ms por frame en Chrome.
- **Metadatos en `.js`, no `.json`**, porque `fetch()` está bloqueado en `file://`.
- **Shiny.** Los shiny de SpriteCollab son el mismo dibujo con otra paleta; están
  en `s/` y sólo 30 tienen geometría distinta (campo `sa` en los metadatos).
  Las hojas se guardan como PNG con paleta exacta: misma imagen, la mitad de peso.
- **Audio.** Sintetizador Web Audio con planificador anticipado (programa las
  notas 150 ms por delante) y reverb por convolución con un impulso generado.
  Las partituras están en `js/data/music.js` en un formato de texto propio.
  Los efectos tienen separación mínima entre repeticiones y un tope de voces,
  para que 400 enemigos golpeados a la vez no saturen.
- **Iconos.** Mapas de caracteres convertidos a canvas y data URLs; siempre a
  múltiplos enteros de su tamaño para que el píxel quede limpio.

## Créditos y licencia

Sprites de [SpriteCollab](https://github.com/PMDCollab/SpriteCollab) bajo
**CC BY-NC 4.0** — uso **no comercial** y con atribución; la lista de artistas
está en [`CREDITS.md`](CREDITS.md). Pokémon es propiedad de Nintendo, Creatures
Inc. y GAME FREAK. Proyecto de fan sin ánimo de lucro.
