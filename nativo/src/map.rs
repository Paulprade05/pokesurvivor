//! Mapa de la partida (fase 2b): el mismo terreno que `js/world/world.js` con la misma semilla.
//! Se copia `terrainNoise` (hash, ruido de valor, fbm, borde natural y claro del inicio), la limpieza de
//! `terrainBase` (cada pared es parte de un bloque de 2×2) y los objetos (`placeProps`: árboles, rocas, hierba,
//! trampas y los interactivos repartidos por lotes: altares, manantiales, cofres y cofres con candado).
//! El dibujo usa los tilesets DTEF de PMD de `assets/tiles-pmd/<bioma>/sheet.png` con el autotiling
//! de `js/world/tileset.js` (`RULE`).

pub const TS: f32 = 48.0;
/// El mapa es [-HALF, HALF) casillas en los dos ejes (250 × 250, como la web).
pub const HALF: i32 = 125;
const EDGE_W: i32 = 2;
const EDGE_V: f64 = 4.0;
const SHORE: f64 = 3.0;

pub const FLOOR: u8 = 0;
pub const WALL: u8 = 1;
pub const LIQUID: u8 = 2;

/// El mismo hash que world.js `H` (Math.imul y >>>), en f64 como la web.
fn h(x: i32, y: i32, s: i32) -> f64 {
    let mut h = x.wrapping_mul(374761393) ^ y.wrapping_mul(668265263) ^ s.wrapping_mul(2246822519u32 as i32);
    h = (h ^ ((h as u32) >> 13) as i32).wrapping_mul(1274126177);
    h ^= ((h as u32) >> 16) as i32;
    (h as u32) as f64 / 4294967296.0
}

fn vnoise(x: f64, y: f64, s: i32) -> f64 {
    let (xi, yi) = (x.floor(), y.floor());
    let (xf, yf) = (x - xi, y - yi);
    let u = xf * xf * (3.0 - 2.0 * xf);
    let v = yf * yf * (3.0 - 2.0 * yf);
    let (xi, yi) = (xi as i32, yi as i32);
    let a = h(xi, yi, s);
    let b = h(xi + 1, yi, s);
    let c = h(xi, yi + 1, s);
    let d = h(xi + 1, yi + 1, s);
    (a + (b - a) * u) * (1.0 - v) + (c + (d - c) * u) * v
}

fn fbm(x: f64, y: f64, s: i32) -> f64 {
    vnoise(x, y, s) * 0.65 + vnoise(x * 2.13 + 17.0, y * 2.13 - 9.0, s + 1) * 0.35
}

/// Terreno de una casilla con la semilla, sin limpiar (world.js `terrainNoise`).
pub fn terrain_noise(tx: i32, ty: i32, seed: i32) -> u8 {
    let e = (tx + HALF).min(HALF - 1 - tx).min(ty + HALF).min(HALF - 1 - ty);
    if e < EDGE_W + (EDGE_V + SHORE) as i32 {
        if e < EDGE_W {
            return WALL;
        }
        let wall = EDGE_W as f64 + EDGE_V * fbm(tx as f64 / 7.0, ty as f64 / 7.0, seed + 404);
        if (e as f64) < wall {
            return WALL;
        }
        let shore = SHORE * ((fbm(tx as f64 / 9.0, ty as f64 / 9.0, seed + 505) - 0.5) * 4.0).clamp(0.0, 1.0);
        if (e as f64) < wall + shore {
            return LIQUID;
        }
    }
    let d = ((tx * tx + ty * ty) as f64).sqrt();
    if d < 6.0 {
        return FLOOR;
    }
    let ramp = ((d - 6.0) / 5.33).clamp(0.0, 1.0);
    if fbm(tx as f64 / 8.67, ty as f64 / 8.67, seed + 101) < 0.04 + 0.23 * ramp {
        return LIQUID;
    }
    if fbm(tx as f64 / 5.33, ty as f64 / 5.33, seed + 202) > 1.0 - 0.27 * ramp {
        return WALL;
    }
    FLOOR
}

/// Autotiling DTEF (tileset.js `RULE`): de los 8 vecinos a la casilla de la sección (fila·6 + columna).
const RULE: [u8; 256] = [
    10, 28, 10, 28, 21, 15, 21, 12, 10, 28, 10, 28, 21, 15, 21, 12, 16, 9, 16, 9, 3, 27, 3, 32, 16, 9, 16, 9, 0, 38, 0, 6, 10, 28, 10, 28, 21, 15, 21, 12, 10, 28, 10, 28, 21, 15, 21, 12, 16, 9, 16, 9, 3, 27, 3, 32, 16, 9, 16, 9, 0, 38, 0, 6, 23, 11, 23, 11, 4, 26, 4, 41, 23, 11, 23, 11, 4, 26, 4, 41, 5, 29, 5, 29,
    20, 22, 20, 44, 5, 29, 5, 29, 35, 42, 35, 19, 23, 11, 23, 11, 4, 26, 4, 41, 23, 11, 23, 11, 4, 26, 4, 41, 2, 39, 2, 39, 34, 43, 34, 46, 2, 39, 2, 39, 1, 24, 1, 37, 10, 28, 10, 28, 21, 15, 21, 12, 10, 28, 10, 28, 21, 15, 21, 12, 16, 9, 16, 9, 3, 27, 3, 32, 16, 9, 16, 9, 0, 38, 0, 6, 10, 28, 10, 28, 21, 15, 21, 12, 10, 28,
    10, 28, 21, 15, 21, 12, 16, 9, 16, 9, 3, 27, 3, 32, 16, 9, 16, 9, 0, 38, 0, 6, 23, 14, 23, 14, 4, 40, 4, 13, 23, 14, 23, 14, 4, 40, 4, 13, 5, 33, 5, 33, 20, 45, 20, 25, 5, 33, 5, 33, 35, 47, 35, 31, 23, 14, 23, 14, 4, 40, 4, 13, 23, 14, 23, 14, 4, 40, 4, 13, 2, 8, 2, 8, 34, 18, 34, 30, 2, 8, 2, 8, 1, 36, 1, 7,
];
/// Sección de cada terreno en la hoja: suelo 2, pared 0, líquido 1 (tileset.js `SEC`).
const SEC: [u32; 3] = [2, 0, 1];
const D8: [(i32, i32, u32); 8] = [(0, -1, 1), (1, -1, 2), (1, 0, 4), (1, 1, 8), (0, 1, 16), (-1, 1, 32), (-1, 0, 64), (-1, -1, 128)];

/// Objetos del escenario (world.js `PROP`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PropT {
    /// Bloquea; no se rompe (cobertura).
    Tree,
    /// Bloquea; se rompe y puede soltar experiencia, monedas o bayas.
    Rock,
    /// Bloquea; se abre con el botón y suelta un buen botín.
    Chest,
    /// Hierba alta: no bloquea; se corta con cualquier ataque.
    Grass,
    /// Torre de poder: al tocarla, un poder de 25 s (una vez).
    Altar,
    /// Manantial: cura mientras estás encima; se agota y se recarga.
    Spring,
    /// Cofre con candado: se abre manteniendo el botón unos segundos.
    BigChest,
    /// Trampa (veneno, pegajosa o explosiva): salta al pisarla.
    Trap,
}

impl PropT {
    /// (sólido, vida, radio)
    fn spec(self) -> (bool, f32, f32) {
        match self {
            PropT::Tree => (true, f32::INFINITY, 13.0),
            PropT::Rock => (true, 34.0, 12.0),
            PropT::Chest => (true, f32::INFINITY, 12.0),
            PropT::Grass => (false, 1.0, 14.0),
            PropT::Altar => (true, f32::INFINITY, 9.0),
            PropT::Spring => (false, f32::INFINITY, 22.0),
            PropT::BigChest => (true, f32::INFINITY, 14.0),
            PropT::Trap => (false, f32::INFINITY, 9.0),
        }
    }
    #[allow(dead_code)]
    pub fn special(self) -> bool {
        matches!(self, PropT::Altar | PropT::Spring | PropT::Chest | PropT::BigChest | PropT::Trap)
    }
}

#[derive(Clone, Debug)]
pub struct Prop {
    pub t: PropT,
    pub tx: i32,
    pub ty: i32,
    /// Altar: el poder (0-3); trampa: veneno, pegajosa o explosiva (0-2).
    pub kind: u8,
    /// Sus pies (world.js: x = tx·TS + TS/2, y = ty·TS + TS − 4).
    pub x: f32,
    pub y: f32,
    pub r: f32,
    pub hp: f32,
    pub solid: bool,
    /// Aspecto (árboles, rocas, hierba).
    #[allow(dead_code)]
    pub look: u8,
    pub flash: f32,
    /// Roto o abierto: ya no está.
    pub gone: bool,
    /// Altar gastado; manantial: carga, seco y avisado; cofre con candado: lo que lleva abierto.
    pub used: bool,
    pub charge: f32,
    pub dry: bool,
    pub told: bool,
    pub open: f32,
}

impl Prop {
    pub fn destructible(&self) -> bool {
        self.hp.is_finite()
    }
    pub fn pos(&self) -> crate::sim::V2 {
        crate::sim::V2::new(self.x, self.y)
    }
}

/// Casillas por chunk (world.js `N`): los objetos se buscan por chunks.
const CN: i32 = 16;
/// Reparto de los interactivos (world.js: bloques de BLK×BLK casillas en lotes de LOT×LOT).
const BLK: i32 = 13;
const LOT: i32 = 3;
const MARGIN: i32 = 2;
const TRIES: i32 = 14;
const HOME_PICK: i32 = 8;
const RATES: [(PropT, f64); 4] = [(PropT::Altar, 1.2), (PropT::Spring, 1.0), (PropT::BigChest, 0.8), (PropT::Chest, 1.3)];
const START_CLEAR: f64 = 9.0;
/// Los objetos tienen los pies abajo de su casilla y su círculo baja hasta PROP_DIP dentro de la de debajo.
const PROP_DIP: f32 = 10.0;

pub struct Map {
    /// Índice en `G.TILESETS` (el bioma).
    pub biome: usize,
    terr: Vec<u8>,
    pub props: Vec<Prop>,
    /// Objeto sólido de cada casilla (índice + 1; 0 nada).
    pa: Vec<u32>,
    /// Objetos de cada chunk (índices).
    chunks: Vec<Vec<u32>>,
}

/// Lo que hace falta para repartir los objetos (world.js lotDeck/placeIn/blockSpecial).
struct Gen<'a> {
    seed: i32,
    off: (i32, i32),
    base: &'a dyn Fn(i32, i32) -> u8,
    lots: std::collections::HashMap<(i32, i32), [Option<PropT>; 9]>,
    blocks: std::collections::HashMap<(i32, i32), Option<(PropT, i32, i32, u8)>>,
}

impl Gen<'_> {
    fn roomy(&self, tx: i32, ty: i32, r: i32) -> bool {
        for b in -r..=r {
            for a in -r..=r {
                if (self.base)(tx + a, ty + b) != FLOOR {
                    return false;
                }
            }
        }
        true
    }

    fn place_in(&self, bx: i32, by: i32, t: PropT) -> Option<(PropT, i32, i32, u8)> {
        let s = self.seed;
        let (x0, y0) = (bx * BLK - self.off.0 + MARGIN, by * BLK - self.off.1 + MARGIN);
        let span = (BLK - 2 * MARGIN) as f64;
        let home = bx.div_euclid(LOT) == 0 && by.div_euclid(LOT) == 0;
        let tries = if home { TRIES * 3 } else { TRIES };
        let (mut best, mut bd, mut valid) = (None, f64::INFINITY, 0);
        for a in 0..tries {
            let tx = x0 + (h(bx, by, s + 981 + a * 2) * span).floor() as i32;
            let ty = y0 + (h(bx, by, s + 982 + a * 2) * span).floor() as i32;
            let d = ((tx as f64).powi(2) + (ty as f64).powi(2)).sqrt();
            if d < START_CLEAR || !self.roomy(tx, ty, 1) {
                continue;
            }
            if d < bd {
                bd = d;
                best = Some((tx, ty));
            }
            valid += 1;
            if !home || valid >= HOME_PICK {
                break;
            }
        }
        best.map(|(tx, ty)| (t, tx, ty, (h(tx, ty, s + 910) * if t == PropT::Altar { 4.0 } else { 1.0 }).floor() as u8))
    }

    fn lot_deck(&mut self, gx: i32, gy: i32) -> [Option<PropT>; 9] {
        if let Some(d) = self.lots.get(&(gx, gy)) {
            return *d;
        }
        let s = self.seed;
        let n = (LOT * LOT) as usize;
        let start = gx == 0 && gy == 0;
        let mid = (n - 1) / 2;
        let mut cells: Vec<usize> = (0..n).filter(|&i| !start || i != mid).collect();
        for i in (1..cells.len()).rev() {
            let j = (h(gx, gy, s + 960 + i as i32) * (i + 1) as f64).floor() as usize;
            cells.swap(i, j);
        }
        let mut deck: [Option<PropT>; 9] = [None; 9];
        let adj = |a: usize, b: usize| (a as i32 % LOT - b as i32 % LOT).abs() <= 1 && (a as i32 / LOT - b as i32 / LOT).abs() <= 1;
        for (r, &(t, rate)) in RATES.iter().enumerate() {
            // Secuencia R2 (baja discrepancia) para la parte decimal (% como en JS: conserva el signo).
            let v = (gx as f64 * 0.7548776662 + gy as f64 * 0.5698402910 + h(r as i32, 5, s + 975)) % 1.0;
            let mut count = if start { 1 } else { rate.floor() as i32 + if (v + 1.0) % 1.0 < rate % 1.0 { 1 } else { 0 } };
            let mut first: Option<usize> = None;
            while count > 0 && !cells.is_empty() {
                count -= 1;
                let mut pick = 0;
                if let Some(f) = first {
                    if let Some(k) = cells.iter().position(|&c| !adj(c, f)) {
                        pick = k;
                    }
                }
                let cell = cells.remove(pick);
                deck[cell] = Some(t);
                if first.is_none() {
                    first = Some(cell);
                }
            }
        }
        // En el lote del inicio, si uno no cabe en su bloque (un lago entero), pasa a otro libre.
        if start {
            let at = |c: usize| (gx * LOT + c as i32 % LOT, gy * LOT + c as i32 / LOT);
            for c in 0..n {
                let Some(t) = deck[c] else { continue };
                let (bx, by) = at(c);
                if self.place_in(bx, by, t).is_some() {
                    continue;
                }
                if let Some(f) = cells.iter().position(|&e| {
                    let (bx, by) = at(e);
                    self.place_in(bx, by, t).is_some()
                }) {
                    let e = cells.remove(f);
                    deck[e] = Some(t);
                    deck[c] = None;
                }
            }
        }
        self.lots.insert((gx, gy), deck);
        deck
    }

    fn block_special(&mut self, bx: i32, by: i32) -> Option<(PropT, i32, i32, u8)> {
        if let Some(b) = self.blocks.get(&(bx, by)) {
            return *b;
        }
        let (gx, gy) = (bx.div_euclid(LOT), by.div_euclid(LOT));
        let t = self.lot_deck(gx, gy)[((bx - gx * LOT) + (by - gy * LOT) * LOT) as usize];
        let out = t.and_then(|t| self.place_in(bx, by, t));
        self.blocks.insert((bx, by), out);
        out
    }

    fn specials_in(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) -> Vec<(PropT, i32, i32, u8)> {
        let mut out = vec![];
        let (b0x, b1x) = ((x0 + self.off.0).div_euclid(BLK), (x1 + self.off.0).div_euclid(BLK));
        let (b0y, b1y) = ((y0 + self.off.1).div_euclid(BLK), (y1 + self.off.1).div_euclid(BLK));
        for by in b0y..=b1y {
            for bx in b0x..=b1x {
                if let Some(s) = self.block_special(bx, by) {
                    if s.1 >= x0 && s.1 <= x1 && s.2 >= y0 && s.2 <= y1 {
                        out.push(s);
                    }
                }
            }
        }
        out
    }
}

fn make_prop(t: PropT, tx: i32, ty: i32, kind: u8, seed: i32) -> Prop {
    let (solid, hp, r) = t.spec();
    Prop {
        t,
        tx,
        ty,
        kind,
        x: tx as f32 * TS + TS / 2.0,
        y: ty as f32 * TS + TS - 4.0,
        r,
        hp,
        solid,
        look: (h(tx, ty, seed + 919) * 6.0).floor() as u8,
        flash: 0.0,
        gone: false,
        used: false,
        charge: 1.0,
        dry: false,
        told: false,
        open: 0.0,
    }
}

impl Map {
    pub fn new(seed: i32, biome: usize) -> Self {
        let n = (2 * HALF) as usize;
        // Ruido con un borde de una casilla (para limpiar las de la orilla) y luego la limpieza (terrainBase).
        let m = n + 2;
        let mut noise = vec![WALL; m * m];
        for ty in -HALF..HALF {
            for tx in -HALF..HALF {
                noise[((ty + HALF + 1) as usize) * m + (tx + HALF + 1) as usize] = terrain_noise(tx, ty, seed);
            }
        }
        let nz = |tx: i32, ty: i32| -> u8 {
            if tx < -HALF - 1 || ty < -HALF - 1 || tx > HALF || ty > HALF {
                return WALL;
            }
            noise[((ty + HALF + 1) as usize) * m + (tx + HALF + 1) as usize]
        };
        let mut terr = vec![FLOOR; n * n];
        for ty in -HALF..HALF {
            for tx in -HALF..HALF {
                let mut t = nz(tx, ty);
                if t == WALL {
                    // Una pared que no es parte de ningún bloque de 2×2 de pared es suelo.
                    let w = |a: i32, b: i32| nz(tx + a, ty + b) == WALL;
                    let (no, su, es, oe) = (w(0, -1), w(0, 1), w(1, 0), w(-1, 0));
                    if !((no && es && w(1, -1)) || (no && oe && w(-1, -1)) || (su && es && w(1, 1)) || (su && oe && w(-1, 1))) {
                        t = FLOOR;
                    }
                }
                terr[((ty + HALF) as usize) * n + (tx + HALF) as usize] = t;
            }
        }
        let mut map = Self { biome, terr, props: vec![], pa: vec![0; n * n], chunks: vec![] };
        map.place_props(seed);
        map
    }

    /// Arena de la grieta (world.js setArena / terrainRaw): un círculo de radio `r` casillas alrededor de la casilla
    /// (0, 0), con columnas y charcos según su tipo y el pasillo libre por donde llegáis; fuera, pared. Los números
    /// salen de las casillas de verdad de la web (`at` + la casilla) para que se vean igual.
    pub fn arena(seed: i32, biome: usize, at: (i32, i32), r: f64, th: &crate::datos::ArenaTh) -> Self {
        let n = (2 * HALF) as usize;
        let mut terr = vec![WALL; n * n];
        let lim = (r + 1.0).ceil() as i32;
        for ly in -lim..=lim {
            for lx in -lim..=lim {
                let ad = ((lx * lx + ly * ly) as f64).sqrt();
                let (ax, ay) = (at.0 + lx, at.1 + ly);
                let safe = (lx.abs() <= 1 && (-4..=3).contains(&ly))
                    || ad < 1.7
                    || (th.clear > 0.0 && (lx as f64).hypot(ly as f64 + 160.0 / TS as f64) < th.clear * 32.0 / TS as f64);
                let t = if ad >= r {
                    WALL
                } else if safe {
                    FLOOR
                } else if th.pillars > 0.0 && ad < r - 1.3 && h(ax, ay, seed + 31 + at.0) < th.pillars {
                    WALL
                } else if th.pools > 0.0 && ad < r - 1.0 && fbm(ax as f64 / 2.13, ay as f64 / 2.13, seed + 37 + at.0) < th.pools {
                    LIQUID
                } else {
                    FLOOR
                };
                if let Some(i) = Self::idx(lx, ly) {
                    terr[i] = t;
                }
            }
        }
        let c0 = (-HALF).div_euclid(CN);
        let nc = ((HALF - 1).div_euclid(CN) - c0 + 1) as usize;
        Self { biome, terr, props: vec![], pa: vec![0; n * n], chunks: vec![vec![]; nc * nc] }
    }

    fn idx(tx: i32, ty: i32) -> Option<usize> {
        if tx < -HALF || ty < -HALF || tx >= HALF || ty >= HALF {
            return None;
        }
        Some(((ty + HALF) as usize) * (2 * HALF) as usize + (tx + HALF) as usize)
    }

    fn chunk_idx(cx: i32, cy: i32) -> Option<usize> {
        let c0 = (-HALF).div_euclid(CN);
        let nc = (HALF - 1).div_euclid(CN) - c0 + 1;
        let (i, j) = (cx - c0, cy - c0);
        (i >= 0 && j >= 0 && i < nc && j < nc).then(|| (j * nc + i) as usize)
    }

    /// world.js placeProps, chunk a chunk (cada chunk mira los interactivos de su borde).
    fn place_props(&mut self, seed: i32) {
        let off = (
            (BLK * LOT) / 2 + (h(3, 7, seed + 950) * 7.0).floor() as i32 - 3,
            (BLK * LOT) / 2 + (h(7, 3, seed + 951) * 7.0).floor() as i32 - 3,
        );
        let terr = |tx: i32, ty: i32| self.at(tx, ty);
        let mut g = Gen { seed, off, base: &terr, lots: Default::default(), blocks: Default::default() };
        let c0 = (-HALF).div_euclid(CN);
        let c1 = (HALF - 1).div_euclid(CN);
        let mut props: Vec<Prop> = vec![];
        let mut per_chunk: Vec<(usize, Vec<u32>)> = vec![];
        for cy in c0..=c1 {
            for cx in c0..=c1 {
                let (x0, y0) = (cx * CN, cy * CN);
                let near = g.specials_in(x0 - 2, y0 - 2, x0 + CN + 1, y0 + CN + 1);
                let mut list = vec![];
                for &(t, tx, ty, kind) in &near {
                    if tx < x0 || ty < y0 || tx >= x0 + CN || ty >= y0 + CN || terr(tx, ty) != FLOOR {
                        continue;
                    }
                    list.push(props.len() as u32);
                    props.push(make_prop(t, tx, ty, kind, seed));
                }
                for j in 0..CN {
                    for i in 0..CN {
                        let (tx, ty) = (x0 + i, y0 + j);
                        if terr(tx, ty) != FLOOR {
                            continue;
                        }
                        let d = ((tx * tx + ty * ty) as f64).sqrt();
                        if d < 4.67 {
                            continue;
                        }
                        if near.iter().any(|s| (s.1 - tx).abs() <= 1 && (s.2 - ty).abs() <= 1) {
                            continue;
                        }
                        // Necesita suelo alrededor para no pegarse a paredes / agua.
                        let open = (-1..=1).all(|b| (-1..=1).all(|a| terr(tx + a, ty + b) == FLOOR));
                        let hh = h(tx, ty, seed + 404);
                        let grove = fbm(tx as f64 / 6.67, ty as f64 / 6.67, seed + 505) > 0.6;
                        let hs = h(tx, ty, seed + 909);
                        let (t, kind) = if open && d > 8.0 && (0.0011..0.0058).contains(&hs) {
                            (PropT::Trap, (h(tx, ty, seed + 910) * 3.0).floor() as u8)
                        } else if open && hh < if grove { 0.14 } else { 0.024 } && (tx | ty) & 1 == 0 {
                            (PropT::Tree, 0)
                        } else if open && hh > 0.982 {
                            (PropT::Rock, 0)
                        } else if fbm(tx as f64 / 3.33, ty as f64 / 3.33, seed + 707) > 0.69 {
                            (PropT::Grass, 0)
                        } else {
                            continue;
                        };
                        list.push(props.len() as u32);
                        props.push(make_prop(t, tx, ty, kind, seed));
                    }
                }
                if let Some(ci) = Self::chunk_idx(cx, cy) {
                    per_chunk.push((ci, list));
                }
            }
        }
        let nc = (c1 - c0 + 1) as usize;
        self.chunks = vec![vec![]; nc * nc];
        for (ci, l) in per_chunk {
            self.chunks[ci] = l;
        }
        for (k, p) in props.iter().enumerate() {
            if p.solid {
                if let Some(i) = Self::idx(p.tx, p.ty) {
                    self.pa[i] = k as u32 + 1;
                }
            }
        }
        self.props = props;
    }

    /// ¿Es casilla de mancha de hierba? (grassField: la misma cuenta que al repartir, sin mirar si salió otra cosa)
    #[allow(dead_code)]
    pub fn grass_field(&self, tx: i32, ty: i32, seed: i32) -> bool {
        self.at(tx, ty) == FLOOR && fbm(tx as f64 / 3.33, ty as f64 / 3.33, seed + 707) > 0.69
    }

    /// El objeto sólido de la casilla (índice), si queda.
    pub fn prop_at_tile(&self, tx: i32, ty: i32) -> Option<usize> {
        let i = Self::idx(tx, ty)?;
        let k = self.pa[i];
        (k > 0 && !self.props[k as usize - 1].gone).then(|| k as usize - 1)
    }

    /// Objetos que tocan un círculo (de los chunks de alrededor), que aún están.
    pub fn props_in(&self, x: f32, y: f32, r: f32) -> Vec<usize> {
        let cw = CN as f32 * TS;
        let (c0x, c1x) = (((x - r) / cw).floor() as i32, ((x + r) / cw).floor() as i32);
        let (c0y, c1y) = (((y - r) / cw).floor() as i32, ((y + r) / cw).floor() as i32);
        let mut out = vec![];
        for cy in c0y..=c1y {
            for cx in c0x..=c1x {
                let Some(ci) = Self::chunk_idx(cx, cy) else { continue };
                for &k in &self.chunks[ci] {
                    let p = &self.props[k as usize];
                    if !p.gone && (p.x - x).powi(2) + (p.y - y).powi(2) <= (r + p.r).powi(2) {
                        out.push(k as usize);
                    }
                }
            }
        }
        out
    }

    /// Quita un objeto (roto o abierto).
    pub fn remove_prop(&mut self, k: usize) {
        let p = &mut self.props[k];
        p.gone = true;
        if p.solid {
            if let Some(i) = Self::idx(p.tx, p.ty) {
                self.pa[i] = 0;
            }
        }
    }

    /// ¿Choca un disparo aquí con un objeto sólido? (projectileBlock, sin la pared)
    pub fn solid_prop_near(&self, x: f32, y: f32, r: f32) -> Option<usize> {
        let (tx, ty) = Self::tile_of(x, y);
        for b in -1..=1 {
            for a in -1..=1 {
                if let Some(k) = self.prop_at_tile(tx + a, ty + b) {
                    let p = &self.props[k];
                    if (p.x - x).powi(2) + (p.y - y).powi(2) < (r + p.r).powi(2) {
                        return Some(k);
                    }
                }
            }
        }
        None
    }

    /// Terreno de la casilla (fuera del mapa, pared).
    pub fn at(&self, tx: i32, ty: i32) -> u8 {
        match Self::idx(tx, ty) {
            Some(i) => self.terr[i],
            None => WALL,
        }
    }

    pub fn tile_of(x: f32, y: f32) -> (i32, i32) {
        ((x / TS).floor() as i32, (y / TS).floor() as i32)
    }

    pub fn solid_at(&self, x: f32, y: f32) -> bool {
        let (tx, ty) = Self::tile_of(x, y);
        self.at(tx, ty) == WALL
    }

    /// ¿Choca un círculo de radio `r` en (x, y) con alguna pared?
    pub fn blocked_wall(&self, x: f32, y: f32, r: f32) -> bool {
        self.blocked_terr(x, y, r, false)
    }

    /// Lo mismo, y con `wet` también el líquido (los enemigos que no pisan el agua).
    fn blocked_terr(&self, x: f32, y: f32, r: f32, wet: bool) -> bool {
        let (x0, y0) = Self::tile_of(x - r, y - r);
        let (x1, y1) = Self::tile_of(x + r, y + r);
        for ty in y0..=y1 {
            for tx in x0..=x1 {
                let t = self.at(tx, ty);
                if t != WALL && !(wet && t == LIQUID) {
                    continue;
                }
                // Punto de la casilla más cercano al centro.
                let cx = x.clamp(tx as f32 * TS, (tx + 1) as f32 * TS);
                let cy = y.clamp(ty as f32 * TS, (ty + 1) as f32 * TS);
                if (cx - x) * (cx - x) + (cy - y) * (cy - y) < r * r {
                    return true;
                }
            }
        }
        false
    }

    /// Los objetos sólidos que tocan el círculo (mirando también la fila de arriba: PROP_DIP).
    fn solid_props(&self, x: f32, y: f32, r: f32) -> impl Iterator<Item = usize> + '_ {
        let (x0, y0) = Self::tile_of(x - r, y - r);
        let (x1, y1) = Self::tile_of(x + r, y + r);
        let top = if (y - r) - y0 as f32 * TS < PROP_DIP { y0 - 1 } else { y0 };
        (top..=y1).flat_map(move |ty| (x0..=x1).map(move |tx| (tx, ty))).filter_map(move |(tx, ty)| {
            let k = self.prop_at_tile(tx, ty)?;
            let p = &self.props[k];
            ((p.x - x).powi(2) + (p.y - y).powi(2) < (r + p.r).powi(2)).then_some(k)
        })
    }

    /// isFree de la web: ni pared ni líquido en las casillas que toca la caja, ni objeto sólido en el círculo.
    pub fn is_free(&self, x: f32, y: f32, r: f32) -> bool {
        let (x0, y0) = Self::tile_of(x - r, y - r);
        let (x1, y1) = Self::tile_of(x + r, y + r);
        for ty in y0..=y1 {
            for tx in x0..=x1 {
                let t = self.at(tx, ty);
                if t == WALL || t == LIQUID {
                    return false;
                }
            }
        }
        self.solid_props(x, y, r).next().is_none()
    }

    /// ¿Choca un círculo con una pared o con un objeto sólido? (lo contrario de isFree, sin el agua)
    pub fn blocked(&self, x: f32, y: f32, r: f32) -> bool {
        self.blocked_wall(x, y, r) || self.solid_props(x, y, r).next().is_some()
    }

    /// Mueve un círculo de (x, y) por (dx, dy) resbalando por las paredes (cada eje por separado)
    /// y lo saca de los objetos sólidos (collide: rodea árboles y rocas).
    pub fn slide(&self, x: f32, y: f32, dx: f32, dy: f32, r: f32) -> (f32, f32) {
        self.slide_ex(x, y, dx, dy, r, false)
    }

    /// slide; con `wet`, el agua también para (Enemy.dry).
    pub fn slide_ex(&self, x: f32, y: f32, dx: f32, dy: f32, r: f32, wet: bool) -> (f32, f32) {
        // Si ya está dentro de una pared (salió ahí), que pueda salir.
        let (mut nx, mut ny) = if self.blocked_terr(x, y, r, wet) {
            (x + dx, y + dy)
        } else {
            let nx = if self.blocked_terr(x + dx, y, r, wet) { x } else { x + dx };
            let ny = if self.blocked_terr(nx, y + dy, r, wet) { y } else { y + dy };
            (nx, ny)
        };
        for _ in 0..2 {
            let ks: Vec<usize> = self.solid_props(nx, ny, r).collect();
            for k in ks {
                let p = &self.props[k];
                let (ddx, ddy) = (nx - p.x, ny - p.y);
                let min = r + p.r;
                let d2 = ddx * ddx + ddy * ddy;
                if d2 < min * min {
                    let d = d2.sqrt().max(0.01);
                    let (qx, qy) = (p.x + ddx / d * min, p.y + ddy / d * min);
                    // (Sin meterlo en una pared al empujarlo.)
                    if !self.blocked_wall(qx, qy, r) {
                        nx = qx;
                        ny = qy;
                    } else {
                        return (x, y);
                    }
                }
            }
        }
        (nx, ny)
    }

    /// Casilla de la hoja de la pared suelta (los árboles: world.js con el tileset).
    pub fn lone_wall_cell() -> (u32, u32) {
        let i = RULE[0] as u32;
        (SEC[WALL as usize] * 6 + i % 6, i / 6)
    }

    /// Casilla de la hoja (columna, fila) para dibujar la casilla (tx, ty).
    pub fn sheet_cell(&self, tx: i32, ty: i32) -> (u32, u32) {
        sheet_cell_by(&|x, y| self.at(x, y), tx, ty)
    }
}

/// Lo mismo para cualquier terreno (la aldea): `at` da 0 suelo, 1 pared, 2 líquido.
pub fn sheet_cell_by(at: &dyn Fn(i32, i32) -> u8, tx: i32, ty: i32) -> (u32, u32) {
    {
        let t = at(tx, ty);
        let same = |dx: i32, dy: i32| at(tx + dx, ty + dy) == t;
        let mut mask = 0u32;
        for (dx, dy, bit) in D8 {
            let diag = dx != 0 && dy != 0;
            if same(dx, dy) && (!diag || (same(dx, 0) && same(0, dy))) {
                mask |= bit;
            }
        }
        let i = RULE[mask as usize] as u32;
        (SEC[t as usize] * 6 + i % 6, i / 6)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_igual_que_la_web() {
        // Valores de world.js H(x, y, s) calculados con node.
        assert!((h(0, 0, 1) - 0.4915040941).abs() < 1e-6, "{}", h(0, 0, 1));
        assert!((h(12, -7, 303) - 0.4561411534).abs() < 1e-6, "{}", h(12, -7, 303));
        assert!((fbm(-3.4, 7.25, 1335) - 0.82432776).abs() < 1e-6, "{}", fbm(-3.4, 7.25, 1335));
    }

    #[test]
    fn claro_al_principio_y_borde_de_pared() {
        let m = Map::new(1234, 0);
        for ty in -5..=5 {
            for tx in -5..=5 {
                if tx * tx + ty * ty < 30 {
                    assert_eq!(m.at(tx, ty), FLOOR);
                }
            }
        }
        assert_eq!(m.at(-HALF, 0), WALL);
        assert_eq!(m.at(HALF - 1, 3), WALL);
        assert_eq!(m.at(HALF + 5, 0), WALL);
        let walls = m.terr.iter().filter(|&&t| t == WALL).count();
        let liq = m.terr.iter().filter(|&&t| t == LIQUID).count();
        assert!(walls > 1000 && liq > 1000, "paredes {walls}, agua {liq}");
    }

    #[test]
    fn no_se_atraviesan_paredes() {
        let m = Map::new(77, 0);
        // Desde el claro, andando en diagonal hacia una esquina: nunca dentro de una pared y sin salir del mapa.
        let (mut px, mut py) = (0.0, 0.0);
        for _ in 0..6000 {
            (px, py) = m.slide(px, py, -2.5, -1.5, 12.0);
            assert!(!m.blocked(px, py, 12.0), "dentro de una pared en {px}, {py}");
        }
        assert!(px > -(HALF - EDGE_W) as f32 * TS && py > -(HALF - EDGE_W) as f32 * TS);
    }

    #[test]
    fn igual_que_la_web_terreno_y_objetos() {
        // datos/prueba_mapa.json: world.js con la semilla 4242 (casillas −40..40, sus objetos y los interactivos de todo el mapa).
        let v: serde_json::Value = serde_json::from_str(include_str!("../datos/prueba_mapa.json")).unwrap();
        let m = Map::new(4242, 0);
        let mut bad = 0;
        for (j, row) in v["terr"].as_array().unwrap().iter().enumerate() {
            for (i, ch) in row.as_str().unwrap().chars().enumerate() {
                let t = ch as u8 - b'0';
                if m.at(i as i32 - 40, j as i32 - 40) != t {
                    bad += 1;
                }
            }
        }
        assert_eq!(bad, 0, "casillas distintas");
        let name = |t: PropT| match t {
            PropT::Tree => "tree",
            PropT::Rock => "rock",
            PropT::Chest => "chest",
            PropT::Grass => "grass",
            PropT::Altar => "altar",
            PropT::Spring => "spring",
            PropT::BigChest => "bigchest",
            PropT::Trap => "trap",
        };
        let mut mine: Vec<String> =
            m.props.iter().filter(|p| (-40..40).contains(&p.tx) && (-40..40).contains(&p.ty)).map(|p| format!("{} {} {} {}", name(p.t), p.tx, p.ty, p.kind)).collect();
        let mut web: Vec<String> = v["props"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| format!("{} {} {} {}", p[0].as_str().unwrap(), p[1], p[2], p[3].as_i64().unwrap_or(0)))
            .collect();
        mine.sort();
        web.sort();
        assert_eq!(mine, web);
        let mut sp: Vec<String> = m.props.iter().filter(|p| p.t.special() && p.t != PropT::Trap).map(|p| format!("{} {} {}", name(p.t), p.tx, p.ty)).collect();
        let mut wsp: Vec<String> = v["specials"].as_array().unwrap().iter().map(|p| format!("{} {} {}", p[0].as_str().unwrap(), p[1], p[2])).collect();
        sp.sort();
        wsp.sort();
        // (La web lista también los que caen en agua o pared: ésos no se ponen.)
        assert!(sp.iter().all(|x| wsp.contains(x)), "interactivos que la web no tiene");
        assert!(sp.len() + 10 > wsp.len(), "{} de {}", sp.len(), wsp.len());
    }

    #[test]
    fn autotiling() {
        let m = Map::new(5, 0);
        // En el centro del claro, suelo rodeado de suelo: el relleno de la sección de suelo (RULE[255]).
        let (c, r) = m.sheet_cell(0, 0);
        let full = RULE[255] as u32;
        assert_eq!((c, r), (12 + full % 6, full / 6));
    }
}

#[cfg(test)]
mod vista {
    use super::*;

    /// `VISTA_MAPA=ruta cargo test vista`: escribe las casillas de la hoja de un trozo del mapa
    /// (para componer una imagen y mirarla sin Windows).
    #[test]
    fn vista() {
        let Ok(out) = std::env::var("VISTA_MAPA") else { return };
        let s: i32 = std::env::var("VISTA_SEED").ok().and_then(|v| v.parse().ok()).unwrap_or(4242); let b: usize = std::env::var("VISTA_BIOMA").ok().and_then(|v| v.parse().ok()).unwrap_or(0); let m = Map::new(s, b);
        let mut txt = String::new();
        for ty in -12..12 {
            for tx in -20..20 {
                let (c, r) = m.sheet_cell(tx, ty);
                txt += &format!("{c},{r} ");
            }
            txt += "\n";
        }
        std::fs::write(out, txt).unwrap();
    }
}
