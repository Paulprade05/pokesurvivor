//! La Sentencia de Arceus (judgment.js): al minuto 30 se acaba la partida normal. Animación (10 s; se puede saltar
//! si ya la has visto), viaje a las Ruinas del Juicio y pelea sin fin: Arceus es invencible y te persigue cada vez
//! más deprisa (tocarlo quita el 40 % de la vida, luego más), lanza pilares de luz, rayos en cruz y una onda; cada
//! 5 s acude un legendario con el doble de vida y daño que el anterior. Sólo dan experiencia.

use super::*;
use super::jefes::HzKind;

pub const AT: f32 = 30.0 * 60.0;
const U: f32 = 32.0;
const ARENA_R: f32 = 24.0;
const BOSS_EVERY: f32 = 5.0;
const TOUCH: f32 = 0.4;
const SPD_SOFT: f32 = 130.0;
const SPD_OVER: f32 = 0.25;
pub const ARCEUS: u32 = 493;
/// Línea de tiempo de la animación (s).
pub const T_TITLE: f32 = 1.3;
pub const T_FLASH: f32 = 4.7;
pub const T_PORT: f32 = 5.1;
pub const T_DESC: f32 = 5.7;
pub const T_LAND: f32 = 7.9;
pub const T_BACK: f32 = 9.1;
pub const T_END: f32 = 10.1;
const RANGED: [&str; 8] = ["psychic", "electric", "ghost", "fairy", "fire", "water", "ice", "dragon"];

/// Velocidad con tope suave en la Sentencia: lo que pase de 130 cuenta un 25 %.
pub fn cap_spd(s: f32) -> f32 {
    if s <= SPD_SOFT { s } else { SPD_SOFT + (s - SPD_SOFT) * SPD_OVER }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JPhase {
    Cine,
    Fight,
}

#[derive(Clone, Debug)]
pub struct JCast {
    pub t: f32,
    pub wind: f32,
    pub done: bool,
}

/// Arceus.
#[derive(Clone, Debug)]
pub struct Arceus {
    pub pos: V2,
    /// Altura mientras baja del cielo (900 → 0).
    pub lift: f32,
    pub r: f32,
    pub cd: f32,
    pub cast: Option<JCast>,
    pub last: &'static str,
    pub touch_cd: f32,
    pub spin: f32,
    pub face: V2,
    pub moving: bool,
}

#[derive(Clone, Debug)]
pub struct Judge {
    pub phase: JPhase,
    /// Reloj de la animación y de la pelea.
    pub ct: f32,
    pub arena_t: f32,
    pub boss_t: f32,
    pub boss_n: u32,
    pub base: f32,
    pub downs: u32,
    pub q: Vec<u32>,
    pub center: V2,
    pub a: Option<Arceus>,
    pub ported: bool,
    pub landed: bool,
    pub can_skip: bool,
    /// Destello blanco de la pantalla (0-1).
    pub flash: f32,
}

impl World {
    /// Para probar (`--sentencia`): a 3 s de las 30:00, sin jefes pendientes.
    pub fn skip_to_judgment(&mut self) {
        self.time = AT - 3.0;
        self.boss_idx = self.datos.bosses.len();
        self.rift_planned = true;
    }

    pub fn judging(&self) -> bool {
        self.judge.is_some()
    }

    pub fn judge_cine(&self) -> bool {
        self.judge.as_ref().is_some_and(|j| j.phase == JPhase::Cine)
    }

    /// Daño a un enemigo por segundo, media de los 6 mejores de los últimos 30 s (singleDps).
    fn single_dps(&self) -> f32 {
        let n = self.dps_long.len();
        let mut v: Vec<f32> = self.dps_long[n.saturating_sub(30)..].to_vec();
        v.sort_by(|a, b| b.total_cmp(a));
        v.truncate(6);
        if v.is_empty() { 0.0 } else { v.iter().sum::<f32>() / v.len() as f32 }
    }

    /// ¿Toca empezar? (a las 30:00, fuera de la grieta y sin carta abierta; en Sin fin, nunca.)
    pub(super) fn judge_check(&mut self) {
        if self.judge.is_none() && !self.endless && self.time >= AT && !self.in_arena() && self.offer.is_none() {
            self.judge_start();
        }
    }

    pub fn judge_start(&mut self) {
        let pool: Vec<u32> = self.datos.dex.iter().filter(|p| p.leg && p.dex != ARCEUS && self.datos.sprites.contains_key(&p.dex)).map(|p| p.dex).collect();
        let q: Vec<u32> = (0..40).map(|_| if pool.is_empty() { 150 } else { pool[self.rng.below(pool.len())] }).collect();
        self.judge = Some(Judge {
            phase: JPhase::Cine,
            ct: 0.0,
            arena_t: 0.0,
            boss_t: 0.0,
            boss_n: 0,
            base: 0.0,
            downs: 0,
            q,
            center: V2::default(),
            a: None,
            ported: false,
            landed: false,
            can_skip: self.judged_before,
            flash: 0.0,
        });
        self.offer = None;
        self.sounds.push(crate::audio::Sfx::new("quake"));
    }

    /// La animación (el resto del juego, parado). Intro / A la salta si ya la has visto.
    pub(super) fn judge_cine_tick(&mut self, input: Input) {
        let Some(j) = self.judge.as_mut() else { return };
        if j.flash > 0.0 {
            j.flash = (j.flash - DT * 1.4).max(0.0);
        }
        if input.confirm && j.can_skip && j.ct < T_BACK {
            if !j.ported {
                self.judge_port();
            }
            self.judge_land(true);
            let j = self.judge.as_mut().unwrap();
            j.ct = T_BACK;
            return;
        }
        let prev = j.ct;
        j.ct += DT;
        let ct = j.ct;
        let at = |x: f32| prev < x && ct >= x;
        let mut snd: Vec<&'static str> = vec![];
        if at(T_TITLE) || at(T_TITLE + 1.7) {
            snd.push("toll");
        }
        if at(T_FLASH) {
            j.flash = 0.9;
        }
        if at(T_DESC) {
            snd.push("descend");
        }
        let port = at(T_PORT) && !j.ported;
        self.sounds.extend(snd.into_iter().map(crate::audio::Sfx::new));
        if port {
            self.judge_port();
        }
        let j = self.judge.as_mut().unwrap();
        if let Some(a) = j.a.as_mut() {
            a.spin += DT;
            if !j.landed {
                let k = ((ct - T_DESC) / (T_LAND - T_DESC)).clamp(0.0, 1.0);
                a.lift = 900.0 * (1.0 - k).powf(2.2);
            }
        }
        if at(T_LAND) {
            self.judge_land(false);
        }
        if ct >= T_END {
            self.judge_fight();
        }
    }

    /// Viaje a la arena (tapado por el destello): fuera todo lo del mapa.
    fn judge_port(&mut self) {
        let ai = self.datos.arenas.iter().position(|a| a.typ == "judgment").unwrap_or(0);
        let th = self.datos.arenas.get(ai).cloned().unwrap_or(crate::datos::ArenaTh { typ: "judgment".into(), pools: 0.0, pillars: 0.03, weather: String::new(), clear: 4.5 });
        let r_tiles = (ARENA_R * U / crate::map::TS) as f64;
        let at = (-6000 - self.rng.below(2000) as i32, -6000 - self.rng.below(2000) as i32);
        self.map = Map::arena(self.seed as i32, self.datos.arena_first + ai, at, r_tiles, &th);
        self.enemies.clear();
        self.gems.clear();
        self.shots.clear();
        self.foe_shots.clear();
        self.fields.clear();
        self.sfields.clear();
        self.hazards.clear();
        self.walls3.clear();
        self.weather = None;
        self.rift = None;
        let center = V2::new(crate::map::TS / 2.0, crate::map::TS / 2.0);
        self.player.pos = V2::new(center.x, center.y + U * 3.0);
        let j = self.judge.as_mut().unwrap();
        j.ported = true;
        j.center = center;
        j.a = Some(Arceus { pos: V2::new(center.x, center.y - U * 5.0), lift: 900.0, r: 30.0, cd: 2.2, cast: None, last: "", touch_cd: 0.0, spin: 0.0, face: V2::new(0.0, 1.0), moving: false });
    }

    fn judge_land(&mut self, quiet: bool) {
        let Some(j) = self.judge.as_mut() else { return };
        if j.landed || j.a.is_none() {
            return;
        }
        j.landed = true;
        let a = j.a.as_mut().unwrap();
        a.lift = 0.0;
        if quiet {
            return;
        }
        j.flash = 0.7;
        let p = a.pos;
        self.sounds.push(crate::audio::Sfx::new("land"));
        for i in 0..4 {
            let r = 260.0 + i as f32 * 140.0;
            self.fx.push(Fx { kind: ataques::FxKind::Ring { r0: 10.0 + i as f32 * 20.0, r }, pos: p, t: 0.0, life: 0.5 + i as f32 * 0.25, typ: "pure".into() });
        }
    }

    /// Fin de la animación: la pelea. Vida del primer legendario: unos 3 s de tu daño a un enemigo (y un mínimo).
    fn judge_fight(&mut self) {
        let floor = (3200.0 + self.time * 9.0) * 0.35;
        let base = floor.max(self.single_dps() * 3.0);
        if !self.judge.as_ref().unwrap().ported {
            self.judge_port();
        }
        self.judge_land(true);
        self.log.judge = true;
        let j = self.judge.as_mut().unwrap();
        j.phase = JPhase::Fight;
        j.arena_t = 0.0;
        j.boss_t = 1.2;
        j.boss_n = 0;
        j.downs = 0;
        j.base = base;
        self.judged_now = true;
        self.say("¡Huye de Arceus! Es invencible".into(), "Run from Arceus! It's invincible".into());
    }

    /// Cada paso de la pelea (el resto del juego sigue).
    pub(super) fn judge_tick(&mut self) {
        let Some(j) = self.judge.as_mut() else { return };
        if j.phase != JPhase::Fight {
            return;
        }
        j.arena_t += DT;
        if j.flash > 0.0 {
            j.flash = (j.flash - DT * 1.4).max(0.0);
        }
        let arena_t = j.arena_t;
        let pp = self.player.pos;
        let pspd = self.player.speed * self.player.spd_mul();
        let a = j.a.as_mut().unwrap();
        a.touch_cd -= DT;
        a.spin += DT;
        // --- Arceus ---
        let mut cast_now: Option<&'static str> = None;
        if let Some(c) = a.cast.as_mut() {
            c.t += DT;
            if c.t >= c.wind && !c.done {
                c.done = true;
            }
            if c.t >= c.wind + 0.35 {
                a.cast = None;
                a.cd = (3.2 - arena_t * 0.025).max(1.4);
            }
            a.moving = false;
        } else if self.player.hp > 0.0 {
            // Más lento que tú al principio; a los ~35 s ya te alcanza; desde los 5 min, sin tope.
            let k = (0.74 + arena_t * 0.013).min(1.22) + (arena_t - 300.0).max(0.0) * 0.0015;
            let spd = (pspd * k).max(70.0);
            let d = pp.sub(a.pos);
            if d.len() > 1.0 {
                a.face = d.norm();
                a.pos = a.pos.add_scaled(a.face, spd * DT);
            }
            a.moving = true;
            a.cd -= DT;
            if a.cd <= 0.0 {
                let near = pp.sub(a.pos).len() < 210.0;
                let id = if near && self.rng.next_f32() < 0.6 { "nova" } else if a.last == "rain" { "cross" } else { "rain" };
                cast_now = Some(id);
            }
        }
        // Nadie sale de la arena.
        let (center, max) = (j.center, (ARENA_R - 1.4) * U);
        let clamp_in = |p: &mut V2| {
            let d = p.sub(center);
            if d.len() > max {
                *p = center.add_scaled(d.norm(), max);
            }
        };
        clamp_in(&mut a.pos);
        for e in &mut self.enemies {
            clamp_in(&mut e.pos);
        }
        if let Some(id) = cast_now {
            self.judge_cast(id);
        }
        // --- tocarlo ---
        let j = self.judge.as_mut().unwrap();
        let a = j.a.as_mut().unwrap();
        if a.touch_cd <= 0.0 && self.player.hp > 0.0 && a.pos.sub(pp).len() < a.r + PLAYER_R {
            a.touch_cd = 0.9;
            let pct = (TOUCH + (arena_t - 420.0).max(0.0) / 180.0 * (1.0 - TOUCH)).min(1.0);
            self.player.iframe = 0.0;
            let d = self.player.hp_max * pct;
            self.hurt_player_raw(d);
            self.fx.push(Fx { kind: ataques::FxKind::Ring { r0: 6.0, r: 70.0 }, pos: pp, t: 0.0, life: 0.4, typ: "pure".into() });
        }
        // --- legendarios ---
        let j = self.judge.as_mut().unwrap();
        j.boss_t -= DT;
        if j.boss_t <= 0.0 {
            j.boss_t = BOSS_EVERY;
            self.judge_boss();
        }
    }

    /// Ataques de Arceus: todos avisan en el suelo y quitan un % de la vida (sin tipos ni defensa).
    fn judge_cast(&mut self, id: &'static str) {
        let j = self.judge.as_mut().unwrap();
        let arena_t = j.arena_t;
        let a = j.a.as_mut().unwrap();
        a.last = id;
        let ap = a.pos;
        let pp = self.player.pos;
        let mut wind = 0.7;
        let mut hz = vec![];
        let h = |kind: HzKind, pos: V2, delay: f32, pct: f32| Hazard { kind, pos, delay, t: 0.0, hit: false, dmg: 1.0, pct, typ: "pure".into(), physical: false, grp: 0, owner: 0 };
        match id {
            "rain" => {
                // La Sentencia: pilares de luz sobre ti (más cuanto más dura).
                let n = 4 + ((arena_t / 10.0).floor() as usize).min(6);
                for i in 0..n {
                    let ang = self.rng.next_f32() * TAU;
                    let d = if i == 0 { 0.0 } else { self.rand(40.0, 150.0) };
                    let p = V2::new(pp.x + ang.cos() * d, pp.y + ang.sin() * d * 0.8);
                    hz.push(h(HzKind::Zone { r: 44.0 }, p, 1.25 + i as f32 * 0.09, 0.3));
                }
            }
            "cross" => {
                // Rayos en cruz que barren la arena.
                let a0 = pp.sub(ap).angle() + if self.rng.next_f32() < 0.5 { 0.0 } else { std::f32::consts::FRAC_PI_4 };
                let n = if arena_t > 30.0 { 8 } else { 4 };
                for i in 0..n {
                    hz.push(h(HzKind::Beam { angle: a0 + i as f32 * TAU / n as f32, len: 1700.0, w: 34.0 }, ap, 1.1, 0.35));
                }
                wind = 1.1;
            }
            _ => {
                // Onda alrededor de él (si estás demasiado cerca).
                hz.push(h(HzKind::Zone { r: 170.0 }, ap, 0.85, 0.4));
                wind = 0.85;
            }
        }
        let a = self.judge.as_mut().unwrap().a.as_mut().unwrap();
        a.cast = Some(JCast { t: 0.0, wind, done: false });
        let r = a.r;
        self.hazards.extend(hz);
        self.fx.push(Fx { kind: ataques::FxKind::Ring { r0: r, r: r * 3.0 }, pos: ap, t: 0.0, life: wind, typ: "pure".into() });
    }

    /// Un legendario más, en el borde de la arena, el doble de fuerte que el anterior.
    fn judge_boss(&mut self) {
        let j = self.judge.as_ref().unwrap();
        let (n, base, center) = (j.boss_n, j.base, j.center);
        let dex = j.q[n as usize % j.q.len()];
        let Some(mon) = self.datos.poke(dex).cloned() else { return };
        let t = self.time;
        let pp = self.player.pos;
        let mut pos = center;
        for _ in 0..16 {
            let a = self.rng.next_f32() * TAU;
            let d = (ARENA_R - self.rand(3.0, 6.0)) * U;
            pos = center.add_scaled(V2::from_angle(a), d);
            if pos.sub(pp).len() > 280.0 {
                break;
            }
        }
        let k = 2f32.powi(n as i32);
        let fast = self.player.speed * self.player.spd_mul();
        let ranged = mon.types.iter().any(|x| RANGED.contains(&x.as_str()));
        let f = crate::datos::Foe {
            dex,
            name: mon.name.clone(),
            behavior: if ranged { "ranged".into() } else { "charger".into() },
            hp: (base * k).round(),
            spd: ((48.0 + (mon.spd - 78.0) * 0.6).clamp(48.0, 105.0)).max(fast * 0.8).round(),
            dmg: ((36.0 + t / 20.0) * k).round(),
            xp: (500.0 + t * 1.2).round(),
            shot_dmg: ((18.0 + t / 40.0) * k).round(),
            shot_cd: 0.9,
            range: 300.0,
            fan_n: 0,
            zones: 0,
            minion: 0,
        };
        let mut e = self.make_enemy(&f, pos, 1.0, 1.0, 1.0, f.xp);
        // (new G.Enemy(def, x, y, {hp:1, spd:1, dmg:1}, true): sin director ni maldición en la vida.)
        e.hp_max = f.hp.max(1.0);
        e.hp = e.hp_max;
        e.dmg = f.dmg;
        e.shot_dmg = f.shot_dmg;
        e.boss = true;
        e.r = 22.0;
        e.def_k = 1.0;
        e.ranged = ranged;
        e.range = f.range;
        e.shot_cd = f.shot_cd;
        e.judge = true;
        self.enemies.push(e);
        self.judge.as_mut().unwrap().boss_n += 1;
        self.fx.push(Fx { kind: ataques::FxKind::Ring { r0: 8.0, r: 120.0 }, pos, t: 0.0, life: 0.6, typ: "pure".into() });
        let (es, en) = (mon.name.clone(), self.datos.tr(&mon.name, true).to_string());
        self.say(format!("¡{es} acude a la Sentencia!"), format!("{en} answers the Judgment!"));
        self.sounds.push(crate::audio::Sfx::new("rift"));
    }

    /// Ha caído un legendario de la Sentencia.
    pub(super) fn judge_down(&mut self) {
        if let Some(j) = self.judge.as_mut() {
            if j.phase == JPhase::Fight {
                j.downs += 1;
            }
        }
    }

    /// Para el resumen: (segundos ante Arceus, legendarios vencidos).
    pub fn judge_summary(&self) -> Option<(f32, u32)> {
        self.judge.as_ref().filter(|j| j.phase == JPhase::Fight).map(|j| (j.arena_t, j.downs))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_sentencia_llega_a_las_30_y_acaba_contigo() {
        let mut w = World::new(31, Rc::new(datos::real()), 25);
        w.time = AT - 0.5;
        w.boss_idx = 99;
        for _ in 0..60 {
            w.step(Input::default());
        }
        assert!(w.judging() && w.judge_cine());
        // La animación entera (10 s) con el resto parado.
        let t0 = w.time;
        let mut k = 0;
        while w.judge_cine() && k < 60 * 12 {
            assert_eq!(w.time, t0, "en la animación no corre el reloj");
            w.step(Input::default());
            k += 1;
        }
        assert!(!w.judge_cine());
        assert!(w.judged_now);
        assert!(w.map.at(crate::map::Map::tile_of(w.player.pos.x, w.player.pos.y).0, crate::map::Map::tile_of(w.player.pos.x, w.player.pos.y).1) != crate::map::WALL);
        // Pelea: salen legendarios y, quieto, Arceus acaba contigo.
        let mut legs = 0;
        for _ in 0..60 * 120 {
            w.step(Input::default());
            legs = legs.max(w.enemies.iter().filter(|e| e.judge).count());
            if w.over {
                break;
            }
        }
        assert!(legs >= 1, "acude algún legendario");
        assert!(w.over, "quieto no se aguanta");
        assert!(w.enemies.iter().all(|e| !e.legend));
    }

    #[test]
    fn se_salta_si_ya_la_viste_y_sin_fin_no_llega() {
        let mut w = World::new(32, Rc::new(datos::real()), 25);
        w.judged_before = true;
        w.time = AT;
        w.boss_idx = 99;
        w.step(Input::default());
        assert!(w.judge_cine());
        w.step(Input { confirm: true, ..Input::default() });
        for _ in 0..80 {
            w.step(Input::default());
        }
        assert!(w.judging() && !w.judge_cine(), "saltada");
        let mut e = World::new(33, Rc::new(datos::real()), 25);
        e.endless = true;
        e.time = AT + 10.0;
        e.boss_idx = 99;
        e.step(Input::default());
        assert!(!e.judging());
        assert_eq!(cap_spd(100.0), 100.0);
        assert_eq!(cap_spd(170.0), 140.0);
    }
}
