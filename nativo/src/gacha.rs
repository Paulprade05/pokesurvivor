//! Gacha (systems/gacha.js): un banner por generación con tickets. Sólo salen formas finales con sprite;
//! las rarezas 1★-3★ de cada banner se reparten por estadísticas base (balanceLow). Garantías: la ×10 trae
//! un 4★ o más y a las 70 tiradas sin 5★ el siguiente lo es. Shiny 1/100 (si tiene sprite shiny); los
//! repetidos dan monedas (los shiny, el triple). Versión con mega (rareza 6): 0,5 % por tirada entre las de la región (0,1 % cada una como mínimo),
//! sólo si tienes el Pokémon normal, nunca repetida y segura a las 1500 tiradas; deja comprar su megapiedra.

use serde_json::json;
use std::collections::HashMap;

use crate::datos::Datos;
use crate::guardado::{now_ms, Save};
use crate::sim::Rng;

/// (generación, nombre).
pub const BANNERS: [(u32, &str); 9] = [(1, "Kanto"), (2, "Johto"), (3, "Hoenn"), (4, "Sinnoh"), (5, "Teselia"), (6, "Kalos"), (7, "Alola"), (8, "Galar"), (9, "Paldea")];
const TOP: [(u32, f32); 2] = [(5, 1.5), (4, 6.5)];
const LOW: f32 = 92.0;
const LOW_PCT: [f32; 4] = [0.0, 40.0, 30.0, 22.0];
pub const PITY_5: u32 = 70;
pub const SHINY_RATE: f32 = 1.0 / 100.0;
pub const MEGA_RATE: f32 = 5.0 / 1000.0;
pub const MEGA_MIN: f32 = 1.0 / 1000.0;
pub const PITY_M: u64 = 1500;
pub const R_MEGA: u32 = 6;
pub const REFUND: [u32; 6] = [0, 25, 30, 35, 120, 300];
pub const RARITY_NAME: [(&str, &str); 7] = [("", ""), ("Común", "Common"), ("Poco común", "Uncommon"), ("Rara", "Rare"), ("Épica", "Epic"), ("Legendaria", "Legendary"), ("Mega", "Mega")];
pub const RARITY_COLOR: [(f32, f32, f32); 7] = [(1.0, 1.0, 1.0), (0.62, 0.69, 0.79), (0.37, 0.88, 0.54), (0.31, 0.71, 1.0), (0.77, 0.48, 1.0), (1.0, 0.8, 0.24), (1.0, 0.54, 0.85)];

/// Lo que sale en una tirada.
#[derive(Clone, Debug, PartialEq)]
pub struct Got {
    pub dex: u32,
    pub rarity: u32,
    pub shiny: bool,
    pub new: bool,
    pub refund: u32,
    /// Id de la mega si es una versión con mega (0 si no).
    pub mega: u32,
}

/// Los banners ya repartidos: gn → rareza → Pokémon.
pub struct Gacha {
    pools: HashMap<u32, [Vec<u32>; 6]>,
    rar: HashMap<u32, u32>,
}

impl Gacha {
    pub fn new(d: &Datos) -> Gacha {
        let mut pools = HashMap::new();
        let mut rar = HashMap::new();
        for &(gn, _) in &BANNERS {
            let inb: Vec<_> = d.dex.iter().filter(|p| p.region == gn && d.sprites.contains_key(&p.dex) && d.finals.contains(&p.dex)).collect();
            // balanceLow: las 1★-3★ por estadísticas base, 30 % Común, 30 % Poco común y el resto Rara.
            let mut low: Vec<_> = inb.iter().filter(|p| p.rarity <= 3).collect();
            low.sort_by(|a, b| a.bst.partial_cmp(&b.bst).unwrap_or(std::cmp::Ordering::Equal).then(a.dex.cmp(&b.dex)));
            let n1 = (low.len() as f32 * 0.3).round() as usize;
            let n2 = (low.len() as f32 * 0.6).round() as usize;
            let mut by: [Vec<u32>; 6] = Default::default();
            for (i, p) in low.iter().enumerate() {
                let r = if i < n1 { 1 } else if i < n2 { 2 } else { 3 };
                rar.insert(p.dex, r as u32);
                by[r].push(p.dex);
            }
            for p in inb.iter().filter(|p| p.rarity >= 4) {
                let r = p.rarity.min(5) as usize;
                rar.insert(p.dex, r as u32);
                by[r].push(p.dex);
            }
            for l in &mut by {
                l.sort();
            }
            pools.insert(gn, by);
        }
        Gacha { pools, rar }
    }

    pub fn pool(&self, gn: u32, r: u32) -> &[u32] {
        self.pools.get(&gn).map(|b| b[r as usize].as_slice()).unwrap_or(&[])
    }
    /// Rareza (la repartida) de un Pokémon del gacha.
    pub fn rarity(&self, dex: u32) -> Option<u32> {
        self.rar.get(&dex).copied()
    }

    /// % de cada rareza en un banner (ratesFor), de 1★ a 5★ (sólo las que tienen Pokémon).
    pub fn rates(&self, gn: u32) -> Vec<(u32, f32)> {
        let has = |r: u32| !self.pool(gn, r).is_empty();
        let low: f32 = (1..=3).filter(|&r| has(r)).map(|r| LOW_PCT[r as usize]).sum();
        let mut out = [0.0f32; 6];
        let mut top = 0.0;
        for (r, w) in TOP {
            if has(r) {
                out[r as usize] = w;
                top += w;
            }
        }
        let low_pct = if low > 0.0 { LOW } else { 0.0 };
        let k = 100.0 / if top + low_pct > 0.0 { top + low_pct } else { 1.0 };
        for r in 1..=3 {
            out[r] = if low > 0.0 && has(r as u32) { low_pct * LOW_PCT[r] / low } else { 0.0 };
        }
        (1..=5).map(|r| (r as u32, (out[r] * k * 10.0).round() / 10.0)).filter(|x| x.1 > 0.0).collect()
    }

    fn pick_top(&self, rng: &mut Rng, gn: u32, r: u32) -> Option<(u32, u32)> {
        let l = self.pool(gn, r);
        (!l.is_empty()).then(|| (r, l[rng.below(l.len())]))
    }

    /// Un Pokémon del banner (rollMon). min 4: Épica o mejor; 5: Legendaria.
    pub fn roll_mon(&self, rng: &mut Rng, gn: u32, min: u32) -> Option<(u32, u32)> {
        if min >= 5 {
            return self.pick_top(rng, gn, 5).or_else(|| self.pick_top(rng, gn, 4)).or_else(|| self.roll_mon(rng, gn, 1));
        }
        let mut x = rng.next_f32() * if min >= 4 { 8.0 } else { 100.0 };
        for (r, w) in TOP {
            x -= w;
            if x <= 0.0 {
                if let Some(t) = self.pick_top(rng, gn, r).or_else(|| self.pick_top(rng, gn, if r == 5 { 4 } else { 5 })) {
                    return Some(t);
                }
            }
        }
        if min >= 4 {
            return self.pick_top(rng, gn, 4).or_else(|| self.pick_top(rng, gn, 5)).or_else(|| self.roll_mon(rng, gn, 1));
        }
        let low: Vec<u32> = (1..=3).filter(|&r| !self.pool(gn, r).is_empty()).collect();
        if low.is_empty() {
            return self.pick_top(rng, gn, 4).or_else(|| self.pick_top(rng, gn, 5));
        }
        let mut y = rng.next_f32() * low.iter().map(|&r| LOW_PCT[r as usize]).sum::<f32>();
        for &r in &low {
            y -= LOW_PCT[r as usize];
            if y <= 0.0 {
                return self.pick_top(rng, gn, r);
            }
        }
        self.pick_top(rng, gn, *low.last().unwrap())
    }

    /// ¿Te llega? ×1: 1 ticket; ×10: 10 tickets o 1 ticket ×10 (`t10`).
    pub fn cost(save: &Save, n: u32, t10: bool) -> Option<(u32, u32)> {
        let (a, b) = save.tickets();
        if n == 10 && t10 {
            return (b >= 1).then_some((0, 1));
        }
        (a >= n).then_some((n, 0))
    }

    /// Las versiones con mega que pueden salir ahora en el banner: tienes el Pokémon normal y aún no la tienes.
    pub fn mega_pool(save: &Save, d: &Datos, gn: u32) -> Vec<u32> {
        d.megas
            .iter()
            .filter(|m| d.poke(m.dex).is_some_and(|p| p.region == gn) && !save.0["owned"][m.dex.to_string()].is_null() && !crate::tienda::mega_open(save, m.id))
            .map(|m| m.id)
            .collect()
    }
    /// Probabilidad por tirada con `left` posibles.
    pub fn mega_rate(left: usize) -> f32 {
        if left == 0 { 0.0 } else { MEGA_RATE.max(left as f32 * MEGA_MIN) }
    }
    fn roll_mega(save: &mut Save, d: &Datos, rng: &mut Rng, gn: u32) -> u32 {
        let list = Self::mega_pool(save, d, gn);
        if list.is_empty() {
            return 0;
        }
        let g = gn.to_string();
        let n = save.0["pityM"][&g].as_u64().unwrap_or(0) + 1;
        save.0["pityM"][&g] = json!(n);
        if n < PITY_M && rng.next_f32() >= Self::mega_rate(list.len()) {
            return 0;
        }
        let id = list[rng.below(list.len())];
        save.0["pityM"][&g] = json!(0);
        save.0["mop"][id.to_string()] = json!(now_ms());
        id
    }

    /// `n` tiradas en el banner `gn` (pull): cobra, cuenta el pity y apunta lo nuevo. None si no te llega.
    pub fn pull(&self, save: &mut Save, d: &Datos, rng: &mut Rng, n: u32, gn: u32, t10: bool) -> Option<Vec<Got>> {
        let (c1, c10) = Self::cost(save, n, t10)?;
        save.add_tickets(-(c1 as i64), -(c10 as i64));
        let s = &mut save.0;
        for k in ["pity", "shiny", "owned", "pityM", "mop"] {
            if !s[k].is_object() {
                s[k] = json!({});
            }
        }
        let g = gn.to_string();
        let mut out: Vec<Got> = vec![];
        for i in 0..n {
            let pity = save.0["pity"][&g].as_u64().unwrap_or(0) + 1;
            save.0["pity"][&g] = json!(pity);
            let mg = Self::roll_mega(save, d, rng, gn);
            if mg > 0 {
                out.push(Got { dex: d.mega(mg).map_or(0, |m| m.dex), rarity: R_MEGA, shiny: false, new: true, refund: 0, mega: mg });
                continue;
            }
            let s = &mut save.0;
            let min = if pity >= PITY_5 as u64 {
                5
            } else if n == 10 && i == n - 1 && !out.iter().any(|r| r.rarity >= 4) {
                4
            } else {
                1
            };
            let Some((rarity, mut dex)) = self.roll_mon(rng, gn, min) else { continue };
            if rarity == 5 {
                s["pity"][&g] = json!(0);
            }
            let mut shiny = d.shiny.contains(&dex) && rng.next_f32() < SHINY_RATE;
            // Los shiny no se repiten: otro de la misma rareza al que le falte; si no queda ninguno, normal.
            if shiny && s["shiny"][dex.to_string()].is_object() {
                let miss: Vec<u32> = self.pool(gn, rarity).iter().copied().filter(|p| d.shiny.contains(p) && !s["shiny"][p.to_string()].is_object()).collect();
                if miss.is_empty() {
                    shiny = false;
                } else {
                    dex = miss[rng.below(miss.len())];
                }
            }
            let k = dex.to_string();
            let new;
            let mut refund = 0;
            let rec = json!({ "at": now_ms(), "from": "gacha" });
            if shiny {
                new = !s["shiny"][&k].is_object();
                if new {
                    s["shiny"][&k] = rec.clone();
                } else {
                    refund = REFUND[rarity as usize] * 3;
                }
                if !s["owned"][&k].is_object() {
                    s["owned"][&k] = rec;
                }
            } else {
                new = !s["owned"][&k].is_object();
                if new {
                    s["owned"][&k] = rec;
                } else {
                    refund = REFUND[rarity as usize];
                }
            }
            s["coins"] = json!(s["coins"].as_u64().unwrap_or(0) + refund as u64);
            out.push(Got { dex, rarity, shiny, new, refund, mega: 0 });
        }
        let s = &mut save.0;
        if !s["stats"].is_object() {
            s["stats"] = json!({});
        }
        s["stats"]["pulls"] = json!(s["stats"]["pulls"].as_u64().unwrap_or(0) + n as u64);
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::datos;

    #[test]
    fn banners_tasas_y_garantias() {
        let d = datos::real();
        let g = Gacha::new(&d);
        for &(gn, name) in &BANNERS {
            let all: usize = (1..=5).map(|r| g.pool(gn, r).len()).sum();
            assert!(all > 10, "{name}: {all}");
            let sum: f32 = g.rates(gn).iter().map(|x| x.1).sum();
            assert!((sum - 100.0).abs() < 0.5, "{name}: {sum}");
        }
        // Sólo finales: Charizard sí, Charmander no.
        assert_eq!(g.rarity(4), None);
        assert!(g.rarity(6).is_some());
        let mut s = Save::new("");
        let mut rng = Rng::new(9);
        assert!(g.pull(&mut s, &d, &mut rng, 1, 1, false).is_none(), "sin tickets");
        s.add_tickets(200, 1);
        // ×10: al menos un 4★.
        for _ in 0..10 {
            let r = g.pull(&mut s, &d, &mut rng, 10, 1, false).unwrap();
            assert_eq!(r.len(), 10);
            assert!(r.iter().any(|x| x.rarity >= 4));
        }
        assert_eq!(s.tickets(), (100, 1));
        // Pity: a las 70 sin 5★, sale.
        s.0["pity"]["2"] = json!(PITY_5 - 1);
        let r = g.pull(&mut s, &d, &mut rng, 1, 2, false).unwrap();
        assert_eq!(r[0].rarity, 5);
        assert_eq!(s.0["pity"]["2"], json!(0));
        // Ticket ×10.
        assert!(g.pull(&mut s, &d, &mut rng, 10, 3, true).is_some());
        assert_eq!(s.tickets(), (99, 0));
        // Repetidos dan monedas.
        let c0 = s.coins();
        let mut refunds = 0;
        for _ in 0..9 {
            refunds += g.pull(&mut s, &d, &mut rng, 10, 1, false).unwrap().iter().map(|x| x.refund).sum::<u32>();
        }
        assert!(refunds > 0);
        assert_eq!(s.coins(), c0 + refunds);
    }

    #[test]
    fn reloj_de_tickets() {
        use crate::guardado::tickets_for_run;
        assert_eq!(tickets_for_run(0.0, 0, false), 0);
        assert_eq!(tickets_for_run(99.0, 0, false), 0);
        assert_eq!(tickets_for_run(100.0, 0, false), 1);
        assert_eq!(tickets_for_run(100.0, 5, false), 3, "tope floor(1,6·min)+1");
        assert_eq!(tickets_for_run(1800.0, 13, true), 30);
        assert_eq!(tickets_for_run(5000.0, 0, false), 18);
    }
}
