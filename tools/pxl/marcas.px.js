// (1.5, bloque D, 02-12-2026) Decoración de los Pokémon de los encuentros, para verlos de lejos. El dueño: «le cuesta distinguir
// a los Pokémon con los que puede interactuar»; decidió (Propuesta 1.5 §1) nidos de huevos para Chansey, carro de madera con
// cajas para Kecleon, suelo pintado para Smeargle y su terminal para Porygon.
// Lo que está de pie lleva contorno oscuro de 1 px, luz arriba a la izquierda, tres tonos planos y un brillo; la pintura es del
// suelo: sin contorno (docs/ESTILO-ARTE.md). 1 px de arte = 2 unidades de mundo (systems/encounters.js). En PC con calidad Alta
// van en 3D (world/props3d.js: nest, cart, terminal); la pintura, igual en los dos (es del suelo).
// Lo construye tools/pxl/build.cjs → assets/pxl/nest.png, cart.png, terminal.png y paint0..3.png.
pal({ k: "#1a1420",
      b: "#4a2a14", B: "#7a4a22", C: "#a8743a", D: "#d6a45a",       // madera y ramas
      e: "#fff6ec", E: "#e2d2c4", F: "#bfae9e", f: "#ff9ab8",        // huevos (Chansey)
      r: "#a82c26", R: "#e0483c", w: "#f6eee2", x: "#c9bcac",         // toldo de rayas
      m: "#3e3846", M: "#6a6474",                                     // hierro de las ruedas
      n: "#8a7250", N: "#b89c6c", O: "#dcc496",                       // sacos
      a: "#e88a2a", A: "#ffc85a", g: "#3a9a42", G: "#7ad25a",         // frutas y hojas de las cajas
      c: "#2c3446", s: "#4a5a76", S: "#7488a8", T: "#aebcd4",         // carcasa del terminal
      q: "#0e5866", Q: "#28b8cc", V: "#a8fff4",                        // pantalla que brilla
      p: "#c83c64", P: "#ff7aa0", u: "#2c6ccc", U: "#6aaaff",         // los colores de Porygon (luces)
      y: "#d8a820", Y: "#ffe05a", z: "#2a7ad8", Z: "#6ab4ff", h: "#c0302a", H: "#ff6a5a", l: "#8a3ad0", L: "#c48aff" })   // pintura
ramps("bBCD", "FEe", "rR", "wx", "mM", "nNO", "csST", "qQV", "pP", "uU", "yY", "zZ", "hH", "lL")

const rect = (c, x, y, w, h, col) => { for (let j = 0; j < h; j++) for (let i = 0; i < w; i++) c.px(x + i, y + j, col) }
/** Óvalo relleno (centro cx, cy; radios rx, ry); col(x, y, t) da el color (t: de 0 en el centro a 1 en el borde). */
const oval = (c, cx, cy, rx, ry, col) => {
  for (let y = Math.floor(cy - ry); y <= Math.ceil(cy + ry); y++) for (let x = Math.floor(cx - rx); x <= Math.ceil(cx + rx); x++) {
    const t = ((x + 0.5 - cx) / rx) ** 2 + ((y + 0.5 - cy) / ry) ** 2
    if (t <= 1) { const k = typeof col === "function" ? col(x, y, t) : col; if (k) c.px(x, y, k) }
  }
}
/** Un huevo: blanco con la sombra a la derecha y abajo y un brillo arriba a la izquierda (spot: lunar rosa). */
const egg = (c, cx, cy, spot) => {
  oval(c, cx, cy, 2.3, 3.1, (x, y) => (x - cx > 0.6 && y - cy > -1.5) || y - cy > 1.6 ? "E" : "e")
  c.px(Math.floor(cx) + 1, Math.floor(cy) + 2, "F")
  c.px(Math.floor(cx) - 1, Math.floor(cy) - 2, "w")
  if (spot) { c.px(Math.floor(cx), Math.floor(cy), "f"); c.px(Math.floor(cx) + 1, Math.floor(cy) - 1, "f") }
}

// Nido de ramas con tres huevos (Chansey: varios alrededor).
sprite("nest", { w: 22, h: 15, outline: "k" }, (c) => {
  // Fondo del nido (lo hondo, oscuro) y los huevos dentro, asomando.
  oval(c, 11, 9.5, 9, 3.2, "b")
  egg(c, 6.5, 6.5, false); egg(c, 15.5, 7, true); egg(c, 11, 4.5, false)
  // El borde de delante del nido: ramas entrelazadas que tapan el pie de los huevos.
  for (let x = 1; x < 21; x++) {
    const d = Math.abs(x - 10.5) / 10.5, top = Math.round(9 + d * d * 1.5), bot = Math.round(13.5 - d * d * 2.5)
    for (let y = top; y <= bot; y++) c.px(x, y, y === bot ? "b" : y === top ? (x < 8 ? "D" : "C") : (x * 3 + y * 5) % 7 < 2 ? "b" : (x + y) % 3 ? "B" : "C")
  }
  // Ramitas sueltas que asoman.
  c.px(0, 9, "C"); c.px(1, 8, "D"); c.px(21, 10, "B"); c.px(20, 9, "C"); c.px(4, 14, "B"); c.px(17, 14, "B")
})

// Carro de Kecleon: toldo de rayas sobre dos postes, caja del carro de tablas con cajas de fruta y sacos, dos ruedas.
sprite("cart", { w: 46, h: 40, outline: "k" }, (c) => {
  // Toldo: rayas rojas y blancas, el borde de delante con picos.
  for (let y = 0; y < 8; y++) {
    const x0 = 3 + Math.max(0, 3 - y), x1 = 42 - Math.max(0, 3 - y)
    for (let x = x0; x <= x1; x++) {
      const red = Math.floor((x - 1) / 5) % 2 === 0
      c.px(x, y, red ? (y < 2 ? "R" : x > 38 ? "r" : "R") : (y < 2 ? "w" : x > 38 ? "x" : "w"))
    }
  }
  for (let x = 2; x <= 43; x++) c.px(x, 8, Math.floor((x - 1) / 5) % 2 === 0 ? "r" : "x")
  for (let x = 2; x <= 43; x += 5) { c.px(x + 1, 9, "r"); c.px(x + 2, 9, "r"); c.px(x + 2, 10, "r") }
  // Postes del toldo.
  for (const x of [5, 39]) { rect(c, x, 9, 2, 19, "C"); c.px(x, 9, "D"); rect(c, x + 1, 10, 1, 18, "B") }
  // Cajas de fruta encima del carro (detrás) y sacos.
  const crate = (x, y, w, h, fruit, leaf) => {
    rect(c, x, y, w, h, "C"); rect(c, x, y, w, 1, "D"); rect(c, x + w - 1, y, 1, h, "B"); rect(c, x, y + h - 1, w, 1, "b")
    rect(c, x + 1, y + Math.floor(h / 2), w - 2, 1, "B")
    for (let i = 0; i < w - 2; i += 2) { c.px(x + 1 + i, y - 1, fruit); c.px(x + 2 + i, y - 1, i % 4 ? leaf : fruit) }
    c.px(x + 1, y - 2, leaf)
  }
  crate(9, 17, 9, 6, "a", "g"); crate(19, 16, 8, 7, "R", "G"); crate(28, 18, 8, 5, "A", "g")
  oval(c, 36.5, 20, 3, 3.5, (x, y, t) => t > 0.6 && x > 36 ? "n" : x < 36 && y < 20 ? "O" : "N"); c.px(36, 16, "n"); c.px(37, 16, "b")
  // Caja del carro: tablas (arriba claro, frente con juntas) y un letrero de monedas.
  rect(c, 3, 23, 40, 2, "D"); rect(c, 3, 23, 40, 1, "C")
  rect(c, 3, 25, 40, 9, "B"); rect(c, 3, 25, 1, 9, "C"); rect(c, 42, 25, 1, 9, "b")
  for (const y of [28, 31]) rect(c, 3, y, 40, 1, "b")
  for (const x of [12, 24, 34]) rect(c, x, 25, 1, 9, "b")
  rect(c, 3, 33, 40, 1, "b")
  rect(c, 16, 26, 7, 5, "D"); rect(c, 16, 26, 7, 1, "w"); rect(c, 22, 26, 1, 5, "C")
  oval(c, 19.5, 28.5, 1.6, 1.6, "A"); c.px(19, 28, "Y")
  // Ruedas (radios de madera y aro de hierro) y la vara del carro.
  for (const cx of [10, 35]) {
    oval(c, cx, 34.5, 4.6, 4.6, (x, y, t) => t > 0.55 ? (x < cx && y < 34 ? "M" : "m") : t < 0.12 ? "D" : (x === cx || y === 34) ? "C" : "b")
  }
  rect(c, 43, 29, 3, 2, "C"); c.px(43, 29, "D")
})

// Terminal de Porygon: pantalla que brilla (con líneas de código), carcasa, teclado y las luces rosa y azul.
sprite("terminal", { w: 26, h: 34, outline: "k" }, (c) => {
  // Antena con su luz.
  rect(c, 18, 0, 1, 4, "S"); c.px(18, 0, "P"); c.px(17, 0, "p")
  // Carcasa del monitor (arriba claro, lado derecho en sombra).
  rect(c, 2, 4, 22, 17, "s"); rect(c, 2, 4, 22, 2, "T"); rect(c, 2, 4, 3, 17, "S"); rect(c, 22, 6, 2, 15, "c")
  // Pantalla: fondo, líneas de código y el brillo.
  rect(c, 5, 7, 15, 11, "q")
  for (const [y, w] of [[8, 9], [10, 6], [12, 11], [14, 4], [16, 8]]) rect(c, 7, y, w, 1, "Q")
  rect(c, 7 + 4, 14, 2, 1, "V"); c.px(6, 8, "V"); c.px(5, 7, "V"); c.px(6, 7, "V")
  // Luces de debajo de la pantalla.
  c.px(6, 19, "P"); c.px(8, 19, "U"); c.px(10, 19, "Y")
  // Pie y caja de la base.
  rect(c, 10, 21, 6, 2, "s"); rect(c, 10, 21, 2, 2, "S")
  rect(c, 1, 23, 24, 9, "s"); rect(c, 1, 23, 24, 2, "T"); rect(c, 1, 23, 2, 9, "S"); rect(c, 23, 25, 2, 7, "c"); rect(c, 1, 31, 24, 1, "c")
  // Teclado encima de la base.
  for (let x = 3; x < 22; x += 2) { c.px(x, 26, "c"); c.px(x + 1, 28, "c") }
  rect(c, 7, 29, 10, 1, "c")
  // Ranura y luces de la base (rosa y azul, como Porygon).
  rect(c, 16, 29, 4, 1, "c"); c.px(4, 29, "P"); c.px(5, 29, "p"); c.px(20, 26, "U")
  // Cable al suelo.
  c.px(25, 30, "c"); c.px(25, 31, "c")
})

// Manchas de pintura del suelo (Smeargle): sin contorno, un tono, su sombra abajo y un brillo. Cuatro formas y colores.
const splat = (name, dk, lt, shape) => sprite(name, { w: 22, h: 12 }, (c) => {
  for (const [cx, cy, rx, ry] of shape) oval(c, cx, cy, rx, ry, (x, y) => y > cy + ry * 0.45 ? dk : lt)
  const [cx, cy] = shape[0]
  c.px(Math.floor(cx) - 1, Math.floor(cy) - 1, "w")
})
splat("paint0", "h", "H", [[9, 6, 7, 3.6], [16.5, 7.5, 3.2, 2.2], [3, 3, 1.4, 1.2], [19.5, 3, 1.2, 1]])
splat("paint1", "z", "Z", [[12, 5.5, 8, 3.4], [4.5, 8.5, 2.8, 2], [19.5, 9.5, 1.5, 1.2]])
splat("paint2", "y", "Y", [[10, 6.5, 6.4, 3.8], [17, 4.5, 3.4, 2.4], [3, 9.5, 1.6, 1.2]])
splat("paint3", "g", "G", [[11, 6, 5.2, 3.2], [5, 4.5, 2.6, 2], [17.5, 8, 3.2, 2.2], [20.5, 3, 1, 1]])
