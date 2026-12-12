//! Las piezas de firma que sólo usan los legendarios de las grietas y algunos jefes del calendario
//! (G.BossSig de `entities/enemy.js`): fissure, flood, echo, storm, surf, timewarp, whirl, gale, dark,
//! dashes, drive, outrage, barrage, bubbles, yawn, swap, spin, decoy, volley, warp, pass, forms, terrain,
//! cage, box, bloom, perfume, whirlpool, bomb, multitype, splash, truant y slam. Metrónomo va en firmas.rs.
//! Las que mueven al jefe (embestidas, Nitrochoque, Enfado, Explosión) llevan su estado en `SigMv`.

use super::firmas::{Eff, OnEnd, PoolFx, SField, SKind, SigCast, SigO};
use super::jefes::{BossAi, HzKind, Jump};
use super::*;

/// Embestidas rapidísimas hacia ti (dashes).
#[derive(Clone, Debug)]
pub struct Dash {
    n: u32,
    k: u32,
    /// 0 apunta, 1 va, 2 acabó.
    ph: u8,
    pt: f32,
    ang: f32,
    s: V2,
    len: f32,
    dur: f32,
    w: f32,
    big: bool,
    o: SigO,
    less: f32,
    trails: Vec<(V2, V2)>,
}

/// Cómo se mueve el jefe mientras lanza su firma (c.mv de la web).
#[derive(Clone, Debug)]
pub enum SigMv {
    Dash(Dash),
    /// Nitrochoque: vuelta a tu alrededor dejando fuego y luego te atraviesa.
    Drive { cen: V2, a: f32, dir: f32, last: V2, acc: f32, done: f32, ph: u8, go: f32, go_at: f32, ang: f32 },
    /// Enfado: te persigue sin parar.
    Outrage,
    /// Explosión: se lanza a por ti y estalla.
    Bomb { ph: u8, go: f32, ang: f32 },
}

const PLATES: [&str; 17] =
    ["fire", "water", "grass", "electric", "ice", "fighting", "poison", "ground", "flying", "psychic", "bug", "rock", "ghost", "dragon", "dark", "steel", "fairy"];
const TYPES: [&str; 18] = [
    "normal", "fire", "water", "grass", "electric", "ice", "fighting", "poison", "ground", "flying", "psychic", "bug", "rock", "ghost", "dragon", "dark", "steel", "fairy",
];

/// Dónde está cada orbe de unos brazos que giran (spinOrbs).
pub(super) fn spin_orbs(f: &SField) -> Vec<V2> {
    let mut out = vec![];
    if let SKind::Spin { arms, per, r0, r1, av, a0, .. } = &f.kind {
        let k = ((f.t - f.delay) / (f.dur - f.delay).max(0.1)).clamp(0.0, 1.0);
        let base = r0 + (r1 - r0) * k;
        let sg = if *av < 0.0 { -1.0 } else { 1.0 };
        for a in 0..*arms {
            for j in 0..*per {
                let an = a0 + av * f.t + a as f32 / *arms as f32 * TAU + j as f32 * 0.32 * sg;
                let rr = base + j as f32 * if r1 > r0 { -34.0 } else { 34.0 };
                if rr > 4.0 {
                    out.push(V2::new(f.pos.x + an.cos() * rr, f.pos.y + an.sin() * rr * 0.82));
                }
            }
        }
    }
    out
}

impl World {
    fn sd(&self, i: usize) -> f32 {
        self.enemies[i].shot_dmg
    }

    /// Se cura una parte de su vida.
    pub(super) fn sig_heal(&mut self, i: usize, frac: f32) {
        let e = &mut self.enemies[i];
        if e.hp > 0.0 {
            e.hp = (e.hp + e.hp_max * frac).min(e.hp_max);
        }
    }

    fn cast_mut(&mut self, i: usize) -> Option<&mut SigCast> {
        self.enemies[i].ai.as_mut().and_then(|a| a.sg.cast.as_mut())
    }

    fn tp(&mut self, i: usize, p: V2) {
        let rr = self.enemies[i].r.min(22.0);
        self.enemies[i].pos = self.free_near(p, rr);
    }

    fn near_player(&mut self, d0: f32, d1: f32, k: f32) -> V2 {
        let p = self.player.pos;
        let a = self.rng.next_f32() * TAU;
        let d = self.rand(d0, d1);
        V2::new(p.x + a.cos() * d, p.y + a.sin() * d * k)
    }

    fn pool(&mut self, i: usize, pos: V2, r: f32, delay: f32, dur: f32, dot: f32, slow: f32, fx: PoolFx) -> &mut SField {
        self.sfield(i, SKind::Pool { r, dot, tick: 0.0, fx, inn: 0.0 }, pos, delay, dur, 0.0, slow)
    }

    fn band(&mut self, i: usize, a: V2, b: V2, w: f32, dur: f32, dot: f32, slow: f32) {
        self.sfield(i, SKind::Band { to: b, w, dot, tick: 0.0 }, a, 0.0, dur, 0.0, slow);
    }

    /// Orbe que te persigue (los de varias piezas).
    fn orb(&mut self, i: usize, pos: V2, vel: V2, spd: f32, turn: f32, r: f32, dur: f32, dmg: f32, eff: Eff) {
        let f = self.sfield(i, SKind::Orb { vel, spd, turn, r, back: false, home: pos, hit: false }, pos, 0.0, dur, dmg, 0.0);
        f.eff = eff;
    }

    fn szone(&mut self, i: usize, p: V2, r: f32, delay: f32, dmg: f32) {
        let g = self.new_grp();
        self.sig_hz(i, HzKind::Zone { r }, p, delay, dmg, g);
    }

    fn beam_at(&mut self, i: usize, from: V2, ang: f32, len: f32, w: f32, delay: f32, dmg: f32, g: u32) {
        self.sig_hz(i, HzKind::Beam { angle: ang, len, w }, from, delay, dmg, g);
    }

    fn aim(&self, i: usize) -> f32 {
        self.player.pos.sub(self.enemies[i].pos).angle()
    }

    fn sign(&mut self) -> f32 {
        if self.rng.next_f32() < 0.5 {
            -1.0
        } else {
            1.0
        }
    }

    /// Cada fotograma de un jefe con firma (tickBoss): Geocontrol, armadura de un rato y Ho-Oh que renace.
    pub(super) fn sig_boss_tick(&mut self, i: usize, ai: &mut BossAi) {
        let now = self.time;
        if ai.sg.rush_t > now {
            ai.cd -= DT * 0.7;
        }
        if ai.sg.armor_t > 0.0 {
            if now < ai.sg.armor_t {
                ai.sg.k = ai.sg.k.min(0.4);
            } else {
                ai.sg.armor_t = 0.0;
                ai.sg.k = 1.0;
            }
        }
        let e = &self.enemies[i];
        if !ai.sg.reborn && ai.sg.sig.is_some_and(|s| s.o.has("rebirth")) && e.hp > 0.0 && e.hp < e.hp_max * 0.3 {
            ai.sg.reborn = true;
            self.sig_heal(i, 0.25);
            self.say("¡Ceniza Sagrada!".into(), "Sacred Ash!".into());
        }
    }

    // ---------------- embestidas ----------------

    pub(super) fn dash_new(&mut self, i: usize, o: SigO, fury: bool, less: f32) -> Dash {
        let n = if o.n > 0 { o.n } else { 3 } + fury as u32;
        let big = o.big;
        let short = o.has("short");
        let charge = o.has("charge");
        let len = if short {
            230.0
        } else if big {
            if charge {
                700.0
            } else {
                520.0
            }
        } else {
            380.0
        };
        let dur = if short {
            0.18
        } else if big {
            0.42
        } else {
            0.28
        };
        let w = (self.enemies[i].r * 2.0 + if big { 40.0 } else { 14.0 }).round();
        let wind = if charge {
            1.4
        } else if o.has("quick") {
            0.26
        } else if short {
            0.36
        } else {
            0.55
        };
        let mut d = Dash { n, k: 0, ph: 0, pt: wind, ang: 0.0, s: V2::default(), len, dur, w, big, o, less, trails: vec![] };
        self.dash_aim(i, &mut d);
        d
    }

    fn dash_aim(&mut self, i: usize, d: &mut Dash) {
        let o = d.o;
        // Velocidad Extrema (Arcanine): aparece de golpe a tu lado y embiste desde ahí.
        if o.has("blink") {
            let b = self.rng.next_f32() * TAU;
            let p = self.player.pos;
            self.tp(i, V2::new(p.x + b.cos() * 190.0, p.y + b.sin() * 150.0));
        }
        let (e, er) = (self.enemies[i].pos, self.enemies[i].r);
        d.ang = self.aim(i);
        d.s = e;
        let k = if d.big {
            1.6
        } else if o.has("short") {
            0.95
        } else {
            1.15
        };
        let g = self.new_grp();
        let dmg = self.enemies[i].dmg * k;
        self.beam_at(i, e, d.ang, d.len + er, d.w, d.pt + d.dur, dmg, g);
        // Megacuerno (Heracross): te lanza por los aires.
        if o.has("toss") {
            let delay = d.pt + d.dur * 0.6;
            let f = self.sfield(i, SKind::Zap { r: 0.0, ang: d.ang, len: d.len + er, w: d.w, p: 520.0, done: false }, e, delay, delay + 0.2, 0.0, 0.0);
            f.eff = Eff::Knock(520.0);
        }
        self.enemies[i].face = V2::from_angle(d.ang);
    }

    fn boss_go(&mut self, i: usize, v: V2) {
        let e = &mut self.enemies[i];
        let st = v.scale(DT);
        let (x, y) = self.map.slide(e.pos.x, e.pos.y, st.x, st.y, e.r * 0.8);
        e.pos = V2::new(x, y);
        if v.len2() > 1.0 {
            e.face = v.norm();
        }
    }

    /// Lo que mueve al jefe en su firma. Devuelve si sigue.
    pub(super) fn sig_move(&mut self, i: usize, ai: &mut BossAi, c: &mut SigCast, mv: &mut SigMv) -> bool {
        match mv {
            SigMv::Dash(d) => {
                d.pt -= DT;
                if d.ph == 0 {
                    if d.pt <= 0.0 {
                        d.ph = 1;
                        d.pt = d.dur;
                    }
                    return true;
                }
                if d.pt > 0.0 {
                    let v = V2::from_angle(d.ang).scale(d.len / d.dur);
                    self.boss_go(i, v);
                    return true;
                }
                let o = d.o;
                let pos = self.enemies[i].pos;
                let sd = self.sd(i);
                if !o.kind.is_empty() {
                    let dot = if matches!(o.kind, "elec" | "fire") { (sd * 0.2).round() } else { 0.0 };
                    let slow = if matches!(o.kind, "water" | "mist") { 1.0 } else { 0.0 };
                    self.band(i, d.s, pos, 30.0, if o.has("live") { 2.6 } else { 4.0 }, dot, slow);
                    d.trails.push((d.s, pos));
                }
                if o.has("rocks") {
                    let mut tmp = SigCast { t: 0.0, end: 0.0, on_end: vec![], lurk: None, mv: None };
                    let ro = SigO { n: 3, pat: "around", r: 40.0, delay: 0.8, ..SigO::default() };
                    self.p_strikes(i, &mut tmp, &ro, false, d.less);
                }
                if o.has("recoil") {
                    let e = &mut self.enemies[i];
                    e.hp = (e.hp - e.hp_max * 0.02).max(1.0);
                }
                d.k += 1;
                if d.k >= d.n {
                    d.ph = 2;
                    if o.has("beam") {
                        let a = self.aim(i);
                        let g = self.new_grp();
                        self.beam_at(i, pos, a, 620.0, 50.0, 1.0, sd * 1.6, g);
                    }
                    // Puños Plasma (Zeraora): su rastro eléctrico estalla.
                    if o.has("live") {
                        let g = self.new_grp();
                        for (a, b) in d.trails.clone() {
                            let v = b.sub(a);
                            self.beam_at(i, a, v.angle(), v.len() + 10.0, 34.0, 0.8, sd * 1.1, g);
                        }
                    }
                    if o.has("ghost") {
                        ai.sg.hidden = false;
                    }
                    // Asalto Espadón (Baxcalibur): queda expuesto.
                    if o.has("exposed") {
                        ai.sg.vuln = (2.0, self.time + 2.6);
                    }
                    c.end = c.t
                        + if o.has("beam") {
                            1.2
                        } else if o.has("live") {
                            0.9
                        } else {
                            0.3
                        };
                    return false;
                }
                d.ph = 0;
                d.pt = if o.has("quick") {
                    0.22
                } else if o.has("short") {
                    0.3
                } else {
                    0.4
                };
                self.dash_aim(i, d);
                true
            }
            SigMv::Drive { cen, a, dir, last, acc, done, ph, go, go_at, ang } => {
                const RR: f32 = 210.0;
                match *ph {
                    0 => {
                        if c.t >= 0.5 {
                            *ph = 1;
                        }
                    }
                    1 => {
                        *a += *dir * DT * 2.6;
                        *done += DT * 2.6;
                        *acc += DT;
                        let pos = self.enemies[i].pos;
                        if *acc >= 0.22 {
                            *acc = 0.0;
                            let dot = (self.sd(i) * 0.2).round();
                            self.band(i, *last, pos, 28.0, 3.6, dot, 0.0);
                            *last = pos;
                        }
                        if *done >= TAU {
                            *ph = 2;
                            let b = self.aim(i);
                            *ang = b;
                            let (w, dmg) = ((self.enemies[i].r * 2.0 + 30.0).round(), self.enemies[i].dmg * 1.4);
                            let g = self.new_grp();
                            self.beam_at(i, pos, b, RR * 2.2, w, 0.5, dmg, g);
                            *go_at = c.t + 0.5;
                        } else {
                            let tgt = V2::new(cen.x + a.cos() * RR, cen.y + a.sin() * RR * 0.8);
                            self.boss_go(i, tgt.sub(pos).scale(1.0 / DT));
                        }
                    }
                    2 => {
                        if c.t >= *go_at {
                            *ph = 3;
                            *go = 0.36;
                        }
                    }
                    3 => {
                        *go -= DT;
                        if *go <= 0.0 {
                            *ph = 4;
                            c.end = c.t + 0.3;
                            return false;
                        }
                        self.boss_go(i, V2::from_angle(*ang).scale(RR * 2.2 / 0.36));
                    }
                    _ => return false,
                }
                true
            }
            SigMv::Outrage => {
                if c.t < 0.6 {
                    return true;
                }
                let a = self.aim(i);
                let sp = (self.enemies[i].speed * 2.6).max(150.0);
                self.boss_go(i, V2::from_angle(a).scale(sp));
                if self.rng.next_f32() < DT * 3.0 {
                    let p = self.enemies[i].pos.add_scaled(V2::from_angle(a), 40.0);
                    let sd = self.sd(i);
                    self.szone(i, p, 50.0, 0.45, sd * 0.8);
                }
                true
            }
            SigMv::Bomb { ph, go, ang } => {
                match *ph {
                    0 => {
                        if c.t >= 0.7 {
                            *ang = self.aim(i);
                            *go = (self.player.pos.sub(self.enemies[i].pos).len() / 700.0).min(0.45);
                            *ph = 1;
                        }
                    }
                    _ => {
                        *go -= DT;
                        if *go <= 0.0 {
                            let (p, sd) = (self.enemies[i].pos, self.sd(i));
                            self.szone(i, p, 150.0, 0.95, sd * 2.0);
                            return false;
                        }
                        self.boss_go(i, V2::from_angle(*ang).scale(700.0));
                    }
                }
                true
            }
        }
    }

    // ---------------- las piezas ----------------

    pub(super) fn p_leg(&mut self, i: usize, ai: &mut BossAi, c: &mut SigCast, p: &str, o: &SigO, fury: bool, less: f32) {
        let id = self.enemies[i].id;
        let (e, er, sd) = (self.enemies[i].pos, self.enemies[i].r, self.sd(i));
        let fz = fury as u32;
        let o = *o;
        let now = self.time;
        match p {
            // Grietas desde el jefe (una hacia ti) que dejan el suelo ardiendo (o seco: frena).
            "fissure" => {
                let n = if o.n > 0 { o.n } else { 5 } + 2 * fz;
                let a0 = self.aim(i);
                let g = self.new_grp();
                let as_: Vec<f32> = (0..n).map(|k| a0 + k as f32 * TAU / n as f32).collect();
                for (k, &a) in as_.iter().enumerate() {
                    self.beam_at(i, e, a, 400.0, 30.0, 1.0 + k as f32 * 0.05, sd * 1.15, g);
                }
                let dry = o.has("dry");
                self.job(id, 1.1, move |w, i| {
                    let dot = if dry { 0.0 } else { (w.sd(i) * 0.22).round() };
                    for a in as_ {
                        w.band(i, e, e.add_scaled(V2::from_angle(a), 400.0), 30.0, 6.0, dot, if dry { 1.0 } else { 0.0 });
                    }
                });
                c.end = 1.7;
            }
            // Inunda alrededor del jefe (frena) y lanza anillos de disparos con un hueco.
            "flood" => {
                let r = if o.r > 0.0 { o.r } else { 240.0 };
                let n = if o.n > 0 { o.n } else { 3 } + fz;
                self.pool(i, e, r, 0.4, 8.0, 0.0, 1.0, PoolFx::Plain);
                let mut g = self.rng.next_f32() * TAU;
                for k in 0..n {
                    let gap = g;
                    self.job(id, 0.8 + k as f32 * 0.6, move |w, i| {
                        let m = (16.0 * less).round() as usize;
                        for j in 0..m {
                            let u = j as f32 / m as f32 * TAU;
                            if u < 0.5 {
                                continue;
                            }
                            w.boss_fire(i, gap + u, 130.0, 0.7, 9.0, 3.6);
                        }
                    });
                    g += self.rand(1.2, 2.2);
                }
                c.end = 0.8 + n as f32 * 0.6 + 0.2;
            }
            // Celebi: relojes donde estuviste que estallan un poco después.
            "echo" => {
                let n = if o.n > 0 { o.n } else { 8 } + 2 * fz;
                let g = self.new_grp();
                for k in 0..n {
                    self.job(id, 0.3 + k as f32 * 0.3, move |w, i| {
                        let (p, sd) = (w.player.pos, w.sd(i));
                        w.sig_hz(i, HzKind::Zone { r: 42.0 }, p, 1.5, sd * 0.95, g);
                    });
                }
                c.end = 0.5 + n as f32 * 0.3;
            }
            // Zapdos: nubes que te persiguen y descargan rayos debajo (sigue mientras ataca).
            "storm" => {
                let n = if o.n > 0 { o.n } else { 3 } + fz;
                let tag = self.new_grp();
                let pp = self.player.pos;
                for k in 0..n {
                    let a = k as f32 / n as f32 * TAU + self.rng.next_f32();
                    self.sfield(i, SKind::Cloud { spd: 62.0, tag }, V2::new(pp.x + a.cos() * 170.0, pp.y + a.sin() * 170.0 * 0.8), 0.0, 6.2, 0.0, 0.0);
                }
                for j in 0..6u32 {
                    self.job(id, 1.1 + j as f32 * 0.8, move |w, i| {
                        let g = w.new_grp();
                        let sd = w.sd(i);
                        let pts: Vec<V2> = w.sfields.iter().filter(|f| matches!(f.kind, SKind::Cloud { tag: t, .. } if t == tag)).map(|f| f.pos).collect();
                        for (k, p) in pts.into_iter().enumerate() {
                            if (j as usize + k) % 2 == 1 && j < 5 {
                                continue;
                            }
                            w.sig_hz(i, HzKind::Zone { r: 46.0 }, p, 0.55, sd * 1.05, g);
                        }
                    });
                }
                c.end = 1.2;
            }
            // Suicune: una ola que cruza la arena de lado a lado (con un hueco por donde pasar).
            "surf" => {
                let n = if o.n > 0 { o.n } else { 2 } + fz;
                let pp = self.player.pos;
                let mut a = self.aim(i);
                for k in 0..n {
                    let dir = V2::from_angle(a);
                    let s = pp.add_scaled(dir, -300.0);
                    let gap = self.rand(-150.0, 150.0).round();
                    let delay = 0.8 + k as f32 * 1.3;
                    self.sfield(i, SKind::Sweep { dir, spd: 210.0, l: 560.0, th: 36.0, gap, gw: 52.0, hit: false }, s, delay, delay + 3.1, sd * 1.25, 1.0);
                    a += PI * if k % 2 == 1 { 0.5 } else { 1.0 } + self.rand(-0.3, 0.3);
                }
                c.end = 1.2 + n as f32 * 0.4;
            }
            // Dialga: el tiempo va lento para ti y dispara un rayo enorme.
            "timewarp" => {
                self.sfield(i, SKind::SlowAll { r: 1200.0 }, e, 0.3, 3.0, 0.0, 0.0);
                self.job(id, 0.6, move |w, i| {
                    let (e, sd, a) = (w.enemies[i].pos, w.sd(i), w.aim(i));
                    let g = w.new_grp();
                    w.beam_at(i, e, a, 760.0, 64.0, 1.4, sd * 1.9, g);
                    if fury {
                        for s in [-0.6, 0.6] {
                            w.beam_at(i, e, a + s, 760.0, 40.0, 1.7, sd * 1.4, g);
                        }
                    }
                });
                c.end = 2.5;
            }
            // Keldeo: un tajo larguísimo que da la vuelta entera a su alrededor.
            "whirl" => {
                let a0 = self.aim(i) + PI * 0.6;
                let dir = self.sign();
                let g = self.new_grp();
                for k in 0..18 {
                    self.beam_at(i, e, a0 + dir * k as f32 / 18.0 * TAU, 330.0, 34.0, 0.95 + k as f32 * 0.07, sd * 1.2, g);
                }
                c.end = 0.95 + 18.0 * 0.07 + 0.2;
            }
            // Viento que te empuja (y luego un rayo, o tornados; el de Tornadus cambia de dirección).
            "gale" => {
                let a = self.aim(i);
                let blow = |w: &mut World, an: f32, t0: f32, d: f32| {
                    w.sfield(i, SKind::Push { r: 1200.0, f: 92.0, dir: V2::from_angle(an), rad: false }, e, t0, t0 + d, 0.0, 0.0);
                };
                if o.has("shift") {
                    let mut b = a;
                    for k in 0..3 {
                        blow(self, b, 0.3 + k as f32 * 1.1, 1.1);
                        b += self.sign() * self.rand(1.6, 2.4);
                    }
                } else {
                    blow(self, a, 0.3, 2.9);
                }
                let fx = if o.has("lure") { PoolFx::Pull } else { PoolFx::Plain };
                for _ in 0..o.n {
                    let at = self.near_player(60.0, 160.0, 1.0);
                    let vel = V2::new(self.rand(-45.0, 45.0).round(), self.rand(-35.0, 35.0).round());
                    let dot = (sd * 0.3).round();
                    self.pool(i, at, 38.0, 0.5, 5.5, dot, 0.0, fx).vel = vel;
                }
                if o.has("beam") {
                    self.job(id, 1.0, |w, i| {
                        let (e, sd, a) = (w.enemies[i].pos, w.sd(i), w.aim(i));
                        let g = w.new_grp();
                        w.beam_at(i, e, a, 660.0, 46.0, 1.0, sd * 1.6, g);
                    });
                }
                c.end = 2.4;
            }
            // Oscuridad: sólo ves cerca de ti, con charcos que te frenan (o te duermen); Lunala, un rayo que barre.
            "dark" => {
                self.sfield(i, SKind::Dark { soft: false }, e, 0.0, 6.5, 0.0, 0.0);
                let n = if o.n > 0 { o.n } else { 4 };
                for _ in 0..n {
                    let at = self.near_player(50.0, 140.0, 0.8);
                    if o.sleep {
                        self.pool(i, at, 50.0, 0.8, 6.5, 0.0, 0.0, PoolFx::Sleep);
                    } else {
                        self.pool(i, at, 50.0, 0.8, 6.5, 0.0, 1.2, PoolFx::Plain);
                    }
                }
                if o.has("sweep") {
                    self.job(id, 0.9, |w, i| {
                        let a = w.aim(i);
                        let dir = w.sign();
                        let g = w.new_grp();
                        let id = w.enemies[i].id;
                        for k in 0..12 {
                            w.job(id, k as f32 * 0.1, move |w, i| {
                                let (e, sd) = (w.enemies[i].pos, w.sd(i));
                                w.beam_at(i, e, a - dir * 0.8 + dir * 1.6 * k as f32 / 11.0, 700.0, 48.0, 0.9, sd * 1.25, g);
                            });
                        }
                    });
                }
                c.end = if o.has("sweep") { 2.6 } else { 1.4 };
            }
            "dashes" => {
                if o.has("ghost") {
                    ai.sg.hidden = true;
                }
                let d = self.dash_new(i, o, fury, less);
                c.mv = Some(SigMv::Dash(d));
                c.end = 99.0;
            }
            "drive" => {
                let pp = self.player.pos;
                c.mv = Some(SigMv::Drive {
                    cen: pp,
                    a: e.sub(pp).angle(),
                    dir: self.sign(),
                    last: e,
                    acc: 0.0,
                    done: 0.0,
                    ph: 0,
                    go: 0.0,
                    go_at: 0.0,
                    ang: 0.0,
                });
                c.end = 6.0;
            }
            "outrage" => {
                c.mv = Some(SigMv::Outrage);
                c.end = 3.6;
                c.on_end.push(OnEnd::Expose(1.5, 2.4));
            }
            // Spectrier: orbes que llegan desde los bordes y se cierran sobre ti.
            "barrage" => {
                let n = (((if o.n > 0 { o.n } else { 10 } + 2 * fz) as f32 * less).round() as usize).max(6);
                self.job(id, 0.7, move |w, i| {
                    let p = w.player.pos;
                    let a0 = w.rng.next_f32() * TAU;
                    let sd = w.sd(i);
                    for k in 0..n {
                        let a = a0 + k as f32 / n as f32 * TAU;
                        let at = V2::new(p.x + a.cos() * 430.0, p.y + a.sin() * 300.0);
                        w.orb(i, at, V2::from_angle(a).scale(-60.0), 120.0 + (k % 3) as f32 * 18.0, 0.7, 9.0, 5.0, sd * 0.85, Eff::None);
                    }
                });
                c.end = 1.1;
            }
            // Phione: burbujas lentas que flotan hacia ti; con la lluvia se cura.
            "bubbles" => {
                let n = (((if o.n > 0 { o.n } else { 9 } + 3 * fz) as f32 * less).round() as usize).max(5);
                let dur = if o.dur > 0.0 { o.dur } else { 8.0 };
                self.job(id, 0.5, move |w, i| {
                    let (e, sd) = (w.enemies[i].pos, w.sd(i));
                    for k in 0..n {
                        let a = k as f32 / n as f32 * TAU;
                        let at = V2::new(e.x + a.cos() * 30.0, e.y - 20.0 + a.sin() * 20.0);
                        w.orb(i, at, V2::from_angle(a).scale(70.0), 52.0 + (k % 3) as f32 * 8.0, 1.1, 11.0, dur, sd * 0.8, Eff::None);
                    }
                });
                for k in 1..=5 {
                    self.job(id, k as f32 * 1.2, |w, i| {
                        if w.wx() == Some("rain") {
                            w.sig_heal(i, 0.012);
                        }
                    });
                }
                c.end = 1.0;
            }
            // Uxie: burbujas de sueño; si te da una, a los 2 s te duermes un momento.
            "yawn" => {
                let n = (((if o.n > 0 { o.n } else { 5 } + fz) as f32 * less).round() as usize).max(3);
                self.job(id, 0.6, move |w, i| {
                    let (e, er, sd) = (w.enemies[i].pos, w.enemies[i].r, w.sd(i));
                    for k in 0..n {
                        let a = k as f32 / n as f32 * TAU;
                        let at = V2::new(e.x + a.cos() * er * 1.4, e.y - er * 0.4);
                        w.orb(i, at, V2::from_angle(a).scale(90.0), 84.0, 1.8, 10.0, 6.0, sd * 0.6, Eff::Yawn);
                    }
                    for _ in 0..2 {
                        let at = w.near_player(80.0, 150.0, 0.8);
                        w.pool(i, at, 48.0, 0.6, 6.0, 0.0, 1.0, PoolFx::Plain);
                    }
                });
                c.end = 1.1;
            }
            // Manaphy: corazones que te siguen y luego se cambia de sitio contigo.
            "swap" => {
                let oo = SigO { n: if o.n > 0 { o.n } else { 4 }, ..SigO::default() };
                self.p_orbs(i, c, &oo, false, less);
                self.job(id, 0.7, |w, i| {
                    let (ox, tx) = (w.enemies[i].pos, w.player.pos);
                    let id = w.enemies[i].id;
                    w.sfield(i, SKind::Portal, ox, 0.0, 1.5, 0.0, 0.0);
                    w.sfield(i, SKind::Portal, tx, 0.0, 1.5, 0.0, 0.0);
                    w.job(id, 1.1, move |w, i| {
                        // Tu Pokémon pasa a donde estaba Manaphy (si cabe).
                        if !w.map.blocked(ox.x, ox.y, PLAYER_R) {
                            w.player.pos = ox;
                        }
                        w.tp(i, tx);
                        let sd = w.sd(i);
                        w.szone(i, tx, 70.0, 0.25, sd * 1.1);
                    });
                });
                c.end = 2.3;
            }
            // Brazos de orbes que giran: alrededor del jefe (Cresselia) o de ti, cerrándose (Meltan).
            "spin" => {
                let arms = if o.n > 0 { o.n } else { 3 } + fz;
                let dir = self.sign();
                let a0 = self.rng.next_f32() * TAU;
                if o.has("around") {
                    let pp = self.player.pos;
                    self.sfield(i, SKind::Spin { arms, per: 2, r0: 230.0, r1: 26.0, av: 1.5 * dir, a0, cd: 0.0, boss: 0, track: true }, pp, 0.6, 4.2, sd * 0.9, 0.0);
                } else {
                    self.sfield(i, SKind::Spin { arms, per: 3, r0: 40.0, r1: 300.0, av: 1.2 * dir, a0, cd: 0.0, boss: id, track: false }, e, 0.5, 4.8, sd * 0.9, 0.0);
                }
                if o.heal > 0.0 {
                    let h = o.heal;
                    self.job(id, 1.6, move |w, i| w.sig_heal(i, h));
                }
                c.end = 1.8;
            }
            // Gengar: copias de sí mismo que disparan Bolas Sombra; sólo una es de verdad.
            "decoy" => {
                let n = if o.n > 0 { o.n } else { 3 } as usize;
                let pp = self.player.pos;
                let a0 = self.rng.next_f32() * TAU;
                let rr = er.min(22.0);
                let spots: Vec<V2> = (0..n)
                    .map(|k| {
                        let a = a0 + k as f32 / n as f32 * TAU;
                        self.free_near(V2::new(pp.x + a.cos() * 200.0, pp.y + a.sin() * 160.0), rr)
                    })
                    .collect();
                let real = (self.rng.next_f32() * n as f32) as usize % n;
                let dex = self.enemies[i].dex;
                let sp = spots.clone();
                self.job(id, 0.35, move |w, i| {
                    w.sfield(i, SKind::Portal, w.enemies[i].pos, 0.0, 0.5, 0.0, 0.0);
                    w.enemies[i].pos = sp[real];
                    for (k, &s) in sp.iter().enumerate() {
                        if k != real {
                            w.sfield(i, SKind::Decoy { dex }, s, 0.0, 3.05, 0.0, 0.0);
                        }
                    }
                });
                for k in 0..3 {
                    let sp = spots.clone();
                    self.job(id, 0.9 + k as f32 * 0.75, move |w, i| {
                        let sd = w.sd(i);
                        for &s in &sp {
                            w.orb(i, V2::new(s.x, s.y - 30.0), V2::default(), 105.0, 1.6, 9.0, 4.5, sd * 0.75, Eff::None);
                        }
                    });
                }
                c.end = 3.4;
            }
            // Greninja: tres tandas de estrellas rapidísimas (y se mueve entre tanda y tanda).
            "volley" => {
                for k in 0..3 + fz {
                    self.job(id, 0.45 + k as f32 * 0.6, move |w, i| {
                        let a = w.aim(i);
                        for s in -2..=2 {
                            w.boss_fire(i, a + s as f32 * 0.16, 290.0, 0.65, 8.0, 1.8);
                        }
                        let b = a + PI / 2.0 * if k % 2 == 1 { 1.0 } else { -1.0 };
                        let p = w.enemies[i].pos.add_scaled(V2::from_angle(b), 60.0);
                        w.tp(i, p);
                    });
                }
                c.end = 2.4;
            }
            // Teletransporte (al otro lado de ti) o portales de Hoopa.
            "warp" => {
                if o.kind == "portals" {
                    let pp = self.player.pos;
                    let a0 = self.rng.next_f32() * TAU;
                    let pts: Vec<V2> = (0..3)
                        .map(|k| {
                            let a = a0 + k as f32 / 3.0 * TAU;
                            V2::new(pp.x + a.cos() * 140.0, pp.y + a.sin() * 110.0)
                        })
                        .collect();
                    for &q in &pts {
                        self.sfield(i, SKind::Portal, q, 0.0, 3.0, 0.0, 0.0);
                    }
                    self.job(id, 0.5, |w, i| w.set_hidden(i, true));
                    for k in 0..3 {
                        self.job(id, 0.9 + k as f32 * 0.35, |w, i| {
                            let (p, sd) = (w.player.pos, w.sd(i));
                            w.szone(i, p, 70.0, 0.6, sd * 1.2);
                        });
                    }
                    self.job(id, 2.2, move |w, i| {
                        let k = (w.rng.next_f32() * 3.0) as usize % 3;
                        w.tp(i, pts[k]);
                        w.set_hidden(i, false);
                    });
                    c.end = 2.6;
                } else {
                    self.sfield(i, SKind::Portal, e, 0.0, 0.9, 0.0, 0.0);
                    self.job(id, 0.35, |w, i| {
                        let a = w.aim(i);
                        let p = w.player.pos;
                        w.tp(i, V2::new(p.x + a.cos() * 150.0, p.y + a.sin() * 120.0));
                        let q = w.enemies[i].pos;
                        w.sfield(i, SKind::Portal, q, 0.0, 0.9, 0.0, 0.0);
                    });
                    self.job(id, 0.6, move |w, i| {
                        let m = (12.0 * less).round() as usize;
                        for k in 0..m {
                            w.boss_fire(i, k as f32 / m as f32 * TAU, 160.0, 0.7, 8.0, 2.6);
                        }
                    });
                    self.job(id, 0.7, |w, i| {
                        let (p, sd) = (w.enemies[i].pos, w.sd(i));
                        w.szone(i, p, 80.0, 0.7, sd * 1.2);
                    });
                    c.end = 1.6;
                }
            }
            // Rayquaza: cruza la arena en picado en línea recta (tres veces).
            "pass" => {
                let n = if o.n > 0 { o.n } else { 3 } + fz;
                ai.sg.spot = e;
                self.job(id, 0.35, |w, i| w.set_hidden(i, true));
                for k in 0..n {
                    self.job(id, 0.8 + k as f32, |w, i| {
                        let p = w.player.pos;
                        let a = w.rng.next_f32() * TAU;
                        let l = 560.0;
                        let s = V2::new(p.x - a.cos() * l, p.y - a.sin() * l * 0.8);
                        let t = V2::new(p.x + a.cos() * l, p.y + a.sin() * l * 0.8);
                        let v = t.sub(s);
                        let (w_, dmg) = ((w.enemies[i].r * 2.0 + 34.0).round(), w.enemies[i].dmg * 1.35);
                        let g = w.new_grp();
                        w.beam_at(i, s, v.angle(), v.len(), w_, 0.85, dmg, g);
                        if let Some(a_) = w.enemies[i].ai.as_mut() {
                            a_.sg.spot = V2::new(p.x + a.cos() * 160.0, p.y + a.sin() * 130.0);
                        }
                    });
                }
                self.job(id, 0.8 + n as f32 + 0.1, |w, i| {
                    let s = w.enemies[i].ai.as_ref().map(|a| a.sg.spot).unwrap_or(w.enemies[i].pos);
                    w.tp(i, s);
                    w.set_hidden(i, false);
                });
                c.end = 0.8 + n as f32 + 0.4;
                c.on_end.push(OnEnd::Land);
            }
            // Deoxys: cambia de forma (ataque, defensa o velocidad) y lanza su Psicoataque.
            "forms" => {
                ai.sg.form = (ai.sg.form + 1) % 3;
                let f = ai.sg.form;
                ai.sg.haste = (1.0, 0.0);
                if f == 1 {
                    ai.sg.armor_t = now + 8.0;
                }
                if f == 2 {
                    ai.sg.haste = (1.7, now + 8.0);
                }
                self.job(id, 0.4, move |w, i| {
                    let (p, sd) = (w.player.pos, w.sd(i));
                    w.szone(i, p, 112.0, 1.2, sd * if f == 0 { 2.2 } else { 1.6 });
                });
                c.end = 1.8;
            }
            // Campo grande (eléctrico, psíquico, de hierba, de niebla) con algo propio dentro.
            "terrain" => {
                const RR: f32 = 270.0;
                self.pool(i, e, RR, 0.0, 9.5, 0.0, 0.0, PoolFx::Terr);
                let few = o.has("orbs") || o.has("heal") || o.has("fog");
                let n = if few { 6 } else { 11 };
                let heal = o.has("heal");
                for k in 0..n {
                    self.job(id, 0.8 + k as f32 * if few { 1.3 } else { 0.75 }, move |w, i| {
                        let p = w.player.pos;
                        let at = if p.sub(e).len() < RR {
                            V2::new(p.x + w.rand(-40.0, 40.0), p.y + w.rand(-30.0, 30.0))
                        } else {
                            let a = w.rng.next_f32() * TAU;
                            let d = w.rng.next_f32() * RR;
                            V2::new(e.x + a.cos() * d, e.y + a.sin() * d * 0.8)
                        };
                        let sd = w.sd(i);
                        w.szone(i, at, 46.0, 0.85, sd);
                        // Campo de Hierba (Tapu Bulu): se cura mientras está dentro de su campo.
                        if heal && w.enemies[i].pos.sub(e).len() < RR {
                            w.sig_heal(i, 0.012);
                        }
                    });
                }
                // Campo Psíquico (Tapu Lele): orbes que te persiguen dentro.
                if o.has("orbs") {
                    self.job(id, 0.8, move |w, i| {
                        let mut tmp = SigCast { t: 0.0, end: 0.0, on_end: vec![], lurk: None, mv: None };
                        w.p_orbs(i, &mut tmp, &SigO { n: 4, ..SigO::default() }, fury, less);
                    });
                }
                // Campo de Hierba: y Mazazo, una embestida.
                if heal {
                    self.job(id, 0.9, move |w, i| {
                        let d = w.dash_new(i, SigO { n: 1, big: true, ..SigO::default() }, false, less);
                        if let Some(c) = w.cast_mut(i) {
                            c.mv = Some(SigMv::Dash(d));
                        }
                    });
                }
                // Campo de Niebla (Tapu Fini): no se ve lejos y hay charcos que frenan.
                if o.has("fog") {
                    self.sfield(i, SKind::Dark { soft: true }, e, 0.0, 6.0, 0.0, 0.0);
                    for _ in 0..3 {
                        let at = self.near_player(40.0, 150.0, 0.8);
                        self.pool(i, at, 54.0, 0.7, 6.0, 0.0, 1.0, PoolFx::Plain).typ = "water".into();
                    }
                }
                c.end = if heal { 99.0 } else { 1.2 };
            }
            // Jaula que se cierra a tu alrededor (Heatran: deja lava); Regieleki, cuadrada.
            "cage" | "box" => {
                let sq = p == "box";
                let pp = self.player.pos;
                let (r0, r1, dur) = if sq { (175.0, 26.0, 3.0) } else { (165.0, 30.0, 3.2) };
                self.sfield(i, SKind::Cage { r0, r1, cd: 0.0, done: false, sq }, pp, 0.0, dur, sd, 0.0);
                if o.has("lava") {
                    self.job(id, 3.2, move |w, i| {
                        let dot = (w.sd(i) * 0.22).round();
                        w.pool(i, pp, 60.0, 0.0, 4.0, dot, 0.0, PoolFx::Plain);
                    });
                }
                c.end = if sq { 1.1 } else { 1.2 };
            }
            // Fulgor Semilla (flores y estallido), Lluevehojas (ondas de hojas) o Geocontrol (se carga y va más rápido).
            "bloom" => match o.kind {
                "geo" => {
                    self.job(id, 1.6, |w, i| {
                        let now = w.time;
                        if let Some(a) = w.enemies[i].ai.as_mut() {
                            a.sg.rush_t = now + 10.0;
                            if a.sg.haste.1 <= now {
                                a.sg.haste = (1.3, now + 10.0);
                            }
                        }
                    });
                    c.end = 1.9;
                }
                "leaf" => self.p_wave(i, c, &SigO { n: 2, gaps: 2, spd: 190.0, ..SigO::default() }, fury),
                _ => {
                    self.pool(i, e, 215.0, 0.0, 1.5, 0.0, 0.0, PoolFx::Terr);
                    self.szone(i, e, 215.0, 1.35, sd * 1.7);
                    c.end = 1.8;
                }
            },
            // Fezandipiti: su perfume te atrae hacia él, que está en medio de un charco tóxico.
            "perfume" => {
                self.sfield(i, SKind::Push { r: 460.0, f: -78.0, dir: V2::default(), rad: true }, e, 0.5, 3.6, 0.0, 0.0);
                let dot = (sd * 0.3).round();
                self.pool(i, e, 92.0, 0.5, 4.4, dot, 0.0, PoolFx::Plain).typ = "poison".into();
                self.job(id, 1.2, move |w, i| {
                    let mut tmp = SigCast { t: 0.0, end: 0.0, on_end: vec![], lurk: None, mv: None };
                    w.p_orbs(i, &mut tmp, &SigO { n: 3, ..SigO::default() }, false, less);
                });
                c.end = 2.2;
            }
            // Kingdra: Hidrobomba en medio de un remolino que te arrastra al centro.
            "whirlpool" => {
                let at = self.player.pos;
                self.pool(i, at, 190.0, 0.3, 4.2, 0.0, 0.0, PoolFx::Terr);
                self.sfield(i, SKind::Push { r: 200.0, f: -58.0, dir: V2::default(), rad: true }, at, 0.5, 4.2, 0.0, 0.0);
                self.job(id, 1.2, move |w, i| {
                    let (e, sd) = (w.enemies[i].pos, w.sd(i));
                    let a = at.sub(e).angle();
                    let g = w.new_grp();
                    for s in -1..=1 {
                        let k = s as f32 * 46.0;
                        let from = V2::new(e.x - a.sin() * k, e.y + a.cos() * k);
                        w.beam_at(i, from, a, 640.0, 30.0, 1.0, sd * 1.2, g);
                    }
                });
                c.end = 2.6;
            }
            "bomb" => {
                c.mv = Some(SigMv::Bomb { ph: 0, go: 0.0, ang: 0.0 });
                c.end = 2.3;
            }
            // Silvally: cambia de tipo (sus disparos) y dispara dos anillos de ese tipo.
            "multitype" => {
                let cur = self.atk_type(i);
                let opts: Vec<&str> = TYPES.iter().copied().filter(|t| *t != cur).collect();
                let t = opts[(self.rng.next_f32() * opts.len() as f32) as usize % opts.len()];
                self.set_atk_type(i, Some(t.to_string()));
                for (k, off) in [(0.6, 0.0), (0.95, 0.5)] {
                    self.job(id, k, move |w, i| {
                        let n = (16.0 * less).round() as usize;
                        for j in 0..n {
                            w.boss_fire(i, (j as f32 + off) / n as f32 * TAU, 170.0, 0.75, 8.0, 2.6);
                        }
                    });
                }
                c.end = 1.4;
            }
            // Cosmog: Salpicadura... y no pasa nada (luego se teletransporta lejos).
            "splash" => {
                self.job(id, 1.25, |w, _| w.say("¡Pero no ha pasado nada!".into(), "But nothing happened!".into()));
                self.job(id, 2.0, |w, i| {
                    let e = w.enemies[i].pos;
                    w.sfield(i, SKind::Portal, e, 0.0, 0.9, 0.0, 0.0);
                    let p = w.player.pos;
                    let a = w.rng.next_f32() * TAU;
                    w.tp(i, V2::new(p.x + a.cos() * 230.0, p.y + a.sin() * 180.0));
                    let q = w.enemies[i].pos;
                    w.sfield(i, SKind::Portal, q, 0.0, 0.9, 0.0, 0.0);
                });
                c.end = 2.4;
            }
            // Slaking: Ausente (se echa a dormir y recibe más daño) y luego un Gigaimpacto enorme.
            "truant" => {
                ai.sg.k = 1.5;
                self.job(id, 3.6, |w, i| {
                    if let Some(a) = w.enemies[i].ai.as_mut() {
                        a.sg.k = 1.0;
                    }
                    w.say("¡Gigaimpacto!".into(), "Giga Impact!".into());
                    let (p, sd) = (w.enemies[i].pos, w.sd(i));
                    w.szone(i, p, 160.0, 1.0, sd * 2.4);
                });
                c.end = 5.0;
            }
            // Snorlax: tres Golpes Cuerpo (saltos que caen sobre ti) y luego Descanso (duerme y se cura).
            "slam" => {
                for k in 0..3 {
                    self.job(id, k as f32 * 1.25, |w, i| {
                        let (s, p, sd) = (w.enemies[i].pos, w.player.pos, w.sd(i));
                        if let Some(a) = w.enemies[i].ai.as_mut() {
                            a.jump = Some(Jump { s, tgt: p, t: -0.35, dur: 0.75 });
                        }
                        w.szone(i, p, 105.0, 1.1, sd * 1.5);
                    });
                }
                if o.has("rest") {
                    self.job(id, 3.9, |w, i| {
                        if let Some(a) = w.enemies[i].ai.as_mut() {
                            a.sg.k = 1.4;
                        }
                    });
                    self.job(id, 6.0, |w, i| {
                        if let Some(a) = w.enemies[i].ai.as_mut() {
                            a.sg.k = 1.0;
                        }
                        w.sig_heal(i, 0.07);
                    });
                    c.end = 6.1;
                } else {
                    c.end = 3.9;
                }
            }
            _ => self.p_strikes(i, c, &o, fury, less),
        }
        let _ = PLATES;
    }

    /// Sentencia (Arceus): cambia de tabla (tipo) antes de que caigan sus pilares.
    pub(super) fn plate_swap(&mut self, i: usize) {
        let cur = self.atk_type(i);
        let opts: Vec<&str> = PLATES.iter().copied().filter(|t| *t != cur).collect();
        let t = opts[(self.rng.next_f32() * opts.len() as f32) as usize % opts.len()];
        self.set_atk_type(i, Some(t.to_string()));
    }
}
