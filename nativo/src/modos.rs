//! Modos de partida (modes.js): normal, Sin fin y Desafío del día.
//!
//! Sin fin: no hay Sentencia, la curva sigue pasado el 30 (CURVE_END), jefes cada vez más fuertes
//! y ningún tope de pasivas (noCap; Réplica hasta +6). Desafío del día: la misma partida para todos
//! ese día (fecha UTC): de la fecha sale una semilla y de ella el Pokémon (uno de los iniciales),
//! un giro (TWISTS) y el mapa; siempre en dificultad normal. Premio: +PRIZE monedas la primera
//! vez del día que aguantas PRIZE_AT segundos. Sus récords van en save.modes.

use crate::sim::encuentros::Mulberry;

pub const PRIZE: u32 = 300;
pub const PRIZE_AT: u32 = 600;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Normal,
    Endless,
    Daily,
}

impl Mode {
    pub const ALL: [Mode; 3] = [Mode::Normal, Mode::Endless, Mode::Daily];
    /// Nombre en la ventana Jugar (español, inglés).
    pub fn name(self) -> (&'static str, &'static str) {
        match self {
            Mode::Normal => ("Normal", "Normal"),
            Mode::Endless => ("Sin fin", "Endless"),
            Mode::Daily => ("Desafío del día", "Daily challenge"),
        }
    }
    pub fn desc(self) -> (&'static str, &'static str) {
        match self {
            Mode::Normal => ("A las 30:00 llega la Sentencia de Arceus.", "At 30:00 Arceus's Judgment arrives."),
            Mode::Endless => ("Sin Sentencia ni topes: aguanta todo lo que puedas.", "No Judgment and no caps: survive as long as you can."),
            Mode::Daily => ("La misma partida para todos hoy. Premio: 300 monedas si aguantas 10:00.", "The same run for everyone today. Prize: 300 coins if you last 10:00."),
        }
    }
}

/// Giro del desafío (TWISTS): sólo sobre tu Pokémon.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Twist {
    pub id: &'static str,
    pub name: (&'static str, &'static str),
    pub desc: (&'static str, &'static str),
    /// × daño, × vida, × velocidad, × experiencia, × monedas.
    pub atk: f32,
    pub hp: f32,
    pub spd: f32,
    pub xp: f32,
    pub coin: f32,
}

pub const TWISTS: [Twist; 5] = [
    Twist { id: "glass", name: ("Cañón de cristal", "Glass cannon"), desc: ("+30 % de daño y −30 % de PS", "+30% damage and −30% HP"), atk: 1.3, hp: 0.7, spd: 1.0, xp: 1.0, coin: 1.0 },
    Twist { id: "tough", name: ("Coraza", "Armor"), desc: ("+40 % de PS y −15 % de daño", "+40% HP and −15% damage"), atk: 0.85, hp: 1.4, spd: 1.0, xp: 1.0, coin: 1.0 },
    Twist { id: "swift", name: ("Viento en cola", "Tailwind"), desc: ("+20 % de velocidad", "+20% speed"), atk: 1.0, hp: 1.0, spd: 1.2, xp: 1.0, coin: 1.0 },
    Twist { id: "wise", name: ("Estudioso", "Studious"), desc: ("+30 % de experiencia", "+30% experience"), atk: 1.0, hp: 1.0, spd: 1.0, xp: 1.3, coin: 1.0 },
    Twist { id: "greed", name: ("Fortuna", "Fortune"), desc: ("+50 % de monedas", "+50% coins"), atk: 1.0, hp: 1.0, spd: 1.0, xp: 1.0, coin: 1.5 },
];

/// El desafío de una fecha.
#[derive(Clone, Debug, PartialEq)]
pub struct Day {
    pub date: String,
    pub seed: u32,
    pub dex: u32,
    pub twist: Twist,
    /// Semilla del mapa y de la partida.
    pub world: u32,
}

/// hashStr de modes.js (FNV-1a sobre unidades UTF-16).
pub fn hash_str(s: &str) -> u32 {
    let mut h: u32 = 2166136261;
    for c in s.encode_utf16() {
        h ^= c as u32;
        h = h.wrapping_mul(16777619);
    }
    h
}

/// La fecha UTC de hoy (AAAA-MM-DD), como `new Date().toISOString().slice(0, 10)`.
pub fn today() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    date_of((secs / 86400) as i64)
}

/// Días desde 1970-01-01 → fecha civil (algoritmo de Howard Hinnant).
pub fn date_of(days: i64) -> String {
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02}")
}

/// El desafío de esa fecha con los iniciales que hay (los mismos números que la web).
pub fn daily(date: &str, starters: &[u32]) -> Day {
    let seed = hash_str(&format!("pokesurvivor-daily:{date}"));
    let mut r = Mulberry(seed);
    let dex = if starters.is_empty() { 1 } else { starters[(r.next() * starters.len() as f64) as usize] };
    let twist = TWISTS[(r.next() * TWISTS.len() as f64) as usize];
    let world = (r.next() * 1e6) as u32;
    Day { date: date.to_string(), seed, dex, twist, world }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fechas_y_semilla() {
        assert_eq!(date_of(0), "1970-01-01");
        assert_eq!(date_of(20_434), "2025-12-12");
        assert_eq!(date_of(11_016), "2000-02-29");
        // FNV-1a de la web: hashStr('a') = 0xe40c292c.
        assert_eq!(hash_str("a"), 0xe40c_292c);
        let a = daily("2026-12-12", &[1, 4, 7, 25]);
        assert_eq!(a, daily("2026-12-12", &[1, 4, 7, 25]));
        assert!([1, 4, 7, 25].contains(&a.dex));
        assert!(a.world < 1_000_000);
        assert_eq!(today().len(), 10);
        // Los mismos números que modes.js con los iniciales de juego.json.
        let d = crate::datos::real();
        let w = daily("2026-12-12", &d.starters);
        assert_eq!((w.dex, w.twist.id, w.world), (7, "tough", 554_204));
    }
}
