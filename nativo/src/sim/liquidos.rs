//! Charcos del mapa según el bioma (world.js LIQ / liquidEffect, player.js y enemy.js «terreno»):
//! el agua y el pantano frenan (los de tipo Agua nadan sin frenarse), la lava, el veneno y la descarga hacen daño
//! (a los de su tipo, no) y el hielo resbala. Los enemigos que no son de agua, voladores, fantasma ni jefes no
//! pisan el agua ni el pantano: para ellos es como una pared (Enemy.dry).

use super::*;

/// Efecto de un charco (world.js LIQ).
#[derive(Clone, Copy, Debug, Default)]
pub struct Liq {
    pub slow: f32,
    /// Daño en % de la vida máxima, mínimo y cada cuánto.
    pub dmg: f32,
    pub flat: f32,
    pub every: f32,
    pub slide: bool,
}

fn liq_of(kind: &str) -> (Liq, &'static [&'static str]) {
    match kind {
        "swamp" => (Liq { slow: 0.45, ..Default::default() }, &["water"]),
        "lava" => (Liq { dmg: 0.06, flat: 5.0, every: 0.5, ..Default::default() }, &["fire"]),
        "poison" => (Liq { dmg: 0.035, flat: 3.0, every: 0.5, ..Default::default() }, &["poison", "steel"]),
        "spark" => (Liq { dmg: 0.045, flat: 4.0, every: 0.7, ..Default::default() }, &["electric", "ground"]),
        "ice" => (Liq { slide: true, ..Default::default() }, &["ice"]),
        _ => (Liq { slow: 0.6, ..Default::default() }, &["water"]),
    }
}

impl World {
    /// El líquido del bioma (water, swamp, lava, poison, spark, ice).
    pub fn liq_kind(&self) -> &str {
        self.datos.biome_liq.get(self.map.biome).map(String::as_str).unwrap_or("water")
    }

    /// ¿Agua o pantano (frena y no hace daño)? (wetLiquid)
    pub(super) fn wet_liquid(&self) -> bool {
        matches!(self.liq_kind(), "water" | "swamp")
    }

    /// Lo que le hace el charco del bioma a uno de estos tipos (liquidEffect): nada a los de su tipo.
    pub(super) fn liquid_effect(&self, types: &[String]) -> Liq {
        let (l, immune) = liq_of(self.liq_kind());
        if types.iter().any(|t| immune.contains(&t.as_str())) {
            return Liq::default();
        }
        l
    }

    pub(super) fn in_liquid(&self, p: V2) -> bool {
        let (tx, ty) = crate::map::Map::tile_of(p.x, p.y);
        self.map.at(tx, ty) == crate::map::LIQUID
    }

    /// Tú en el charco: lo que frena (× a la velocidad) y si resbalas; el daño de la lava, aparte.
    pub(super) fn player_liquid(&mut self) -> (f32, bool) {
        // Globo Helio: flotas sobre el agua y la lava.
        let fx = self.ab.fx.clone();
        let (lev, steady, lava) = fx.as_ref().map_or((false, false, false), |f| (f.levitate, f.steady, f.lava_proof));
        if lev || !self.in_liquid(self.player.pos) || self.player.item("airballoon").is_some() {
            return (1.0, false);
        }
        let mut le = self.liquid_effect(&self.player.types);
        if lava {
            le.dmg = 0.0;
        }
        // Hierba Blanca (y las habilidades «steady»): no te frenan el agua ni el hielo.
        if steady || self.player.item("whiteherb").is_some() {
            le.slow = 0.0;
            le.slide = false;
        }
        if le.dmg > 0.0 {
            self.lava_t -= DT;
            if self.lava_t <= 0.0 {
                self.lava_t = le.every;
                self.player.iframe = 0.0;
                let d = le.flat.max(self.player.hp_max * le.dmg * 0.5);
                let typ = match self.liq_kind() {
                    "poison" => "poison",
                    "spark" => "electric",
                    _ => "fire",
                };
                self.hurt_player(d, typ, false);
            }
        }
        (if le.slow > 0.0 { le.slow } else { 1.0 }, le.slide)
    }

    /// Un enemigo en el charco: × a su velocidad; la lava le quita 6 + 4 % cada tic.
    pub(super) fn foe_liquid(&mut self, i: usize) -> f32 {
        let e = &self.enemies[i];
        if e.boss || World::flies(e) || !self.in_liquid(e.pos) {
            return 1.0;
        }
        let le = self.liquid_effect(&e.types);
        if le.dmg > 0.0 {
            let every = le.every;
            let e = &mut self.enemies[i];
            e.st.lava_t -= DT;
            if e.st.lava_t <= 0.0 {
                e.st.lava_t = every;
                let d = 6.0 + e.hp_max * 0.04;
                e.hp -= d;
                e.dmg_in += d;
                e.flash = 0.1;
            }
            return 1.0;
        }
        // Los de agua nadan (×1,5); los que no sufren la lava de este bioma, ×1,3.
        if le.slow == 0.0 && !le.slide && self.wet_liquid() && e.types.iter().any(|t| t == "water") {
            return 1.5;
        }
        if le.slow == 0.0 && !le.slide && !self.wet_liquid() && self.liq_kind() != "ice" {
            return 1.3;
        }
        if le.slow > 0.0 {
            return if le.slow < 0.5 { 0.45 } else { 0.55 };
        }
        1.0
    }

    /// ¿No pisa el agua? (Enemy.dry: ni de agua, ni voladores, ni fantasma, ni jefes)
    pub(super) fn foe_dry(&self, i: usize) -> bool {
        let e = &self.enemies[i];
        self.wet_liquid() && !e.boss && !World::flies(e) && !e.types.iter().any(|t| t == "water" || t == "flying" || t == "ghost")
    }
}

#[cfg(test)]
mod tests {
    use super::super::mech::prueba::*;
    use super::*;
    use crate::map::{LIQUID, TS};

    /// Una casilla de líquido con agua alrededor (centro en el mundo).
    fn charco(w: &World) -> V2 {
        for r in 6..60 {
            for ty in -r..=r {
                for tx in -r..=r {
                    if (-1..=1).all(|b| (-1..=1).all(|a| w.map.at(tx + a, ty + b) == LIQUID)) {
                        return V2::new(tx as f32 * TS + TS / 2.0, ty as f32 * TS + TS / 2.0);
                    }
                }
            }
        }
        panic!("sin charco");
    }

    #[test]
    fn lava_quema_y_agua_frena() {
        let mut w = mundo_con("tackle", false);
        let at = charco(&w);
        w.player.pos = at;
        w.map.biome = 2; // Volcán Ceniza: lava
        assert_eq!(w.liq_kind(), "lava");
        let h0 = w.player.hp;
        w.player.types = vec!["normal".into()];
        for _ in 0..40 {
            let _ = w.player_liquid();
        }
        assert!(w.player.hp < h0);
        w.map.biome = 0;
        w.player.hp = h0;
        let (k, slide) = w.player_liquid();
        assert!((k - 0.6).abs() < 1e-6 && !slide);
        w.player.types = vec!["water".into()];
        assert_eq!(w.player_liquid().0, 1.0);
    }

    #[test]
    fn los_secos_no_pisan_el_agua() {
        let mut w = mundo_con("tackle", false);
        let at = charco(&w);
        let e = pon(&mut w, V2::new(at.x, at.y - 3.0 * TS));
        w.enemies[e].types = vec!["fire".into()];
        assert!(w.foe_dry(e));
        let p0 = w.enemies[e].pos;
        let (x, y) = w.map.slide_ex(p0.x, p0.y, 0.0, 3.0 * TS, w.enemies[e].r * 0.8, true);
        assert!(!w.in_liquid(V2::new(x, y)));
        w.enemies[e].types = vec!["water".into()];
        assert!(!w.foe_dry(e));
    }
}
