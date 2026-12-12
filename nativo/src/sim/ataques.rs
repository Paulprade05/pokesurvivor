//! Los ataques del jugador por familias, como `systems/combat.js` y `entities/projectile.js` de la web.
//!
//! Cada ataque se «hornea» a su nivel con los pasivos (Amplitud, Persistencia, Réplica, Propulsión: las reglas
//! `PASSIVE_RULES` de moves.js) y se lanza según su familia (`kind`): disparos, rayos, cadenas, bumeranes,
//! minas, meteoros, torretas, remolinos, columnas, agujas, aliados, aves, charcos, lluvias...
//! Lo que se queda en el mapa un rato vive en `World::fields` (los `fields` de combat.js).
//! Fuera de momento: las mecánicas propias de cada ataque (`MECH[id]`, «ataques únicos») y las evoluciones.

use super::*;
use std::rc::Rc;

/// Un ataque listo para lanzar: sus números con los pasivos y cuánto pega cada golpe.
#[derive(Clone, Debug)]
pub struct Cast {
    pub id: String,
    pub kind: String,
    pub typ: String,
    pub cat: String,
    pub anchor: String,
    pub mode: String,
    pub stat: String,
    pub st: MoveStats,
    /// Daño de un golpe: dmg × ataque del Pokémon (atkFor, con danzas) × Potencia.
    pub dmg: f32,
    /// Evolucionado (m.evolved): su mecánica única cambia.
    pub evolved: bool,
    /// Golpe de segunda (sub3 de la web): no vuelve a llamar a los ganchos de su mecánica.
    pub sub: bool,
    /// Los números de su mecánica única (wave, conf, lift...).
    pub x: Rc<crate::datos::Xn>,
}

impl Cast {
    /// Un número de su mecánica (o `d`).
    pub fn num(&self, k: &str, d: f32) -> f32 {
        self.x.get(k).and_then(|v| v.first().copied()).unwrap_or(d)
    }
    /// El elemento `i` de una lista de su mecánica (o `d`).
    pub fn arr(&self, k: &str, i: usize, d: f32) -> f32 {
        self.x.get(k).and_then(|v| v.get(i).copied()).unwrap_or(d)
    }
    /// El mismo ataque sin sus ganchos (sub3).
    pub fn sub3(&self) -> Rc<Cast> {
        Rc::new(Cast { sub: true, ..self.clone() })
    }
    /// El mismo ataque con otro tipo (asType).
    pub fn as_type(&self, t: &str) -> Rc<Cast> {
        Rc::new(Cast { typ: t.to_string(), ..self.clone() })
    }
}

/// Distancia entre ondas de un terremoto (QSTEP).
const QSTEP: f32 = 34.0;
/// Caja de «una pantalla» del barrido (WIPE_W × WIPE_H) y de la lluvia (RAIN_W × RAIN_H).
pub(super) const WIPE_W: f32 = 400.0;
pub(super) const WIPE_H: f32 = 260.0;
const RAIN_W: f32 = 300.0;
const RAIN_H: f32 = 260.0;
/// Los que buscan un enemigo a tiro para lanzarse (TARGETED).
const TARGETED: [&str; 19] = [
    "melee", "beam", "projectile", "boomerang", "chain", "meteor", "dash", "cone", "homing", "bounce", "charge", "spin", "quake", "vortex", "shove", "stun", "lob",
    "cross", "ricochet",
];
/// Los que sólo esperan a que haya alguno cerca (AMBIENT).
const AMBIENT: [&str; 6] = ["knife", "sweep", "ally", "wings", "puddle", "dusting"];
/// Todas las familias que se lanzan aquí (las 35 de la web).
pub const FAMILIES: [&str; 35] = [
    "projectile", "homing", "bounce", "nova", "cone", "melee", "beam", "charge", "orbit", "aura", "buff", "boomerang", "chain", "mine", "meteor", "turret", "dash",
    "trail", "spin", "quake", "vortex", "shove", "stun", "lob", "knife", "cross", "column", "sweep", "ricochet", "wipe", "ward", "ally", "wings", "puddle", "dusting",
];

/// Órbita: el orbe gira alrededor del jugador (ángulo, radio, velocidad en rad/s).
#[derive(Clone, Debug)]
pub struct Orb {
    pub oa: f32,
    pub orad: f32,
    pub ospeed: f32,
}

/// Un disparo del jugador (G.Projectiles de la web, con todas sus variantes).
#[derive(Clone, Debug)]
pub struct Shot {
    /// Objetos del mapa que ya ha golpeado (índices).
    pub phits: Vec<u32>,
    pub pos: V2,
    pub prev: V2,
    pub vel: V2,
    pub t: f32,
    pub life: f32,
    pub dmg: f32,
    pub r: f32,
    pub c: Rc<Cast>,
    pub pierce: i32,
    pub hit: Vec<u32>,
    pub homing: f32,
    /// Bumerán: a los `boom` s se da la vuelta y vuelve a ti a `bsp`.
    pub boom: f32,
    pub back: bool,
    pub bsp: f32,
    /// Parábola: cae con gravedad; `air`: las paredes no lo paran.
    pub grav: f32,
    pub air: bool,
    /// Aspas: la velocidad gira `curl` rad/s.
    pub curl: f32,
    /// Lluvia: vaivén a los lados.
    pub sway: Option<f32>,
    /// Carambola: rebota en una caja de ±200 alrededor de ti y vuelve a golpear cada `rehit` s.
    pub ricochet: bool,
    pub spd: f32,
    pub rehit: f32,
    pub log: Vec<(u32, f32)>,
    /// Rebotes a otro enemigo (familia bounce).
    pub bounce: i32,
    pub orb: Option<Orb>,
    pub knock: f32,
    /// Marcas (mech.rs F_*: ya pasó por un Campo Psíquico...).
    pub flags: u8,
    /// Lo que lleva por su mecánica única (pp) y si ya se le ha puesto.
    pub mx: Option<super::mech::MxShot>,
    pub mx_init: bool,
}

impl Shot {
    pub fn new(c: &Rc<Cast>, pos: V2, vel: V2, life: f32) -> Self {
        Shot {
            pos,
            prev: pos,
            vel,
            t: 0.0,
            life,
            dmg: c.dmg,
            r: c.st.size.max(3.0),
            c: c.clone(),
            pierce: c.st.pierce as i32,
            hit: vec![],
            homing: c.st.homing,
            boom: 0.0,
            back: false,
            bsp: 0.0,
            grav: 0.0,
            air: false,
            curl: 0.0,
            sway: None,
            ricochet: false,
            spd: 0.0,
            rehit: 0.5,
            log: vec![],
            phits: vec![],
            bounce: c.st.bounce as i32,
            orb: None,
            knock: c.st.knock,
            flags: 0,
            mx: None,
            mx_init: false,
        }
    }
}

/// Un ave de las «wings» y una bomba que cae.
#[derive(Clone, Debug)]
pub struct Bird {
    pub a: f32,
    pub dir: f32,
    pub next: f32,
}
#[derive(Clone, Debug)]
pub struct Bomb {
    pub from: V2,
    pub to: V2,
    pub t: f32,
}

/// Lo que se queda en el mapa un rato (los `fields` de combat.js).
#[derive(Clone, Debug)]
pub enum FieldKind {
    Mine { arm: f32 },
    Meteor { fall: f32 },
    Turret { shot_t: f32 },
    Patch { tick: f32 },
    Charge { at: f32 },
    Spin { n: i32, next: f32, a: f32 },
    Quake { dir: V2, i: i32, n: i32, next: f32 },
    Vortex { tick: f32, pull: f32 },
    StunZone { delay: f32 },
    Burst { a: f32, n: i32, i: i32, next: f32, every: f32 },
    Column { follow: bool, n: i32, w: f32, h: f32, hl: f32, k: i32 },
    Sweep { a: f32, n: i32, logs: Vec<Vec<(u32, f32)>> },
    Wipe { exec: bool, delay: f32, marked: Vec<u32>, done: bool },
    Ally { vel: V2, tgt: Option<u32>, look: f32, wa: f32, log: Vec<(u32, f32)> },
    Wings { birds: Vec<Bird>, bombs: Vec<Bomb> },
    Flask { from: V2, to: V2, fall: f32 },
    /// x: Voto Fuego ya reaccionó (1 Planta, 2 Agua).
    Puddle { tick: f32, r0: f32, x: u8 },
    Shower { left: i32, k: i32, every: f32, next: f32 },
    /// Campo propio de un ataque único (mech.rs).
    Mx(super::mech::MxF),
}

#[derive(Clone, Debug)]
pub struct Field {
    pub kind: FieldKind,
    pub pos: V2,
    pub t: f32,
    /// Vida en s (0: la decide su familia).
    pub life: f32,
    pub r: f32,
    pub dmg: f32,
    pub c: Rc<Cast>,
    pub gone: bool,
}

/// Algo que se ve un momento (los G.FX de la web, sólo para dibujar).
#[derive(Clone, Debug)]
pub enum FxKind {
    /// Aro que crece de r0 a r.
    Ring { r0: f32, r: f32 },
    /// Golpe en arco: radio, dirección y ancho del arco.
    Arc { r: f32, dir: f32, arc: f32 },
    /// Rayo de `a` a `b` con grosor.
    Line { b: V2, w: f32 },
}
#[derive(Clone, Debug)]
pub struct Fx {
    pub kind: FxKind,
    pub pos: V2,
    pub t: f32,
    pub life: f32,
    pub typ: String,
}

/// Figuras sencillas para que win.rs dibuje campos, escudos y destellos sin saber de familias.
#[derive(Clone, Debug)]
pub enum Look {
    Disc { pos: V2, r: f32 },
    Ring { pos: V2, r: f32, w: f32 },
    Rect { pos: V2, hw: f32, hh: f32 },
    Line { a: V2, b: V2, w: f32 },
    Arc { pos: V2, r: f32, dir: f32, arc: f32 },
}

/// Un potenciador (Danza Espada, Agilidad...): por estadística y origen, con sus cargas y lo que le queda.
#[derive(Clone, Debug)]
pub struct Buff {
    pub stat: String,
    pub src: String,
    pub n: u32,
    pub amount: f32,
    pub t: f32,
}

fn damp(a: f32, b: f32, rate: f32, dt: f32) -> f32 {
    b + (a - b) * (-rate * dt).exp()
}

/// ¿Está el ángulo de (p → q) a menos de `half` de `aim`?
pub(super) fn in_arc(p: V2, q: V2, aim: f32, half: f32) -> bool {
    let a = q.sub(p).angle();
    ((a - aim + PI * 3.0).rem_euclid(TAU) - PI).abs() <= half
}

/// Distancia² del punto c al segmento a-b.
pub fn seg_dist2(a: V2, b: V2, c: V2) -> f32 {
    let d = b.sub(a);
    let l2 = d.x * d.x + d.y * d.y;
    let t = if l2 > 0.0 { (((c.x - a.x) * d.x + (c.y - a.y) * d.y) / l2).clamp(0.0, 1.0) } else { 0.0 };
    let q = a.add_scaled(d, t).sub(c);
    q.x * q.x + q.y * q.y
}

impl Player {
    /// Lo que suman los potenciadores de una estadística (n × amount de cada origen).
    pub fn buff_k(&self, stat: &str) -> f32 {
        self.buffs.iter().filter(|b| b.stat == stat && b.n > 0).map(|b| b.n as f32 * b.amount).sum()
    }
    pub(super) fn add_buff(&mut self, stat: &str, amount: f32, dur: f32, stacks: u32, src: &str) {
        if !["atk", "patk", "satk", "spd", "def", "regen"].contains(&stat) {
            return;
        }
        if let Some(b) = self.buffs.iter_mut().find(|b| b.stat == stat && b.src == src) {
            b.amount = amount;
            b.n = (b.n + 1).min(stacks.max(1));
            b.t = dur;
        } else {
            self.buffs.push(Buff { stat: stat.into(), src: src.into(), n: 1, amount, t: dur });
        }
    }
    pub fn tick_buffs(&mut self) {
        for b in &mut self.buffs {
            b.t -= DT;
        }
        self.buffs.retain(|b| b.t > 0.0);
    }
}

impl World {
    /// El ataque `i` del jugador hecho a su nivel con los pasivos (G.Moves.bake sin evolución ni rareza).
    pub fn baked(&self, i: usize) -> Option<Cast> {
        let om = self.player.moves.get(i)?;
        let m = self.datos.mv(&om.id)?;
        let (base, x) = match (&m.evo, om.evolved) {
            (Some(e), true) => (e.st, e.x.clone()),
            _ => (*m.lvls.get(om.lvl.max(1) as usize - 1)?, m.xl.get(om.lvl.max(1) as usize - 1).cloned().unwrap_or_default()),
        };
        let mut st = base;
        // Rareza de las cartas de cada nivel (G.Moves.instance con rr): lo que de más sube cada carta.
        let lv = om.lvl.max(1) as usize;
        for (i, &r) in om.rr.iter().enumerate().take(lv - 1) {
            let Some(um) = m.up_m.get(i) else { continue };
            if r == 0 {
                continue;
            }
            let big = crate::sim::up_mods(&self.datos, um, r);
            for (k, v) in &big {
                let base_v = um.iter().find(|(a, _)| a == k).map(|(_, x)| *x);
                let Some(f) = st.key_mut(k) else { continue };
                if self.datos.mv_mult.iter().any(|x| x == k) {
                    let b = base_v.unwrap_or(1.0);
                    if b != 0.0 {
                        *f *= v / b;
                    }
                } else if self.datos.mv_add.iter().any(|x| x == k) {
                    *f += v - base_v.unwrap_or(0.0);
                }
            }
        }
        let p = &self.player;
        let (a, d, s, n) = (p.area(), p.dur_k(), p.pspd_k(), p.n("amt"));
        if let Some(r) = self.datos.pass_rules.get(&m.kind) {
            let mut mul = |keys: &Vec<String>, k: f32| {
                for key in keys {
                    if let Some(v) = st.key_mut(key) {
                        *v *= k;
                    }
                }
            };
            mul(&r.a, a);
            mul(&r.ah, 1.0 + (a - 1.0) / 2.0);
            mul(&r.d, d);
            mul(&r.s, s);
            mul(&r.s2, s * s);
            mul(&r.si, 1.0 / s);
            if r.n > 0.0 && n > 0.0 {
                st.count += r.n * n;
            }
        }
        // Tope: como mucho EXTRA_MAX más de lo que lanza a su nivel.
        let lvl_count = m.lvls.get(om.lvl.max(1) as usize - 1).map(|l| l.count).unwrap_or(base.count);
        st.count = st.count.min(lvl_count + self.datos.extra_max);
        // Más PP (vitamina): sin ese tope.
        if om.pp > 0 {
            if let Some(r) = self.datos.pass_rules.get(&m.kind).filter(|r| r.n > 0.0) {
                st.count += r.n * om.pp as f32;
            }
        }
        let dmg = st.dmg * self.atk_for(&m.cat) * p.atk_mul() * p.over_k(i);
        Some(Cast {
            id: m.id.clone(),
            kind: m.kind.clone(),
            typ: m.typ.clone(),
            cat: m.cat.clone(),
            anchor: m.anchor.clone(),
            mode: m.mode.clone(),
            stat: m.stat.clone(),
            st,
            dmg,
            evolved: om.evolved && m.evo.is_some(),
            sub: false,
            x,
        })
    }

    /// Hasta dónde llega un ataque para lanzarse (combat.js reach).
    fn reach(c: &Cast) -> f32 {
        if let Some(r) = Self::mech_reach(c) {
            return r;
        }
        let s = &c.st;
        match c.kind.as_str() {
            "melee" => s.radius + 30.0,
            "beam" => s.radius + 20.0,
            "boomerang" => s.radius + 40.0,
            "chain" => 280.0,
            "meteor" => 340.0,
            "dash" => s.radius + 60.0,
            "cone" | "knife" | "cross" => s.speed * s.life + 30.0,
            "spin" | "shove" | "charge" => s.radius + 20.0,
            "quake" => s.count.floor() * QSTEP + s.radius,
            "vortex" | "stun" => 300.0,
            "lob" => 360.0,
            "column" => {
                if c.anchor == "target" { 300.0 } else { s.height / 2.0 + 40.0 }
            }
            "sweep" => s.radius + 30.0,
            "ricochet" => 400.0,
            "ally" => 320.0,
            "wings" => (if s.ring > 0.0 { s.ring } else { 150.0 }) + 120.0,
            "puddle" => if s.range > 0.0 { s.range } else { 260.0 },
            "dusting" => 420.0,
            "wipe" => WIPE_W,
            "ward" => f32::INFINITY,
            _ => 520.0,
        }
    }

    /// El enemigo vivo más cercano a `p` a menos de `max` (índice).
    pub fn nearest(&self, p: V2, max: f32) -> Option<usize> {
        let mut best = None;
        let mut bd = max * max;
        for (i, e) in self.enemies.iter().enumerate() {
            if e.hp <= 0.0 {
                continue;
            }
            let d = e.pos.sub(p);
            let d2 = d.x * d.x + d.y * d.y;
            if d2 < bd {
                bd = d2;
                best = Some(i);
            }
        }
        best
    }

    /// Índices de los enemigos vivos cuyo cuerpo toca el círculo (como queryCircle, que cuenta su radio).
    fn in_circle(&self, p: V2, r: f32) -> Vec<usize> {
        self.enemies.iter().enumerate().filter(|(_, e)| e.hp > 0.0 && e.pos.sub(p).len() <= r + e.r).map(|(i, _)| i).collect()
    }

    pub(super) fn rand(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.rng.next_f32()
    }

    /// Un golpe del ataque `c` al enemigo `ei` (combat.js hit): tipo, defensa, crítico, estados y empujón.
    pub fn hit(&mut self, ei: usize, dmg: f32, c: &Cast, dir: V2, knock: f32) -> f32 {
        let datos = self.datos.clone();
        let wxk = self.wx_mult(&c.typ);
        let crit = std::mem::take(&mut self.force_crit) || self.rng.next_f32() < self.player.crit() + self.coins.len() as f32 * 0.02 + self.rainbow_crit() + self.items_crit(&c.typ);
        let cm = self.player.crit_mul() + self.ab.fx.as_ref().map_or(0.0, |f| if f.crit_mul > 0.0 { f.crit_mul - crate::sim::CRIT_MUL } else { 0.0 });
        let now = self.time;
        let e = &mut self.enemies[ei];
        if e.hp <= 0.0 {
            return 0.0;
        }
        let tk = datos.type_mult(&c.typ, &e.types);
        let tk = if e.legend { tk.powf(0.5) } else { tk };
        let base = dmg * tk * wxk * e.taken(&c.cat);
        // Estados (hitPre): empapado, congelado (×1,5 y se rompe), dormido (un golpe fuerte lo despierta ×1,25).
        let mut k = 1.0;
        let mut wet = false;
        let mut ended: Vec<super::estados::K> = vec![];
        if let Some(s) = e.sts.as_mut() {
            use super::estados::K;
            if s.has(K::Wet) {
                wet = true;
                if c.typ == "electric" {
                    k *= 1.4;
                } else if c.typ == "fire" {
                    k *= 0.6;
                    s.s[K::Wet as usize] = None;
                }
            }
            if s.get(K::Freeze).is_some_and(|f| f.age > 0.25) {
                k *= 1.5;
                ended.push(K::Freeze);
            }
            if s.has(K::Sleep) && base * k > 0.15 * e.hp_max {
                k *= 1.25;
                ended.push(K::Sleep);
            }
        }
        for kk in ended {
            self.enemies[ei].st.stun_t = 0.0;
            self.st_end(ei, kk);
        }
        let mut crit = crit;
        // Marca X: el siguiente golpe, crítico seguro.
        if self.enemies[ei].st_has(super::estados::K::MarkX) {
            crit = true;
            self.st_end(ei, super::estados::K::MarkX);
        }
        self.last_hit = Some(self.enemies[ei].id);
        // Cambio de Marcha y el crítico seguro de Maquinación.
        k *= self.gear_k() * self.efield_k(c, ei) * self.items_out(&c.typ, ei) * self.ab_out(c, ei);
        crit = crit || self.plan_crit(c);
        if !c.sub {
            k *= self.mech_k(c, ei, base * k);
            let x = self.mech_crit(c, ei);
            crit = crit || x >= 1.0 || (x > 0.0 && self.rng.next_f32() < x);
        }
        // Potencia Bruta: sin estados ni empujones; Dicha: el doble (combat.js statusK).
        let sk = self.ab.fx.as_ref().map_or(1.0, |f| if f.sheer { 0.0 } else if f.serene { 2.0 } else { 1.0 });
        let knock = if sk > 0.0 { knock } else { 0.0 };
        let st2;
        let st = if sk == 1.0 {
            &c.st
        } else {
            let mut x = c.st.clone();
            x.burn *= sk;
            x.poison *= sk;
            x.slow = (x.slow * sk).min(0.8);
            st2 = x;
            &st2
        };
        let e = &mut self.enemies[ei];
        let raw = base * k * if crit { cm } else { 1.0 };
        hit_enemy(e, raw, now, st);
        self.last_dmg = raw;
        let e = &mut self.enemies[ei];
        let id = e.id;
        if knock > 0.0 && !e.boss && dir.len() > 0.0 {
            e.kv = e.kv.add_scaled(dir.norm(), knock);
        }
        self.note_dmg(id, raw);
        if !self.player.items.is_empty() {
            self.items_bell(raw);
            if !c.sub {
                self.items_hit(ei);
            }
        }
        if !c.sub && ei < self.enemies.len() {
            self.ab_hit(ei, c);
        }
        // Hielo sobre empapado: congela.
        if c.typ == "ice" && wet && sk > 0.0 && self.enemies[ei].st_has(super::estados::K::Wet) && self.enemies[ei].hp > 0.0 {
            self.st_add(ei, super::estados::K::Freeze, 0.9, 0.0, Default::default());
        }
        if !c.sub && !self.in_shot {
            self.mech_after(c, ei, raw, crit);
        }
        match self.type_at.get_mut(c.typ.as_str()) {
            Some(t) => *t = now,
            None => {
                self.type_at.insert(c.typ.clone(), now);
            }
        }
        // Planta o Agua sobre un mar de Voto Fuego.
        if c.typ == "grass" || c.typ == "water" {
            let at = self.enemies[ei].pos;
            self.pledge_at(at, &c.typ);
        }
        raw
    }

    /// Daño a todo lo que hay en el círculo (blast).
    fn blast(&mut self, pos: V2, r: f32, dmg: f32, c: &Cast) {
        for ei in self.in_circle(pos, r) {
            let d = self.enemies[ei].pos.sub(pos);
            self.hit(ei, dmg, c, d, c.st.knock);
        }
        self.props_area(pos, r, dmg);
    }

    pub(super) fn fx(&mut self, kind: FxKind, pos: V2, life: f32, typ: &str) {
        if self.fx.len() < 400 {
            self.fx.push(Fx { kind, pos, t: 0.0, life, typ: typ.to_string() });
        }
    }

    fn field(&mut self, kind: FieldKind, pos: V2, life: f32, r: f32, c: &Rc<Cast>) {
        self.fields.push(Field { kind, pos, t: 0.0, life, r, dmg: c.dmg, c: c.clone(), gone: false });
    }

    /// Deja sólo los `keep` más nuevos de una familia y ataque.
    fn trim_old(&mut self, family: fn(&FieldKind) -> bool, id: &str, keep: usize) {
        let mut k = 0;
        for f in self.fields.iter_mut().rev() {
            if f.gone || f.c.id != id || !family(&f.kind) {
                continue;
            }
            k += 1;
            if k > keep {
                f.gone = true;
            }
        }
    }

    /// Escudos llenos de un ataque de la familia ward.
    fn ward_max(c: &Cast) -> u32 {
        (c.st.count as u32).max(1)
    }

    /// ¿Merece la pena el barrido? 4 enemigos o un jefe en la caja.
    fn wipe_worth(&self) -> bool {
        let p = self.player.pos;
        let mut n = 0;
        for e in &self.enemies {
            if e.hp <= 0.0 || (e.pos.x - p.x).abs() > WIPE_W || (e.pos.y - p.y).abs() > WIPE_H {
                continue;
            }
            n += 1;
            if e.boss || n >= 4 {
                return true;
            }
        }
        false
    }

    /// Cada paso: recargas y lanzamientos de los ataques del jugador (combat.js tick / tickMove).
    pub fn use_moves(&mut self) {
        self.tick_pl3();
        // Hacia dónde apunta: al más cercano; sin nadie, hacia donde mira.
        let pp = self.player.pos;
        self.player.aim = match self.nearest(pp, 520.0) {
            Some(i) => self.enemies[i].pos.sub(pp).angle(),
            None => self.player.face.angle(),
        };
        self.sync_slots();
        if self.player.swap_lock > 0.0 {
            self.player.swap_lock -= DT;
        }
        let act: Vec<usize> = self.player.active_group().to_vec();
        for i in 0..self.player.moves.len() {
            let Some(c) = self.baked(i) else { continue };
            // Sólo el hueco activo: los demás recargan (y Frío Polar actúa esté donde esté: M.idle).
            if !act.contains(&i) {
                if self.player.moves[i].cd > 0.0 {
                    self.player.moves[i].cd -= DT;
                }
                if c.id == "freeze-dry" {
                    self.mech_tick(&c);
                }
                continue;
            }
            self.mech_tick(&c);
            if c.kind == "orbit" && c.id != "fire-spin" {
                let c = self.mech_orbit(c);
                self.orbit(&c);
                if c.id == "gust" {
                    self.gust_reflect(&c);
                }
                if c.id == "ancient-power" {
                    self.ancient_orbs(&c);
                }
                self.petal_dance(&c);
                continue;
            }
            if c.kind == "ward" && self.player.moves[i].charges >= Self::ward_max(&c) {
                self.player.moves[i].cd = 0.0;
                continue;
            }
            self.player.moves[i].cd -= DT;
            if self.player.moves[i].cd > 0.0 {
                continue;
            }
            if !self.mech_ready(&c) {
                self.player.moves[i].cd = 0.05;
                continue;
            }
            if c.kind == "wipe" && !self.wipe_worth() {
                self.player.moves[i].cd = 0.5;
                continue;
            }
            let reach = Self::reach(&c);
            let targeted = TARGETED.contains(&c.kind.as_str()) || c.id == "fire-spin" || (c.kind == "column" && c.anchor == "target");
            let ambient = AMBIENT.contains(&c.kind.as_str()) || (c.kind == "column" && c.anchor != "target");
            let saved = self.player.aim;
            let mut target = None;
            if targeted {
                match self.nearest(pp, reach) {
                    Some(t) => {
                        target = Some(t);
                        self.player.aim = self.enemies[t].pos.sub(pp).angle();
                    }
                    None => {
                        self.player.moves[i].cd = 0.05;
                        continue;
                    }
                }
            } else if ambient && self.nearest(pp, reach).is_none() {
                self.player.moves[i].cd = 0.05;
                continue;
            }
            if c.kind == "knife" {
                self.player.aim = self.knife_aim(reach);
            }
            let cd = self.cooldown(&c);
            self.player.moves[i].cd = cd;
            self.orb_cost(&c.kind);
            if let Some(k) = crate::audio::shot_kind(&c.kind) {
                self.sounds.push(crate::audio::Sfx::shot(k, &c.typ));
            }
            self.run(i, Rc::new(c), target, cd);
            self.player.aim = saved;
        }
        self.tick_fields();
        self.move_shots();
        for f in &mut self.fx {
            f.t += DT;
        }
        self.fx.retain(|f| f.t < f.life);
    }

    /// Lanza un ataque que no está en tus huecos (el movimiento Z) con su propia recarga `cd`, como los de siempre.
    pub(super) fn fire_extra(&mut self, c: Cast, cd: &mut f32) {
        *cd -= DT;
        if *cd > 0.0 {
            return;
        }
        if !self.mech_ready(&c) {
            *cd = 0.05;
            return;
        }
        let pp = self.player.pos;
        let reach = Self::reach(&c);
        let targeted = TARGETED.contains(&c.kind.as_str()) || (c.kind == "column" && c.anchor == "target");
        let ambient = AMBIENT.contains(&c.kind.as_str()) || (c.kind == "column" && c.anchor != "target");
        let saved = self.player.aim;
        let mut target = None;
        if targeted {
            match self.nearest(pp, reach) {
                Some(t) => {
                    target = Some(t);
                    self.player.aim = self.enemies[t].pos.sub(pp).angle();
                }
                None => {
                    *cd = 0.05;
                    return;
                }
            }
        } else if ambient && self.nearest(pp, reach).is_none() {
            *cd = 0.05;
            return;
        }
        let k = self.cooldown(&c);
        *cd = k;
        if let Some(sk) = crate::audio::shot_kind(&c.kind) {
            self.sounds.push(crate::audio::Sfx::shot(sk, &c.typ));
        }
        self.run(usize::MAX, Rc::new(c), target, k);
        self.player.aim = saved;
    }

    pub(super) fn cooldown(&self, c: &Cast) -> f32 {
        let min = if c.st.cd_min > 0.0 { c.st.cd_min } else { 0.05 };
        let st = match self.ab.fx.as_ref() {
            Some(f) if f.status_cd > 0.0 && (c.kind == "buff" || c.kind == "ward") => f.status_cd,
            _ => 1.0,
        };
        (c.st.cd * self.player.cd_mul() * st).max(min)
    }

    /// Ráfaga: hacia donde andas, o al enemigo más cercano en ese lado.
    fn knife_aim(&self, reach: f32) -> f32 {
        let p = &self.player;
        let ma = p.face.angle();
        let mut best = None;
        let mut bd = reach * reach;
        for e in &self.enemies {
            if e.hp <= 0.0 || !in_arc(p.pos, e.pos, ma, 0.8) {
                continue;
            }
            let d = e.pos.sub(p.pos);
            let d2 = d.x * d.x + d.y * d.y;
            if d2 < bd {
                bd = d2;
                best = Some(d.angle());
            }
        }
        best.unwrap_or(ma)
    }

    /// Lanza el ataque según su familia (combat.js run).
    fn run(&mut self, i: usize, c: Rc<Cast>, target: Option<usize>, cd: f32) {
        // Ataque único: su mecánica en vez de (o además de) su familia.
        if self.mech_cast(&c, target) == Some(true) {
            return;
        }
        let pp = self.player.pos;
        let aim = self.player.aim;
        let s = c.st;
        let typ = c.typ.clone();
        match c.kind.as_str() {
            "projectile" | "homing" | "bounce" => {
                let n = (s.count as i32).max(1);
                for k in 0..n {
                    let off = if n == 1 { 0.0 } else { (k as f32 / (n - 1) as f32 - 0.5) * s.spread * n as f32 };
                    let a = aim + off + self.rand(-0.03, 0.03);
                    let sh = Shot::new(&c, pp.add_scaled(V2::from_angle(a), 3.0), V2::from_angle(a).scale(s.speed), s.life);
                    self.shots.push(sh);
                }
            }
            "nova" => {
                let n = (s.count as i32).max(3);
                for k in 0..n {
                    let a = k as f32 / n as f32 * TAU + self.rand(-0.06, 0.06);
                    let sh = Shot::new(&c, pp.add_scaled(V2::from_angle(a), 3.0), V2::from_angle(a).scale(s.speed), s.life);
                    self.shots.push(sh);
                }
                self.fx(FxKind::Ring { r0: PLAYER_R, r: PLAYER_R * 4.0 }, pp, 0.3, &typ);
            }
            "cone" => {
                let n = (s.count as i32).max(2);
                let arc = if s.arc > 0.0 { s.arc } else { 0.9 };
                for k in 0..n {
                    let a = aim + (k as f32 / (n - 1) as f32 - 0.5) * arc + self.rand(-0.05, 0.05);
                    let sp = s.speed * self.rand(0.85, 1.1);
                    let life = s.life * self.rand(0.85, 1.05);
                    let sh = Shot::new(&c, pp.add_scaled(V2::from_angle(a), 4.0), V2::from_angle(a).scale(sp), life);
                    self.shots.push(sh);
                }
            }
            "melee" => {
                let half = s.arc.min(TAU) / 2.0;
                for ei in self.in_circle(pp, s.radius) {
                    let ep = self.enemies[ei].pos;
                    if in_arc(pp, ep, aim, half) {
                        self.hit(ei, c.dmg, &c, ep.sub(pp), s.knock);
                    }
                }
                self.props_area(pp, s.radius, c.dmg);
                self.fx(FxKind::Arc { r: s.radius, dir: aim, arc: s.arc.min(TAU) }, pp, 0.18, &typ);
            }
            "beam" => self.beam(&c, aim),
            "aura" => {
                let mut healed = 0.0;
                for ei in self.in_circle(pp, s.radius) {
                    let d = self.enemies[ei].pos.sub(pp);
                    self.hit(ei, c.dmg, &c, d, 0.0);
                    healed += s.drain;
                }
                if healed > 0.0 {
                    self.player.hp = (self.player.hp + healed.min(6.0)).min(self.player.hp_max);
                }
                self.props_area(pp, s.radius, c.dmg);
                self.fx(FxKind::Ring { r0: s.radius * 0.5, r: s.radius }, pp, 0.28, &typ);
            }
            "buff" => {
                let dur = s.dur;
                self.player.add_buff(&c.stat, s.amount, dur, s.stacks as u32, &c.id);
                self.fx(FxKind::Ring { r0: PLAYER_R * 2.4, r: PLAYER_R * 1.1 }, pp, 0.35, &typ);
            }
            "boomerang" => {
                let n = (s.count as i32).max(1);
                let spread = if s.spread > 0.0 { s.spread } else { 0.5 };
                let out = s.radius / s.speed.max(1.0);
                for k in 0..n {
                    let a = aim + if n == 1 { 0.0 } else { (k as f32 / (n - 1) as f32 - 0.5) * spread * (n.min(3) as f32) };
                    let mut sh = Shot::new(&c, pp, V2::from_angle(a).scale(s.speed), out * 4.0 + 1.5);
                    sh.pierce = 999;
                    sh.boom = out;
                    sh.bsp = s.speed * 1.1;
                    self.shots.push(sh);
                }
            }
            "chain" => self.chain(&c, target),
            "mine" => {
                let n = (s.count as i32).max(1);
                for _ in 0..n {
                    let a = self.rand(0.0, TAU);
                    let d = if n == 1 { 0.0 } else { self.rand(18.0, 46.0) };
                    let p = V2::new(pp.x + a.cos() * d, pp.y + a.sin() * d * 0.8);
                    let life = if s.dur > 0.0 { s.dur } else { 7.0 };
                    self.field(FieldKind::Mine { arm: 0.35 }, p, life, s.radius, &c);
                }
                let keep = (4 + n * 2) as usize;
                self.trim_old(|k| matches!(k, FieldKind::Mine { .. }), &c.id, keep);
            }
            "meteor" => {
                let n = (s.count as i32).max(1);
                let mut near = self.in_circle(pp, Self::reach(&c));
                for k in (1..near.len()).rev() {
                    let j = self.rng.below(k + 1);
                    near.swap(k, j);
                }
                let fall = 0.5 / self.player.pspd_k();
                for k in 0..n as usize {
                    let p = match near.get(k) {
                        Some(&ei) => {
                            let e = self.enemies[ei].pos;
                            V2::new(e.x + self.rand(-8.0, 8.0), e.y + self.rand(-6.0, 6.0))
                        }
                        None => V2::new(pp.x + self.rand(-140.0, 140.0), pp.y + self.rand(-110.0, 110.0)),
                    };
                    self.field(FieldKind::Meteor { fall }, p, 0.0, s.radius, &c);
                    let f = self.fields.last_mut().unwrap();
                    f.t = -(k as f32) * 0.09;
                }
            }
            "turret" => {
                let a = aim + PI + self.rand(-0.6, 0.6);
                let p = V2::new(pp.x + a.cos() * 26.0, pp.y + a.sin() * 20.0);
                let life = if s.dur > 0.0 { s.dur } else { 6.0 };
                self.field(FieldKind::Turret { shot_t: 0.3 }, p, life, s.size.max(6.0), &c);
                self.trim_old(|k| matches!(k, FieldKind::Turret { .. }), &c.id, (s.count as usize).max(1));
            }
            "dash" => self.dash(&c, aim),
            "trail" => {
                // Parado no deja uno nuevo encima del anterior (sólo cuando ya lleva un segundo).
                let last = self.fields.iter().rev().find(|f| !f.gone && f.c.id == c.id && matches!(f.kind, FieldKind::Patch { .. }));
                if let Some(l) = last {
                    if l.pos.sub(pp).len() < s.radius * 0.9 && l.t < 1.0 {
                        return;
                    }
                }
                let life = if s.dur > 0.0 { s.dur } else { 3.0 };
                self.field(FieldKind::Patch { tick: 0.0 }, pp, life, s.radius, &c);
                self.trim_old(|k| matches!(k, FieldKind::Patch { .. }), &c.id, 18);
            }
            "charge" => {
                let at = if s.charge > 0.0 { s.charge } else { 0.75 };
                self.field(FieldKind::Charge { at }, pp, 0.0, 0.0, &c);
                self.fx(FxKind::Ring { r0: PLAYER_R * 3.2, r: PLAYER_R * 0.8 }, pp, at, &typ);
            }
            "spin" => self.field(FieldKind::Spin { n: (s.count as i32).max(1), next: 0.0, a: aim }, pp, 0.0, s.radius, &c),
            "quake" => self.field(FieldKind::Quake { dir: V2::from_angle(aim), i: 0, n: (s.count as i32).max(1), next: 0.0 }, pp, 0.0, s.radius, &c),
            "vortex" => {
                let p = target.map(|t| self.enemies[t].pos).unwrap_or(V2::new(pp.x + aim.cos() * 120.0, pp.y + aim.sin() * 100.0));
                let life = if s.dur > 0.0 { s.dur } else { 2.6 };
                let pull = if s.pull > 0.0 { s.pull } else { 140.0 };
                self.field(FieldKind::Vortex { tick: 0.15, pull }, p, life, s.radius, &c);
                self.trim_old(|k| matches!(k, FieldKind::Vortex { .. }), &c.id, 2);
            }
            "shove" => {
                let knock = if s.knock > 0.0 { s.knock } else { 300.0 };
                for ei in self.in_circle(pp, s.radius) {
                    let d = self.enemies[ei].pos.sub(pp);
                    self.hit(ei, c.dmg, &c, d, knock);
                }
                self.fx(FxKind::Ring { r0: PLAYER_R, r: s.radius }, pp, 0.35, &typ);
            }
            "stun" => {
                let Some(t) = target else { return };
                let tp = self.enemies[t].pos;
                self.field(FieldKind::StunZone { delay: 0.45 }, tp, 0.0, s.radius, &c);
                // Réplica: una zona más por carta sobre otros enemigos (con el tope), más las que traiga.
                let mut extra = (self.player.n("amt").min(self.datos.extra_max) + s.zones) as i32;
                if extra > 0 {
                    let near = self.in_circle(pp, Self::reach(&c));
                    if !near.is_empty() {
                        let start = self.rng.below(near.len());
                        for k in 0..near.len() {
                            if extra <= 0 {
                                break;
                            }
                            let ei = near[(start + k) % near.len()];
                            if ei == t {
                                continue;
                            }
                            let p = self.enemies[ei].pos;
                            self.field(FieldKind::StunZone { delay: 0.45 }, p, 0.0, s.radius, &c);
                            extra -= 1;
                        }
                    }
                }
            }
            "lob" => {
                self.lob(&c, target, (s.count as i32).max(1));
            }
            "knife" => {
                let n = (s.count as i32).max(1);
                let every = 0.05f32.min(cd * 0.8 / n as f32);
                self.field(FieldKind::Burst { a: aim, n, i: 0, next: 0.0, every }, pp, 0.0, 0.0, &c);
            }
            "cross" => {
                let n = (s.count as i32).max(1);
                for k in 0..n {
                    let a = aim + k as f32 * TAU / n as f32;
                    let mut sh = Shot::new(&c, pp.add_scaled(V2::from_angle(a), 3.0), V2::from_angle(a).scale(s.speed), s.life);
                    sh.curl = if k > 0 { s.curl } else { 0.0 };
                    self.shots.push(sh);
                }
                self.fx(FxKind::Ring { r0: PLAYER_R, r: PLAYER_R * 3.0 }, pp, 0.25, &typ);
            }
            "column" => {
                let follow = c.anchor != "target";
                let p = if follow {
                    pp
                } else {
                    target.map(|t| self.enemies[t].pos).unwrap_or(pp.add_scaled(V2::from_angle(aim), 140.0))
                };
                let n = (s.count as i32).max(1);
                self.field(FieldKind::Column { follow, n, w: s.width, h: s.height, hl: s.life, k: 0 }, p, s.life + 0.08, 0.0, &c);
            }
            "sweep" => {
                for f in &mut self.fields {
                    if f.c.id == c.id && matches!(f.kind, FieldKind::Sweep { .. }) {
                        f.gone = true;
                    }
                }
                let n = (s.count as i32).max(1);
                let life = if s.dur > 0.0 { s.dur } else { 2.0 };
                self.field(FieldKind::Sweep { a: aim, n, logs: vec![vec![]; n as usize] }, pp, life, s.radius, &c);
            }
            "ricochet" => {
                self.shots.retain(|sh| !(sh.ricochet && sh.c.id == c.id));
                let n = (s.count as i32).max(1);
                for k in 0..n {
                    let a = aim + if n == 1 { 0.0 } else { (k as f32 / (n - 1) as f32 - 0.5) * 0.5 };
                    let life = if s.dur > 0.0 { s.dur } else { 3.0 };
                    let mut sh = Shot::new(&c, pp.add_scaled(V2::from_angle(a), 4.0), V2::from_angle(a).scale(s.speed), life);
                    sh.pierce = i32::MAX;
                    sh.ricochet = true;
                    sh.rehit = 0.5;
                    sh.spd = s.speed;
                    self.shots.push(sh);
                }
            }
            "wipe" => {
                let exec = c.mode != "cut";
                let delay = if s.delay > 0.0 { s.delay } else { 2.0 };
                let mut marked = vec![];
                if exec {
                    for e in &self.enemies {
                        if e.hp > 0.0 && (e.pos.x - pp.x).abs() <= WIPE_W && (e.pos.y - pp.y).abs() <= WIPE_H && marked.len() < 80 {
                            marked.push(e.id);
                        }
                    }
                }
                let life = delay + if exec { 0.5 } else { (if s.stun > 0.0 { s.stun } else { 1.0 }) + 0.3 };
                self.field(FieldKind::Wipe { exec, delay, marked, done: false }, pp, life, WIPE_W, &c);
            }
            "ward" => {
                let max = Self::ward_max(&c);
                let m = &mut self.player.moves[i];
                m.charges = (m.charges + 1).min(max);
                self.fx(FxKind::Ring { r0: PLAYER_R * 3.0, r: PLAYER_R * 1.2 }, pp, 0.35, &typ);
            }
            "ally" => {
                let n = (s.count as i32).max(1);
                let life = if s.dur > 0.0 { s.dur } else { 6.0 };
                let sp = if s.speed > 0.0 { s.speed } else { 150.0 };
                for k in 0..n {
                    let a = aim + k as f32 * TAU / n as f32;
                    let p = V2::new(pp.x + a.cos() * 18.0, pp.y + a.sin() * 14.0);
                    let r = if s.size > 0.0 { s.size } else { 7.0 };
                    self.field(FieldKind::Ally { vel: V2::from_angle(a).scale(sp), tgt: None, look: 0.0, wa: a, log: vec![] }, p, life, r, &c);
                }
                self.trim_old(|k| matches!(k, FieldKind::Ally { .. }), &c.id, n as usize);
            }
            "wings" => {
                let n = (s.count as usize).max(1);
                let life = if s.dur > 0.0 { s.dur } else { 8.0 };
                let rate = if s.rate > 0.0 { s.rate } else { 0.6 };
                let dmg = c.dmg;
                if let Some(f) = self.fields.iter_mut().find(|f| !f.gone && f.c.id == c.id && matches!(f.kind, FieldKind::Wings { .. })) {
                    f.t = 0.0;
                    f.life = life;
                    f.dmg = dmg;
                    f.c = c.clone();
                    if let FieldKind::Wings { birds, .. } = &mut f.kind {
                        birds.truncate(n);
                        for k in birds.len()..n {
                            birds.push(Bird { a: aim + k as f32 * TAU / n as f32, dir: if k % 2 == 1 { -1.0 } else { 1.0 }, next: rate * (k + 1) as f32 / n as f32 });
                        }
                    }
                } else {
                    let birds = (0..n).map(|k| Bird { a: aim + k as f32 * TAU / n as f32, dir: if k % 2 == 1 { -1.0 } else { 1.0 }, next: rate * (k + 1) as f32 / n as f32 }).collect();
                    self.field(FieldKind::Wings { birds, bombs: vec![] }, pp, life, s.radius, &c);
                }
            }
            "puddle" => {
                let n = (s.count as i32).max(1);
                let range = if s.range > 0.0 { s.range } else { 260.0 };
                let mut near = self.in_circle(pp, range);
                for k in (1..near.len()).rev() {
                    let j = self.rng.below(k + 1);
                    near.swap(k, j);
                }
                let fall = 0.45 / self.player.pspd_k();
                for k in 0..n as usize {
                    let to = match near.get(k) {
                        Some(&ei) => {
                            let e = self.enemies[ei].pos;
                            V2::new(e.x + self.rand(-8.0, 8.0), e.y + self.rand(-8.0, 8.0))
                        }
                        None => {
                            let a = self.rand(0.0, TAU);
                            let d = self.rand(30.0, 120.0);
                            V2::new(pp.x + a.cos() * d, pp.y + a.sin() * d * 0.8)
                        }
                    };
                    let r = if s.radius > 0.0 { s.radius } else { 36.0 };
                    self.field(FieldKind::Flask { from: pp, to, fall }, pp, 0.0, r, &c);
                    self.fields.last_mut().unwrap().t = -(k as f32) * 0.06;
                }
            }
            "dusting" => {
                let n = (s.count as i32).max(1);
                self.field(FieldKind::Shower { left: n, k: 0, every: 0.8 / n as f32, next: 0.0 }, pp, 0.0, 0.0, &c);
            }
            _ => {}
        }
    }

    /// Parábola hacia el blanco (familia lob): `n` disparos.
    pub(super) fn lob(&mut self, c: &Rc<Cast>, target: Option<usize>, n: i32) {
        let pp = self.player.pos;
        let aim = self.player.aim;
        let s = c.st;
        let tgt = target.map(|t| self.enemies[t].pos).unwrap_or(pp.add_scaled(V2::from_angle(aim), 220.0));
        let g = if s.grav > 0.0 { s.grav } else { 700.0 };
        let up = pp.y - tgt.y;
        let mut v0 = s.speed;
        if v0 * v0 < 2.0 * g * (up + 24.0) {
            v0 = (2.0 * g * (up + 24.0)).sqrt();
        }
        let tt = (v0 + (v0 * v0 - 2.0 * g * up).max(0.0).sqrt()) / g;
        let lim = 420.0 * self.player.pspd_k();
        let vx0 = ((tgt.x - pp.x) / tt).clamp(-lim, lim);
        for k in 0..n {
            let side = if k % 2 == 1 { -1.0 } else { 1.0 };
            let vx = vx0 + if k > 0 { side * s.spread * ((k + 1) / 2) as f32 } else { 0.0 };
            let mut sh = Shot::new(c, pp, V2::new(vx, -v0), s.life);
            sh.grav = g;
            sh.air = true;
            self.shots.push(sh);
        }
    }

    /// Rayo: se corta en la primera pared y golpea a todo lo que toca su grosor.
    fn beam(&mut self, c: &Rc<Cast>, aim: f32) {
        let s = c.st;
        let pp = self.player.pos;
        let dir = V2::from_angle(aim);
        let mut len = s.radius;
        let mut d = 8.0;
        while d < s.radius {
            let p = pp.add_scaled(dir, d);
            if self.map.solid_at(p.x, p.y) {
                len = d;
                break;
            }
            d += 8.0;
        }
        let w = s.width.max(6.0);
        let end = pp.add_scaled(dir, len);
        for ei in self.in_circle(pp.add_scaled(dir, len / 2.0), len / 2.0 + w) {
            let e = &self.enemies[ei];
            let q = e.pos.sub(pp);
            let along = q.x * dir.x + q.y * dir.y;
            if along < -e.r || along > len + e.r {
                continue;
            }
            if (-q.x * dir.y + q.y * dir.x).abs() <= w / 2.0 + e.r {
                self.hit(ei, c.dmg, c, dir, 0.0);
            }
        }
        self.props_seg(pp, end, w, c.dmg);
        self.fx(FxKind::Line { b: end, w }, pp, 0.2, &c.typ);
    }

    /// Cadena: golpea a uno y salta al siguiente más cercano (cada salto, un 15 % menos).
    fn chain(&mut self, c: &Rc<Cast>, target: Option<usize>) {
        let s = c.st;
        let Some(mut cur) = target else { return };
        let mut from = self.player.pos;
        let mut k = 1.0;
        let mut done: Vec<u32> = vec![];
        let n = (s.count as i32).max(1);
        for _ in 0..n {
            let e = &self.enemies[cur];
            done.push(e.id);
            let to = e.pos;
            let hex = if s.hex > 0.0 && (e.st.burn > 0.0 || e.st.poison > 0.0 || e.st.slow > 0.0) { s.hex } else { 1.0 };
            self.fx(FxKind::Line { b: to, w: 5.0 }, from, 0.15, &c.typ);
            self.hit(cur, c.dmg * k * hex, c, to.sub(from), 0.0);
            k *= 0.85;
            from = to;
            let mut best = None;
            let mut bd = s.radius * s.radius;
            for (j, o) in self.enemies.iter().enumerate() {
                if o.hp <= 0.0 || done.contains(&o.id) {
                    continue;
                }
                let d = o.pos.sub(to);
                let d2 = d.x * d.x + d.y * d.y;
                if d2 < bd {
                    bd = d2;
                    best = Some(j);
                }
            }
            match best {
                Some(b) => cur = b,
                None => break,
            }
        }
    }

    /// Embestida: cruzas hacia el enemigo golpeando lo del camino; invulnerable un momento.
    pub(super) fn dash(&mut self, c: &Rc<Cast>, aim: f32) {
        let s = c.st;
        let from = self.player.pos;
        let dir = V2::from_angle(aim);
        let mut len = 0.0;
        let mut d = 8.0;
        while d <= s.radius {
            let p = from.add_scaled(dir, d);
            if self.map.blocked(p.x, p.y, PLAYER_R * 0.8) {
                break;
            }
            len = d;
            d += 8.0;
        }
        let to = from.add_scaled(dir, len);
        self.player.pos = to;
        let gap = self.player.dash_at.map(|t| self.time - t).unwrap_or(1.0);
        self.player.dash_at = Some(self.time);
        self.player.iframe = self.player.iframe.max(0.3f32.min(gap * 0.6));
        let w = if s.width > 0.0 { s.width } else { 34.0 };
        for ei in self.in_circle(from.add_scaled(dir, len / 2.0), len / 2.0 + w) {
            let e = &self.enemies[ei];
            if seg_dist2(from, to, e.pos) <= (w / 2.0 + e.r).powi(2) {
                self.hit(ei, c.dmg, c, dir, s.knock);
            }
        }
        self.fx(FxKind::Line { b: to, w: w * 0.6 }, from, 0.22, &c.typ);
        self.fx(FxKind::Arc { r: 34.0, dir: aim, arc: 2.2 }, to, 0.18, &c.typ);
    }

    /// Órbita: `count` orbes girando a tu alrededor que vuelven a golpear cada recarga (como mucho cada 0,12 s).
    fn orbit(&mut self, c: &Cast) {
        let want = (c.st.count as usize).max(1);
        let pp = self.player.pos;
        let mine: Vec<usize> = self.shots.iter().enumerate().filter(|(_, s)| s.orb.is_some() && s.c.id == c.id).map(|(i, _)| i).collect();
        let relayout = mine.len() != want;
        let base = mine.first().and_then(|&i| self.shots[i].orb.as_ref().map(|o| o.oa)).unwrap_or(self.time * c.st.speed);
        if mine.len() > want {
            let drop: Vec<usize> = mine[want..].to_vec();
            let mut k = 0;
            self.shots.retain(|_| {
                let keep = !drop.contains(&k);
                k += 1;
                keep
            });
        }
        let rc = Rc::new(c.clone());
        let have = mine.len().min(want);
        for _ in have..want {
            let mut sh = Shot::new(&rc, pp, V2::default(), f32::INFINITY);
            sh.pierce = i32::MAX;
            sh.rehit = c.st.cd.max(0.12);
            sh.orb = Some(Orb { oa: 0.0, orad: c.st.radius, ospeed: c.st.speed });
            self.shots.push(sh);
        }
        let mut k = 0;
        for sh in self.shots.iter_mut().filter(|s| s.orb.is_some() && s.c.id == c.id) {
            sh.dmg = c.dmg;
            sh.r = c.st.size.max(3.0);
            sh.c = rc.clone();
            sh.rehit = c.st.cd.max(0.12);
            let o = sh.orb.as_mut().unwrap();
            o.orad = c.st.radius;
            o.ospeed = c.st.speed;
            if relayout {
                o.oa = base + k as f32 / want as f32 * TAU;
            }
            k += 1;
        }
    }

    /// Lo que se queda en el mapa: cada paso (updateFields y tickNewField).
    fn tick_fields(&mut self) {
        // Las piedras y tumbas de este paso (las vuelven a poner sus campos).
        self.walls3.clear();
        let mut fields = std::mem::take(&mut self.fields);
        let dead = self.player.hp <= 0.0;
        for f in fields.iter_mut() {
            f.t += DT;
            if f.gone || (f.life > 0.0 && f.t >= f.life && !matches!(f.kind, FieldKind::Mine { .. })) {
                f.gone = true;
                continue;
            }
            if dead {
                continue;
            }
            if self.tick_field(f) {
                f.gone = true;
            }
        }
        // Los nuevos que han salido mientras (minas de otro, charcos de un frasco...) van detrás.
        fields.append(&mut self.fields);
        fields.retain(|f| !f.gone);
        self.fields = fields;
    }

    /// Un paso de un campo → true si se acaba.
    fn tick_field(&mut self, f: &mut Field) -> bool {
        let pp = self.player.pos;
        let c = f.c.clone();
        let s = c.st;
        let typ = c.typ.as_str();
        if matches!(f.kind, FieldKind::Mx(_)) {
            return self.mech_field(f);
        }
        if matches!(f.kind, FieldKind::Puddle { .. }) {
            self.mech_field_extra(f);
        }
        match &mut f.kind {
            FieldKind::Mx(_) => false,
            FieldKind::Mine { arm } => {
                let armed = f.t >= *arm;
                let trig = armed && self.enemies.iter().any(|e| e.hp > 0.0 && e.pos.sub(f.pos).len() <= 14.0 + e.r);
                if trig || f.t >= f.life {
                    self.blast(f.pos, f.r, f.dmg * if trig { 1.0 } else { 0.5 }, &c);
                    self.fx(FxKind::Ring { r0: 4.0, r: f.r }, f.pos, 0.3, typ);
                    return true;
                }
                false
            }
            FieldKind::Meteor { fall } => {
                if f.t >= *fall {
                    self.blast(f.pos, f.r, f.dmg, &c);
                    self.fx(FxKind::Ring { r0: 4.0, r: f.r }, f.pos, 0.35, typ);
                    return true;
                }
                false
            }
            FieldKind::Turret { shot_t } => {
                *shot_t -= DT;
                if *shot_t <= 0.0 {
                    let range = if s.range > 0.0 { s.range } else { 300.0 };
                    match self.nearest(f.pos, range) {
                        Some(t) => {
                            *shot_t = if s.rate > 0.0 { s.rate } else { 0.6 };
                            let a = self.enemies[t].pos.sub(f.pos).angle();
                            let sp = if s.speed > 0.0 { s.speed } else { 300.0 };
                            let mut sh = Shot::new(&c, f.pos, V2::from_angle(a).scale(sp), 1.4);
                            sh.r = if s.size > 0.0 { s.size } else { 6.0 };
                            self.shots.push(sh);
                        }
                        None => *shot_t = 0.15,
                    }
                }
                false
            }
            FieldKind::Patch { tick } => {
                *tick -= DT;
                if *tick <= 0.0 {
                    *tick = 0.5;
                    self.blast(f.pos, f.r, f.dmg, &c);
                }
                false
            }
            FieldKind::Charge { at } => {
                f.pos = pp;
                if f.t < *at {
                    return false;
                }
                let aim = self.player.aim;
                self.beam(&c, aim);
                true
            }
            FieldKind::Spin { n, next, a } => {
                *next -= DT;
                if *next > 0.0 {
                    return false;
                }
                *next = 0.13;
                self.fx(FxKind::Arc { r: s.radius, dir: *a, arc: 3.6 }, pp, 0.13, typ);
                *a += 2.2;
                for ei in self.in_circle(pp, s.radius) {
                    let d = self.enemies[ei].pos.sub(pp);
                    self.hit(ei, c.dmg, &c, d, 40.0);
                }
                *n -= 1;
                *n <= 0
            }
            FieldKind::Quake { dir, i, n, next } => {
                *next -= DT;
                while *next <= 0.0 && *i < *n {
                    *next += 0.07 / self.player.pspd_k();
                    *i += 1;
                    let p = f.pos.add_scaled(*dir, *i as f32 * QSTEP);
                    if self.map.solid_at(p.x, p.y) {
                        *i = *n;
                        break;
                    }
                    self.fx(FxKind::Ring { r0: 4.0, r: f.r }, p, 0.3, typ);
                    self.blast(p, f.r, f.dmg, &c);
                }
                *i >= *n
            }
            FieldKind::Vortex { tick, pull } => {
                let (fp, r) = (f.pos, f.r);
                for e in &mut self.enemies {
                    let d = fp.sub(e.pos);
                    let l = d.len();
                    if e.hp <= 0.0 || l > r * 1.4 + e.r || l < 4.0 {
                        continue;
                    }
                    let k = l.min(*pull * DT * if e.boss { 0.25 } else { 1.0 });
                    e.pos = e.pos.add_scaled(d.norm(), k);
                }
                *tick -= DT;
                if *tick <= 0.0 {
                    *tick = 0.4;
                    self.blast(fp, r, f.dmg, &c);
                }
                false
            }
            FieldKind::StunZone { delay } => {
                if f.t < *delay {
                    return false;
                }
                if c.id == "thunder-wave" && !c.sub {
                    self.twave_zone(&c, f.pos, f.r, f.dmg);
                    return true;
                }
                if c.id == "freeze-dry" && !c.sub {
                    self.fx(FxKind::Ring { r0: 4.0, r: f.r }, f.pos, 0.35, typ);
                    self.fdry_zone(&c, f.pos, f.r, f.dmg);
                    return true;
                }
                let stun = if s.stun > 0.0 { s.stun } else { 1.0 };
                for ei in self.in_circle(f.pos, f.r) {
                    let d = self.enemies[ei].pos.sub(f.pos);
                    self.hit(ei, f.dmg, &c, d, 0.0);
                    let e = &mut self.enemies[ei];
                    if e.hp > 0.0 {
                        e.st.stun_t = e.st.stun_t.max(stun * if e.boss { 0.35 } else { 1.0 });
                    }
                }
                self.props_area(f.pos, f.r, f.dmg);
                self.fx(FxKind::Ring { r0: 4.0, r: f.r }, f.pos, 0.35, typ);
                true
            }
            FieldKind::Burst { a, n, i, next, every } => {
                f.pos = pp;
                *next -= DT;
                let dir = V2::from_angle(*a);
                while *next <= 0.0 && *i < *n {
                    *next += *every;
                    let side = if *i % 2 == 1 { 4.0 } else { -4.0 };
                    let aa = *a + self.rand(-s.spread, s.spread);
                    let p = V2::new(pp.x + dir.x * 4.0 - dir.y * side, pp.y + dir.y * 4.0 + dir.x * side);
                    let sh = Shot::new(&c, p, V2::from_angle(aa).scale(s.speed), s.life);
                    self.shots.push(sh);
                    *i += 1;
                }
                *i >= *n
            }
            FieldKind::Column { follow, n, w, h, hl, k } => {
                if *follow {
                    f.pos = pp;
                }
                // Un golpe en t = 0; 0,25; 0,5... mientras dure.
                while (*k as f32) * 0.25 < *hl && f.t >= *k as f32 * 0.25 {
                    *k += 1;
                    let (hw, hh) = (*w / 2.0, *h / 2.0);
                    for j in 0..*n {
                        let off = if j > 0 { (if j % 2 == 1 { 1.0 } else { -1.0 }) * (*w + 12.0) * ((j + 1) / 2) as f32 } else { 0.0 };
                        let cpos = V2::new(f.pos.x + off, f.pos.y);
                        for ei in self.in_circle(cpos, hw.hypot(hh)) {
                            let e = &self.enemies[ei];
                            if (e.pos.x - cpos.x).abs() > hw + e.r || (e.pos.y - cpos.y).abs() > hh {
                                continue;
                            }
                            let dir = if s.knock_up > 0.0 { V2::new(0.0, -1.0) } else if e.pos.x >= cpos.x { V2::new(1.0, 0.0) } else { V2::new(-1.0, 0.0) };
                            self.hit(ei, f.dmg, &c, dir, s.knock);
                        }
                        let first = *k == 1 && j == 0;
                        self.column_strike(&c, cpos, *w, *h, first);
                    }
                }
                false
            }
            FieldKind::Sweep { a, n, logs } => {
                f.pos = pp;
                let prev = *a;
                let turn = if s.turn > 0.0 { s.turn } else { 4.0 };
                *a += turn * DT;
                let (l, hw) = (s.radius, s.width / 2.0);
                let stun = s.stun;
                let now = f.t;
                let gt = self.time;
                for ei in self.in_circle(pp, l) {
                    let e = &self.enemies[ei];
                    let d = e.pos.sub(pp);
                    let dist = d.len();
                    let tol = (hw + e.r) / dist.max(1.0);
                    let th = d.angle();
                    let mut ray = None;
                    if tol >= PI {
                        ray = Some(0);
                    } else {
                        let step = TAU / *n as f32;
                        for r in 0..*n as usize {
                            let kk = (th - (prev + r as f32 * step) + tol).rem_euclid(TAU);
                            if kk <= (*a - prev) + 2.0 * tol {
                                ray = Some(r);
                                break;
                            }
                        }
                    }
                    let Some(r) = ray else { continue };
                    let id = e.id;
                    let log = &mut logs[r];
                    if let Some(x) = log.iter_mut().find(|x| x.0 == id) {
                        if now - x.1 < 0.45 {
                            continue;
                        }
                        x.1 = now;
                    } else {
                        log.push((id, now));
                    }
                    self.hit(ei, f.dmg, &c, d, s.knock);
                    if stun > 0.0 && self.enemies[ei].hp > 0.0 {
                        let until = self.sweep_stun.iter().find(|x| x.0 == id).map(|x| x.1).unwrap_or(-1.0);
                        if until <= gt {
                            let e = &mut self.enemies[ei];
                            let st = stun * if e.boss { 0.35 } else { 1.0 };
                            e.st.stun_t = e.st.stun_t.max(st);
                            self.sweep_stun.retain(|x| x.0 != id);
                            self.sweep_stun.push((id, gt + st + 1.2));
                        }
                    }
                }
                if self.sweep_stun.len() > 200 {
                    self.sweep_stun.retain(|x| x.1 > gt);
                }
                for log in logs.iter_mut() {
                    if log.len() > 300 {
                        log.retain(|x| now - x.1 < 0.45);
                    }
                }
                false
            }
            FieldKind::Wipe { exec, delay, marked, done } => {
                f.pos = pp;
                if f.t < *delay || *done {
                    return false;
                }
                *done = true;
                let cut = !*exec;
                let pct = s.pct.min(if cut { 0.55 } else { 0.65 });
                let list: Vec<usize> = if cut {
                    self.enemies
                        .iter()
                        .enumerate()
                        .filter(|(_, e)| e.hp > 0.0 && (e.pos.x - pp.x).abs() <= WIPE_W && (e.pos.y - pp.y).abs() <= WIPE_H)
                        .map(|(i, _)| i)
                        .take(120)
                        .collect()
                } else {
                    self.enemies.iter().enumerate().filter(|(_, e)| marked.contains(&e.id)).map(|(i, _)| i).collect()
                };
                let stun = if s.stun > 0.0 { s.stun } else { 1.0 };
                for ei in list {
                    if self.enemies[ei].hp <= 0.0 {
                        continue;
                    }
                    let big = self.enemies[ei].boss;
                    let d = self.enemies[ei].pos.sub(pp);
                    if cut {
                        if !big {
                            let e = &mut self.enemies[ei];
                            let lose = pct * e.hp;
                            e.hp -= lose;
                            e.dmg_in += lose;
                        }
                        self.hit(ei, f.dmg, &c, d, 0.0);
                        // Dormido de verdad (un golpe fuerte lo despierta).
                        if self.enemies[ei].hp > 0.0 {
                            self.st_add(ei, super::estados::K::Sleep, stun, 0.0, Default::default());
                        }
                    } else if !big && self.enemies[ei].hp <= pct * self.enemies[ei].hp_max {
                        let e = &mut self.enemies[ei];
                        e.dmg_in += e.hp;
                        e.hp = 0.0;
                        e.hit_t0.get_or_insert(self.time);
                    } else {
                        self.hit(ei, f.dmg, &c, d, 0.0);
                    }
                }
                self.fx(FxKind::Ring { r0: PLAYER_R, r: WIPE_W }, pp, 0.5, typ);
                false
            }
            FieldKind::Ally { vel, tgt, look, wa, log } => {
                let sp = if s.speed > 0.0 { s.speed } else { 150.0 };
                let dpo = pp.sub(f.pos).len();
                if dpo > 420.0 {
                    f.pos = V2::new(pp.x + self.rand(-16.0, 16.0), pp.y + self.rand(-12.0, 12.0));
                    *tgt = None;
                }
                let (to, spd);
                if dpo > 260.0 {
                    to = pp;
                    spd = sp * 1.4;
                    *tgt = None;
                } else {
                    *look -= DT;
                    if let Some(t) = self.mech_ally_target(&c) {
                        *tgt = Some(t);
                    } else if *look <= 0.0 {
                        *look = 0.15;
                        // El más cercano al aliado a menos de 170, sin alejarse más de 260 de ti.
                        let mut best = None;
                        let mut bd = 170.0f32 * 170.0;
                        for e in &self.enemies {
                            if e.hp <= 0.0 || e.pos.sub(pp).len() >= 260.0 {
                                continue;
                            }
                            let d = e.pos.sub(f.pos);
                            let d2 = d.x * d.x + d.y * d.y;
                            if d2 < bd {
                                bd = d2;
                                best = Some(e.id);
                            }
                        }
                        *tgt = best;
                    }
                    match tgt.and_then(|id| self.enemies.iter().find(|e| e.id == id && e.hp > 0.0)) {
                        Some(e) => {
                            to = e.pos;
                            spd = sp;
                        }
                        None => {
                            *tgt = None;
                            *wa += DT * 1.2;
                            to = V2::new(pp.x + wa.cos() * 60.0, pp.y + wa.sin() * 42.0);
                            spd = sp * 0.7;
                        }
                    }
                }
                let d = to.sub(f.pos);
                let l = d.len().max(1.0);
                let k = (l / 24.0).min(1.0);
                vel.x = damp(vel.x, d.x / l * spd * k, 8.0, DT);
                vel.y = damp(vel.y, d.y / l * spd * k, 8.0, DT);
                let nx = f.pos.x + vel.x * DT;
                if !self.map.blocked(nx, f.pos.y, 4.0) {
                    f.pos.x = nx;
                } else {
                    vel.x *= -0.3;
                }
                let ny = f.pos.y + vel.y * DT;
                if !self.map.blocked(f.pos.x, ny, 4.0) {
                    f.pos.y = ny;
                } else {
                    vel.y *= -0.3;
                }
                let v = *vel;
                for ei in self.in_circle(f.pos, f.r) {
                    let id = self.enemies[ei].id;
                    if let Some(x) = log.iter_mut().find(|x| x.0 == id) {
                        if f.t - x.1 < 0.45 {
                            continue;
                        }
                        x.1 = f.t;
                    } else {
                        log.push((id, f.t));
                    }
                    self.hit(ei, f.dmg, &c, v, s.knock);
                }
                false
            }
            FieldKind::Wings { birds, bombs } => {
                f.pos = pp;
                let ring = if s.ring > 0.0 { s.ring } else { 150.0 };
                let sp = if s.speed > 0.0 { s.speed } else { 1.6 };
                let rate = if s.rate > 0.0 { s.rate } else { 0.6 };
                for b in birds.iter_mut() {
                    b.a += sp * b.dir * DT;
                    let bp = V2::new(pp.x + b.a.cos() * ring, pp.y + b.a.sin() * ring * 0.7);
                    b.next -= DT;
                    if b.next > 0.0 {
                        continue;
                    }
                    b.next += rate;
                    let to = self.nearest(bp, 70.0).map(|i| self.enemies[i].pos).unwrap_or(bp);
                    bombs.push(Bomb { from: bp, to, t: 0.0 });
                }
                let r = f.r;
                let mut k = 0;
                while k < bombs.len() {
                    bombs[k].t += DT;
                    if bombs[k].t < 0.25 {
                        k += 1;
                        continue;
                    }
                    let b = bombs.remove(k);
                    self.blast(b.to, r, f.dmg, &c);
                    self.fx(FxKind::Ring { r0: 4.0, r }, b.to, 0.3, typ);
                }
                false
            }
            FieldKind::Flask { from, to, fall } => {
                if f.t < 0.0 {
                    return false;
                }
                let k = (f.t / *fall).min(1.0);
                f.pos = from.add_scaled(to.sub(*from), k);
                if k < 1.0 {
                    return false;
                }
                let life = if s.dur > 0.0 { s.dur } else { 3.0 };
                self.fields.push(Field { kind: FieldKind::Puddle { tick: 0.0, r0: f.r, x: 0 }, pos: *to, t: 0.0, life, r: f.r, dmg: f.dmg, c: c.clone(), gone: false });
                self.trim_old(|k| matches!(k, FieldKind::Puddle { .. }), &c.id, 12);
                true
            }
            FieldKind::Puddle { tick, r0, .. } => {
                // Evolucionado: va hacia ti despacio y crece.
                if s.follow > 0.0 {
                    let d = pp.sub(f.pos);
                    if d.len() > 6.0 {
                        f.pos = f.pos.add_scaled(d.norm(), 45.0 * DT);
                    }
                    f.r = *r0 * (1.0 + 0.3 * (f.t / f.life).min(1.0));
                }
                *tick -= DT;
                if *tick <= 0.0 {
                    *tick += 0.33;
                    self.blast(f.pos, f.r, f.dmg, &c);
                }
                false
            }
            FieldKind::Shower { left, k, every, next } => {
                f.pos = pp;
                *next -= DT;
                while *next <= 0.0 && *left > 0 {
                    *next += *every;
                    *left -= 1;
                    *k += 1;
                    // La mitad sobre un enemigo al azar de la caja; la otra mitad, donde caiga.
                    let mut x = pp.x + self.rand(-RAIN_W + 40.0, RAIN_W - 40.0);
                    if *k % 2 == 0 {
                        let inbox: Vec<f32> =
                            self.enemies.iter().filter(|e| e.hp > 0.0 && (e.pos.x - pp.x).abs() <= RAIN_W && (e.pos.y - pp.y).abs() <= RAIN_H).map(|e| e.pos.x).collect();
                        if !inbox.is_empty() {
                            x = inbox[self.rng.below(inbox.len())] + self.rand(-6.0, 6.0);
                        }
                    }
                    let sp = if s.speed > 0.0 { s.speed } else { 220.0 };
                    let mut sh = Shot::new(&c, V2::new(x, pp.y - 250.0), V2::new(0.0, sp), 500.0 / sp);
                    sh.sway = Some(self.rand(0.0, TAU));
                    sh.air = true;
                    sh.pierce = i32::MAX;
                    self.shots.push(sh);
                }
                *left <= 0
            }
        }
    }

    /// Un escudo para el golpe que iba a recibir el jugador (wardBlock) → true si lo ha parado.
    pub fn ward_block(&mut self) -> bool {
        let mut best: Option<(usize, Cast)> = None;
        for i in 0..self.player.moves.len() {
            if self.player.moves[i].charges == 0 {
                continue;
            }
            let Some(c) = self.baked(i) else { continue };
            if c.kind != "ward" {
                continue;
            }
            if best.as_ref().is_none_or(|b| c.st.dmg > b.1.st.dmg) {
                best = Some((i, c));
            }
        }
        let Some((i, c)) = best else { return false };
        if self.player.moves[i].charges >= Self::ward_max(&c) {
            self.player.moves[i].cd = self.cooldown(&c);
        }
        self.player.moves[i].charges -= 1;
        self.mech_block(&Rc::new(c.clone()));
        self.player.iframe = self.player.iframe.max(0.5);
        if c.st.heal > 0.0 {
            self.player.hp = (self.player.hp + self.player.hp_max * c.st.heal).min(self.player.hp_max);
        }
        let pp = self.player.pos;
        for ei in self.in_circle(pp, c.st.radius) {
            let d = self.enemies[ei].pos.sub(pp);
            self.hit(ei, c.dmg, &c, d, c.st.knock);
            let e = &mut self.enemies[ei];
            if c.st.stun > 0.0 && e.hp > 0.0 {
                e.st.stun_t = e.st.stun_t.max(c.st.stun * if e.boss { 0.35 } else { 1.0 });
            }
        }
        self.fx(FxKind::Ring { r0: PLAYER_R, r: c.st.radius }, pp, 0.35, &c.typ);
        true
    }

    /// Los disparos del jugador: trayectoria y golpes (projectile.js update y combat.js resolve).
    fn move_shots(&mut self) {
        let mut shots = std::mem::take(&mut self.shots);
        let pp = self.player.pos;
        let lim = crate::map::HALF as f32 * crate::map::TS;
        for p in shots.iter_mut() {
            p.t += DT;
            if let Some(o) = p.orb.as_mut() {
                o.oa += o.ospeed * DT;
                p.prev = p.pos;
                p.pos = V2::new(pp.x + o.oa.cos() * o.orad, pp.y + o.oa.sin() * o.orad * 0.7);
            } else {
                if p.t >= p.life {
                    p.life = -1.0;
                    continue;
                }
                if p.boom > 0.0 {
                    if !p.back && p.t >= p.boom {
                        p.back = true;
                        p.hit.clear();
                    }
                    if p.back {
                        let d = pp.sub(p.pos).norm();
                        p.vel.x = damp(p.vel.x, d.x * p.bsp, 7.0, DT);
                        p.vel.y = damp(p.vel.y, d.y * p.bsp, 7.0, DT);
                        if pp.sub(p.pos).len() < PLAYER_R + 8.0 {
                            p.life = -1.0;
                            continue;
                        }
                    }
                }
                if p.grav > 0.0 {
                    p.vel.y += p.grav * DT;
                }
                if let (Some(sw), true) = (p.sway, p.homing <= 0.0) {
                    p.vel.x = 30.0 * (4.0 * p.t + sw).sin();
                }
                if p.curl != 0.0 {
                    let (cs, sn) = ((p.curl * DT).cos(), (p.curl * DT).sin());
                    p.vel = V2::new(p.vel.x * cs - p.vel.y * sn, p.vel.x * sn + p.vel.y * cs);
                }
                if p.homing > 0.0 {
                    if let Some(t) = self.nearest(p.pos, if p.ricochet { 150.0 } else { 340.0 }) {
                        let d = self.enemies[t].pos.sub(p.pos).norm();
                        let sp = p.vel.len();
                        p.vel.x = damp(p.vel.x, d.x * sp, p.homing, DT);
                        p.vel.y = damp(p.vel.y, d.y * sp, p.homing, DT);
                    }
                    if p.ricochet && p.spd > 0.0 {
                        let sp = p.vel.len();
                        if sp > 1.0 {
                            p.vel = p.vel.scale(p.spd / sp);
                        }
                    }
                }
                p.prev = p.pos;
                if p.ricochet {
                    let b = self.ricochet(p);
                    if b && p.c.id == "aura-wheel" {
                        self.aura_flip(p);
                    }
                    if b && p.c.st.blast > 0.0 {
                        let c = p.c.clone();
                        self.blast(p.pos, c.st.blast, p.dmg * 0.6, &c);
                    }
                } else {
                    p.pos = p.pos.add_scaled(p.vel, DT);
                }
                if p.pos.x.abs() > lim || p.pos.y.abs() > lim {
                    p.life = -1.0;
                    continue;
                }
                if !p.air && !p.ricochet && self.map.solid_at(p.pos.x, p.pos.y) {
                    p.life = -1.0;
                    continue;
                }
            }
            if !p.mx_init {
                p.mx_init = true;
                p.mx = World::mech_pp(&p.c);
            }
            if p.mx.is_some() && self.mech_shot_upd(p) {
                p.life = -1.0;
                continue;
            }
            // Objetos del mapa (árboles y cofres paran; rocas y hierba se rompen). De paso (vuelve, cae...), nada.
            if World::mech_shot_only(p) != Some(u32::MAX) && self.shot_props(p) {
                p.life = -1.0;
                continue;
            }
            self.shot_hits(p);
        }
        shots.append(&mut self.shots);
        self.twister_clash(&mut shots);
        // Los disparos con mecánica que acaban (plumas de Aerochorro, aspas, piedras...).
        let ended: Vec<Shot> = shots.iter().filter(|s| s.life < 0.0 && s.mx.is_some()).cloned().collect();
        for s in ended {
            self.mech_shot_end(&s);
        }
        shots.retain(|s| s.life >= 0.0);
        self.shots = shots;
    }

    /// Carambola: rebota en las paredes y en la caja de ±200 alrededor de ti → true si ha rebotado.
    fn ricochet(&self, p: &mut Shot) -> bool {
        let o = self.player.pos;
        let b = 200.0;
        let mut n = p.pos.add_scaled(p.vel, DT);
        let mut hit = false;
        if !self.map.solid_at(p.pos.x, p.pos.y) {
            if self.map.solid_at(n.x, p.pos.y) {
                p.vel.x = -p.vel.x;
                n.x = p.pos.x;
                hit = true;
            }
            if self.map.solid_at(n.x, n.y) {
                p.vel.y = -p.vel.y;
                n.y = p.pos.y;
                hit = true;
            }
        }
        if n.x > o.x + b {
            n.x = o.x + b;
            if p.vel.x > 0.0 {
                p.vel.x = -p.vel.x;
                hit = true;
            }
        } else if n.x < o.x - b {
            n.x = o.x - b;
            if p.vel.x < 0.0 {
                p.vel.x = -p.vel.x;
                hit = true;
            }
        }
        if n.y > o.y + b {
            n.y = o.y + b;
            if p.vel.y > 0.0 {
                p.vel.y = -p.vel.y;
                hit = true;
            }
        } else if n.y < o.y - b {
            n.y = o.y - b;
            if p.vel.y < 0.0 {
                p.vel.y = -p.vel.y;
                hit = true;
            }
        }
        p.pos = n;
        hit
    }

    /// Golpes de un disparo en el tramo recorrido este paso (colisión barrida).
    fn shot_hits(&mut self, p: &mut Shot) {
        let now = self.time;
        let (a, b) = (p.prev, p.pos);
        let mid = V2::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
        let half = b.sub(a).len() / 2.0;
        let c = p.c.clone();
        let only = Self::mech_shot_only(p);
        for ei in self.in_circle(mid, half + p.r) {
            let e = &self.enemies[ei];
            if seg_dist2(a, b, e.pos) > (p.r + e.r).powi(2) {
                continue;
            }
            let id = e.id;
            if only.is_some_and(|o| o != id) {
                continue;
            }
            if p.orb.is_some() || p.ricochet {
                if let Some(x) = p.log.iter_mut().find(|x| x.0 == id) {
                    if now - x.1 < p.rehit {
                        continue;
                    }
                    x.1 = now;
                } else {
                    p.log.push((id, now));
                }
                if p.log.len() > 300 {
                    let r = p.rehit;
                    p.log.retain(|x| now - x.1 < r);
                }
            } else {
                if p.hit.contains(&id) {
                    continue;
                }
                p.hit.push(id);
            }
            let dir = if p.vel.len() > 0.0 { p.vel } else { e.pos.sub(self.player.pos) };
            let k = self.mech_shot_k(p, ei);
            self.force_crit = self.mech_shot_crit(p, ei);
            self.in_shot = true;
            self.hit(ei, p.dmg * k, &c, dir, p.knock);
            self.in_shot = false;
            if p.mx.is_some() || World::mech_pp(&c).is_none() {
                self.mech_shot_hit(p, ei);
            }
            if c.st.drain > 0.0 {
                self.player.hp = (self.player.hp + c.st.drain).min(self.player.hp_max);
            }
            if p.orb.is_some() || p.ricochet {
                continue;
            }
            // Rebote: sale hacia el más cercano que aún no ha tocado.
            if p.bounce > 0 {
                let from = self.enemies[ei].pos;
                let mut best = None;
                let mut bd = 220.0f32 * 220.0;
                for o in &self.enemies {
                    if o.hp <= 0.0 || p.hit.contains(&o.id) {
                        continue;
                    }
                    let d = o.pos.sub(from);
                    let d2 = d.x * d.x + d.y * d.y;
                    if d2 < bd {
                        bd = d2;
                        best = Some(o.pos);
                    }
                }
                if let Some(to) = best {
                    p.bounce -= 1;
                    let sp = if p.vel.len() > 0.0 { p.vel.len() } else { 300.0 };
                    p.vel = to.sub(from).norm().scale(sp);
                    p.pos = from;
                    p.t = (p.t - 0.5).max(0.0);
                    break;
                }
            }
            if p.pierce > 0 {
                p.pierce -= 1;
                continue;
            }
            p.life = -1.0;
            break;
        }
    }

    /// Lo que hay que dibujar de los ataques: campos, escudos y destellos (con el tipo para el color y su opacidad).
    pub fn looks(&self) -> Vec<(Look, String, f32)> {
        let mut out = vec![];
        let pp = self.player.pos;
        for f in &self.fields {
            let t = f.c.typ.clone();
            match &f.kind {
                FieldKind::Mine { arm } => {
                    out.push((Look::Disc { pos: f.pos, r: 7.5 }, "".into(), 0.7));
                    out.push((Look::Disc { pos: f.pos, r: 5.5 }, t, if f.t < *arm { 0.4 } else { 0.95 }));
                }
                FieldKind::Meteor { fall } => {
                    let k = (f.t / fall).clamp(0.0, 1.0);
                    out.push((Look::Disc { pos: f.pos, r: f.r * (0.3 + 0.7 * k) }, "".into(), 0.25));
                }
                FieldKind::Turret { .. } => out.push((Look::Rect { pos: f.pos, hw: 7.0, hh: 7.0 }, t, 0.9)),
                FieldKind::Patch { .. } | FieldKind::Puddle { .. } => out.push((Look::Disc { pos: f.pos, r: f.r }, t, 0.3)),
                FieldKind::Vortex { .. } => {
                    out.push((Look::Disc { pos: f.pos, r: f.r }, t.clone(), 0.18));
                    out.push((Look::Ring { pos: f.pos, r: f.r * (0.5 + 0.5 * (f.t * 6.0).sin().abs()), w: 2.0 }, t, 0.6));
                }
                FieldKind::StunZone { delay } => out.push((Look::Ring { pos: f.pos, r: f.r * (f.t / delay).min(1.0), w: 2.0 }, t, 0.7)),
                FieldKind::Column { follow: _, n, w, h, .. } => {
                    for j in 0..*n {
                        let off = if j > 0 { (if j % 2 == 1 { 1.0 } else { -1.0 }) * (*w + 12.0) * ((j + 1) / 2) as f32 } else { 0.0 };
                        out.push((Look::Rect { pos: V2::new(f.pos.x + off, f.pos.y), hw: w / 2.0, hh: h / 2.0 }, t.clone(), 0.35));
                    }
                }
                FieldKind::Sweep { a, n, .. } => {
                    for r in 0..*n {
                        let aa = a + r as f32 * TAU / *n as f32;
                        out.push((Look::Line { a: pp, b: pp.add_scaled(V2::from_angle(aa), f.c.st.radius), w: f.c.st.width.max(4.0) }, t.clone(), 0.7));
                    }
                }
                FieldKind::Wipe { delay, done, .. } => {
                    if !done {
                        out.push((Look::Rect { pos: pp, hw: WIPE_W, hh: WIPE_H }, t, 0.06 + 0.06 * (f.t / delay).min(1.0)));
                    }
                }
                FieldKind::Ally { .. } => out.push((Look::Disc { pos: f.pos, r: f.r + 2.0 }, t, 0.95)),
                FieldKind::Wings { birds, bombs } => {
                    let ring = if f.c.st.ring > 0.0 { f.c.st.ring } else { 150.0 };
                    for b in birds {
                        out.push((Look::Disc { pos: V2::new(pp.x + b.a.cos() * ring, pp.y + b.a.sin() * ring * 0.7 - 34.0), r: 6.0 }, t.clone(), 0.95));
                    }
                    for b in bombs {
                        let k = (b.t / 0.25).min(1.0);
                        out.push((Look::Disc { pos: b.from.add_scaled(b.to.sub(b.from), k), r: 4.0 }, t.clone(), 0.9));
                    }
                }
                FieldKind::Flask { .. } => out.push((Look::Disc { pos: f.pos, r: 5.0 }, t, if f.t < 0.0 { 0.0 } else { 0.9 })),
                FieldKind::Charge { at } => out.push((Look::Ring { pos: pp, r: PLAYER_R * (3.2 - 2.4 * (f.t / at).min(1.0)), w: 2.0 }, t, 0.8)),
                _ => {}
            }
        }
        // Escudos guardados: girando a tus pies.
        let total: u32 = self.player.moves.iter().map(|m| m.charges).sum();
        if total > 0 {
            let mut k = 0;
            for m in &self.player.moves {
                let typ = self.datos.mv(&m.id).map(|d| d.typ.clone()).unwrap_or_default();
                for _ in 0..m.charges {
                    let a = self.time * 0.9 + k as f32 * TAU / total as f32;
                    out.push((Look::Disc { pos: V2::new(pp.x + a.cos() * PLAYER_R * 1.9, pp.y + a.sin() * PLAYER_R * 0.95 - 5.0), r: 4.0 }, typ.clone(), 0.9));
                    k += 1;
                }
            }
        }
        self.mech_looks(&mut out);
        for f in &self.fx {
            let a = (1.0 - f.t / f.life).clamp(0.0, 1.0);
            let k = (f.t / f.life).clamp(0.0, 1.0);
            let l = match &f.kind {
                FxKind::Ring { r0, r } => Look::Ring { pos: f.pos, r: r0 + (r - r0) * k, w: 3.0 },
                FxKind::Arc { r, dir, arc } => Look::Arc { pos: f.pos, r: *r, dir: *dir, arc: *arc },
                FxKind::Line { b, w } => Look::Line { a: f.pos, b: *b, w: *w },
            };
            out.push((l, f.typ.clone(), a * 0.8));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::datos;

    fn mundo_con(id: &str) -> World {
        let mut w = World::new(9, Rc::new(datos::real()), 25);
        w.spawn_off = true;
        w.player.moves = vec![OwnedMove { id: id.into(), lvl: 1, cd: 0.0, charges: 0, evolved: false, rr: vec![], pp: 0 }];
        w.player.hp_max = 1e9;
        w.player.hp = 1e9;
        w
    }

    fn pon_enemigo(w: &mut World, pos: V2) -> u32 {
        let f = w.datos.cast[0].list[0].clone();
        let mut e = w.make_enemy(&f, pos, 1.0, 0.0, 0.0, 1.0);
        e.hp = 1e6;
        e.hp_max = 1e6;
        e.dmg = 0.0;
        e.speed = 0.0;
        e.fa.behavior = "chase".into();
        // Sin tipo: que ninguna tabla deje un ataque a ×0.
        e.types.clear();
        let id = e.id;
        w.enemies.push(e);
        id
    }

    fn dano(w: &World) -> f32 {
        w.enemies.iter().map(|e| e.hp_max - e.hp).sum()
    }

    #[test]
    fn todas_las_familias_de_la_web_se_lanzan() {
        let d = datos::real();
        let mut kinds: Vec<&str> = d.moves.iter().map(|m| m.kind.as_str()).collect();
        kinds.sort();
        kinds.dedup();
        for k in &kinds {
            assert!(FAMILIES.contains(k), "familia sin hacer: {k}");
        }
        // Cada ataque del juego hace algo con un enemigo delante (los que hacen daño, daño; el resto, su efecto).
        for (m, evo) in d.moves.iter().filter(|m| !m.lvls.is_empty()).flat_map(|m| [(m, false), (m, true)]) {
            if evo && m.evo.is_none() {
                continue;
            }
            let mut w = mundo_con(&m.id);
            if evo {
                w.player.moves[0].lvl = m.max_lvl;
                w.player.moves[0].evolved = true;
            }
            pon_enemigo(&mut w, V2::new(70.0, 0.0));
            pon_enemigo(&mut w, V2::new(90.0, 30.0));
            pon_enemigo(&mut w, V2::new(-60.0, 50.0));
            pon_enemigo(&mut w, V2::new(20.0, -80.0));
            pon_enemigo(&mut w, V2::new(28.0, 12.0));
            // (La ráfaga va hacia donde miras: abajo al empezar.)
            pon_enemigo(&mut w, V2::new(5.0, 60.0));
            for f in 0..(60 * 6) {
                // (Un poco a un lado y a otro: Terratemblor sólo pisa si andas.)
                w.step(Input { mv: V2::new(if (f / 20) % 2 == 0 { 0.2 } else { -0.2 }, 0.0), ..Default::default() });
            }
            let p = &w.player;
            let hizo = dano(&w) > 0.0 || !p.buffs.is_empty() || p.moves[0].charges > 0;
            assert!(hizo, "{} ({}, evolucionado {evo}) no hace nada", m.id, m.kind);
        }
    }

    #[test]
    fn los_pasivos_cambian_los_numeros_como_la_web() {
        let mut w = mundo_con("water-gun");
        let a = w.baked(0).unwrap();
        w.player.pass = vec![("area", 2), ("pspd", 3), ("amt", 2)];
        let b = w.baked(0).unwrap();
        assert!((b.st.size - a.st.size * 1.2).abs() < 1e-3);
        assert!((b.st.speed - a.st.speed * 1.3).abs() < 1e-2);
        assert_eq!(b.st.count, a.st.count + 2.0);
        // Rayo: el grosor con toda la Amplitud y el largo con la mitad.
        let mut w = mundo_con("ice-beam");
        let a = w.baked(0).unwrap();
        w.player.pass = vec![("area", 2)];
        let b = w.baked(0).unwrap();
        assert!((b.st.width - a.st.width * 1.2).abs() < 1e-3);
        assert!((b.st.radius - a.st.radius * 1.1).abs() < 1e-2);
        // Réplica con tope: nunca más de EXTRA_MAX sobre lo de su nivel.
        let mut w = mundo_con("water-gun");
        w.player.pass = vec![("amt", 9)];
        assert_eq!(w.baked(0).unwrap().st.count, a_count("water-gun") + 4.0);
    }

    impl World {
        fn baked_for(&mut self, id: &str) -> Cast {
            let keep = self.player.moves.clone();
            self.player.moves = vec![OwnedMove { id: id.into(), lvl: 1, cd: 0.0, charges: 0, evolved: false, rr: vec![], pp: 0 }];
            let c = self.baked(0).unwrap();
            self.player.moves = keep;
            c
        }
    }

    fn a_count(id: &str) -> f32 {
        datos::real().mv(id).unwrap().lvls[0].count
    }

    #[test]
    fn la_orbita_gira_y_vuelve_a_golpear() {
        let mut w = mundo_con("fire-spin");
        let d = datos::real();
        let orbit = d.moves.iter().find(|m| m.kind == "orbit" && m.id != "fire-spin").unwrap().id.clone();
        w.player.moves[0].id = orbit;
        let id = pon_enemigo(&mut w, V2::new(0.0, 0.0));
        let _ = id;
        for _ in 0..120 {
            w.step(Input::default());
        }
        let n = w.shots.iter().filter(|s| s.orb.is_some()).count();
        assert!(n >= 1);
        assert!(dano(&w) > 0.0);
    }

    #[test]
    fn el_escudo_para_un_golpe() {
        let mut w = mundo_con("kings-shield");
        for _ in 0..30 {
            w.step(Input::default());
        }
        assert!(w.player.moves[0].charges >= 1, "gana un escudo");
        let hp = w.player.hp;
        let c0 = w.player.moves[0].charges;
        let f = w.datos.cast[0].list[0].clone();
        let mut e = w.make_enemy(&f, V2::new(5.0, 0.0), 1.0, 1.0, 0.0, 1.0);
        e.dmg = 50.0;
        e.hp = 1e6;
        e.hp_max = 1e6;
        w.enemies.push(e);
        w.step(Input::default());
        assert_eq!(w.player.hp, hp, "no le entra el golpe");
        assert_eq!(w.player.moves[0].charges, c0 - 1);
    }

    #[test]
    fn el_potenciador_sube_la_velocidad() {
        let mut w = mundo_con("agility");
        w.step(Input::default());
        assert!(w.player.buff_k("spd") > 0.0);
        let x0 = w.player.pos.x;
        w.step(Input { mv: V2::new(1.0, 0.0), ..Default::default() });
        let fast = w.player.pos.x - x0;
        w.player.buffs.clear();
        let x1 = w.player.pos.x;
        w.player.moves.clear();
        w.step(Input { mv: V2::new(1.0, 0.0), ..Default::default() });
        assert!(fast > w.player.pos.x - x1);
    }

    #[test]
    fn el_bumeran_vuelve() {
        let mut w = mundo_con("bonemerang");
        pon_enemigo(&mut w, V2::new(150.0, 0.0));
        w.step(Input::default());
        assert_eq!(w.shots.len(), 1);
        // Sin blanco no se lanza otro: se ve sólo el primero.
        w.enemies.clear();
        let mut far = 0.0f32;
        for _ in 0..240 {
            w.step(Input::default());
            if let Some(s) = w.shots.first() {
                far = far.max(s.pos.x);
            }
            if w.shots.is_empty() {
                break;
            }
        }
        assert!(far > 150.0, "llega lejos ({far})");
        assert!(w.shots.is_empty(), "y vuelve a ti");
    }

    #[test]
    fn evoluciona_con_su_pasiva() {
        let mut w = mundo_con("water-gun");
        let max = w.datos.mv("water-gun").unwrap().max_lvl;
        assert!(!w.can_evolve(0));
        w.player.moves[0].lvl = max;
        w.player.pass = vec![("pspd", 4)];
        assert!(!w.can_evolve(0), "Propulsión 4 de 10: aún no");
        w.player.pass = vec![("pspd", 5)];
        assert!(w.can_evolve(0));
        let antes = w.baked(0).unwrap();
        w.player.moves[0].evolved = true;
        let despues = w.baked(0).unwrap();
        assert!(despues.dmg > antes.dmg * 1.9);
        assert_eq!(w.move_name(0, false), "Escaldar");
        assert!(!w.can_evolve(0));
        let (t, _) = w.card_text(&Card::Evo(0), false);
        assert_eq!(t, "Pistola Agua → Escaldar");
    }

    #[test]
    fn jefe_con_fases_tope_y_furia() {
        let mut w = mundo_con("tackle");
        w.player.moves.clear();
        pon_enemigo(&mut w, V2::new(300.0, 0.0));
        let e = &mut w.enemies[0];
        e.boss = true;
        e.hp_max = 10000.0;
        e.hp = 10000.0;
        e.bs = Some(BossState { phases: vec![0.5], ttk: 15.0, cap_rate: 1e9, cap_max: 1e9, cap_pool: 1e9, wear_k: 1.0, ..Default::default() });
        let c = w.baked_for("tackle");
        // Un golpe enorme se queda en el umbral del 50 % y cambia de fase.
        w.hit(0, 1e6, &c, V2::default(), 0.0);
        assert_eq!(w.enemies[0].hp, 5000.0);
        w.step(Input::default());
        assert!(w.enemies[0].bs.as_ref().unwrap().phase_t > 2.0);
        assert!(matches!(w.banner, Some((Banner::Fury(_), _))), "la última fase es furia");
        // Intocable mientras cambia de fase.
        w.hit(0, 1e6, &c, V2::default(), 0.0);
        assert_eq!(w.enemies[0].hp, 5000.0);
        // Tope de daño: con el depósito vacío, sólo entra el 15 %.
        let b = w.enemies[0].bs.as_mut().unwrap();
        b.phase_t = 0.0;
        b.cap_pool = 0.0;
        b.cap_rate = 0.0;
        w.hit(0, 1000.0, &c, V2::default(), 0.0);
        let lost = 5000.0 - w.enemies[0].hp;
        let e = &w.enemies[0];
        assert!((lost - 1000.0 * e.def_k * 0.15 * w.datos.type_mult(&c.typ, &e.types) * e.taken(&c.cat)).abs() < 1.0, "{lost}");
    }

    #[test]
    fn modo_prueba() {
        let mut w = mundo_con("tackle");
        w.set_moves(vec!["thunderbolt".into(), "no-existe".into(), "spikes".into()]);
        assert_eq!(w.player.moves.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), vec!["thunderbolt", "spikes"]);
        w.god = true;
        w.player.hp_max = 50.0;
        w.player.hp = 50.0;
        let f = w.datos.cast[0].list[0].clone();
        let mut e = w.make_enemy(&f, V2::new(5.0, 0.0), 1.0, 1.0, 0.0, 1.0);
        e.dmg = 500.0;
        e.hp = 1e6;
        w.enemies.push(e);
        for _ in 0..120 {
            w.step(Input::default());
        }
        assert_eq!(w.player.hp, 50.0);
        assert!(!w.over);
    }

    #[test]
    fn la_cadena_salta_entre_enemigos() {
        let mut w = mundo_con("thunderbolt");
        for k in 0..4 {
            pon_enemigo(&mut w, V2::new(60.0 + k as f32 * 50.0, 0.0));
        }
        w.step(Input::default());
        let tocados = w.enemies.iter().filter(|e| e.hp < e.hp_max).count();
        assert_eq!(tocados, 4);
    }
}
