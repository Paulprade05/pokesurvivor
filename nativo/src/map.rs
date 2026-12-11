//! Mapa de la partida (fase 2b): el mismo terreno que `js/world/world.js` con la misma semilla.
//! Se copia `terrainNoise` (hash, ruido de valor, fbm, borde natural y claro del inicio); los objetos
//! (árboles, cofres, altares…) y la limpieza de rincones llegan en otra fase.
//! El dibujo usa los tilesets DTEF de PMD de `assets/tiles-pmd/<bioma>/sheet.png` con el autotiling
//! de `js/world/tileset.js` (`RULE`).

pub const TS: f32 = 48.0;
/// El mapa es [-HALF, HALF) casillas en los dos ejes (250 × 250, como la web).
pub const HALF: i32 = 125;
const EDGE_W: i32 = 2;
const EDGE_V: f32 = 4.0;
const SHORE: f32 = 3.0;

pub const FLOOR: u8 = 0;
pub const WALL: u8 = 1;
pub const LIQUID: u8 = 2;

/// El mismo hash que world.js `H` (Math.imul y >>>).
fn h(x: i32, y: i32, s: i32) -> f32 {
    let mut h = x.wrapping_mul(374761393) ^ y.wrapping_mul(668265263) ^ s.wrapping_mul(2246822519u32 as i32);
    h = (h ^ ((h as u32) >> 13) as i32).wrapping_mul(1274126177);
    h ^= ((h as u32) >> 16) as i32;
    (h as u32) as f32 / 4294967296.0
}

fn vnoise(x: f32, y: f32, s: i32) -> f32 {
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

fn fbm(x: f32, y: f32, s: i32) -> f32 {
    vnoise(x, y, s) * 0.65 + vnoise(x * 2.13 + 17.0, y * 2.13 - 9.0, s + 1) * 0.35
}

/// Terreno de una casilla con la semilla (world.js `terrainNoise`).
pub fn terrain_noise(tx: i32, ty: i32, seed: i32) -> u8 {
    let e = (tx + HALF).min(HALF - 1 - tx).min(ty + HALF).min(HALF - 1 - ty);
    if e < EDGE_W + EDGE_V as i32 + SHORE as i32 {
        if e < EDGE_W {
            return WALL;
        }
        let wall = EDGE_W as f32 + EDGE_V * fbm(tx as f32 / 7.0, ty as f32 / 7.0, seed + 404);
        if (e as f32) < wall {
            return WALL;
        }
        let shore = SHORE * ((fbm(tx as f32 / 9.0, ty as f32 / 9.0, seed + 505) - 0.5) * 4.0).clamp(0.0, 1.0);
        if (e as f32) < wall + shore {
            return LIQUID;
        }
    }
    let d = ((tx * tx + ty * ty) as f32).sqrt();
    if d < 6.0 {
        return FLOOR;
    }
    let ramp = ((d - 6.0) / 5.33).clamp(0.0, 1.0);
    if fbm(tx as f32 / 8.67, ty as f32 / 8.67, seed + 101) < 0.04 + 0.23 * ramp {
        return LIQUID;
    }
    if fbm(tx as f32 / 5.33, ty as f32 / 5.33, seed + 202) > 1.0 - 0.27 * ramp {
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

pub struct Map {
    /// Índice en `G.TILESETS` (el bioma).
    pub biome: usize,
    terr: Vec<u8>,
}

impl Map {
    pub fn new(seed: i32, biome: usize) -> Self {
        let n = (2 * HALF) as usize;
        let mut terr = vec![FLOOR; n * n];
        for ty in -HALF..HALF {
            for tx in -HALF..HALF {
                terr[((ty + HALF) as usize) * n + (tx + HALF) as usize] = terrain_noise(tx, ty, seed);
            }
        }
        Self { biome, terr }
    }

    /// Terreno de la casilla (fuera del mapa, pared).
    pub fn at(&self, tx: i32, ty: i32) -> u8 {
        if tx < -HALF || ty < -HALF || tx >= HALF || ty >= HALF {
            return WALL;
        }
        let n = (2 * HALF) as usize;
        self.terr[((ty + HALF) as usize) * n + (tx + HALF) as usize]
    }

    pub fn tile_of(x: f32, y: f32) -> (i32, i32) {
        ((x / TS).floor() as i32, (y / TS).floor() as i32)
    }

    pub fn solid_at(&self, x: f32, y: f32) -> bool {
        let (tx, ty) = Self::tile_of(x, y);
        self.at(tx, ty) == WALL
    }

    /// ¿Choca un círculo de radio `r` en (x, y) con alguna pared?
    pub fn blocked(&self, x: f32, y: f32, r: f32) -> bool {
        let (x0, y0) = Self::tile_of(x - r, y - r);
        let (x1, y1) = Self::tile_of(x + r, y + r);
        for ty in y0..=y1 {
            for tx in x0..=x1 {
                if self.at(tx, ty) != WALL {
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

    /// Mueve un círculo de (x, y) por (dx, dy) resbalando por las paredes (cada eje por separado).
    pub fn slide(&self, x: f32, y: f32, dx: f32, dy: f32, r: f32) -> (f32, f32) {
        // Si ya está dentro de una pared (salió ahí), que pueda salir.
        if self.blocked(x, y, r) {
            return (x + dx, y + dy);
        }
        let nx = if self.blocked(x + dx, y, r) { x } else { x + dx };
        let ny = if self.blocked(nx, y + dy, r) { y } else { y + dy };
        (nx, ny)
    }

    /// Casilla de la hoja (columna, fila) para dibujar la casilla (tx, ty).
    pub fn sheet_cell(&self, tx: i32, ty: i32) -> (u32, u32) {
        let t = self.at(tx, ty);
        let same = |dx: i32, dy: i32| self.at(tx + dx, ty + dy) == t;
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
        assert!((fbm(-3.4, 7.25, 1335) - 0.82432776).abs() < 1e-4, "{}", fbm(-3.4, 7.25, 1335));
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
