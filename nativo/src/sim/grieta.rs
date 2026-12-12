//! Grietas y arena del legendario (systems/rift.js de la web).
//!
//! Una grieta por marca de 5 minutos (5, 10, 15, 20 y 25), en un momento al azar de ±22,5 s alrededor; con un jefe
//! vivo, o con el jefe de su misma marca aún por salir, espera; si pasa 150 s de su marca sin poder abrirse, se pierde.
//! Dura 45 s. Si entras, vas a una arena redonda del tipo del legendario (columnas, charcos y clima de su tipo) contra
//! 1 legendario (2 desde el minuto 10, 3 desde el 20). Mientras, los enemigos del mapa esperan guardados. Ganas: cada
//! uno suelta monedas y un objeto, y te llevas un vínculo (fusión de ataques, huecos.rs); pierdes (caes o se acaba el
//! tiempo): vuelves con algo de vida y la partida sigue.
//!
//! Sin el viaje por el túnel ni la presentación con cámara (sólo dibujo en la web): se llega y salen a los 1,2 s.

use super::*;

const RIFT_EVERY: f32 = 300.0;
const RIFT_JIT: f32 = 22.5;
const RIFT_LATE: f32 = 150.0;
const TTL: f32 = 45.0;
/// La Sentencia (minuto 30): 2 min antes ya no se abren.
const JUDGE_AT: f32 = 1800.0;
/// En baldosas de 32 (las casillas de antes): radio de la arena y dónde salen.
const U: f32 = 32.0;
const ARENA_R: f32 = 11.0;
const ARENA_TIME: f32 = 120.0;
const HP_EACH: [f32; 4] = [1.0, 0.65, 0.95, 0.8];
const TIME_FOR: [f32; 4] = [ARENA_TIME, ARENA_TIME, 170.0, 215.0];
const ARENA_TTK: [f32; 4] = [0.0, 32.0, 55.0, 72.0];
const SPOTS_IN: [[(f32, f32); 3]; 4] = [
    [(0.0, 0.0); 3],
    [(5.6, 0.6), (0.0, 0.0), (0.0, 0.0)],
    [(-5.6, 0.6), (5.6, 0.6), (0.0, 0.0)],
    [(-5.8, 0.6), (5.8, 0.6), (3.4, 4.0)],
];
const PLAYERS_IN: f32 = 1.0;
const EXIT_GRACE: f32 = 2.5;
const EXIT_R: f32 = 140.0;
/// Golpe de un legendario (LEG_HIT) y lo que tarda en salir al llegar.
const LEG_HIT: f32 = 39.0;
const INTRO: f32 = 1.2;
/// Segundos de pelea de un legendario según la marca (enemies.js LEG_TTK).
const LEG_TTK: [(f32, f32); 3] = [(240.0, 20.0), (600.0, 28.0), (1200.0, 34.0)];

/// La grieta abierta en el mapa.
#[derive(Clone, Debug)]
pub struct Rift {
    pub pos: V2,
    pub ttl: f32,
    pub t: f32,
    pub mark: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ArenaPhase {
    Intro,
    Fight,
    Won,
    Lost,
}

/// La arena (y lo que se guardó del mapa para volver).
pub struct Arena {
    /// Tipo de la arena (uno de los del primer legendario).
    #[allow(dead_code)]
    pub typ: String,
    pub dexes: Vec<u32>,
    pub time: f32,
    pub t: f32,
    pub phase: ArenaPhase,
    pub end_t: f32,
    pub boss_ids: Vec<u32>,
    pub center: V2,
    pub r: f32,
    mark: f32,
    back: V2,
    map: Map,
    enemies: Vec<Enemy>,
    gems: Vec<Gem>,
    weather: Option<Weather>,
}

impl Arena {
    pub fn time_left(&self) -> f32 {
        (self.time - self.t).max(0.0)
    }
}

/// El calendario de una partida: [(marca, cuándo)].
pub(super) fn plan(rng: &mut Rng) -> Vec<(f32, f32)> {
    let end = JUDGE_AT - 120.0;
    let mut out = vec![];
    let mut m = RIFT_EVERY;
    while m + RIFT_JIT < end {
        let at = ((m + (rng.next_f32() * 2.0 - 1.0) * RIFT_JIT) * 10.0).round() / 10.0;
        out.push((m, at));
        m += RIFT_EVERY;
    }
    out
}

fn tab(t: &[(f32, f32)], x: f32) -> f32 {
    if x <= t[0].0 {
        return t[0].1;
    }
    for w in t.windows(2) {
        let ((t0, v0), (t1, v1)) = (w[0], w[1]);
        if x <= t1 {
            return v0 + (v1 - v0) * (x - t0) / (t1 - t0);
        }
    }
    t[t.len() - 1].1
}

fn wx_kind(k: &str) -> Option<&'static str> {
    match k {
        "sun" => Some("sun"),
        "rain" => Some("rain"),
        "sand" => Some("sand"),
        "snow" => Some("snow"),
        "fog" => Some("fog"),
        _ => None,
    }
}

impl World {
    pub fn in_arena(&self) -> bool {
        self.arena.is_some()
    }

    /// ¿Puede abrirse ya la siguiente grieta? (due)
    fn rift_due(&mut self) -> bool {
        while self.rift_plan.get(self.rift_i).is_some_and(|s| self.time > s.0 + RIFT_LATE) {
            self.rift_i += 1;
        }
        let Some(&(mark, at)) = self.rift_plan.get(self.rift_i) else { return false };
        if self.time < at || self.boss_alive() {
            return false;
        }
        // Primero el jefe de su misma marca (los jefes van cada 150 s, ±22,5).
        let due = self.datos.bosses[self.boss_idx.min(self.datos.bosses.len())..].iter().any(|b| ((b.at / 150.0).round() * 150.0 - mark).abs() < 1.0);
        !due
    }

    /// Cada paso: la grieta del mapa (se abre, caduca o entras) y la arena.
    pub(super) fn tick_rift(&mut self) {
        if self.arena.is_some() {
            self.tick_arena();
            return;
        }
        if let Some(r) = self.rift.as_mut() {
            r.t += DT;
            r.ttl -= DT;
            if r.ttl <= 0.0 {
                self.rift = None;
                return;
            }
            let at = V2::new(r.pos.x, r.pos.y - 10.0);
            if self.player.hp > 0.0 && self.player.pos.sub(at).len() < 30.0 {
                self.enter_rift();
            }
        } else if self.time < JUDGE_AT - 120.0 && !self.spawn_off {
            if self.rift_retry > 0.0 {
                self.rift_retry -= DT;
            } else if self.rift_due() {
                let mark = self.rift_plan[self.rift_i].0;
                if self.open_rift(mark) {
                    self.rift_i += 1;
                } else {
                    self.rift_retry = 5.0;
                }
            }
        }
    }

    /// Abre la grieta a 380-560 del jugador, en un sitio libre.
    pub fn open_rift(&mut self, mark: f32) -> bool {
        let pp = self.player.pos;
        for _ in 0..24 {
            let a = self.rng.next_f32() * TAU;
            let d = self.rand(380.0, 560.0);
            let p = V2::new(pp.x + a.cos() * d, pp.y + a.sin() * d * 0.85);
            if self.map.blocked(p.x, p.y, 22.0) || self.map.at(Map::tile_of(p.x, p.y).0, Map::tile_of(p.x, p.y).1) == crate::map::LIQUID {
                continue;
            }
            self.rift = Some(Rift { pos: p, ttl: TTL, t: 0.0, mark });
            self.banner = Some((Banner::Rift, 3.5));
            return true;
        }
        false
    }

    /// Legendario al azar (los no vencidos aún no se guardan: todos igual).
    fn pick_legend(&mut self, pool: &[u32]) -> u32 {
        pool[self.rng.below(pool.len())]
    }

    /// ¿Sus golpes (su primer tipo) te hacen más daño?
    fn beats_us(&self, dex: u32) -> bool {
        let Some(p) = self.datos.poke(dex) else { return false };
        let t = p.types.first().cloned().unwrap_or_default();
        self.datos.type_mult(&t, &self.player.types) > 1.05
    }

    /// Entras: eliges legendarios y vas a la arena (start + port).
    pub fn enter_rift(&mut self) {
        self.enter_rift_with(None, 0);
    }

    pub(super) fn enter_rift_with(&mut self, force_dex: Option<u32>, force_n: usize) {
        if self.arena.is_some() {
            return;
        }
        let all: Vec<u32> = self.datos.dex.iter().filter(|p| p.leg).map(|p| p.dex).collect();
        if all.is_empty() {
            return;
        }
        let first = force_dex.filter(|d| all.contains(d)).unwrap_or_else(|| self.pick_legend(&all));
        let types = self.datos.poke(first).map(|p| p.types.clone()).unwrap_or_default();
        let typ = types[self.rng.below(types.len().max(1)).min(types.len().saturating_sub(1))].clone();
        let tm = self.rift.as_ref().map(|r| r.mark).filter(|m| *m > 0.0).unwrap_or(self.time);
        let n = if force_n > 0 { force_n.clamp(1, 3) } else if tm >= 1200.0 { 3 } else if tm >= 600.0 { 2 } else { 1 };
        let mut mons = vec![first];
        while mons.len() < n {
            let rest: Vec<u32> = all.iter().copied().filter(|d| !mons.contains(d)).collect();
            if rest.is_empty() {
                break;
            }
            let same: Vec<u32> = rest.iter().copied().filter(|d| self.datos.poke(*d).is_some_and(|p| p.types.contains(&typ))).collect();
            let strong = mons.iter().any(|&d| self.beats_us(d));
            let fair = |v: &Vec<u32>, w: &World| v.iter().copied().filter(|&d| !w.beats_us(d)).collect::<Vec<u32>>();
            let opts = [if strong { fair(&same, self) } else { same.clone() }, if strong { fair(&rest, self) } else { vec![] }, same, rest];
            let pool = opts.into_iter().find(|v| !v.is_empty()).unwrap();
            let d = self.pick_legend(&pool);
            mons.push(d);
        }
        // La arena: su bioma y su tema.
        let ai = self.datos.arenas.iter().position(|a| a.typ == typ).unwrap_or(0);
        let th = self.datos.arenas.get(ai).cloned().unwrap_or(crate::datos::ArenaTh { typ: "normal".into(), pools: 0.0, pillars: 0.0, weather: String::new(), clear: 0.0 });
        let r_tiles = (ARENA_R * U / crate::map::TS) as f64;
        let at = (5000 + self.rng.below(3000) as i32, 5000 + self.rng.below(3000) as i32);
        let amap = Map::arena(self.seed as i32, self.datos.arena_first + ai, at, r_tiles, &th);
        let back = self.player.pos;
        let old_map = std::mem::replace(&mut self.map, amap);
        let enemies = std::mem::take(&mut self.enemies);
        let gems = std::mem::take(&mut self.gems);
        let weather = self.weather.take();
        self.clear_battle();
        let center = V2::new(crate::map::TS / 2.0, crate::map::TS / 2.0);
        let time = TIME_FOR[mons.len()];
        if let Some(k) = wx_kind(&th.weather) {
            self.wx_start(k, time + 15.0);
        }
        self.player.pos = V2::new(center.x, center.y + U * PLAYERS_IN);
        self.rift = None;
        self.arena = Some(Arena {
            typ,
            dexes: mons,
            time,
            t: 0.0,
            phase: ArenaPhase::Intro,
            end_t: INTRO,
            boss_ids: vec![],
            center,
            r: r_tiles as f32 * crate::map::TS,
            mark: tm,
            back,
            map: old_map,
            enemies,
            gems,
            weather,
        });
        self.banner = Some((Banner::RiftIn, 2.4));
    }

    /// Fuera los disparos, campos y avisos (al entrar y al volver).
    fn clear_battle(&mut self) {
        self.shots.clear();
        self.foe_shots.clear();
        self.fields.clear();
        self.sfields.clear();
        self.hazards.clear();
        self.walls3.clear();
    }

    /// Salen los legendarios (spawnLegends).
    fn spawn_legends(&mut self) {
        let Some(a) = self.arena.as_ref() else { return };
        let (dexes, center, now) = (a.dexes.clone(), a.center, a.mark);
        let t = self.datos.curve_at(now).eff;
        let soft = 0.55 + 0.45 * ((now - 180.0) / 420.0).clamp(0.0, 1.0);
        let hit_soft = 0.85 + 0.15 * ((now - 180.0) / 420.0).clamp(0.0, 1.0);
        let k = dexes.len();
        let ttk = ARENA_TTK[k.min(3)];
        let mut ids = vec![];
        let mut names = vec![];
        for (i, &dex) in dexes.iter().enumerate() {
            let Some(mon) = self.datos.poke(dex).cloned() else { continue };
            // Vida: bossHp('leg') con tu daño y tu nivel.
            let floor = (4000.0 + t * 22.0) * soft;
            let lv = self.dir.lv_hp();
            let dps = self.long_dps();
            let hp = if dps > 0.0 {
                let want = dps * 0.65 * tab(&LEG_TTK, now);
                floor.max((floor * 6.0).min(floor * (want / floor).powf(0.75)))
            } else {
                floor
            } * lv
                * HP_EACH[k.min(3)];
            let ranged = mon.types.iter().any(|x| ["psychic", "electric", "ghost", "fairy", "fire", "water", "ice", "dragon"].contains(&x.as_str()));
            let dmg = (LEG_HIT * hit_soft).round();
            let f = crate::datos::Foe {
                dex,
                name: mon.name.clone(),
                behavior: if ranged { "ranged".into() } else { "charger".into() },
                hp: 1.0,
                spd: (48.0 + (mon.spd - 78.0) * 0.6).clamp(48.0, 105.0).round(),
                dmg,
                xp: (500.0 + t * 1.2).round(),
                shot_dmg: dmg,
                shot_cd: 0.9,
                range: 300.0,
                fan_n: 0,
                zones: 0,
                minion: 0,
            };
            let (sx, sy) = SPOTS_IN[k.min(3)][i.min(2)];
            let pos = self.leg_spot(V2::new(center.x + sx * U, center.y + sy * U), 26.0);
            let mut e = self.make_enemy(&f, pos, 1.0, 1.0, 1.0, f.xp);
            e.boss = true;
            e.legend = true;
            e.r = 22.0;
            e.hp_max = hp.round().max(1.0);
            e.hp = e.hp_max;
            e.def_k = 1.0;
            e.xp = f.xp;
            e.ranged = true;
            e.range = 300.0;
            e.shot_dmg = dmg * self.dir.dmg();
            e.shot_cd = 0.9;
            e.bs = Some(BossState {
                phases: vec![0.66, 0.33],
                ttk,
                cap_rate: e.hp_max / (0.6 * ttk),
                cap_max: e.hp_max * 0.1,
                cap_pool: e.hp_max * 0.1,
                wear_k: 1.0,
                ..Default::default()
            });
            ids.push(e.id);
            names.push(mon.name.clone());
            self.enemies.push(e);
        }
        if let Some(a) = self.arena.as_mut() {
            a.boss_ids = ids;
            a.phase = ArenaPhase::Fight;
        }
        self.banner = Some((Banner::Legends(names), 3.4));
    }

    /// Lo más cerca de `p` donde quepa.
    fn leg_spot(&self, p: V2, r: f32) -> V2 {
        for d in (0..=96).step_by(16) {
            let m = if d == 0 { 1 } else { 10 };
            for j in 0..m {
                let a = j as f32 / m as f32 * TAU;
                let q = V2::new(p.x + a.cos() * d as f32, p.y + a.sin() * d as f32 * 0.8);
                if !self.map.blocked(q.x, q.y, r) && !self.enemies.iter().any(|e| e.pos.sub(q).len() < e.r + r + 8.0) {
                    return q;
                }
            }
        }
        p
    }

    fn tick_arena(&mut self) {
        let Some(a) = self.arena.as_mut() else { return };
        match a.phase {
            ArenaPhase::Intro => {
                a.end_t -= DT;
                if a.end_t <= 0.0 {
                    self.spawn_legends();
                }
            }
            ArenaPhase::Fight => {
                a.t += DT;
                let (c, max) = (a.center, a.r - 1.4 * U);
                // Nadie sale del círculo.
                for e in &mut self.enemies {
                    let d = e.pos.sub(c);
                    let l = d.len();
                    if l > max {
                        e.pos = c.add_scaled(d.norm(), max);
                    }
                }
                let left = a.boss_ids.iter().any(|id| self.enemies.iter().any(|e| e.id == *id && e.hp > 0.0));
                if !left {
                    a.phase = ArenaPhase::Won;
                    a.end_t = 5.0;
                    self.log.rifts.push(a.typ.clone());
                    self.player.bonds += 1;
                    for g in &mut self.gems {
                        g.pulled = true;
                    }
                    self.banner = Some((Banner::RiftWon, 3.4));
                } else if self.player.hp <= 0.0 || a.t > a.time {
                    a.phase = ArenaPhase::Lost;
                    a.end_t = 1.2;
                    self.banner = Some((Banner::RiftLost, 2.6));
                }
            }
            ArenaPhase::Won | ArenaPhase::Lost => {
                a.end_t -= DT;
                if a.end_t <= 0.0 {
                    self.finish_arena();
                }
            }
        }
    }

    /// Vuelta al mapa (finish).
    fn finish_arena(&mut self) {
        let Some(a) = self.arena.take() else { return };
        // Lo que quedaba en la arena por coger, ya en el bolsillo.
        for g in std::mem::take(&mut self.gems) {
            if g.kind == objetos::Pick::Xp {
                self.player.xp += g.xp * self.player.xp_mul();
            } else {
                self.pick_up(g.kind);
            }
        }
        self.map = a.map;
        self.enemies = a.enemies;
        self.gems = a.gems;
        self.weather = a.weather;
        self.clear_battle();
        self.player.pos = a.back;
        // Aparta a los que esperaban encima del punto de vuelta.
        let back = a.back;
        for e in &mut self.enemies {
            if e.boss {
                continue;
            }
            let d = e.pos.sub(back);
            let l = d.len();
            if l < EXIT_R {
                let dir = if l > 1.0 { d.norm() } else { V2::new(1.0, 0.0) };
                e.pos = back.add_scaled(dir, EXIT_R + 4.0);
            }
        }
        if self.player.hp <= 0.0 {
            self.player.hp = (self.player.hp_max * 0.3).max(1.0);
        }
        self.player.iframe = self.player.iframe.max(EXIT_GRACE);
        while self.player.xp >= self.player.xp_next {
            self.player.xp -= self.player.xp_next;
            self.player.level += 1;
            self.player.xp_next = xp_for(self.player.level);
            self.pending_levels += 1;
        }
        if self.player.bonds > 0 {
            self.offer_bond();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::datos;

    fn mundo() -> World {
        World::new(15, Rc::new(datos::real()), 4)
    }

    #[test]
    fn calendario_cada_cinco_minutos() {
        let mut r = Rng::new(3);
        let p = plan(&mut r);
        assert_eq!(p.iter().map(|x| x.0).collect::<Vec<_>>(), vec![300.0, 600.0, 900.0, 1200.0, 1500.0]);
        assert!(p.iter().all(|(m, at)| (at - m).abs() <= RIFT_JIT));
    }

    #[test]
    fn arena_ganar_y_volver() {
        let mut w = mundo();
        w.spawn_off = true;
        w.time = 650.0;
        let back = w.player.pos;
        let foe = crate::sim::tests_foe(back.x + 300.0, 100.0, 0.0);
        w.enemies.push(foe);
        assert!(w.open_rift(600.0));
        w.enter_rift();
        assert!(w.in_arena());
        assert!(w.enemies.is_empty(), "los del mapa esperan guardados");
        let a = w.arena.as_ref().unwrap();
        assert_eq!(a.dexes.len(), 2);
        // Dentro, el centro es suelo y el borde, pared.
        assert!(!w.map.blocked(a.center.x, a.center.y + U, 12.0));
        assert!(w.map.solid_at(a.center.x + a.r + 60.0, a.center.y));
        for _ in 0..80 {
            w.step(Input::default());
        }
        assert_eq!(w.enemies.iter().filter(|e| e.legend).count(), 2);
        assert!(w.enemies.iter().all(|e| e.boss && e.hp_max > 1000.0));
        for e in &mut w.enemies {
            e.hp = 0.0;
        }
        for _ in 0..(6 * 60) {
            w.step(Input::default());
            if w.offer.is_some() {
                w.offer = None;
            }
        }
        assert!(!w.in_arena());
        assert_eq!(w.player.pos.x, back.x);
        assert_eq!(w.enemies.len(), 1, "vuelven los del mapa");
        assert!(w.player.bonds >= 1 || w.player.slots.len() < w.player.moves.len());
        assert!(w.run_coins > 0);
    }

    #[test]
    fn caer_en_la_arena_no_acaba_la_partida() {
        let mut w = mundo();
        w.spawn_off = true;
        w.time = 320.0;
        w.enter_rift_with(Some(150), 1);
        for _ in 0..80 {
            w.step(Input::default());
        }
        w.player.hp = 0.0;
        for _ in 0..120 {
            w.step(Input::default());
        }
        assert!(!w.over);
        assert!(!w.in_arena());
        assert!(w.player.hp > 0.0);
    }
}
