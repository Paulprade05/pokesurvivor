# PokéSurvivor nativo para Windows (prototipo, bloque 10)

Estado: **ruta A en marcha** (el dueño eligió el 11-12-2026 pasar todo el juego a nativo hasta igualar la web; luego sólo se seguirá el nativo). Fase 0 (prototipo), fase 1 (datos) fase 2a (combate con los ataques de la web) fase 2b (horda, jefes y mapa de la web), fase 2c (director y estados), fase 2d (pasivas de las cartas) y fase 2e (las 35 familias de ataques con su forma, potenciadores, escudos y pasivos de área/duración/cantidad/velocidad; bioma cada 240 s) fase 2f (evoluciones de los ataques; jefes con vida según tu daño, fases, furia, tope de daño y desgaste) fase 2g (repertorio de los jefes con avisos en el suelo, personalidades de la horda y daño al jugador con tipos y cuerpo a cuerpo) y fase 2h, primera parte (firmas de los jefes del calendario) hechas. No sustituye a la app de `desktop-rust/` (que envuelve la web con WebView2) ni toca la web.

## Qué es
Un juego de Windows **sin navegador**: ventana Win32, dibujo por GPU con Direct2D, texto con DirectWrite,
PNG con WIC y mando con XInput. Todo sale del crate `windows` 0.62.2, el mismo que ya usa `desktop-rust`
(más `serde_json`): **ninguna librería nueva**.

Hace una partida mínima (desde la fase 1, con la horda de la web: quién sale, cuándo, vida, velocidad, daño y experiencia) para medir el camino nativo: Pikachu se mueve (WASD, flechas, stick o cruceta), salen
Rattata y Pidgey cada vez más rápido y le persiguen, dispara solo al más cercano, sueltan gemas, sube de nivel
(dispara más rápido) y al morir se reinicia con Intro o Start. Usa los sprites y los datos de la web
(`assets/pokemon/*/Walk.png` y `js/data/sprites-meta.js`) sin copiarlos.

## Cómo se juega (fase 2a)
- Mover: WASD, flechas, stick o cruceta. Los ataques salen solos hacia el enemigo más cercano.
- Al subir de nivel salen hasta 3 cartas: arriba/abajo para elegir e Intro, Espacio, A o Start para coger. Hasta 4 ataques.
- Para probar: `--prueba` (no te entra daño), `--jefe` (el primer jefe sale a los 3 s) y `--ataques thunderbolt,bonemerang,spikes,fire-spin` (empiezas con esos, hasta 4).
- `--en` para jugar en inglés (o Windows en inglés); `--es` para forzar español.

## Partes
- `datos/juego.json`: los datos de `js/data` (Pokédex, ataques, enemigos, jefes, tipos, tienda, mejoras, textos en inglés...). **Generado** por `tools/export_nativo.cjs`, que lo llama `tools/build.js`: no se edita a mano.
- `src/map.rs`: el mapa de 250 × 250 casillas con el mismo terreno que `js/world/world.js` (misma semilla, mismo mapa) y el autotiling DTEF de los tilesets de PMD.
- `src/director.rs`: el director de la web (vida, «defensa» y daño de la horda según lo rápido que matas, tu vida y tu nivel).
- `src/datos.rs`: lee ese JSON con tipos de Rust (fase 1 de la ruta A).
- `src/sim.rs`: la simulación, paso fijo de 1/60 s, determinista (semilla). No sabe nada de Windows.
- `src/sim/ataques.rs`: los ataques por familias como `systems/combat.js` (disparos, rayos, cadenas, bumeranes, minas, meteoros, torretas, remolinos, columnas, agujas, barridos, escudos, aliados, aves, charcos, lluvias...). Con evoluciones; sin las mecánicas propias de cada ataque (`MECH`) todavía.
- `src/sim/jefes.rs`: los jefes como `enemy.js` (BOSS_KIT: pisotón, embestida, salto, meteoros, rayos, barrido, cruz, abanico, anillo, espiral, ráfagas, ondas, esbirros) y los avisos en el suelo de `hazards.js` (zonas y rayos que caen tras llenarse; por grupos). 
- `src/sim/firmas.rs`: las firmas de los jefes (`G.BossSig`): la propia de los jefes del calendario o la de su tipo con su toque (rápido, duro, especial, físico), y una segunda al pasar la primera fase. Piezas: caídas del cielo en patrones, ondas con hueco, rayos cargados, tajos, orbes que persiguen, charcos, terremoto, picado y sombra. Te pueden dormir, frenar y apartar. Sin las piezas de los legendarios de las grietas todavía.
- `src/sim/evo.rs`: tu Pokémon evoluciona en partida como `G.Evo` (empiezas en la primera fase de la línea del que elegiste; nivel o minuto fijo; pasos, KO, jefes, daño o movimiento con nivel de reserva) y `youngK` (−25 % de daño recibido hasta el minuto 8 si empiezas como preevolución). Sin carta para elegir rama ni piedra en el suelo todavía.
- `src/sim/horda.rs`: las personalidades de la horda (`enemy.js` y `enemy-ai.js`): embestir, kamikaze, escudero, tirador, abanico, rayo, zonas, curandero y el que llama ayudantes; guardan distancia, rodean, huyen y apuntan a donde vas según lo listos que son (`iq`). Sin buscar camino por el mapa todavía.
- `src/meta.rs`: busca la carpeta del juego y lee `sprites-meta.js`.
- `src/win.rs`: ventana, bucle, dibujo, teclado y mando (sólo en Windows).

## Compilar y probar
- Windows (con Rust y las Build Tools de C++, ya instalados en el PC del dueño):
  `cd nativo` y `cargo run --release`. El .exe busca `assets/` subiendo desde la carpeta actual y la del .exe,
  así que se abre desde el clon del repositorio.
- Cualquier sistema: `cargo test` (simulación y lectura de datos).
- Sin Windows: `cargo check --target x86_64-pc-windows-msvc` comprueba que compila.
- GitHub Actions (`.github/workflows/nativo.yml`) lo compila en Windows y deja el .exe como artefacto.

## Sin probar
El mando físico. (La ventana se abrió en el PC del dueño el 11-12-2026 con la fase 2d: 53-60 FPS.) Plan completo en el vault: «Versión nativa de Windows».
