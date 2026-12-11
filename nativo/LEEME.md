# PokéSurvivor nativo para Windows (prototipo, bloque 10)

Estado: **prototipo**, 11-12-2026. No sustituye a la app de `desktop-rust/` (que envuelve la web con WebView2) ni toca la web.

## Qué es
Un juego de Windows **sin navegador**: ventana Win32, dibujo por GPU con Direct2D, texto con DirectWrite,
PNG con WIC y mando con XInput. Todo sale del crate `windows` 0.62.2, el mismo que ya usa `desktop-rust`
(más `serde_json`): **ninguna librería nueva**.

Hace una partida mínima para medir el camino nativo: Pikachu se mueve (WASD, flechas, stick o cruceta), salen
Rattata y Pidgey cada vez más rápido y le persiguen, dispara solo al más cercano, sueltan gemas, sube de nivel
(dispara más rápido) y al morir se reinicia con Intro o Start. Usa los sprites y los datos de la web
(`assets/pokemon/*/Walk.png` y `js/data/sprites-meta.js`) sin copiarlos.

## Partes
- `src/sim.rs`: la simulación, paso fijo de 1/60 s, determinista (semilla). No sabe nada de Windows.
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
Abrir la ventana de verdad en Windows, el mando físico y los FPS reales. Plan completo en el vault: «Versión nativa de Windows».
