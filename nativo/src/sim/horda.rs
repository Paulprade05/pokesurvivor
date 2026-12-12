//! Las personalidades de la horda, como `entities/enemy.js` (special, castShields, summon, startFuse, charger)
//! y `systems/enemy-ai.js` (ranged: guardar distancia, rodearte, huir, línea de vista, apuntar por delante).
//!
//! - chase / runner: van a por ti.
//! - charger: se para, apunta y embiste (×3,4 de velocidad) si la recta está libre.
//! - bomber: al llegar a tu lado enciende la mecha (1 s) y estalla con aviso.
//! - shielder: cada 6 s pone escudos (35 % de su vida) a los 6 más cercanos.
//! - ranged / fan / beamer / zoner / healer / summoner: guardan distancia y, cada `shotCd`, su ataque:
//!   disparo, abanico, rayo con aviso, zonas con aviso, curar a los de alrededor o llamar a dos ayudantes.
//!
//! Lo que es más listo con el tiempo va con `iq` (enemy-ai.js): rodear, huir y apuntar a donde vas.
//! Fuera de momento: buscar camino por el mapa (G.Path), excavar y saltar obstáculos, cubrirse tras un tanque.

use super::jefes::{Hazard, HzKind, GRP_FOES};
use super::*;

/// Lo de cada personalidad (los campos sueltos de enemy.js).
#[derive(Clone, Debug, Default)]
pub struct FoeAi {
    pub behavior: String,
    pub fan_n: u32,
    pub zones: u32,
    pub minion: u32,
    /// Escudo que absorbe daño y cuánto le dura.
    pub shield: f32,
    pub shield_t: f32,
    pub skill_cd: f32,
    /// 0 andar, 1 apuntar, 2 embestir, 3 mecha.
    pub phase: u8,
    pub pt: f32,
    pub dash: V2,
    pub heal_lock: f32,
    pub flee_t: f32,
    pub flee_cd: f32,
    pub minions: Vec<u32>,
    /// Hora dorada (doble de experiencia) y lo que le queda al de las monedas antes de escaparse (eventos.rs).
    pub golden: bool,
    pub life: f32,
}

/// Una cura a un mismo enemigo como mucho cada HEAL_LOCK s; a un jefe, lo que le quitas en BOSS_HEAL_S s.
const HEAL_LOCK: f32 = 3.4;
const BOSS_HEAL_S: f32 = 0.4;
const BOSS_SHIELD_S: f32 = 1.2;
const FOE_SHOT_SPEED: f32 = 190.0;

const KEEPS: [&str; 6] = ["ranged", "fan", "beamer", "zoner", "healer", "summoner"];
const SHOOTERS: [&str; 4] = ["ranged", "fan", "beamer", "zoner"];
const LOS_NEED: [&str; 3] = ["ranged", "fan", "beamer"];

impl World {
    /// Lo listos que son (enemy-ai.js iq): de 0 a 1 con el tiempo efectivo de la horda.
    pub(super) fn iq(&self) -> f32 {
        ((self.datos.curve_at(self.time).eff - 80.0) / 440.0).clamp(0.0, 1.0)
    }

    /// ¿Hay pared entre a y b? (a saltos de 12 px)
    fn line_clear(&self, a: V2, b: V2) -> bool {
        let d = b.sub(a);
        let n = (d.len() / 12.0).ceil() as usize;
        (1..n).all(|k| {
            let p = a.add_scaled(d, k as f32 / n as f32);
            !self.map.solid_at(p.x, p.y)
        })
    }

    /// Cada enemigo de la horda según su personalidad (los jefes, en jefes.rs).
    pub(super) fn horde_ai(&mut self) {
        let q = self.iq();
        let pp = self.player.pos;
        let pv = self.player_vel();
        let n = self.enemies.len();
        for i in 0..n {
            if self.enemies[i].boss || self.enemies[i].hp <= 0.0 {
                continue;
            }
            if self.thief_ai(i) {
                continue;
            }
            if self.stampede_ai(i) {
                continue;
            }
            // El charco del bioma: frena, hace nadar o quema; y los que no pisan el agua.
            let lk = self.foe_liquid(i) * self.wx_speed(&self.enemies[i].types);
            let dry = self.foe_dry(i);
            let e = &mut self.enemies[i];
            if e.fa.shield_t > 0.0 {
                e.fa.shield_t -= DT;
                if e.fa.shield_t <= 0.0 {
                    e.fa.shield = 0.0;
                }
            }
            // Estados que se llevan la IA (estados.rs): en el aire o lanzado, nada; confuso, con miedo,
            // marioneta, encandilado o perdido, va a su sitio y no hace lo suyo; enraizado no anda.
            let sv = self.st_steer(i);
            if sv.carried {
                continue;
            }
            let e = &mut self.enemies[i];
            if let Some(g) = sv.goal {
                if e.st.stun_t <= 0.0 && !sv.root {
                    let d = g.sub(e.pos);
                    if d.len() > 2.0 {
                        let st = d.norm().scale(e.speed * (1.0 - e.st.slow) * lk * DT);
                        let (x, y) = self.map.slide_ex(e.pos.x, e.pos.y, st.x, st.y, e.r * 0.8, dry);
                        e.pos = V2::new(x, y);
                        e.face = d.norm();
                    }
                }
                self.st_after(i);
                continue;
            }
            if e.st.stun_t > 0.0 {
                // Aturdido: se le corta la embestida y la mecha.
                match e.fa.phase {
                    1 | 2 => (e.fa.phase, e.fa.pt) = (0, 1.1),
                    3 => (e.fa.phase, e.fa.pt) = (0, 1.2),
                    _ => {}
                }
                continue;
            }
            let d = pp.sub(e.pos);
            let dist = d.len();
            let dir = d.norm();
            let spd = e.speed * (1.0 - e.st.slow) * lk;
            let mut v = dir.scale(spd);
            let beh = e.fa.behavior.clone();
            // --- mecha del kamikaze ---
            if beh == "bomber" && e.fa.phase == 3 {
                e.fa.pt -= DT;
                e.flash = if ((e.fa.pt * 10.0) as i32) % 2 == 1 { 0.05 } else { 0.0 };
                if e.fa.pt <= 0.0 {
                    e.hp = 0.0;
                }
                continue;
            }
            if beh == "bomber" && dist < e.r + PLAYER_R + 26.0 {
                e.fa.phase = 3;
                e.fa.pt = 1.0;
                let h = Hazard {
                    kind: HzKind::Zone { r: 62.0 },
                    pos: e.pos,
                    delay: 1.0,
                    t: 0.0,
                    hit: false,
                    dmg: e.dmg * 1.4,
                    pct: 0.0,
                    typ: e.types.first().cloned().unwrap_or_default(),
                    physical: e.physical,
                    grp: GRP_FOES,
                    owner: 0, // (se mata él al estallar: su aviso no se corta)
                };
                self.hazard(h);
                continue;
            }
            // --- escudero ---
            if beh == "shielder" {
                e.fa.skill_cd -= DT;
                if e.fa.skill_cd <= 0.0 {
                    e.fa.skill_cd = 6.0;
                    let at = e.pos;
                    self.cast_shields(at);
                }
            }
            let e = &mut self.enemies[i];
            if beh == "charger" {
                e.fa.pt -= DT;
                match e.fa.phase {
                    0 => {
                        if dist < 200.0 && e.fa.pt <= 0.0 {
                            let (a, b) = (e.pos, pp);
                            if self.line_clear(a, b) {
                                let e = &mut self.enemies[i];
                                e.fa.phase = 1;
                                e.fa.pt = 0.55;
                            } else {
                                self.enemies[i].fa.pt = 0.4;
                            }
                        }
                    }
                    1 => {
                        v = V2::default();
                        if e.fa.pt <= 0.0 {
                            e.fa.phase = 2;
                            e.fa.pt = 0.42;
                            // A donde estarás (según lo listo que sea).
                            let lead = q * (dist / (spd * 3.4).max(60.0)).min(0.6);
                            e.fa.dash = V2::new(pp.x + pv.x * lead, pp.y + pv.y * lead).sub(e.pos).norm();
                        }
                    }
                    _ => {
                        v = e.fa.dash.scale(spd * 3.4);
                        if e.fa.pt <= 0.0 {
                            e.fa.phase = 0;
                            e.fa.pt = 1.1;
                        }
                    }
                }
            } else if KEEPS.contains(&beh.as_str()) {
                v = self.keep_away(i, q, dist, dir, spd, v, pv);
            }
            let e = &mut self.enemies[i];
            if sv.root {
                v = V2::default();
            }
            if v.len() > 2.0 {
                e.face = if e.fa.phase == 2 { e.fa.dash } else { v.norm() };
                let st = v.scale(DT);
                let (x, y) = self.map.slide_ex(e.pos.x, e.pos.y, st.x, st.y, e.r * 0.8, dry);
                e.pos = V2::new(x, y);
            } else {
                e.face = dir;
            }
            self.st_after(i);
        }
    }

    /// Los que guardan distancia (enemy-ai.js ranged): huir si te echas encima, rodearte, y su ataque cada `shotCd`.
    fn keep_away(&mut self, i: usize, q: f32, dist: f32, dir: V2, spd: f32, mut v: V2, pv: V2) -> V2 {
        let pp = self.player.pos;
        let (beh, range, hp, hp_max, epos, id) = {
            let e = &self.enemies[i];
            (e.fa.behavior.clone(), if e.range > 0.0 { e.range } else { 200.0 }, e.hp, e.hp_max, e.pos, e.id)
        };
        let shooter = SHOOTERS.contains(&beh.as_str());
        let keep = range * if shooter && hp < hp_max * 0.35 { 0.95 } else { 0.82 };
        let away = dir.scale(-1.0);
        {
            let e = &mut self.enemies[i];
            if e.fa.flee_cd > 0.0 {
                e.fa.flee_cd -= DT;
            }
            // Tirador al que se le echan encima: huye 1 s, más rápido y sin disparar.
            if shooter && q > 0.0 && e.fa.flee_cd <= 0.0 && dist < range * 0.45 {
                e.fa.flee_t = 1.0;
                e.fa.flee_cd = 5.0;
            }
            if e.fa.flee_t > 0.0 {
                e.fa.flee_t -= DT;
                e.cd = e.cd.max(0.3);
                return away.scale(spd * 1.3);
            }
        }
        let los = !LOS_NEED.contains(&beh.as_str()) || self.line_clear(epos, pp);
        let e = &mut self.enemies[i];
        if !los && dist < range * 1.4 {
            e.cd = e.cd.max(0.4);
        } else if dist < keep * 0.75 {
            v = away.scale(spd * 0.8);
        } else if dist < keep {
            if q > 0.05 {
                // Rodea a 0,82·rango (el lado sale de su id).
                let side = if super::jefes::hash(id as i32, 7, 4111) < 0.5 { -1.0 } else { 1.0 };
                v = V2::new(-dir.y, dir.x).scale(side * spd * 0.55 * q);
            } else {
                v = v.scale(0.1);
            }
        }
        e.cd -= DT;
        if e.cd <= 0.0 && dist < range && los {
            e.cd = e.shot_cd;
            let aim = match beh.as_str() {
                "healer" | "summoner" => pp,
                _ => {
                    let tau = match beh.as_str() {
                        "beamer" => q * 0.6,
                        "zoner" => {
                            if q > 0.5 {
                                1.2
                            } else {
                                0.0
                            }
                        }
                        _ => q * (dist / 190.0).clamp(0.0, 1.2) * (0.6 + 0.4 * self.rng.next_f32()),
                    };
                    V2::new(pp.x + pv.x * tau, pp.y + pv.y * tau)
                }
            };
            self.special(i, aim);
        }
        v
    }

    /// Un disparo de enemigo normal (shoot): uno o varios en abanico.
    fn foe_shoot(&mut self, i: usize, ang: f32, spread: f32, n: usize, k: f32) {
        let e = &self.enemies[i];
        let typ = e.types.first().cloned().unwrap_or_default();
        for j in 0..n {
            let a = ang + if n == 1 { 0.0 } else { (j as f32 / (n - 1) as f32 - 0.5) * spread };
            self.foe_shots.push(FoeShot {
                pos: e.pos,
                vel: V2::from_angle(a).scale(FOE_SHOT_SPEED),
                life: 2.4,
                dmg: e.shot_dmg * k,
                r: 7.0,
                typ: typ.clone(),
                physical: e.physical,
                flags: 0,
            });
        }
    }

    /// Lo que hace cada personalidad cuando le toca (special).
    fn special(&mut self, i: usize, aim: V2) {
        let (beh, pos, sd, typ, ph, fan_n, zones) = {
            let e = &self.enemies[i];
            (e.fa.behavior.clone(), e.pos, e.shot_dmg, e.types.first().cloned().unwrap_or_default(), e.physical, e.fa.fan_n, e.fa.zones)
        };
        let ang = aim.sub(pos).angle();
        let oid = self.enemies[i].id;
        let hz = |kind, at, delay, dmg| Hazard { kind, pos: at, delay, t: 0.0, hit: false, dmg, pct: 0.0, typ: typ.clone(), physical: ph, grp: GRP_FOES, owner: oid };
        match beh.as_str() {
            "fan" => {
                let n = if fan_n > 0 { fan_n } else { 5 } as usize;
                self.foe_shoot(i, ang, if n == 3 { 0.6 } else { 0.9 }, n, 0.65);
            }
            "beamer" => {
                // Rayo con aviso: primero se ve la franja en el suelo.
                let h = hz(HzKind::Beam { angle: ang, len: 360.0, w: 22.0 }, pos, 1.0, sd * 1.05);
                self.hazard(h);
            }
            "zoner" => {
                let max = if zones > 0 { zones } else { 3 } as usize;
                let n = 1 + self.rng.below(max);
                let pp = self.player.pos;
                for k in 0..n {
                    let at = if k == 0 { aim } else { V2::new(pp.x + self.rand(-70.0, 70.0), pp.y + self.rand(-55.0, 55.0)) };
                    let h = hz(HzKind::Zone { r: 44.0 }, at, 1.2, sd * 0.95);
                    self.hazard(h);
                }
            }
            "healer" => self.heal_around(i),
            "summoner" => self.summon(i),
            _ => self.foe_shoot(i, ang, 0.0, 1, 1.0),
        }
    }

    /// Cura a los de alrededor (healAround): 7 % de su vida, más cuanto más fuerte pegas (como mucho ×2,5).
    fn heal_around(&mut self, i: usize) {
        let pos = self.enemies[i].pos;
        let k = 0.07 * self.player.atk_mul().max(1.0).powf(0.35).min(2.5);
        let now = self.time;
        let dps = self.long_dps();
        for (j, e) in self.enemies.iter_mut().enumerate() {
            if j == i || e.hp <= 0.0 || e.hp >= e.hp_max || e.fa.heal_lock > now || e.pos.sub(pos).len() > 150.0 {
                continue;
            }
            e.fa.heal_lock = now + HEAL_LOCK;
            let heal = e.hp_max * k;
            e.hp = (e.hp + if e.boss { heal.min(dps * BOSS_HEAL_S) } else { heal }).min(e.hp_max);
        }
        self.fx_ring(pos, 150.0, "grass");
    }

    /// Escudos a los 6 más cercanos (castShields): 35 % de su vida; a un jefe, lo que le quitas en 1,2 s.
    fn cast_shields(&mut self, pos: V2) {
        let dps = self.long_dps();
        let mut near: Vec<(f32, usize)> =
            self.enemies.iter().enumerate().filter(|(_, e)| e.hp > 0.0).map(|(j, e)| (e.pos.sub(pos).len(), j)).filter(|x| x.0 <= 160.0).collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, j) in near.into_iter().take(6) {
            let e = &mut self.enemies[j];
            if e.boss && e.fa.shield_t > 2.0 {
                continue;
            }
            let s = if e.boss { (e.hp_max * 0.35).min(dps * BOSS_SHIELD_S) } else { e.hp_max * 0.35 };
            e.fa.shield = e.fa.shield.max(s);
            e.fa.shield_t = 8.0;
        }
        self.fx_ring(pos, 160.0, "ice");
    }

    /// Llama a dos ayudantes (summon): vida ×0,35, velocidad ×1,1, daño ×0,6, experiencia ×0,25; como mucho 4 vivos.
    fn summon(&mut self, i: usize) {
        let alive: Vec<u32> = self.enemies.iter().filter(|e| e.hp > 0.0).map(|e| e.id).collect();
        self.enemies[i].fa.minions.retain(|m| alive.contains(m));
        let c = self.datos.curve_at(self.time);
        if self.enemies[i].fa.minions.len() >= 4 || self.enemies.len() as f32 > c.cap + 15.0 {
            return;
        }
        let (pos, dex0, minion) = (self.enemies[i].pos, self.enemies[i].dex, self.enemies[i].fa.minion);
        // Su ficha de la horda (para sus números).
        let Some(f) = self.datos.cast.iter().flat_map(|t| t.list.iter()).find(|f| f.dex == dex0).cloned() else { return };
        let dex = if minion > 0 { minion } else { dex0 };
        let mut m = f.clone();
        m.dex = dex;
        m.name = self.datos.poke(dex).map(|p| p.name.clone()).unwrap_or_default();
        m.hp = (f.hp * 0.35).round();
        m.spd = (f.spd * 1.1).round();
        m.dmg = (f.dmg * 0.6).round();
        m.xp = (f.xp * 0.25).round().max(1.0);
        m.behavior = "chase".into();
        m.range = 0.0;
        m.shot_dmg = 0.0;
        for _ in 0..2 {
            let a = self.rng.next_f32() * TAU;
            let p = V2::new(pos.x + a.cos() * 30.0, pos.y + a.sin() * 22.0);
            let xp = (c.xp * 0.25).round().max(1.0);
            let e = self.make_enemy(&m, p, c.hp, c.dmg, c.spd, xp);
            self.enemies[i].fa.minions.push(e.id);
            self.enemies.push(e);
        }
        self.fx_ring(pos, 50.0, "ghost");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mundo() -> World {
        let mut w = World::new(3, Rc::new(crate::datos::real()), 25);
        w.spawn_off = true;
        w.god = true;
        w.player.moves.clear();
        w.enemies.clear();
        w
    }

    fn de(w: &mut World, beh: &str, pos: V2) -> usize {
        let f = w.datos.cast.iter().flat_map(|t| t.list.iter()).find(|f| f.behavior == beh).cloned().unwrap_or_else(|| panic!("no hay {beh}"));
        let mut e = w.make_enemy(&f, pos, 1.0, 1.0, 1.0, 1.0);
        e.cd = 0.0;
        w.enemies.push(e);
        w.enemies.len() - 1
    }

    fn pasos(w: &mut World, n: usize) {
        for _ in 0..n {
            w.step(Input::default());
        }
    }

    #[test]
    fn cada_personalidad_hace_lo_suyo() {
        let mut w = mundo();
        let pp = w.player.pos;
        de(&mut w, "beamer", pp.add_scaled(V2::new(1.0, 0.0), 180.0));
        pasos(&mut w, 30);
        assert!(w.hazards.iter().any(|h| matches!(h.kind, HzKind::Beam { .. })), "el del rayo avisa");

        let mut w = mundo();
        de(&mut w, "zoner", pp.add_scaled(V2::new(1.0, 0.0), 150.0));
        pasos(&mut w, 30);
        assert!(w.hazards.iter().any(|h| matches!(h.kind, HzKind::Zone { .. })), "el de zonas avisa");

        let mut w = mundo();
        de(&mut w, "fan", pp.add_scaled(V2::new(1.0, 0.0), 150.0));
        pasos(&mut w, 30);
        assert!(w.foe_shots.len() >= 3, "abanico: {}", w.foe_shots.len());

        let mut w = mundo();
        let i = de(&mut w, "summoner", pp.add_scaled(V2::new(1.0, 0.0), 150.0));
        pasos(&mut w, 30);
        assert_eq!(w.enemies.len(), 3, "llama a dos");
        assert_eq!(w.enemies[i].fa.minions.len(), 2);

        let mut w = mundo();
        let s = de(&mut w, "shielder", pp.add_scaled(V2::new(1.0, 0.0), 300.0));
        let o = de(&mut w, "chase", pp.add_scaled(V2::new(1.0, 0.0), 330.0));
        w.enemies[s].fa.skill_cd = 0.0;
        pasos(&mut w, 2);
        assert!(w.enemies[o].fa.shield > 0.0, "pone escudo");
    }

    #[test]
    fn el_kamikaze_estalla_con_aviso() {
        let mut w = mundo();
        w.god = false;
        let pp = w.player.pos;
        de(&mut w, "bomber", pp.add_scaled(V2::new(1.0, 0.0), 30.0));
        pasos(&mut w, 2);
        assert_eq!(w.hazards.len(), 1);
        let hp0 = w.player.hp;
        w.player.iframe = 10.0; // (el toque no cuenta; el aviso se salta la invulnerabilidad)
        pasos(&mut w, 70);
        assert!(w.enemies.iter().all(|e| e.fa.behavior != "bomber"), "se ha matado");
        assert!(w.player.hp < hp0, "le ha dado");
    }

    #[test]
    fn el_que_embiste_se_para_y_embiste() {
        let mut w = mundo();
        let pp = w.player.pos;
        let i = de(&mut w, "charger", pp.add_scaled(V2::new(1.0, 0.0), 150.0));
        let mut fases = std::collections::HashSet::new();
        for _ in 0..90 {
            w.step(Input::default());
            if let Some(e) = w.enemies.get(i) {
                fases.insert(e.fa.phase);
            }
        }
        assert!(fases.contains(&1) && fases.contains(&2), "{fases:?}");
    }

    #[test]
    fn el_escudo_para_el_golpe() {
        let mut w = mundo();
        let pp = w.player.pos;
        let i = de(&mut w, "chase", pp.add_scaled(V2::new(1.0, 0.0), 300.0));
        let hp = w.enemies[i].hp;
        w.enemies[i].fa.shield = 50.0;
        w.enemies[i].fa.shield_t = 8.0;
        w.enemies[i].def_k = 1.0;
        hit_enemy(&mut w.enemies[i], 30.0, 0.0, &MoveStats::default());
        assert_eq!(w.enemies[i].hp, hp);
        hit_enemy(&mut w.enemies[i], 30.0, 0.0, &MoveStats::default());
        assert!((w.enemies[i].hp - (hp - 10.0)).abs() < 0.01);
    }
}
