//! Climas (weather.js): desde el minuto 2, cada 60 s un 18 % de que llegue uno que dura 55-75 s.
//! sol: Fuego ×1,5, Agua ×0,5 · lluvia: Agua ×1,5, Eléctrico ×1,2, Fuego ×0,5 · arena: Roca, Tierra y
//! Acero ×1,3, los demás pierden un poco de vida · nieve: Hielo ×1,5, los demás pierden vida y van un 10 %
//! más lentos · niebla: Fantasma, Hada y Psíquico ×1,3. Cada bioma tiene sus climas más probables.

use super::*;

const FROM: f32 = 120.0;
const CHECK: f32 = 60.0;
const CHANCE: f32 = 0.18;

/// El clima que hace: cuál, cuánto lleva y cuánto dura.
#[derive(Clone, Debug, Default)]
pub struct Weather {
    pub kind: &'static str,
    pub t: f32,
    pub dur: f32,
}

fn mult_of(kind: &str, typ: &str) -> f32 {
    match (kind, typ) {
        ("sun", "fire") | ("rain", "water") | ("snow", "ice") => 1.5,
        ("sun", "water") | ("rain", "fire") => 0.5,
        ("rain", "electric") => 1.2,
        ("sand", "rock" | "ground" | "steel") | ("fog", "ghost" | "fairy" | "psychic") => 1.3,
        _ => 1.0,
    }
}

fn safe_of(kind: &str) -> Option<&'static [&'static str]> {
    match kind {
        "sand" => Some(&["rock", "ground", "steel"]),
        "snow" => Some(&["ice"]),
        _ => None,
    }
}

/// Probabilidad de cada clima según el bioma (bosque, cueva, volcán; luego, se repite).
const BIOME_W: [[(&str, f32); 5]; 3] = [
    [("rain", 3.0), ("fog", 2.0), ("sun", 1.5), ("snow", 0.5), ("sand", 0.5)],
    [("fog", 3.0), ("snow", 2.5), ("rain", 1.0), ("sand", 1.0), ("sun", 0.0)],
    [("sun", 3.0), ("sand", 3.0), ("fog", 1.0), ("rain", 0.0), ("snow", 0.0)],
];

impl World {
    /// Intensidad 0..1 (entra y sale en 3 s).
    pub fn wx_level(&self) -> f32 {
        self.weather.as_ref().map_or(0.0, |w| (w.t / 3.0).min((w.dur - w.t) / 3.0).clamp(0.0, 1.0))
    }

    /// El clima que hace (wx()), si se nota.
    pub fn wx(&self) -> Option<&'static str> {
        self.weather.as_ref().filter(|_| self.wx_level() > 0.0).map(|w| w.kind)
    }

    /// × al daño de un ataque de este tipo con el clima (para ti y para ellos).
    pub(super) fn wx_mult(&self, typ: &str) -> f32 {
        match &self.weather {
            Some(w) => 1.0 + (mult_of(w.kind, typ) - 1.0) * self.wx_level(),
            None => 1.0,
        }
    }

    /// × a la velocidad (nieve: los que no son de Hielo, un 10 % menos).
    pub(super) fn wx_speed(&self, types: &[String]) -> f32 {
        match &self.weather {
            Some(w) if w.kind == "snow" && !types.iter().any(|t| t == "ice") => 1.0 - 0.1 * self.wx_level(),
            _ => 1.0,
        }
    }

    fn wx_hurts(&self, types: &[String]) -> bool {
        self.weather.as_ref().and_then(|w| safe_of(w.kind)).is_some_and(|safe| !types.iter().any(|t| safe.contains(&t.as_str())))
    }

    /// Pone un clima ya.
    pub fn wx_start(&mut self, kind: &'static str, dur: f32) {
        self.weather = Some(Weather { kind, t: 0.0, dur });
        self.banner = Some((Banner::Weather(kind.to_string()), 3.4));
    }

    pub(super) fn tick_weather(&mut self) {
        if let Some(w) = self.weather.as_mut() {
            w.t += DT;
            if w.t >= w.dur {
                self.weather = None;
            }
        } else if self.time > FROM {
            self.wx_check -= DT;
            if self.wx_check <= 0.0 {
                self.wx_check = CHECK;
                if self.rng.next_f32() < CHANCE {
                    let w = &BIOME_W[self.map.biome % 3];
                    let sum: f32 = w.iter().map(|x| x.1).sum();
                    let mut r = self.rng.next_f32() * sum;
                    let mut kind = "rain";
                    for &(k, p) in w {
                        r -= p;
                        if p > 0.0 && r <= 0.0 {
                            kind = k;
                            break;
                        }
                    }
                    let dur = self.rand(55.0, 75.0).round();
                    self.wx_start(kind, dur);
                }
            }
        }
        // Arena y nieve: te van quitando un poco de vida (nunca te dejan KO); a ellos, un 2 % + 1.
        self.wx_chip -= DT;
        if self.wx_chip <= 0.0 {
            self.wx_chip = 2.0;
            if self.wx_level() > 0.5 {
                if self.player.hp > 0.0 && self.wx_hurts(&self.player.types) {
                    let d = (self.player.hp_max * 0.012).max(1.0);
                    if self.player.hp > d + 1.0 {
                        self.player.hp -= d;
                    }
                }
                for i in 0..self.enemies.len() {
                    if self.enemies[i].boss || self.enemies[i].hp <= 0.0 || !self.wx_hurts(&self.enemies[i].types) {
                        continue;
                    }
                    let e = &mut self.enemies[i];
                    let d = e.hp_max * 0.02 + 1.0;
                    e.hp -= d;
                    e.dmg_in += d;
                    e.flash = 0.05;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::mech::prueba::*;
    use super::*;

    #[test]
    fn el_clima_cambia_el_dano_y_llega_solo() {
        let mut w = mundo_con("tackle", false);
        w.wx_start("rain", 60.0);
        for _ in 0..240 {
            w.tick_weather();
        }
        assert_eq!(w.wx(), Some("rain"));
        assert!((w.wx_mult("water") - 1.5).abs() < 1e-5);
        assert!((w.wx_mult("fire") - 0.5).abs() < 1e-5);
        w.weather = None;
        w.time = 200.0;
        let mut came = false;
        for _ in 0..(60 * 60 * 20) {
            w.tick_weather();
            came |= w.weather.is_some();
        }
        assert!(came, "en 20 minutos no ha llegado ningún clima");
    }

    #[test]
    fn la_nieve_frena_y_pica() {
        let mut w = mundo_con("tackle", false);
        w.wx_start("snow", 60.0);
        for _ in 0..240 {
            w.tick_weather();
        }
        assert!(w.wx_speed(&["normal".to_string()]) < 1.0);
        assert_eq!(w.wx_speed(&["ice".to_string()]), 1.0);
        let h0 = w.player.hp;
        w.player.types = vec!["normal".into()];
        for _ in 0..150 {
            w.tick_weather();
        }
        assert!(w.player.hp < h0);
    }
}
