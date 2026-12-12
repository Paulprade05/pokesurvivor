//! Mejoras permanentes de cada Pokémon (data/upgrades.js): se compran con monedas fuera de la partida
//! (save.pupg[dex]) y se aplican al empezar (perks → G.Player).

/// (id, apartado, nombre, qué da cada nivel, máximo, precio base, crecimiento).
pub type Up = (&'static str, &'static str, &'static str, &'static str, u32, f32, f32);

pub const LIST: [Up; 19] = [
    ("hp", "stats", "Vitalidad", "+8 vida", 10, 60.0, 1.35),
    ("atk", "stats", "Fuerza", "+4% daño", 10, 80.0, 1.38),
    ("spd", "stats", "Zancada", "+3% velocidad", 8, 70.0, 1.4),
    ("cd", "stats", "Reflejos", "-3% recarga", 8, 90.0, 1.42),
    ("def", "stats", "Coraza", "+2% defensa", 8, 80.0, 1.4),
    ("regen", "stats", "Síntesis", "+0.2 vida/s", 5, 120.0, 1.5),
    ("crit", "stats", "Golpe Crítico", "+3% de críticos (x1,5 de daño)", 10, 90.0, 1.4),
    ("dur", "atk", "Persistencia", "+4% duración de los efectos", 8, 90.0, 1.42),
    ("pspd", "atk", "Propulsión", "+3% velocidad de proyectiles", 8, 70.0, 1.4),
    ("amt", "atk", "Réplica", "+1 proyectil en todos los ataques", 1, 2500.0, 1.0),
    ("magnet", "run", "Imán", "+12% recogida", 6, 50.0, 1.4),
    ("xp", "run", "Sabiduría", "+5% experiencia", 8, 100.0, 1.42),
    ("coins", "run", "Fortuna", "+8% Pokémonedas", 8, 120.0, 1.45),
    ("reroll", "run", "Cambio de cartas", "+1 cambio de cartas de nivel por run", 5, 150.0, 1.6),
    ("lcurse", "run", "Suerte y maldición", "+8% suerte y +1 nivel de maldición", 3, 250.0, 1.7),
    ("ban", "run", "Veto", "Bloquea 1 movimiento: no te sale en las cartas", 3, 300.0, 1.9),
    ("moves", "moves", "Repertorio", "Empiezas con 2 movimientos", 1, 1500.0, 1.0),
    ("start", "moves", "Movimiento inicial", "Eliges con qué ataque empiezas la partida", 1, 400.0, 1.0),
    ("start2", "moves", "Segundo movimiento inicial", "Eliges el segundo ataque con el que empiezas (necesita Repertorio)", 1, 400.0, 1.0),
];

/// Las que se compran una vez y luego se eligen gratis (abren la lista de ataques).
pub fn picks(id: &str) -> bool {
    matches!(id, "ban" | "start" | "start2")
}
/// La que hace falta antes (u.needs).
pub fn needs(id: &str) -> Option<&'static str> {
    (id == "start2").then_some("moves")
}

pub fn by(id: &str) -> Option<&'static Up> {
    LIST.iter().find(|u| u.0 == id)
}

/// Niveles de todas las mejoras de la web (también start2) para el recargo.
const TOTAL: u32 = 10 + 10 + 8 + 8 + 8 + 5 + 10 + 8 + 8 + 1 + 6 + 8 + 8 + 5 + 3 + 3 + 1 + 1 + 1;
const SURCHARGE: f32 = 0.75;

/// Niveles comprados en total (cada uno hasta su máximo) → × al precio (recargo, 21-11-2026).
pub fn mult(n: u32) -> f32 {
    1.0 + SURCHARGE / (TOTAL - 1) as f32 * n.min(TOTAL - 1) as f32
}

/// Precio del nivel lvl → lvl+1 con n niveles ya comprados (de todas).
pub fn cost(id: &str, lvl: u32, n: u32) -> u32 {
    let u = by(id).expect("mejora");
    ((u.5 * u.6.powi(lvl as i32) * mult(n) / 10.0).round() * 10.0) as u32
}

/// Lo que dan los niveles comprados (perks).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Perks {
    pub hp: f32,
    pub atk_mul: f32,
    pub spd_mul: f32,
    pub cd_mul: f32,
    pub dmg_reduce: f32,
    pub regen: f32,
    pub magnet_mul: f32,
    pub xp_mul: f32,
    pub coin_mul: f32,
    pub start_moves: u32,
    pub crit: f32,
    pub rerolls: u32,
    pub bans: u32,
    pub fortune: f32,
    pub curse: u32,
    pub pass_dur: f32,
    pub pass_spd: f32,
    pub pass_amt: f32,
}

impl Default for Perks {
    fn default() -> Self {
        perks(|_| 0)
    }
}

/// Niveles (lo que diga `lv`, nunca por encima del máximo) → perks.
pub fn perks(lv: impl Fn(&str) -> u32) -> Perks {
    let l = |id: &str| lv(id).min(by(id).map(|u| u.4).unwrap_or(0)) as f32;
    let r2 = |v: f32| (v * 100.0).round() / 100.0;
    Perks {
        hp: l("hp") * 8.0,
        atk_mul: 1.0 + l("atk") * 0.04,
        spd_mul: 1.0 + l("spd") * 0.03,
        cd_mul: 1.0 - l("cd") * 0.03,
        dmg_reduce: l("def") * 0.02,
        regen: l("regen") * 0.2,
        magnet_mul: 1.0 + l("magnet") * 0.12,
        xp_mul: 1.0 + l("xp") * 0.05,
        coin_mul: 1.0 + l("coins") * 0.08,
        start_moves: 1 + l("moves") as u32,
        crit: l("crit") * 0.03,
        rerolls: l("reroll") as u32,
        bans: lv("ban").min(3),
        fortune: r2(l("lcurse") * 0.08),
        curse: l("lcurse") as u32,
        pass_dur: r2(1.0 + l("dur") * 0.04),
        pass_spd: r2(1.0 + l("pspd") * 0.03),
        pass_amt: l("amt"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn precios_y_perks_como_la_web() {
        // upgrades.js: Math.round(base * grow^lvl * mult(n) / 10) * 10.
        assert_eq!(cost("hp", 0, 0), 60);
        assert_eq!(cost("hp", 3, 0), 150);
        assert_eq!(cost("amt", 0, 0), 2500);
        assert!(cost("hp", 0, 50) > 60);
        let p = perks(|id| if id == "atk" { 99 } else if id == "def" { 3 } else { 0 });
        assert_eq!(p.atk_mul, 1.4);
        assert!((p.dmg_reduce - 0.06).abs() < 1e-6);
        assert_eq!(Perks::default().start_moves, 1);
    }
}
