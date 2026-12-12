//! Eventos de la partida (events.js) como la web.
//!
//! - Cada 4-5 min (nunca con un jefe vivo ni en la grieta), una de dos durante 30 s: horda de un tipo (sólo salen
//!   Pokémon de ese tipo) u hora dorada (enemigos dorados: doble de experiencia y a veces una moneda).
//! - Pokémon perdido (3 sitios fijos de la semilla): quieto con su «!» hasta que lo tocas; te sigue y tienes 120 s para
//!   llevarlo a su marca (a 700-850). Los enemigos que lo tocan le hacen daño. Premio: te cura la mitad y monedas.
//! - Pokémon con monedas (3 sitios): dormido hasta que te acercas a 320; entonces huye 15 s. Meowth suelta 20 montones
//!   de monedas; Gholdengo (1 de cada 4), 56.

use super::*;

const EVERY: (f32, f32) = (240.0, 300.0);
const DUR: f32 = 30.0;
const LOST_TIME: f32 = 120.0;
const THIEF_LIFE: f32 = 15.0;
const THIEF_WAKE: f32 = 320.0;
const THIEF_GOLD: f32 = 0.25;
const NO_HORDE: [&str; 4] = ["bomber", "healer", "shielder", "summoner"];

#[derive(Clone, Debug)]
pub struct Ev {
    /// Hora dorada (si no, horda de `typ`).
    pub gold: bool,
    pub typ: String,
    pub defs: Vec<crate::datos::Foe>,
    pub t: f32,
}

/// El Pokémon perdido que te sigue.
#[derive(Clone, Debug)]
pub struct Lost {
    pub dex: u32,
    pub pos: V2,
    pub to: V2,
    pub hp: f32,
    pub t: f32,
    pub face: V2,
    pub moving: bool,
    pub flash: f32,
    hit_cd: f32,
}

#[derive(Clone, Debug, Default)]
pub struct EvState {
    next_t: f32,
    started: bool,
    pub cur: Option<Ev>,
    last_gold: Option<bool>,
    pub lost: Option<Lost>,
}

impl World {
    /// Qué Pokémon espera en un sitio (spotDex): sale de su número k.
    pub fn spot_dex(&self, t: super::EncT, k: f32) -> u32 {
        if t == super::EncT::Thief {
            return if k < THIEF_GOLD { 1000 } else { 52 };
        }
        let pool: Vec<u32> = self.datos.dex.iter().filter(|p| p.rarity <= 3 && !p.leg).map(|p| p.dex).collect();
        if pool.is_empty() {
            25
        } else {
            pool[((k * pool.len() as f32).floor() as usize) % pool.len()]
        }
    }

    pub fn ev_golden(&self) -> bool {
        self.ev.cur.as_ref().is_some_and(|c| c.gold)
    }

    /// Lo que sale durante una horda (bagAt).
    pub(super) fn ev_horde(&self) -> Option<Vec<crate::datos::Foe>> {
        self.ev.cur.as_ref().filter(|c| !c.gold && !c.defs.is_empty()).map(|c| c.defs.clone())
    }

    /// Tipos con al menos 3 Pokémon de los que salen ahora (hordeTypes).
    fn horde_pool(&self) -> Vec<crate::datos::Foe> {
        let eff = self.datos.curve_at(self.time).eff;
        self.datos.cast.iter().filter(|t| eff >= t.from).flat_map(|t| t.list.iter()).filter(|f| !NO_HORDE.contains(&f.behavior.as_str())).cloned().collect()
    }

    pub(super) fn tick_events(&mut self) {
        if !self.ev.started {
            self.ev.started = true;
            self.ev.next_t = self.rand(EVERY.0, EVERY.1);
        }
        if self.in_arena() {
            return;
        }
        if let Some(c) = self.ev.cur.as_mut() {
            c.t += DT;
            if c.t >= DUR {
                self.ev.cur = None;
            }
        }
        if self.ev.lost.is_some() {
            self.lost_tick();
        }
        self.spots_tick();
        if self.ev.cur.is_some() || self.spawn_off {
            return;
        }
        self.ev.next_t -= DT;
        if self.ev.next_t > 0.0 {
            return;
        }
        if self.boss_alive() {
            self.ev.next_t = 10.0;
            return;
        }
        self.ev.next_t = self.rand(EVERY.0, EVERY.1);
        let gold = match self.ev.last_gold {
            Some(g) => !g,
            None => self.rng.next_f32() < 0.5,
        };
        self.ev_start(gold);
    }

    fn ev_start(&mut self, gold: bool) {
        if !gold {
            let pool = self.horde_pool();
            let mut types: Vec<String> = vec![];
            for f in &pool {
                for t in self.datos.poke(f.dex).map(|p| p.types.clone()).unwrap_or_default() {
                    if !types.contains(&t) && pool.iter().filter(|g| self.datos.poke(g.dex).is_some_and(|p| p.types.contains(&t))).count() >= 3 {
                        types.push(t);
                    }
                }
            }
            if !types.is_empty() {
                let typ = types[self.rng.below(types.len())].clone();
                let mut of: Vec<crate::datos::Foe> = pool.into_iter().filter(|f| self.datos.poke(f.dex).is_some_and(|p| p.types.contains(&typ))).collect();
                of.dedup_by_key(|f| f.dex);
                let mut defs = vec![];
                while defs.len() < 4 && !of.is_empty() {
                    let i = self.rng.below(of.len());
                    defs.push(of.remove(i));
                }
                self.ev.last_gold = Some(false);
                let (es, en) = (type_label(&typ, false), type_label(&typ, true));
                self.ev.cur = Some(Ev { gold: false, typ, defs, t: 0.0 });
                self.spawn_acc += 6.0;
                self.say(format!("¡Horda de tipo {es}!"), format!("{en}-type horde!"));
                return;
            }
        }
        self.ev.last_gold = Some(true);
        self.ev.cur = Some(Ev { gold: true, typ: String::new(), defs: vec![], t: 0.0 });
        for e in &mut self.enemies {
            make_golden(e);
        }
        self.say("¡Hora dorada! Doble de experiencia".into(), "Golden hour! Double experience".into());
    }

    /// Los que esperan en su sitio: tocas al perdido, despiertas al de las monedas.
    fn spots_tick(&mut self) {
        let pp = self.player.pos;
        if self.player.hp <= 0.0 {
            return;
        }
        for i in 0..self.enc.list.len() {
            let e = &self.enc.list[i];
            if e.used || !matches!(e.t, super::EncT::Lost | super::EncT::Thief) {
                continue;
            }
            let d = e.pos.sub(pp).len();
            if e.t == super::EncT::Lost {
                if self.ev.lost.is_none() && d < PLAYER_R + 14.0 + 18.0 && self.take_lost(i) {
                    self.enc.list[i].used = true;
                }
            } else if d < THIEF_WAKE && !self.boss_alive() {
                self.enc.list[i].used = true;
                self.spawn_thief(i);
            }
        }
    }

    fn take_lost(&mut self, i: usize) -> bool {
        let (at, t, k) = (self.enc.list[i].pos, self.enc.list[i].t, self.enc.list[i].k);
        let mut to = None;
        for _ in 0..30 {
            let a = self.rng.next_f32() * TAU;
            let d = self.rand(700.0, 850.0);
            let p = V2::new(at.x + a.cos() * d, at.y + a.sin() * d * 0.85);
            let lim = crate::map::HALF as f32 * crate::map::TS - 300.0;
            if self.map.is_free(p.x, p.y, 30.0) && p.x.abs() < lim && p.y.abs() < lim {
                to = Some(p);
                break;
            }
        }
        let Some(to) = to else { return false };
        let dex = self.spot_dex(t, k);
        self.ev.lost = Some(Lost { dex, pos: at, to, hp: 100.0, t: 0.0, face: V2::new(0.0, 1.0), moving: false, flash: 0.0, hit_cd: 0.0 });
        let (n, ne) = self.poke_names(dex);
        self.say(format!("¡{n} te sigue! Llévalo a la marca verde"), format!("{ne} follows you! Take it to the green mark"));
        true
    }

    fn poke_names(&self, dex: u32) -> (String, String) {
        let n = self.datos.poke(dex).map(|p| p.name.clone()).unwrap_or_default();
        (self.datos.tr(&n, false).to_string(), self.datos.tr(&n, true).to_string())
    }

    fn lost_tick(&mut self) {
        let pp = self.player.pos;
        let spd = self.player.speed * self.player.spd_mul();
        let l = self.ev.lost.as_mut().unwrap();
        l.t += DT;
        l.flash = (l.flash - DT).max(0.0);
        let d = pp.sub(l.pos).len();
        let keep = PLAYER_R + 14.0 + 14.0;
        l.moving = d > keep;
        if l.moving {
            let sp = (d - keep).min(120f32.max(spd * 1.15) * DT);
            let n = pp.sub(l.pos).norm();
            let (x, y) = self.map.slide(l.pos.x, l.pos.y, n.x * sp, n.y * sp, 12.0);
            l.pos = V2::new(x, y);
            l.face = n;
        }
        if l.pos.sub(l.to).len() < 56.0 {
            self.lost_rescued();
            return;
        }
        l.hit_cd -= DT;
        if l.hit_cd <= 0.0 {
            let lp = l.pos;
            let hits: f32 = self.enemies.iter().filter(|e| e.hp > 0.0 && e.fa.behavior != "thief" && e.pos.sub(lp).len() < 14.0 + e.r).map(|e| 4.0 + e.dmg * 0.12).sum();
            if hits > 0.0 {
                let l = self.ev.lost.as_mut().unwrap();
                l.hit_cd = 0.5;
                l.hp -= hits.min(30.0);
                l.flash = 0.1;
                if l.hp <= 0.0 {
                    let dex = l.dex;
                    let (n, ne) = self.poke_names(dex);
                    self.ev.lost = None;
                    self.say(format!("¡{n} se ha asustado y ha huido…!"), format!("{ne} got scared and ran away…"));
                    return;
                }
            }
        }
        let l = self.ev.lost.as_ref().unwrap();
        if l.t > LOST_TIME {
            let (n, ne) = self.poke_names(l.dex);
            self.ev.lost = None;
            self.say(format!("{n} se ha cansado de esperar y se ha ido…"), format!("{ne} got tired of waiting and left…"));
        }
    }

    fn lost_rescued(&mut self) {
        let l = self.ev.lost.take().unwrap();
        for (n, dx, dy) in [(12, 40.0, 30.0), (5, 30.0, 22.0)] {
            for _ in 0..n {
                let p = V2::new(l.to.x + self.rand(-dx, dx), l.to.y + self.rand(-dy, dy));
                self.gems.push(Gem { pos: p, xp: 0.0, pulled: false, kind: Pick::Coin(5) });
            }
        }
        if self.player.hp > 0.0 {
            self.heal_player(self.player.hp_max * 0.5);
        }
        let (n, ne) = self.poke_names(l.dex);
        self.say(format!("¡Has llevado a {n} a casa! Te lo agradece"), format!("You brought {ne} home! It thanks you"));
    }

    fn spawn_thief(&mut self, i: usize) {
        let (at, k) = (self.enc.list[i].pos, self.enc.list[i].k);
        let dex = self.spot_dex(super::EncT::Thief, k);
        let gold = dex == 1000;
        let Some(base) = self.datos.cast.first().and_then(|t| t.list.first()).cloned() else { return };
        let name = self.datos.poke(dex).map(|p| p.name.clone()).unwrap_or_default();
        let f = crate::datos::Foe {
            dex,
            name,
            behavior: "thief".into(),
            hp: (60.0 * (1.0 + self.time / 95.0) * if gold { 1.5 } else { 1.0 }).round(),
            spd: 92.0,
            dmg: 0.0,
            xp: 10.0,
            shot_dmg: 0.0,
            shot_cd: 0.0,
            range: 0.0,
            ..base
        };
        let mut e = self.make_enemy(&f, at, 1.0, 1.0, 1.0, 10.0);
        e.fa.life = THIEF_LIFE;
        e.dmg = 0.0;
        self.fx(super::ataques::FxKind::Ring { r0: 4.0, r: 40.0 }, at, 0.5, "electric");
        self.enemies.push(e);
        let (n, ne) = self.poke_names(dex);
        self.say(format!("¡Un {n} cargado de monedas! ¡Atrápalo antes de que huya!"), format!("A {ne} loaded with coins! Catch it before it flees!"));
    }

    /// El de las monedas: huye de ti en zigzag; a los 15 s se escapa. true: ya está movido.
    pub(super) fn thief_ai(&mut self, i: usize) -> bool {
        if self.enemies[i].fa.behavior != "thief" {
            return false;
        }
        let pp = self.player.pos;
        let e = &mut self.enemies[i];
        e.fa.life -= DT;
        if e.fa.life <= 0.0 {
            e.hp = 0.0;
            e.xp = 0.0;
            e.fa.behavior = "gone".into();
            let dex = e.dex;
            let (n, ne) = self.poke_names(dex);
            self.say(format!("¡{n} se ha escapado!"), format!("{ne} got away!"));
            return true;
        }
        e.fa.pt += DT;
        let u = pp.sub(e.pos);
        let dist = u.len();
        let a = (-u.y).atan2(-u.x) + (e.fa.pt * 2.2).sin() * 0.7;
        let k = if dist < 300.0 { 1.0 } else { 0.35 };
        let spd = e.speed * (1.0 - e.st.slow) * k;
        let st = V2::from_angle(a).scale(spd * DT);
        let (x, y) = self.map.slide(e.pos.x, e.pos.y, st.x, st.y, e.r * 0.8);
        if V2::new(x, y).sub(e.pos).len() < spd * DT * 0.3 {
            e.fa.pt += 1.4;
        }
        e.pos = V2::new(x, y);
        e.face = V2::from_angle(a);
        true
    }

    /// Lo que suelta al caer uno dorado o el de las monedas.
    pub(super) fn ev_drops(&mut self, at: V2, golden: bool, thief: Option<bool>) {
        if golden && self.rng.next_f32() < 0.35 {
            self.gems.push(Gem { pos: V2::new(at.x + 6.0, at.y - 4.0), xp: 0.0, pulled: false, kind: Pick::Coin(3) });
        }
        if let Some(gold) = thief {
            for _ in 0..if gold { 56 } else { 20 } {
                let p = V2::new(at.x + self.rand(-36.0, 36.0), at.y + self.rand(-26.0, 26.0));
                self.gems.push(Gem { pos: p, xp: 0.0, pulled: false, kind: Pick::Coin(5) });
            }
        }
    }
}

/// Nombre de un tipo.
pub fn type_label(t: &str, en: bool) -> String {
    const T: [(&str, &str, &str); 18] = [
        ("normal", "Normal", "Normal"),
        ("fire", "Fuego", "Fire"),
        ("water", "Agua", "Water"),
        ("electric", "Eléctrico", "Electric"),
        ("grass", "Planta", "Grass"),
        ("ice", "Hielo", "Ice"),
        ("fighting", "Lucha", "Fighting"),
        ("poison", "Veneno", "Poison"),
        ("ground", "Tierra", "Ground"),
        ("flying", "Volador", "Flying"),
        ("psychic", "Psíquico", "Psychic"),
        ("bug", "Bicho", "Bug"),
        ("rock", "Roca", "Rock"),
        ("ghost", "Fantasma", "Ghost"),
        ("dragon", "Dragón", "Dragon"),
        ("dark", "Siniestro", "Dark"),
        ("steel", "Acero", "Steel"),
        ("fairy", "Hada", "Fairy"),
    ];
    T.iter().find(|x| x.0 == t).map(|x| if en { x.2 } else { x.1 }).unwrap_or(t).to_string()
}

/// Dorado: doble de experiencia (no jefes ni el de las monedas).
pub fn make_golden(e: &mut Enemy) {
    if e.fa.golden || e.boss || e.fa.behavior == "thief" {
        return;
    }
    e.fa.golden = true;
    e.xp *= 2.0;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn perdido_te_sigue_y_llega_a_casa() {
        let mut w = World::new(9, Rc::new(crate::datos::real()), 25);
        w.spawn_off = true;
        w.god = true;
        w.step(Input::default());
        let i = w.enc.list.iter().position(|e| e.t == super::super::EncT::Lost).unwrap();
        w.player.pos = w.enc.list[i].pos;
        w.step(Input::default());
        let to = w.ev.lost.as_ref().expect("no te sigue").to;
        // Te sigue cuando te alejas un poco.
        let p0 = w.ev.lost.as_ref().unwrap().pos;
        w.player.pos = p0.add_scaled(V2::new(0.0, 1.0), 60.0);
        for _ in 0..30 {
            w.step(Input::default());
        }
        assert!(w.ev.lost.as_ref().unwrap().pos.sub(p0).len() > 5.0, "no te sigue");
        // Ya en su marca (sin el camino: los dos de un salto).
        w.player.pos = to;
        w.ev.lost.as_mut().unwrap().pos = to.add_scaled(V2::new(1.0, 0.0), 30.0);
        w.step(Input::default());
        assert!(w.ev.lost.is_none());
        assert!(w.gems.iter().filter(|g| matches!(g.kind, Pick::Coin(_))).count() >= 17);
    }

    #[test]
    fn el_de_las_monedas_huye_y_suelta_monedas() {
        let mut w = World::new(9, Rc::new(crate::datos::real()), 25);
        w.spawn_off = true;
        w.god = true;
        w.step(Input::default());
        let i = w.enc.list.iter().position(|e| e.t == super::super::EncT::Thief).unwrap();
        w.player.pos = w.enc.list[i].pos.add_scaled(V2::new(1.0, 0.0), 200.0);
        w.step(Input::default());
        let k = w.enemies.iter().position(|e| e.fa.behavior == "thief").expect("no ha salido");
        let p0 = w.enemies[k].pos;
        for _ in 0..30 {
            w.step(Input::default());
        }
        let k = w.enemies.iter().position(|e| e.fa.behavior == "thief").unwrap();
        assert!(w.enemies[k].pos.sub(w.player.pos).len() > p0.sub(w.player.pos).len());
        w.enemies[k].hp = 0.0;
        let before = w.gems.len();
        w.step(Input::default());
        assert!(w.gems.len() >= before + 20);
    }

    #[test]
    fn hora_dorada_y_horda() {
        let mut w = World::new(9, Rc::new(crate::datos::real()), 25);
        w.time = 400.0;
        w.ev_start(false);
        let h = w.ev_horde();
        assert!(h.is_some_and(|d| !d.is_empty()));
        w.ev.cur = None;
        w.enemies.push(super::super::tests::foe(10.0, 10.0, 0.0));
        let xp = w.enemies[0].xp;
        w.ev_start(true);
        assert!(w.ev_golden());
        assert_eq!(w.enemies[0].xp, xp * 2.0);
    }
}
