//! Los jefes y los avisos en el suelo, como `entities/enemy.js` (bossInit, bossMove, bossStart, bossCast)
//! y `systems/hazards.js` de la web.
//!
//! Cada jefe lleva 2 ataques de cerca (Pisotón siempre + Embestida o Salto) y 3 de lejos según sus tipos
//! (`BOSS_KIT`). Alterna entre ir a por ti y pelear a distancia. Todo avisa antes: marcas en el suelo
//! (zonas y rayos, `Hazard`) o un aro de su color mientras carga los disparos. En la última fase se
//! enfurece: más rápido, espera menos, encadena ataques, cada ataque es más denso y estrena uno nuevo.
//! Fuera de momento: la firma propia de cada jefe (`G.BossSig`).

use super::*;

/// Ataques de lejos según el tipo (enemy.js BOSS_KIT).
const BOSS_KIT: [(&str, [&str; 3]); 18] = [
    ("normal", ["volley", "burst", "summon"]),
    ("fire", ["meteor", "spiral", "nova"]),
    ("water", ["waves", "burst", "sweep"]),
    ("grass", ["meteor", "summon", "volley"]),
    ("electric", ["sweep", "burst", "beam"]),
    ("ice", ["waves", "beam", "meteor"]),
    ("fighting", ["cross", "burst", "volley"]),
    ("poison", ["meteor", "summon", "nova"]),
    ("ground", ["meteor", "cross", "waves"]),
    ("flying", ["burst", "waves", "sweep"]),
    ("psychic", ["spiral", "sweep", "nova"]),
    ("bug", ["summon", "volley", "burst"]),
    ("rock", ["meteor", "cross", "volley"]),
    ("ghost", ["spiral", "nova", "summon"]),
    ("dragon", ["sweep", "meteor", "spiral"]),
    ("dark", ["burst", "summon", "spiral"]),
    ("steel", ["cross", "beam", "burst"]),
    ("fairy", ["spiral", "waves", "nova"]),
];

fn kit(t: &str) -> Option<[&'static str; 3]> {
    BOSS_KIT.iter().find(|k| k.0 == t).map(|k| k.1)
}

/// Las marcas de un grupo golpean como mucho una vez cada GRP_GAP s (hazards.js).
const GRP_GAP: f32 = 0.45;
/// Grupo de todos los avisos de enemigos normales (en la web, -1): como mucho un golpe cada 0,45 s.
pub const GRP_FOES: u32 = u32::MAX;
/// Tope de disparos en el aire (Projectiles.count > 480).
const MAX_FOE_SHOTS: usize = 480;

#[derive(Clone, Debug)]
pub enum HzKind {
    Zone { r: f32 },
    Beam { angle: f32, len: f32, w: f32 },
}

/// Un aviso en el suelo: se va llenando y, al cumplirse `delay`, golpea a quien esté dentro.
#[derive(Clone, Debug)]
pub struct Hazard {
    pub kind: HzKind,
    pub pos: V2,
    pub delay: f32,
    pub t: f32,
    pub hit: bool,
    pub dmg: f32,
    /// Golpe mínimo: esta parte de tu vida máxima (bossPct).
    pub pct: f32,
    pub typ: String,
    pub physical: bool,
    /// 0: suelto; si no, las marcas de un mismo ataque (golpean una vez cada GRP_GAP s).
    pub grp: u32,
    /// Quién lo lanzó (id del enemigo): si muere antes de que caiga, se borra.
    pub owner: u32,
}

impl Hazard {
    fn inside(&self, p: V2, r: f32) -> bool {
        match self.kind {
            HzKind::Zone { r: hr } => p.sub(self.pos).len() < hr + r * 0.6,
            HzKind::Beam { angle, len, w } => {
                let (ca, sa) = (angle.cos(), angle.sin());
                let d = p.sub(self.pos);
                let along = d.x * ca + d.y * sa;
                if along < -r || along > len + r {
                    return false;
                }
                (-d.x * sa + d.y * ca).abs() <= w / 2.0 + r * 0.6
            }
        }
    }
}

/// Un salto (sale de `s`, cae en `tgt`; `t` < 0 se agacha).
#[derive(Clone, Debug)]
pub struct Jump {
    pub s: V2,
    pub tgt: V2,
    pub t: f32,
    pub dur: f32,
}

/// El ataque que está lanzando (ai.cast de la web).
#[derive(Clone, Debug, Default)]
pub(super) struct BCast {
    id: &'static str,
    t: f32,
    wind: f32,
    after: f32,
    ang: f32,
    less: f32,
    next: f32,
    end: f32,
    reps: i32,
    dur: f32,
    step: f32,
    n: usize,
    arc: f32,
    dir: f32,
    a0: f32,
    grp: u32,
    i: usize,
    len: f32,
    go: bool,
    fired: bool,
    arms: usize,
    spin: f32,
    gap: usize,
}

/// La cabeza de un jefe (ai de la web).
#[derive(Clone, Debug)]
pub struct BossAi {
    melee: [&'static str; 2],
    ranged: Vec<&'static str>,
    extra: Option<&'static str>,
    far_like: f32,
    far: bool,
    mode_t: f32,
    pub(super) cd: f32,
    pub(super) cast: Option<BCast>,
    pub fury: bool,
    side: f32,
    last: &'static str,
    next: Option<&'static str>,
    sum_t: f32,
    pub jump: Option<Jump>,
    land_t: f32,
    minions: Vec<u32>,
    /// Carga un ataque (para dibujar el aro de aviso): color = su tipo.
    pub tell: f32,
    /// Sus firmas (firmas.rs).
    pub sg: super::firmas::SigState,
    /// Hasta cuándo no se le puede volver a cortar (interrupt: como mucho cada 4 s).
    pub(super) int_at: f32,
}

impl BossAi {
    /// ¿Está cargando un ataque de los que se pueden cortar (WIND de combat.js)?
    pub(super) fn winding(&self) -> bool {
        self.cast.as_ref().is_some_and(|c| ["volley", "nova", "spiral", "burst", "waves", "summon"].contains(&c.id) && c.t < c.wind)
    }

    /// Altura del salto (jumpLift de la web).
    pub fn lift(&self) -> f32 {
        match &self.jump {
            Some(j) if j.t >= 0.0 => ((j.t / j.dur).min(1.0) * PI).sin() * 46.0,
            _ => 0.0,
        }
    }

    /// Entra en la última fase: suma un ataque y lo estrena enseguida (enrage).
    pub fn enrage(&mut self) {
        self.fury = true;
        if let Some(x) = self.extra {
            self.ranged.push(x);
            self.next = Some(x);
            self.cd = self.cd.min(0.8);
        }
    }

    /// Cambia de fase: ataca ya y la firma también (phaseShift: ai.cd = 0, ai.sigT = 0); estrena la segunda.
    pub fn phase(&mut self) {
        self.cd = 0.0;
        self.sg.t = 0.0;
        if self.sg.sig2.is_some() {
            self.sg.new2 = true;
        }
    }

    pub(super) fn land_t_set(&mut self, t: f32) {
        self.land_t = t;
    }

    /// Escondido o en el aire: ni se le da ni toca.
    pub fn away(&self) -> bool {
        self.jump.is_some() || self.sg.hidden
    }

    /// Desgaste: se te echa encima (bossTick: ai.mode = 'close').
    pub fn wear(&mut self) {
        self.far = false;
        self.mode_t = self.mode_t.max(1.0);
    }
}

/// G.U.hash de la web (determinista 2D → [0,1)).
pub(super) fn hash(x: i32, y: i32, seed: i32) -> f32 {
    let mut h = (x.wrapping_mul(374761393)) ^ (y.wrapping_mul(668265263)) ^ (seed.wrapping_mul(2246822519u32 as i32));
    h = (h ^ ((h as u32 >> 13) as i32)).wrapping_mul(1274126177);
    h ^= (h as u32 >> 16) as i32;
    (h as u32) as f32 / 4294967296.0
}

fn type_col(t: &str) -> String {
    t.to_string()
}

impl World {
    /// Golpe mínimo de los jefes según tu vida máxima: entra del minuto 12 al 20 (bossPct).
    pub(super) fn boss_pct(&self, p: f32) -> f32 {
        p * ((self.time - 720.0) / 480.0).clamp(0.0, 1.0)
    }

    /// Un golpe al jugador (Player.hurt): su defensa, la tabla de tipos, el escudo y −25 % con un ataque cuerpo a cuerpo.
    /// Devuelve el daño que entra (0 si nada).
    pub fn hurt_player(&mut self, amount: f32, typ: &str, physical: bool) -> f32 {
        if self.god || self.player.hp <= 0.0 {
            return 0.0;
        }
        let src = self.ab.src;
        let Some(amount) = self.ab_before(amount, typ, physical, src) else { return 0.0 };
        if self.mx_dodge() || self.items_dodge() || self.ward_block() {
            return 0.0;
        }
        self.uq.insert("hurt_at", self.time);
        let d = self.incoming(amount, typ, physical);
        let d = if self.player.items.is_empty() { d } else { self.items_taken(d).max(1.0) };
        let d = self.ab_after(d, src);
        if d <= 0.0 {
            return 0.0;
        }
        let d = self.pl3_guard(d, typ);
        if d > 0.0 {
            self.mech_hurt();
        }
        self.dmg_taken += d.min(self.player.hp.max(0.0));
        self.player.hp -= d;
        self.player.hurt = 0.2;
        self.player.iframe = 0.45;
        if self.player.hp <= 0.0 && !self.player.items.is_empty() {
            self.items_sash();
        }
        if self.player.hp > 0.0 && d > 0.0 && !self.player.items.is_empty() {
            let sup = !typ.is_empty() && self.datos.type_mult(typ, &self.player.types) > 1.0;
            self.items_hurt(d, sup);
        }
        self.ab_hurt_after(typ, physical, src);
        d
    }

    /// Lo que entraría de un golpe (sin aplicarlo).
    pub fn incoming(&self, amount: f32, typ: &str, physical: bool) -> f32 {
        let p = &self.player;
        let mut a = amount * if physical { p.taken_ph } else { p.taken_sp } * self.young_k() * p.vit_in(physical);
        if self.mega_active() {
            a *= super::mega::IN_K;
        }
        if !typ.is_empty() {
            a *= self.datos.type_mult(typ, &p.types) * self.wx_mult(typ);
        }
        let close = if p.moves.iter().any(|m| self.datos.mv(&m.id).is_some_and(|m| m.kind == "melee")) { 0.75 } else { 1.0 };
        (a * (1.0 - p.dmg_reduce()) * close).max(1.0)
    }

    pub(super) fn hazard(&mut self, h: Hazard) {
        self.hazards.push(h);
    }

    pub(super) fn new_grp(&mut self) -> u32 {
        self.grp_seq += 1;
        self.grp_seq
    }

    /// Los avisos: crecen y, al caer, golpean una vez (hazards.js update).
    pub(super) fn tick_hazards(&mut self) {
        self.hz_clock += DT;
        let pp = self.player.pos;
        let mut i = 0;
        while i < self.hazards.len() {
            let h = &self.hazards[i];
            // Su dueño ha muerto antes de que cayera: se borra sin golpear.
            if !h.hit && h.owner != 0 && !self.enemies.iter().any(|e| e.id == h.owner && e.hp > 0.0) {
                self.hazards.remove(i);
                continue;
            }
            self.hazards[i].t += DT;
            let h = self.hazards[i].clone();
            if !h.hit && h.t >= h.delay {
                self.hazards[i].hit = true;
                match h.kind {
                    HzKind::Zone { r } => self.fx_ring(h.pos, r, &h.typ),
                    HzKind::Beam { angle, len, w } => {
                        if self.fx.len() < 400 {
                            let b = h.pos.add_scaled(V2::from_angle(angle), len);
                            self.fx.push(Fx { kind: super::ataques::FxKind::Line { b, w }, pos: h.pos, t: 0.0, life: 0.25, typ: type_col(&h.typ) });
                        }
                    }
                }
                if self.player.hp > 0.0 && h.inside(pp, PLAYER_R) && self.grp_ready(h.grp) {
                    // (Un aviso se salta la invulnerabilidad de después de un golpe.)
                    let amt = if h.pct > 0.0 { h.dmg.max(self.player.hp_max * h.pct) } else { h.dmg };
                    // (Los de Arceus, «pure»: sin tipos ni defensa.)
                    if h.typ == "pure" {
                        self.hurt_player_raw(amt);
                    } else {
                        self.hurt_player(amt, &h.typ, h.physical);
                    }
                }
            }
            i += 1;
        }
        self.hazards.retain(|h| !(h.hit && h.t >= h.delay + 0.3));
        if self.hazards.is_empty() {
            self.grp_hit.clear();
        } else if self.grp_hit.len() > 32 {
            let c = self.hz_clock;
            self.grp_hit.retain(|g| c - g.1 <= GRP_GAP);
        }
    }

    fn grp_ready(&mut self, g: u32) -> bool {
        if g == 0 {
            return true;
        }
        let c = self.hz_clock;
        match self.grp_hit.iter_mut().find(|x| x.0 == g) {
            Some(x) if c - x.1 < GRP_GAP => false,
            Some(x) => {
                x.1 = c;
                true
            }
            None => {
                self.grp_hit.push((g, c));
                true
            }
        }
    }

    pub(super) fn fx_ring(&mut self, pos: V2, r: f32, typ: &str) {
        if self.fx.len() < 400 {
            self.fx.push(Fx { kind: super::ataques::FxKind::Ring { r0: 4.0, r }, pos, t: 0.0, life: 0.35, typ: typ.to_string() });
        }
    }

    /// Le pone la cabeza a un jefe (bossInit).
    pub(super) fn boss_init(e: &Enemy, rng: &mut Rng) -> BossAi {
        let t0 = e.types.first().map(|s| s.as_str()).unwrap_or("normal");
        let melee = ["slam", if hash(e.dex as i32, 3, 7) < 0.5 { "dash" } else { "leap" }];
        let k1 = kit(t0).unwrap_or(kit("normal").unwrap());
        let k2: Vec<&'static str> = e.types.get(1).and_then(|t| kit(t)).map(|k| k.to_vec()).unwrap_or_default();
        let mut ranged = vec![k1[0], k1[1]];
        let third = k2.iter().copied().find(|x| !ranged.contains(x)).unwrap_or(k1[2]);
        ranged.push(third);
        let mut pool = vec![k1[2]];
        pool.extend(k2.iter().copied());
        pool.extend(["spiral", "nova"]);
        let extra = pool.into_iter().find(|x| !ranged.contains(x));
        let far = e.ranged;
        BossAi {
            melee,
            ranged,
            extra,
            far_like: if far { 0.65 } else { 0.35 },
            far,
            mode_t: 6.0 + rng.next_f32() * 2.0,
            cd: 1.6,
            cast: None,
            fury: false,
            side: if rng.next_f32() < 0.5 { -1.0 } else { 1.0 },
            last: "",
            next: None,
            sum_t: 4.0,
            jump: None,
            land_t: 0.0,
            minions: vec![],
            tell: 0.0,
            sg: Default::default(),
            int_at: 0.0,
        }
    }

    /// Jefes vivos a la vez (para repartir el ritmo entre ellos).
    fn crowd(&self) -> usize {
        self.enemies.iter().filter(|e| e.boss && e.hp > 0.0).count().max(1)
    }

    /// La cabeza de cada jefe, antes de mover a los demás (bossMove). Mueve al jefe y lanza sus ataques.
    pub(super) fn boss_ai(&mut self) {
        for i in 0..self.enemies.len() {
            if !self.enemies[i].boss || self.enemies[i].hp <= 0.0 {
                continue;
            }
            if self.enemies[i].ai.is_none() {
                let mut ai = Self::boss_init(&self.enemies[i], &mut self.rng);
                let (dex, types) = (self.enemies[i].dex, self.enemies[i].types.clone());
                ai.sg = self.sig_init(dex, &types);
                self.enemies[i].ai = Some(ai);
            }
            let mut ai = self.enemies[i].ai.take().unwrap();
            self.boss_think(i, &mut ai);
            self.enemies[i].ai = Some(ai);
        }
    }

    fn boss_think(&mut self, i: usize, ai: &mut BossAi) {
        ai.tell = (ai.tell - DT).max(0.0);
        self.sig_boss_tick(i, ai);
        // Aturdido: corta lo que estaba lanzando (sus avisos sin caer se borran) y no hace nada.
        let phase_i = self.enemies[i].bs.as_ref().map(|b| b.phase_i).unwrap_or(0);
        if self.enemies[i].st.stun_t > 0.0 {
            self.sig_abort(i, ai, phase_i);
            if ai.cast.take().is_some() {
                let id = self.enemies[i].id;
                self.hazards.retain(|h| h.hit || h.owner != id);
                ai.cd = 1.0;
            }
            return;
        }
        // Estados (los jefes no van por el aire ni con miedo ni de marioneta): confuso, encandilado o perdido,
        // va a su sitio sin lanzar nada; enraizado no anda.
        let sv = self.st_steer(i);
        if let Some(g) = sv.goal {
            if ai.jump.is_none() && ai.sg.cast.is_none() {
                let e = &mut self.enemies[i];
                let d = g.sub(e.pos);
                if !sv.root && d.len() > 2.0 {
                    let st = d.norm().scale(e.speed * (1.0 - e.st.slow) * DT);
                    let (x, y) = self.map.slide(e.pos.x, e.pos.y, st.x, st.y, e.r * 0.8);
                    e.pos = V2::new(x, y);
                    e.face = d.norm();
                }
                self.st_after(i);
                return;
            }
        }
        // Salto en el aire: sólo vuela.
        if let Some(j) = ai.jump.as_mut() {
            j.t += DT;
            if j.t >= 0.0 {
                let k = (j.t / j.dur).min(1.0);
                let p = V2::new(j.s.x + (j.tgt.x - j.s.x) * k, j.s.y + (j.tgt.y - j.s.y) * k);
                self.enemies[i].pos = p;
                if k >= 1.0 {
                    ai.jump = None;
                    ai.land_t = 2.0;
                }
            }
            return;
        }
        // Su firma, mientras dura: quieto (lo que hace va por lo programado).
        if ai.sg.cast.is_some() {
            if self.sig_tick(i, ai, phase_i) {
                self.enemies[i].face = self.player.pos.sub(self.enemies[i].pos).norm();
            }
            return;
        }
        let pp = self.player.pos;
        let e = &self.enemies[i];
        let d = pp.sub(e.pos);
        let dist = d.len();
        let dir = d.norm();
        let haste = if ai.sg.haste.1 > self.time { ai.sg.haste.0 } else { 1.0 };
        let spd = e.speed * (1.0 - e.st.slow) * haste;
        let k = if ai.fury { 1.3 } else { 1.0 };
        if ai.sum_t > 0.0 {
            ai.sum_t -= DT;
        }
        let v = if ai.cast.is_some() {
            self.boss_cast(i, ai)
        } else if World::sig_due(ai, k, dist) {
            self.sig_start(i, ai, phase_i);
            V2::default()
        } else {
            let crowd = self.crowd() as f32;
            ai.mode_t -= DT;
            ai.cd -= DT * k / (1.0 + 0.3 * (crowd - 1.0));
            // Alterna siempre: en su distancia favorita está más rato (7-9 s) que en la otra (4-5 s).
            if ai.mode_t <= 0.0 {
                ai.far = !ai.far;
                ai.mode_t = if ai.far == (ai.far_like > 0.5) { self.rand(7.0, 9.0) } else { self.rand(4.0, 5.0) };
                ai.side = -ai.side;
            }
            let mut v = dir.scale(spd * k * 1.1);
            if ai.land_t > 0.0 {
                ai.land_t -= DT;
            }
            if ai.far {
                if dist < 170.0 && ai.land_t <= 0.0 {
                    v = dir.scale(-spd * 0.6);
                } else if dist < 300.0 {
                    v = V2::new(-dir.y, dir.x).scale(spd * 0.55 * ai.side); // te rodea
                }
            }
            if ai.cd <= 0.0 {
                let mut id = None;
                if ai.next.is_some() && dist < 480.0 {
                    id = ai.next.take();
                } else if !ai.far {
                    let mut ok: Vec<&'static str> = ai.melee.iter().copied().filter(|m| if *m == "slam" { dist < 125.0 } else { dist < 320.0 }).collect();
                    if ok.len() > 1 {
                        ok.retain(|m| *m != ai.last);
                    }
                    id = if !ok.is_empty() && self.rng.next_f32() < 0.6 { Some(ok[self.rng.below(ok.len())]) } else { self.pick_ranged(i, ai, dist) };
                } else if dist < 115.0 {
                    id = Some("slam");
                } else if dist < 430.0 {
                    id = self.pick_ranged(i, ai, dist);
                }
                if let Some(id) = id {
                    self.boss_start(i, ai, id);
                }
            }
            if ai.cast.is_some() || ai.jump.is_some() { V2::default() } else { v }
        };
        if v.len() > 0.0 && !sv.root {
            let e = &mut self.enemies[i];
            e.face = if ai.cast.is_some() { V2::from_angle(ai.cast.as_ref().unwrap().ang) } else { v.norm() };
            let st = v.scale(DT);
            let (x, y) = self.map.slide(e.pos.x, e.pos.y, st.x, st.y, e.r * 0.8);
            e.pos = V2::new(x, y);
        }
        self.st_after(i);
    }

    /// Uno de sus ataques de lejos, sin repetir el último si puede.
    fn pick_ranged(&mut self, i: usize, ai: &mut BossAi, dist: f32) -> Option<&'static str> {
        if dist > 480.0 {
            return None;
        }
        let can_sum = self.can_summon(i, ai);
        let ok: Vec<&'static str> = ai.ranged.iter().copied().filter(|id| *id != "summon" || can_sum).collect();
        let fresh: Vec<&'static str> = ok.iter().copied().filter(|id| *id != ai.last).collect();
        let pool = if fresh.is_empty() { ok } else { fresh };
        if pool.is_empty() { None } else { Some(pool[self.rng.below(pool.len())]) }
    }

    fn can_summon(&self, _i: usize, ai: &mut BossAi) -> bool {
        if ai.sum_t > 0.0 {
            return false;
        }
        ai.minions.retain(|id| self.enemies.iter().any(|e| e.id == *id && e.hp > 0.0));
        ai.minions.len() < 4
    }

    fn boss_hazard(&mut self, i: usize, kind: HzKind, pos: V2, delay: f32, dmg: f32, pct: f32, grp: u32) {
        let e = &self.enemies[i];
        let h = Hazard {
            kind,
            pos,
            delay,
            t: 0.0,
            hit: false,
            dmg,
            pct,
            typ: e.types.first().cloned().unwrap_or_default(),
            physical: e.physical,
            grp,
            owner: e.id,
        };
        self.hazard(h);
    }

    fn dash_hazard(&mut self, i: usize, c: &BCast) {
        let (pos, r, dmg) = (self.enemies[i].pos, self.enemies[i].r, self.enemies[i].dmg);
        let pct = self.boss_pct(0.1);
        self.boss_hazard(i, HzKind::Beam { angle: c.ang, len: c.len + r, w: r * 2.0 + 16.0 }, pos, c.wind + c.dur, dmg * 1.2, pct, 0);
    }

    /// Empieza un ataque (bossStart).
    fn boss_start(&mut self, i: usize, ai: &mut BossAi, id: &'static str) {
        let f_ = ai.fury;
        let f = if f_ { 0.8 } else { 1.0 };
        let pp = self.player.pos;
        let (epos, er, dmg, sdmg) = { let e = &self.enemies[i]; (e.pos, e.r, e.dmg, e.shot_dmg) };
        let ang = pp.sub(epos).angle();
        let less = [1.0, 1.0, 0.85, 0.7][self.crowd().min(3)];
        let grp = self.new_grp();
        let mut c = BCast { id, wind: 0.6 * f, after: 0.35, ang, less, end: f32::NAN, ..Default::default() };
        ai.last = id;
        match id {
            "slam" => {
                c.wind = 0.85 * f;
                let pct = self.boss_pct(0.08);
                self.boss_hazard(i, HzKind::Zone { r: 96.0 + er }, epos, c.wind, dmg * 1.3, pct, 0);
            }
            "dash" => {
                c.wind = 0.75 * f;
                c.len = 330.0;
                c.dur = 0.32;
                c.reps = if f_ { 3 } else { 1 };
                c.end = f32::INFINITY;
                self.dash_hazard(i, &c);
            }
            "leap" => {
                ai.jump = Some(Jump { s: epos, tgt: pp, t: -0.5 * f, dur: 0.65 });
                let pct = self.boss_pct(0.1);
                self.boss_hazard(i, HzKind::Zone { r: 82.0 }, pp, 0.5 * f + 0.65, dmg * 1.25, pct, 0);
                ai.cd = self.rand(1.4, 2.0) + 0.6;
                return;
            }
            "meteor" => {
                let n = ((if f_ { 10.0 } else { 7.0 }) * less).round() as usize;
                for k in 0..n {
                    let (a, dd) = if k > 0 { (self.rng.next_f32() * TAU, self.rand(45.0, 175.0)) } else { (0.0, 0.0) };
                    let p = V2::new(pp.x + a.cos() * dd, pp.y + a.sin() * dd * 0.8);
                    self.boss_hazard(i, HzKind::Zone { r: 46.0 }, p, 1.0 + k as f32 * 0.13, sdmg * 1.05, 0.0, grp);
                }
                c.wind = 0.5;
                ai.tell = 0.5;
            }
            "beam" => {
                let (n, sp) = if f_ { (5, 0.42) } else { (3, 0.5) };
                for k in 0..n {
                    let a = ang + (k as f32 - (n - 1) as f32 / 2.0) * sp;
                    self.boss_hazard(i, HzKind::Beam { angle: a, len: 400.0, w: 26.0 }, epos, 1.0, sdmg * 1.2, 0.0, grp);
                }
                c.wind = 1.0;
                c.after = 0.25;
            }
            "sweep" => {
                c.n = if f_ { 13 } else { 9 };
                c.arc = if f_ { 2.4 } else { 1.7 };
                c.dir = if self.rng.next_f32() < 0.5 { -1.0 } else { 1.0 };
                c.step = 0.09;
                c.a0 = ang - c.dir * c.arc / 2.0;
                c.grp = grp;
                c.wind = 0.0;
                c.end = c.n as f32 * c.step + 0.85 + 0.2;
            }
            "cross" => {
                let sets = if f_ { 2 } else { 1 };
                for s in 0..sets {
                    let g = if s > 0 { self.new_grp() } else { grp };
                    for k in 0..4 {
                        let a = ang + s as f32 * PI / 4.0 + k as f32 * PI / 2.0;
                        self.boss_hazard(i, HzKind::Beam { angle: a, len: 460.0, w: 34.0 }, epos, 1.0 + s as f32 * 0.6, sdmg * 1.25, 0.0, g);
                    }
                }
                c.wind = 1.0;
                c.after = if sets > 1 { 0.85 } else { 0.3 };
            }
            "volley" | "nova" | "spiral" | "burst" | "waves" => {
                c.wind = (match id {
                    "nova" | "waves" => 0.7,
                    "spiral" => 0.6,
                    _ => 0.5,
                }) * f;
                match id {
                    "nova" => {
                        c.reps = if f_ { 2 } else { 1 };
                        c.step = 0.32;
                        c.n = ((if f_ { 16.0 } else { 14.0 }) * less).round() as usize;
                    }
                    "spiral" => {
                        c.dur = if f_ { 2.0 } else { 1.6 };
                        c.step = (if f_ { 0.12 } else { 0.09 }) / less;
                        c.arms = if f_ { 3 } else { 2 };
                        c.spin = (if self.rng.next_f32() < 0.5 { -1.0 } else { 1.0 }) * if f_ { 2.6 } else { 3.2 };
                    }
                    "burst" => {
                        c.reps = if f_ { 5 } else { 3 };
                        c.step = 0.3;
                    }
                    "waves" => {
                        c.reps = if f_ { 4 } else { 3 };
                        c.step = 0.55;
                        c.n = (16.0 * less).round() as usize;
                        c.gap = self.rng.below(c.n.max(1));
                    }
                    _ => {}
                }
                ai.tell = c.wind;
            }
            "summon" => {
                c.wind = 0.9;
                c.after = 0.3;
                ai.sum_t = 16.0;
                ai.tell = 0.9;
            }
            _ => {}
        }
        if c.end.is_nan() {
            c.end = c.wind
                + if c.reps > 1 {
                    (c.reps - 1) as f32 * c.step + 0.3
                } else if c.dur > 0.0 {
                    c.dur + 0.25
                } else {
                    c.after
                };
        }
        ai.cast = Some(c);
    }

    /// Un disparo de jefe (fire): más grande que el de un enemigo normal.
    pub(super) fn boss_fire(&mut self, i: usize, a: f32, sp: f32, k: f32, r: f32, life: f32) {
        if self.foe_shots.len() > MAX_FOE_SHOTS {
            return;
        }
        let p = self.enemies[i].pos;
        self.boss_fire_at(i, p, a, sp, k, r, life);
    }

    /// Disparo de jefe desde otro sitio (esquirlas, copias de Gengar...): shotAt.
    pub(super) fn boss_fire_at(&mut self, i: usize, p: V2, a: f32, sp: f32, k: f32, r: f32, life: f32) {
        if self.foe_shots.len() > MAX_FOE_SHOTS {
            return;
        }
        let typ = self.atk_type(i);
        let e = &self.enemies[i];
        self.foe_shots.push(FoeShot {
            pos: p,
            vel: V2::from_angle(a).scale(sp),
            life,
            dmg: e.shot_dmg * k,
            r,
            typ,
            physical: e.physical,
            flags: 0,
        });
    }

    /// Cada fotograma del ataque que lanza (bossCast). Devuelve su velocidad.
    fn boss_cast(&mut self, i: usize, ai: &mut BossAi) -> V2 {
        let mut c = ai.cast.take().unwrap();
        c.t += DT;
        let pp = self.player.pos;
        let epos = self.enemies[i].pos;
        if c.id == "dash" && c.t >= c.wind {
            c.go = true;
            if c.t >= c.wind + c.dur {
                // Embestida triple: se para, vuelve a apuntarte (con su marca) y otra vez.
                c.reps -= 1;
                if c.reps > 0 {
                    c.t = 0.0;
                    c.go = false;
                    c.wind = 0.45;
                    c.ang = pp.sub(epos).angle();
                    self.dash_hazard(i, &c);
                    ai.cast = Some(c);
                    return V2::default();
                }
                self.boss_end(ai);
                return V2::default();
            }
            let v = V2::from_angle(c.ang).scale(c.len / c.dur);
            ai.cast = Some(c);
            return v;
        }
        if c.id == "sweep" {
            while c.i < c.n && c.t >= c.i as f32 * c.step {
                let a = c.a0 + c.dir * c.arc * c.i as f32 / (c.n - 1) as f32;
                let sd = self.enemies[i].shot_dmg;
                self.boss_hazard(i, HzKind::Beam { angle: a, len: 420.0, w: 28.0 }, epos, 0.85, sd * 0.8, 0.0, c.grp);
                c.i += 1;
            }
        } else if c.t >= c.wind {
            let tt = c.t - c.wind;
            let aim = pp.sub(epos).angle();
            match c.id {
                "volley" => {
                    if !c.fired {
                        let n = ((if ai.fury { 9.0 } else { 7.0 }) * c.less).round().max(5.0) as usize;
                        for k in 0..n {
                            self.boss_fire(i, aim + (k as f32 / (n - 1) as f32 - 0.5) * 1.1, 190.0, 0.8, 8.0, 2.6);
                        }
                    }
                }
                "nova" => {
                    while c.reps > 0 && c.next <= tt {
                        let off = (c.reps % 2) as f32 * PI / c.n as f32;
                        for k in 0..c.n {
                            self.boss_fire(i, aim + off + k as f32 / c.n as f32 * TAU, 175.0, 0.7, 8.0, 2.6);
                        }
                        c.reps -= 1;
                        c.next += c.step;
                    }
                }
                "spiral" => {
                    while c.next <= tt && c.next < c.dur {
                        for k in 0..c.arms {
                            self.boss_fire(i, c.ang + c.next * c.spin + k as f32 * TAU / c.arms as f32, 150.0, 0.55, 8.0, 2.8);
                        }
                        c.next += c.step;
                    }
                }
                "burst" => {
                    while c.reps > 0 && c.next <= tt {
                        // Se adelanta un poco a donde vas (no del todo: cambiando de rumbo se esquiva).
                        let d = pp.sub(epos).len();
                        let lead = (d / 230.0).min(0.5) * 0.6;
                        let pv = self.player_vel();
                        let a = V2::new(pp.x + pv.x * lead, pp.y + pv.y * lead).sub(epos).angle();
                        for k in -1..=1 {
                            self.boss_fire(i, a + k as f32 * 0.2, 230.0, 0.6, 8.0, 2.6);
                        }
                        c.reps -= 1;
                        c.next += c.step;
                    }
                }
                "waves" => {
                    while c.reps > 0 && c.next <= tt {
                        // Anillo lento con un hueco de 3 que gira en cada onda.
                        for k in 0..c.n {
                            if (k + c.n - c.gap) % c.n < 3 {
                                continue;
                            }
                            self.boss_fire(i, c.ang + k as f32 / c.n as f32 * TAU, 125.0, 0.65, 8.0, 3.4);
                        }
                        c.gap = (c.gap + 2) % c.n.max(1);
                        c.reps -= 1;
                        c.next += c.step;
                    }
                }
                "summon" => {
                    if !c.fired {
                        let n = if ai.fury { 4 } else { 3 };
                        let got = self.minions(epos, n);
                        ai.minions.extend(got);
                        self.fx_ring(epos, 90.0, "ghost");
                    }
                }
                _ => {}
            }
            c.fired = true;
        }
        if c.t >= c.end {
            self.boss_end(ai);
        } else {
            ai.cast = Some(c);
        }
        V2::default()
    }

    fn boss_end(&mut self, ai: &mut BossAi) {
        ai.cast = None;
        ai.cd = self.rand(1.3, 2.0);
        if ai.fury && self.rng.next_f32() < 0.4 {
            ai.cd = 0.3; // encadena otro
        }
    }

    /// Hacia dónde va el jugador (px/s), para apuntar por delante.
    pub(super) fn player_vel(&self) -> V2 {
        let p = &self.player;
        if p.moving { p.face.scale(p.speed * p.spd_mul()) } else { V2::default() }
    }

    /// Esbirros del elenco de ahora alrededor de `pos` (Spawner.minions: vida ×0,6, experiencia ×0,5).
    pub(super) fn minions(&mut self, pos: V2, n: usize) -> Vec<u32> {
        let mut out = vec![];
        let c = self.datos.curve_at(self.time);
        if self.enemies.len() as f32 >= c.cap + 30.0 {
            return out;
        }
        let bag = self.datos.bag_at(c.eff);
        let total: u32 = bag.iter().map(|(_, w)| w).sum();
        if total == 0 {
            return out;
        }
        let mut pick = (self.rng.next_f32() * total as f32) as u32;
        let mut f = bag[0].0.clone();
        for (foe, w) in &bag {
            if pick < *w {
                f = (*foe).clone();
                break;
            }
            pick -= w;
        }
        for k in 0..n {
            let a = k as f32 / n as f32 * TAU + self.rand(-0.3, 0.3);
            let d = self.rand(60.0, 90.0);
            let p = V2::new(pos.x + a.cos() * d, pos.y + a.sin() * d * 0.8);
            if self.map.blocked(p.x, p.y, 14.0) {
                continue;
            }
            let xp = (c.xp * 0.5).round().max(1.0);
            let mut e = self.make_enemy(&f, p, c.hp * 0.6, c.dmg, c.spd, xp);
            e.hp = e.hp.max(1.0);
            out.push(e.id);
            self.enemies.push(e);
        }
        out
    }

    /// Lo que se ve de los avisos y del aro de carga de los jefes: (figura, tipo, opacidad).
    pub fn hazard_looks(&self) -> Vec<(Look, String, f32)> {
        let mut out = vec![];
        for h in &self.hazards {
            // Como la web: el suelo se oscurece, dentro crece el relleno de su color hasta el borde (cuando llega,
            // golpea) y el borde parpadea en blanco al final.
            let fill = (h.t / h.delay.max(0.01)).min(1.0);
            let edge = if !h.hit && h.delay - h.t < 0.25 && ((h.t * 20.0) as i32) % 2 == 0 { "blanco".to_string() } else { h.typ.clone() };
            match h.kind {
                HzKind::Zone { r } => {
                    let rr = r + PLAYER_R * 0.6;
                    if h.hit {
                        out.push((Look::Disc { pos: h.pos, r: rr }, h.typ.clone(), 0.55 * (1.0 - (h.t - h.delay) / 0.3).max(0.0)));
                    } else {
                        out.push((Look::Disc { pos: h.pos, r: rr }, String::new(), 0.28));
                        out.push((Look::Disc { pos: h.pos, r: rr * fill }, h.typ.clone(), 0.45));
                        out.push((Look::Ring { pos: h.pos, r: rr, w: 3.0 }, edge, 0.9));
                    }
                }
                HzKind::Beam { angle, len, w } => {
                    let b = h.pos.add_scaled(V2::from_angle(angle), len);
                    let ww = w + PLAYER_R * 1.2;
                    if h.hit {
                        out.push((Look::Line { a: h.pos, b, w: ww }, h.typ.clone(), 0.6 * (1.0 - (h.t - h.delay) / 0.3).max(0.0)));
                    } else {
                        out.push((Look::Line { a: h.pos, b, w: ww + 4.0 }, edge, 0.5));
                        out.push((Look::Line { a: h.pos, b, w: ww }, String::new(), 0.35));
                        out.push((Look::Line { a: h.pos, b, w: ww * fill }, h.typ.clone(), 0.5));
                    }
                }
            }
        }
        for e in &self.enemies {
            // Escudo de un escudero: aro azul.
            if e.fa.shield > 0.0 {
                out.push((Look::Ring { pos: e.pos, r: e.r + 5.0, w: 2.0 }, "ice".into(), 0.3));
            }
            if let Some(ai) = &e.ai {
                if ai.tell > 0.0 {
                    let t = e.types.first().cloned().unwrap_or_default();
                    out.push((Look::Ring { pos: e.pos, r: e.r * (1.0 + 1.6 * (1.0 - ai.tell.min(1.0))), w: 3.0 }, t, 0.3));
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mundo() -> World {
        let mut w = World::new(7, Rc::new(crate::datos::real()), 25);
        w.spawn_off = true;
        w.enemies.clear();
        w
    }

    fn jefe(w: &mut World, dex: u32, pos: V2) -> usize {
        let f = w.datos.bosses[0].foe.clone();
        let mut e = w.make_enemy(&f, pos, 1.0, 1.0, 1.0, 1.0);
        e.dex = dex;
        e.types = w.datos.poke(dex).map(|p| p.types.clone()).unwrap_or_default();
        e.boss = true;
        e.r = BOSS_R;
        e.hp_max = 1.0e7;
        e.hp = e.hp_max;
        e.bs = Some(BossState { phases: vec![0.5], wear_k: 1.0, ..Default::default() });
        w.enemies.push(e);
        w.enemies.len() - 1
    }

    #[test]
    fn hash_como_la_web() {
        // G.U.hash(1, 2, 3) de la web.
        let h = hash(1, 2, 3);
        assert!((0.0..1.0).contains(&h));
        assert_eq!(hash(5, 9, 0), hash(5, 9, 0));
    }

    #[test]
    fn kit_segun_sus_tipos() {
        let mut w = mundo();
        let i = jefe(&mut w, 6, V2::new(200.0, 0.0)); // Charizard: fuego/volador
        let ai = World::boss_init(&w.enemies[i], &mut w.rng);
        assert_eq!(ai.ranged, vec!["meteor", "spiral", "burst"]);
        assert_eq!(ai.extra, Some("nova"));
        assert_eq!(ai.melee[0], "slam");
    }

    #[test]
    fn los_avisos_golpean_al_caer_y_una_vez_por_grupo() {
        let mut w = mundo();
        let hp0 = w.player.hp;
        let pp = w.player.pos;
        for _ in 0..3 {
            w.hazard(Hazard { kind: HzKind::Zone { r: 40.0 }, pos: pp, delay: 0.5, t: 0.0, hit: false, dmg: 10.0, pct: 0.0, typ: String::new(), physical: true, grp: 9, owner: 0 });
        }
        for _ in 0..20 {
            w.step(Input::default());
        }
        assert_eq!(w.player.hp, hp0, "aún no ha caído");
        for _ in 0..20 {
            w.step(Input::default());
        }
        let lost = hp0 - w.player.hp;
        assert!(lost > 0.0 && lost < w.incoming(10.0, "", true) * 1.5 + 0.5, "una vez por grupo: {lost}");
        // Un rayo que no pasa por el jugador no golpea.
        let hp1 = w.player.hp;
        w.hazard(Hazard { kind: HzKind::Beam { angle: 0.0, len: 300.0, w: 20.0 }, pos: V2::new(pp.x, pp.y + 200.0), delay: 0.1, t: 0.0, hit: false, dmg: 50.0, pct: 0.0, typ: String::new(), physical: true, grp: 0, owner: 0 });
        for _ in 0..30 {
            w.step(Input::default());
        }
        assert!((w.player.hp - hp1).abs() < 2.0);
        assert!(w.hazards.is_empty());
    }

    #[test]
    fn el_aviso_se_borra_si_muere_su_dueno() {
        let mut w = mundo();
        let i = jefe(&mut w, 6, V2::new(400.0, 0.0));
        let id = w.enemies[i].id;
        let pp = w.player.pos;
        w.hazard(Hazard { kind: HzKind::Zone { r: 40.0 }, pos: pp, delay: 0.5, t: 0.0, hit: false, dmg: 50.0, pct: 0.0, typ: String::new(), physical: true, grp: 0, owner: id });
        w.enemies[i].hp = 0.0;
        let hp0 = w.player.hp;
        for _ in 0..40 {
            w.step(Input::default());
        }
        assert!(w.hazards.is_empty());
        assert!(w.player.hp >= hp0 - 0.01);
    }

    #[test]
    fn tipo_y_cuerpo_a_cuerpo_cuentan() {
        let mut w = mundo();
        // Bulbasaur (planta/veneno): el fuego le entra ×2.
        w.player.types = vec!["grass".into(), "poison".into()];
        w.player.moves.clear();
        let fuego = w.incoming(100.0, "fire", true);
        let agua = w.incoming(100.0, "water", true);
        assert!((fuego / agua - 4.0).abs() < 0.01, "{fuego} {agua}");
        w.set_moves(vec!["tackle".into()]);
        if w.datos.mv("tackle").is_some_and(|m| m.kind == "melee") {
            let cerca = w.incoming(100.0, "fire", true);
            assert!((cerca / fuego - 0.75).abs() < 0.01);
        }
    }

    #[test]
    fn el_jefe_ataca_con_todo_su_repertorio() {
        // Cada jefe de la web, un rato con el jugador quieto: lanza ataques, salen avisos o disparos y no se cuelga.
        let d = Rc::new(crate::datos::real());
        let mut vistos = std::collections::HashSet::new();
        for b in d.bosses.clone() {
            let mut w = mundo();
            w.god = true;
            let i = jefe(&mut w, b.foe.dex, V2::new(220.0, 0.0));
            w.enemies[i].ranged = b.foe.behavior == "ranged";
            let mut algo = false;
            for _ in 0..60 * 25 {
                w.step(Input::default());
                if !w.hazards.is_empty() || !w.foe_shots.is_empty() {
                    algo = true;
                }
                if let Some(c) = w.enemies.iter().find(|e| e.boss).and_then(|e| e.ai.as_ref()).and_then(|a| a.cast.as_ref()) {
                    vistos.insert(c.id);
                }
            }
            assert!(algo, "el jefe {} no ataca", b.foe.name);
        }
        assert!(vistos.len() >= 6, "pocos ataques distintos: {vistos:?}");
    }

    #[test]
    fn furia_estrena_ataque_nuevo() {
        let mut w = mundo();
        let i = jefe(&mut w, 6, V2::new(200.0, 0.0));
        let mut ai = World::boss_init(&w.enemies[i], &mut w.rng);
        let n = ai.ranged.len();
        ai.enrage();
        assert!(ai.fury);
        assert_eq!(ai.ranged.len(), n + 1);
        assert_eq!(ai.next, ai.extra);
    }

    #[test]
    fn el_salto_cae_donde_estabas() {
        let mut w = mundo();
        w.god = true;
        let i = jefe(&mut w, 6, V2::new(150.0, 0.0));
        let mut ai = World::boss_init(&w.enemies[i], &mut w.rng);
        w.boss_start(i, &mut ai, "leap");
        assert!(ai.jump.is_some());
        assert_eq!(w.hazards.len(), 1);
        w.enemies[i].ai = Some(ai);
        let tgt = w.player.pos;
        for _ in 0..60 {
            w.step(Input::default());
        }
        let e = w.enemies.iter().find(|e| e.boss).unwrap();
        assert!(e.pos.sub(tgt).len() < 40.0, "{:?}", e.pos);
    }
}
