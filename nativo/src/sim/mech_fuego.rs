//! Ataques únicos de tipo Fuego (combat.js, bloque «mech: fuego»): Ascuas, Lanzallamas, Giro Fuego, Onda Ígnea,
//! Fuego Fatuo, Rueda Fuego, Nitrocarga, Balón Ígneo y Voto Fuego.

use super::ataques::{in_arc, Cast, Field, FieldKind, FxKind, Look, Shot};
use super::estados::{K, StO};
use super::mech::{MxF, MxShot};
use super::mech_normal::Toss;
use super::mech_zona::{ZShape, Zone};
use super::*;
use std::rc::Rc;

/// Una llama de Fuego Fatuo pegada a un enemigo (STUCK).
#[derive(Clone, Debug)]
pub struct Stuck {
    pub id: u32,
    pub until: f32,
    pub pos: V2,
    pub c: Rc<Cast>,
}

impl World {
    /// El mismo ataque con otra quemadura (FIRE_O: 0, FIRE_B1: 1).
    fn burn_as(c: &Cast, burn: f32, sub: bool) -> Rc<Cast> {
        let mut x = Cast { typ: "fire".into(), sub: sub || c.sub, ..c.clone() };
        x.st.burn = burn;
        Rc::new(x)
    }

    fn add_burn(&mut self, ei: usize, n: f32) {
        let e = &mut self.enemies[ei];
        e.st.burn = (e.st.burn + n).min(8.0);
        e.st.burn_t = 3.0;
    }

    fn size_k(c: &Cast) -> f32 {
        (if c.st.size > 0.0 { c.st.size } else { 7.0 }) / 7.0
    }

    // ---------------- Ascuas / Llamarada ----------------

    /// La brasa sobre un quemado: la quemadura estalla y pasa una pila a los de alrededor.
    fn ember_blast(&mut self, c: &Cast, ei: usize, n: f32) {
        let r = 40.0 * Self::size_k(c);
        let d = c.dmg * 0.05 * n.clamp(1.0, 8.0);
        let at = self.enemies[ei].pos;
        self.enemies[ei].st.burn = 0.0;
        self.enemies[ei].st.burn_t = 0.0;
        self.fx(FxKind::Ring { r0: 4.0, r }, at, 0.25, "electric");
        for o in self.foes_in(at, r) {
            if o != ei {
                self.add_burn(o, 1.0);
            }
        }
        let raw = Self::burn_as(c, 0.0, true);
        self.area_hit(&raw, at, r, d, 40.0);
    }

    /// Llamarada: fuego en forma de 大 que se queda ardiendo.
    fn flare(&mut self, c: &Rc<Cast>, at: V2) {
        let l = 46.0 * Self::size_k(c);
        let arms = vec![-PI / 2.0, 0.0, PI, PI * 0.75, PI * 0.25];
        self.zone(c, at, 0.0, 1.5, c.dmg * 0.08, Zone { shape: ZShape::Arms(arms, l), w: 14.0, every: 0.3, burn: 1.0, ..Zone::of("fire") });
    }

    // ---------------- Lanzallamas / Sofoco ----------------

    fn flamethrower(&mut self, c: &Rc<Cast>) -> bool {
        self.mx_trim("flame", &c.id, 0);
        let combo = if self.time - self.uq.get("fl_end").copied().unwrap_or(-9.0) < 0.35 { self.uq_val("fl_combo") + 1.0 } else { 1.0 };
        self.uq.insert("fl_combo", combo);
        let s = c.st;
        let len = 140.0 * (if s.life > 0.0 { s.life } else { 0.42 }) / 0.42;
        let half = (if c.evolved { 0.42 } else { 0.21 }) * (s.count.max(1.0) / 7.0).sqrt();
        let pp = self.player.pos;
        let aim = self.player.aim;
        self.mx_field(c, "flame", pp, 0.95, len, c.dmg, MxF { a: aim, b: half, k: 0, tick: 0.0, done2: false, pts: vec![(V2::new(0.3, 0.0), 0.0)], ..Default::default() });
        true
    }

    pub(super) fn flame_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        if self.player.hp <= 0.0 {
            return true;
        }
        let c = f.c.clone();
        f.pos = self.player.pos;
        mx.a = self.player.aim;
        let (len, half) = (f.r, mx.b);
        let dir = V2::from_angle(mx.a);
        if f.t >= 0.9 {
            // Al acabar: Sofoco a la 3.ª seguida.
            self.uq.insert("fl_end", self.time);
            let combo = self.uq_val("fl_combo") as i32;
            if c.evolved && combo % 3 == 0 {
                let r = 110.0 * self.player.area();
                self.fx(FxKind::Ring { r0: PLAYER_R, r }, f.pos, 0.4, "ice");
                let b1 = Self::burn_as(&c, 1.0, false);
                self.area_hit(&b1, f.pos, r, c.dmg * 2.0, 140.0);
                self.uq.insert("fl_combo", 0.0);
            }
            return true;
        }
        mx.tick -= DT;
        if mx.tick <= 0.0 {
            mx.tick += 0.1;
            mx.k += 1;
            let ho = Self::burn_as(&c, if mx.k % 3 == 1 { 1.0 } else { 0.0 }, false);
            for ei in self.foes_in(f.pos, len) {
                let (p, r) = (self.enemies[ei].pos, self.enemies[ei].r);
                let d = p.sub(f.pos).len();
                if d > len + r || !in_arc(f.pos, p, mx.a, half + r / d.max(20.0)) {
                    continue;
                }
                self.hit(ei, c.dmg * 0.28, &ho, dir, 20.0);
            }
        }
        // Al final del chorro caen charquitos de fuego.
        mx.pts[0].0.x -= DT;
        if mx.pts[0].0.x <= 0.0 {
            mx.pts[0].0.x = 0.3;
            let at = f.pos.add_scaled(dir, len * 0.85);
            let r = 18.0 * self.player.area();
            self.zone(&c, at, r, 1.2, c.dmg * 0.3, Zone { every: 0.4, ..Zone::of(if c.evolved { "whitehot" } else { "fire" }) });
        }
        false
    }

    // ---------------- Giro Fuego / Fuego Sagrado ----------------

    fn fire_spin(&mut self, c: &Rc<Cast>, target: Option<usize>) -> bool {
        let pp = self.player.pos;
        let Some(tg) = target.or_else(|| self.nearest(pp, 260.0)) else { return true };
        self.mx_trim("cage", &c.id, 1);
        let r = c.st.radius;
        let at = self.enemies[tg].pos;
        let ids = self.foes_in(at, r).into_iter().map(|i| self.enemies[i].id).collect();
        let n = c.st.count.max(1.0);
        self.mx_field(c, "cage", at, 4.05, r, c.dmg * n / 3.0, MxF { ids, b: 4.0, tick: 0.05, pairs: vec![(self.enemies[tg].id, None)], ..Default::default() });
        true
    }

    pub(super) fn cage_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        let c = f.c.clone();
        let sacred = c.evolved;
        if let Some(t) = mx.pairs.first().and_then(|p| self.idx_of(p.0)).filter(|&i| self.enemies[i].hp > 0.0) {
            f.pos = self.enemies[t].pos;
        }
        mx.a += DT * (if c.st.speed > 0.0 { c.st.speed } else { 2.4 }) * 1.6;
        // Los de dentro no pueden salir.
        let tg = mx.pairs.first().map_or(0, |p| p.0);
        let mut keep = vec![];
        for &id in &mx.ids {
            let Some(i) = self.idx_of(id) else { continue };
            let e = &self.enemies[i];
            if e.hp <= 0.0 {
                // Fuego Sagrado: cada quemado que cae dentro te cura un 1 % (como mucho un 5 % por segundo).
                if sacred && e.st.burn > 0.0 {
                    if f.t - mx.pts.first().map_or(-9.0, |p| p.1) > 1.0 {
                        mx.pts = vec![(V2::default(), f.t)];
                        mx.done2 = false;
                        mx.tick = mx.tick.max(0.0);
                        self.uq.insert("cage_heal", 0.0);
                    }
                    if self.uq_val("cage_heal") < 0.05 {
                        self.uq.insert("cage_heal", self.uq_val("cage_heal") + 0.01);
                        self.player.hp = (self.player.hp + self.player.hp_max * 0.01).min(self.player.hp_max);
                    }
                }
                continue;
            }
            keep.push(id);
            if id == tg || e.st_carried() {
                continue;
            }
            let d = e.pos.sub(f.pos);
            let l = d.len();
            let lim = (f.r - e.r * 0.5).max(4.0);
            if l > lim && l > 0.0 {
                self.enemies[i].pos = f.pos.add_scaled(d, lim / l);
            }
        }
        mx.ids = keep;
        mx.tick -= DT;
        if mx.tick <= 0.0 {
            mx.tick = 0.35;
            mx.k += 1;
            let ho = Self::burn_as(&c, if mx.k % 2 == 1 { 1.0 } else { 0.0 }, false);
            for ei in self.foes_in(f.pos, f.r) {
                let id = self.enemies[ei].id;
                if mx.ids.len() < 40 && !mx.ids.contains(&id) {
                    mx.ids.push(id);
                }
                self.hit(ei, f.dmg, &ho, V2::default(), 0.0);
            }
        }
        if f.t >= mx.b {
            if sacred {
                // Pilar de fuego sagrado al acabar.
                let r = 50.0 * self.player.area();
                self.fx(FxKind::Ring { r0: 4.0, r }, f.pos, 0.4, "electric");
                let b2 = Self::burn_as(&c, 2.0, false);
                self.area_hit(&b2, f.pos, r, c.dmg * 3.0, 80.0);
            }
            return true;
        }
        false
    }

    // ---------------- Onda Ígnea / Erupción ----------------

    fn heat_wave(&mut self, c: &Rc<Cast>) -> bool {
        if c.evolved {
            self.eruption(c);
        }
        let s = c.st;
        // Un frente en arco que avanza despacio; con sol, llega el doble y quema el doble.
        let sun = self.wx() == Some("sun");
        let arc = (2.8 * (s.count.max(1.0) / 10.0).sqrt()).min(TAU);
        let reach = 200.0 * Self::size_k(c) * if sun { 2.0 } else { 1.0 };
        let sp = 120.0 * (if s.speed > 0.0 { s.speed } else { 250.0 }) / 250.0;
        let dk = 1.2 * (s.count.max(1.0) / 10.0).sqrt();
        let pp = self.player.pos;
        let aim = self.player.aim;
        self.mx_field(c, "hwave", pp, reach / sp + 0.2, 8.0, c.dmg * dk, MxF { a: aim, b: arc, k: sun as i32, pts: vec![(V2::new(reach, sp), 0.0)], ..Default::default() });
        true
    }

    pub(super) fn hwave_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        let (reach, sp) = (mx.pts[0].0.x, mx.pts[0].0.y);
        f.r = reach.min(8.0 + sp * f.t);
        let ho = Self::burn_as(&f.c, if mx.k == 1 { 2.0 } else { 1.0 }, false);
        for ei in self.foes_in(f.pos, f.r + 10.0) {
            let e = &self.enemies[ei];
            if mx.ids.contains(&e.id) {
                continue;
            }
            let d = e.pos.sub(f.pos).len();
            if d < f.r - 18.0 - e.r || !in_arc(f.pos, e.pos, mx.a, mx.b / 2.0) {
                continue;
            }
            mx.ids.push(e.id);
            let dir = e.pos.sub(f.pos);
            self.hit(ei, f.dmg, &ho, dir, 60.0);
        }
        false
    }

    /// Erupción: rocas de lava según tu vida (8 con la vida llena, 3 con un 30 %; el daño también).
    fn eruption(&mut self, c: &Rc<Cast>) {
        let frac = (self.player.hp / self.player.hp_max.max(1.0)).clamp(0.0, 1.0);
        let n = (3.0 + 5.0 * ((frac - 0.3) / 0.7).clamp(0.0, 1.0)).round() as usize;
        let k = 0.6 + 0.8 * frac;
        let sz = Self::size_k(c);
        let pp = self.player.pos;
        let near = self.nearest_n(pp, 180.0 * sz, n, None);
        for i in 0..n {
            let at = match near.get(i) {
                Some(&e) => {
                    let p = self.enemies[e].pos;
                    V2::new(p.x + self.rand(-8.0, 8.0), p.y + self.rand(-6.0, 6.0))
                }
                None => {
                    let a = self.rand(0.0, TAU);
                    let d = self.rand(30.0, 160.0) * sz;
                    V2::new(pp.x + a.cos() * d, pp.y + a.sin() * d * 0.8)
                }
            };
            let t = 0.45 + i as f32 * 0.07;
            self.mx_field(c, "erock", at, t + 0.1, 30.0 * sz, c.dmg * k, MxF { a: t, ..Default::default() });
        }
    }

    pub(super) fn erock_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        if f.t < mx.a {
            return false;
        }
        let c = f.c.clone();
        self.fx(FxKind::Ring { r0: 4.0, r: f.r }, f.pos, 0.3, "fire");
        let b1 = Self::burn_as(&c, 1.0, true);
        self.area_hit(&b1, f.pos, f.r, f.dmg, 60.0);
        let sz = Self::size_k(&c);
        self.zone(&c, f.pos, 22.0 * sz, 1.0, c.dmg * 0.25, Zone { every: 0.3, burn: 1.0, ..Zone::of("lava") });
        true
    }

    // ---------------- Fuego Fatuo / Infierno ----------------

    fn will_o_wisp(&mut self, c: &Rc<Cast>) -> bool {
        let n = 2 + (c.st.count as i32).max(1);
        let life = if c.st.dur > 0.0 { c.st.dur } else { 6.0 };
        if let Some(i) = self.mx_find3("wisps", &c.id) {
            let f = &mut self.fields[i];
            f.t = 0.0;
            f.life = life;
            f.c = c.clone();
            if let FieldKind::Mx(m) = &mut f.kind {
                m.k = n;
            }
            return true;
        }
        let pp = self.player.pos;
        self.mx_field(c, "wisps", pp, life, 0.0, c.dmg, MxF { k: n, tick: 0.4, ..Default::default() });
        true
    }

    pub(super) fn wisps_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        if self.player.hp <= 0.0 {
            return true;
        }
        let pp = self.player.pos;
        f.pos = pp;
        mx.a += DT * 1.3;
        mx.tick -= DT;
        if mx.tick <= 0.0 {
            let c = f.c.clone();
            let range = if c.st.range > 0.0 { c.st.range } else { 300.0 };
            // Prefiere a los que aún no arden.
            let mut tg = None;
            let mut bd = range * range;
            for ei in self.foes_in(pp, range) {
                let e = &self.enemies[ei];
                let d = e.pos.sub(pp);
                let d2 = (d.x * d.x + d.y * d.y) * if e.st.burn > 0.0 { 4.0 } else { 1.0 };
                if d2 < bd {
                    bd = d2;
                    tg = Some(ei);
                }
            }
            // Uno cada 1,2 s (más fuegos, más seguidos).
            mx.tick = if tg.is_some() { (if c.st.rate > 0.0 { c.st.rate } else { 0.55 }) * 2.2 / c.st.count.max(1.0) } else { 0.2 };
            if let Some(t) = tg {
                mx.done2 = true;
                let i = (mx.pairs.len() as i32 + 1) % mx.k.max(1);
                mx.pairs = vec![(i as u32, None)];
                let a = mx.a + i as f32 * TAU / mx.k.max(1) as f32;
                let from = V2::new(pp.x + a.cos() * 26.0, pp.y + a.sin() * 18.0 - 14.0);
                mx.b = 0.6;
                self.wisp_shot(&c, from, self.enemies[t].id);
            }
        }
        if mx.b > 0.0 {
            mx.b -= DT;
        }
        false
    }

    fn wisp_shot(&mut self, c: &Rc<Cast>, from: V2, tg: u32) {
        let mut x = Cast { typ: "fire".into(), ..(**c).clone() };
        x.st.burn = 3.0;
        x.st.slow = 0.0;
        let x = Rc::new(x);
        let mut sh = Shot::new(&x, from, V2::new(0.0, -70.0), 2.4);
        sh.pierce = 0;
        sh.homing = 0.0;
        sh.curl = 0.0;
        sh.mx = Some(MxShot { tag: "wisp", b: if c.st.speed > 0.0 { c.st.speed } else { 300.0 }, ids: vec![tg], ..Default::default() });
        sh.mx_init = true;
        self.shots.push(sh);
    }

    fn wisp_upd(&mut self, p: &mut Shot) -> bool {
        let Some(mx) = p.mx.as_mut() else { return false };
        let mut t = mx.ids.first().and_then(|&id| self.idx_of(id)).filter(|&i| self.enemies[i].hp > 0.0);
        if t.is_none() {
            t = self.nearest(p.pos, 280.0);
            mx.ids = t.map(|i| vec![self.enemies[i].id]).unwrap_or_default();
        }
        if let Some(t) = t {
            let sp = mx.b.min(80.0 + p.t * 700.0);
            let e = &self.enemies[t];
            let n = V2::new(e.pos.x - p.pos.x, e.pos.y - e.r * 0.6 - p.pos.y).norm();
            let k = (-7.0 * DT).exp();
            p.vel = V2::new(n.x * sp + (p.vel.x - n.x * sp) * k, n.y * sp + (p.vel.y - n.y * sp) * k);
        }
        false
    }

    /// La llama se pega al que toca (stick): le baja el ataque.
    fn stick(&mut self, c: &Rc<Cast>, ei: usize) {
        let dur = 5.0 * self.player.dur_k();
        self.st_add(ei, K::Atkdown, dur, 0.5, StO::default());
        let id = self.enemies[ei].id;
        let pos = self.enemies[ei].pos;
        if let Some(s) = self.stuck.iter_mut().find(|s| s.id == id) {
            s.until = self.time + dur;
            return;
        }
        if self.stuck.len() >= 6 {
            self.stuck.remove(0);
        }
        self.stuck.push(Stuck { id, until: self.time + dur, pos, c: c.clone() });
    }

    /// Las llamas pegadas: se van al acabar; Infierno, si cae el que la lleva, salta a los 2 más cercanos.
    pub(super) fn tick_stuck(&mut self) {
        if self.stuck.is_empty() {
            return;
        }
        let list = std::mem::take(&mut self.stuck);
        let mut keep = vec![];
        for mut s in list {
            match self.idx_of(s.id).filter(|&i| self.enemies[i].hp > 0.0) {
                Some(i) => {
                    s.pos = self.enemies[i].pos;
                    if self.time <= s.until {
                        keep.push(s);
                    }
                }
                None => {
                    if s.c.evolved && self.player.hp > 0.0 {
                        for t in self.nearest_n(s.pos, 160.0, 2, Some(s.id)) {
                            let id = self.enemies[t].id;
                            self.wisp_shot(&s.c, V2::new(s.pos.x, s.pos.y - 20.0), id);
                        }
                    }
                }
            }
        }
        keep.extend(std::mem::take(&mut self.stuck));
        self.stuck = keep;
    }

    // ---------------- Rueda Fuego / Envite Ígneo ----------------

    /// Cuánto llevas corriendo (moverte suma; quieto 0,2 s, vuelve a 0).
    fn wheel_tick(&mut self) {
        let mv = self.pl_v > 36.0;
        let still = if mv { 0.0 } else { self.uq_val("fw_still") + DT };
        self.uq.insert("fw_still", still);
        if mv {
            self.uq.insert("fw_run", self.uq_val("fw_run") + DT);
        } else if still > 0.2 {
            self.uq.insert("fw_run", 0.0);
        }
    }

    fn flame_wheel(&mut self, c: &Rc<Cast>) -> bool {
        let run = self.uq_val("fw_run");
        if run <= 0.0 {
            return false;
        }
        // La rueda pega más cuanto más rato llevas corriendo (×1 → ×2 en 2 s).
        let ramp = 1.0 + (run / 2.0).min(1.0);
        let dir = self.player.face.norm();
        let pp = self.player.pos;
        let at = V2::new(pp.x + dir.x * 16.0, pp.y + dir.y * 12.0);
        let r = (if c.st.radius > 0.0 { c.st.radius } else { 28.0 }) * 0.95;
        for ei in self.foes_in(at, r) {
            if self.enemies[ei].hp <= 0.0 {
                continue;
            }
            if c.evolved && ramp >= 2.0 {
                // Envite Ígneo: a tope, cometa que estalla y la rueda vuelve a ×1.
                let rr = 80.0 * self.player.area();
                let ep = self.enemies[ei].pos;
                self.fx(FxKind::Ring { r0: 4.0, r: rr }, ep, 0.35, "electric");
                let b2 = Self::burn_as(c, 2.0, false);
                self.area_hit(&b2, ep, rr, c.dmg * 3.0, 260.0);
                if self.enemies[ei].hp > 0.0 && !self.enemies[ei].boss {
                    let id = self.enemies[ei].id;
                    self.tossed.retain(|q| q.id != id);
                    self.tossed.push(Toss { id, v: dir.scale(520.0), t: 0.35, t0: 0.35, k: 0.5, chain: 0, hit: vec![id], boom: None, c: c.clone(), dmg: c.dmg });
                }
                self.uq.insert("fw_run", 0.0);
                return false;
            }
            self.hit(ei, c.dmg * ramp, c, dir, 60.0);
        }
        // Y el rastro de siempre.
        false
    }

    // ---------------- Nitrocarga / Golpe Calor ----------------

    fn flame_charge(&mut self, c: &Rc<Cast>) -> bool {
        let aim = self.player.aim;
        let dir = V2::from_angle(aim);
        let stacks = self.stacks_of("spd", &c.id);
        // Llega un 15 % más lejos por pila.
        let want = c.st.radius * (1.0 + 0.15 * stacks as f32);
        let from = self.player.pos;
        let len = self.path_len3(aim, want);
        let to = from.add_scaled(dir, len);
        self.zone(c, from, 0.0, 1.0, c.dmg * 0.12, Zone { shape: ZShape::Line(from, to), w: 18.0, every: 0.3, burn: 1.0, ..Zone::of("fire") });
        self.player.pos = to;
        self.invul3(0.3);
        let w = if c.st.width > 0.0 { c.st.width } else { 36.0 };
        let mut carried = vec![];
        let mut n = 0;
        for ei in self.on_seg(from, to, w) {
            let e = &self.enemies[ei];
            let small = !e.boss && e.r < 16.0;
            if c.evolved && small {
                carried.push(e.id);
            }
            let k = if c.evolved && !small { 1.5 } else { 1.0 };
            self.hit(ei, c.dmg * k, c, dir, if c.evolved { 0.0 } else { c.st.knock });
            n += 1;
        }
        self.fx(FxKind::Line { b: to, w: w * 0.6 }, from, 0.22, "fire");
        // +1 pila de velocidad por enemigo golpeado (máx 5, 4 s).
        for _ in 0..n.min(5) {
            self.player.add_buff("spd", 0.08, 4.0, 5, &c.id);
        }
        if c.evolved && !carried.is_empty() {
            // Golpe Calor: los pequeños van empujados delante de ti y estallan al final.
            let b = to.add_scaled(dir, PLAYER_R + 14.0);
            for id in carried {
                if let Some(i) = self.idx_of(id).filter(|&i| self.enemies[i].hp > 0.0) {
                    let j = V2::new(self.rand(-6.0, 6.0), self.rand(-5.0, 5.0));
                    self.enemies[i].pos = b.add_scaled(j, 1.0);
                }
            }
            let r = 40.0 * self.player.area();
            self.mx_field(c, "hblast", b, 0.1, r, c.dmg, MxF { a: 0.06, ..Default::default() });
        }
        true
    }

    pub(super) fn hblast_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        if f.t < mx.a {
            return false;
        }
        self.fx(FxKind::Ring { r0: 4.0, r: f.r }, f.pos, 0.3, "fire");
        let b1 = Self::burn_as(&f.c, 1.0, true);
        self.area_hit(&b1, f.pos, f.r, f.dmg, 160.0);
        true
    }

    // ---------------- Balón Ígneo / V de Fuego ----------------

    fn pyro_ball(&mut self, c: &Rc<Cast>) -> bool {
        self.shots.retain(|s| !s.mx.as_ref().is_some_and(|m| m.tag == "pyro"));
        let n = (c.st.count as usize).max(1);
        let pp = self.player.pos;
        let tgs = self.nearest_n(pp, 400.0, n, None);
        let sp = if c.st.speed > 0.0 { c.st.speed } else { 320.0 };
        for i in 0..n {
            let tg = tgs.get(i).or(tgs.first()).copied();
            let a = match tg {
                Some(t) => self.enemies[t].pos.sub(pp).angle(),
                None => self.player.aim + (i as f32 - (n as f32 - 1.0) / 2.0) * 0.4,
            };
            let mut sh = Shot::new(c, pp, V2::from_angle(a).scale(sp), 9.0);
            sh.pierce = i32::MAX;
            sh.homing = 0.0;
            sh.air = true;
            sh.mx = Some(MxShot { tag: "pyro", a: 1.0, b: sp, ids: tg.map(|t| vec![self.enemies[t].id]).unwrap_or_default(), ..Default::default() });
            sh.mx_init = true;
            self.shots.push(sh);
        }
        true
    }

    fn pyro_upd(&mut self, p: &mut Shot) -> bool {
        let Some(mut mx) = p.mx.take() else { return false };
        let out = self.pyro_step(p, &mut mx);
        p.mx = Some(mx);
        out
    }

    fn pyro_step(&mut self, p: &mut Shot, mx: &mut MxShot) -> bool {
        let pp = self.player.pos;
        let steer = |p: &mut Shot, to: V2, rate: f32| {
            let sp = p.vel.len().max(1.0);
            let n = to.sub(p.pos).norm();
            let k = (-rate * DT).exp();
            p.vel = V2::new(n.x * sp + (p.vel.x - n.x * sp) * k, n.y * sp + (p.vel.y - n.y * sp) * k);
        };
        if mx.c == 0.0 {
            let mut t = mx.ids.first().and_then(|&id| self.idx_of(id)).filter(|&i| self.enemies[i].hp > 0.0);
            if t.is_none() {
                t = self.nearest(p.pos, 300.0);
                mx.ids = t.map(|i| vec![self.enemies[i].id]).unwrap_or_default();
            }
            if let Some(t) = t {
                let to = self.enemies[t].pos;
                steer(p, to, 9.0);
            }
            // Contra la pared (o sin nadie, o tras 2,2 s): vuelve.
            if p.t > 2.2 || t.is_none() || self.map.solid_at(p.pos.x, p.pos.y) {
                mx.c = 1.0;
                p.hit.clear();
            }
        } else {
            steer(p, pp, 12.0);
            if pp.sub(p.pos).len() < PLAYER_R + 10.0 {
                // Vuelve a tus pies y lo vuelves a chutar (hasta 4): +25 % de daño y +15 % de velocidad.
                if mx.a >= 4.0 || self.player.hp <= 0.0 {
                    return true;
                }
                mx.a += 1.0;
                p.dmg *= 1.25;
                mx.b *= 1.15;
                mx.c = 0.0;
                p.t = 0.0;
                p.hit.clear();
                let t = self.nearest(pp, 400.0);
                mx.ids = t.map(|i| vec![self.enemies[i].id]).unwrap_or_default();
                let a = t.map_or(self.player.aim, |t| self.enemies[t].pos.sub(pp).angle());
                p.pos = pp;
                p.prev = pp;
                p.vel = V2::from_angle(a);
                if mx.a >= 4.0 && p.c.evolved {
                    let c = p.c.clone();
                    self.v_create(&c, a);
                }
            }
        }
        let s = p.vel.len().max(1e-3);
        p.vel = p.vel.scale(mx.b / s);
        false
    }

    /// V de Fuego: dos rayos de fuego en V (±20°) hasta el borde de la caja que dejan líneas de fuego.
    fn v_create(&mut self, c: &Rc<Cast>, a: f32) {
        let pp = self.player.pos;
        let b1 = Self::burn_as(c, 1.0, true);
        for s in [-0.35f32, 0.35] {
            let b = a + s;
            let len = self.ray_len(pp, b, 400.0);
            let e = pp.add_scaled(V2::from_angle(b), len);
            self.fx(FxKind::Line { b: e, w: 16.0 }, pp, 0.3, "fire");
            self.zone(c, pp, 0.0, 1.5, c.dmg * 0.3, Zone { shape: ZShape::Line(pp, e), w: 16.0, every: 0.35, burn: 1.0, ..Zone::of("fire") });
            self.hit_seg(&b1, pp, e, 18.0, c.dmg * 1.2, 60.0);
        }
    }

    fn pyro_hit(&mut self, p: &mut Shot, ei: usize) {
        let Some(mx) = p.mx.as_mut() else { return };
        if mx.c != 0.0 {
            return;
        }
        if mx.a >= 4.0 {
            // El 4.º estalla.
            let r = 50.0 * p.r / 8.0;
            let at = self.enemies[ei].pos;
            self.fx(FxKind::Ring { r0: 4.0, r }, at, 0.3, "fire");
            let b1 = Self::burn_as(&p.c, 1.0, true);
            self.area_hit(&b1, at, r, p.dmg * 0.8, 120.0);
            p.life = -1.0;
            return;
        }
        mx.c = 1.0;
        let id = self.enemies[ei].id;
        p.hit = vec![id];
    }

    // ---------------- Voto Fuego / Lluvia Ígnea ----------------

    /// Un mar de Voto Fuego con Planta (mar de llamas) o Agua (arcoíris).
    fn pledge_react(&mut self, i: usize, typ: &str) {
        let f = &mut self.fields[i];
        let FieldKind::Puddle { r0, x, .. } = &mut f.kind else { return };
        if *x != 0 {
            return;
        }
        if typ == "grass" {
            // Mar de llamas: ×1,5 de radio y de daño, 2 s más.
            *x = 1;
            f.r *= 1.5;
            *r0 = f.r;
            f.dmg *= 1.5;
            f.life += 2.0;
            let (p, r) = (f.pos, f.r);
            self.fx(FxKind::Ring { r0: 4.0, r }, p, 0.4, "fire");
        } else {
            // Arcoíris 4 s: dentro, +15 % de crítico y regeneración.
            *x = 2;
            f.gone = true;
            let (c, p, r) = (f.c.clone(), f.pos, f.r);
            self.zone(&c, p, (r * 1.3).max(44.0), 4.0, 0.0, Zone { every: 1.0, hook: "rainbow", ..Zone::of("rainbow") });
        }
    }

    /// Un golpe de Planta o Agua cae sobre un mar de Voto Fuego (pledgeAt).
    pub(super) fn pledge_at(&mut self, at: V2, typ: &str) {
        let hit: Vec<usize> = (0..self.fields.len())
            .filter(|&i| {
                let f = &self.fields[i];
                !f.gone && f.c.id == "fire-pledge" && matches!(f.kind, FieldKind::Puddle { x: 0, .. }) && f.pos.sub(at).len() <= f.r
            })
            .collect();
        for i in hit {
            self.pledge_react(i, typ);
        }
    }

    /// Cada paso de un mar de Voto Fuego: disparos de Planta o Agua que pasan por encima y (Lluvia Ígnea) lava.
    pub(super) fn pledge_upd(&mut self, f: &mut Field) {
        let FieldKind::Puddle { x, .. } = f.kind else { return };
        if x == 0 && (f.t / 0.25).floor() != ((f.t - DT) / 0.25).floor() {
            if let Some(t) = self.shots.iter().find(|s| s.orb.is_none() && (s.c.typ == "grass" || s.c.typ == "water") && s.pos.sub(f.pos).len() < f.r).map(|s| s.c.typ.clone()) {
                // (El campo está fuera de la lista mientras se actualiza: se cambia aquí.)
                self.fields.push(f.clone());
                let i = self.fields.len() - 1;
                self.pledge_react(i, &t);
                let g = self.fields.pop().unwrap();
                *f = g;
            }
        }
        // Lluvia Ígnea: cada mar es un volcancito que escupe lava al más cercano (cada 0,6 s).
        if f.c.evolved && ((f.t + 0.3) / 0.6).floor() != ((f.t + 0.3 - DT) / 0.6).floor() {
            if let Some(e) = self.nearest(f.pos, 140.0) {
                let at = self.enemies[e].pos;
                let c = f.c.clone();
                self.mx_field(&c, "lball", at, 0.6, 24.0, f.dmg * 1.5, MxF { a: 0.5, pts: vec![(f.pos, 0.0)], ..Default::default() });
            }
        }
    }

    pub(super) fn lball_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        if f.t < mx.a {
            return false;
        }
        self.fx(FxKind::Ring { r0: 4.0, r: 24.0 }, f.pos, 0.25, "fire");
        let b1 = Self::burn_as(&f.c, 1.0, true);
        self.area_hit(&b1, f.pos, 24.0, f.dmg, 40.0);
        true
    }

    // ---------------- ganchos del bloque ----------------

    pub(super) fn cast_fuego(&mut self, c: &Rc<Cast>, target: Option<usize>) -> Option<bool> {
        Some(match c.id.as_str() {
            "flamethrower" => self.flamethrower(c),
            "fire-spin" => self.fire_spin(c, target),
            "heat-wave" => self.heat_wave(c),
            "will-o-wisp" => self.will_o_wisp(c),
            "flame-wheel" => self.flame_wheel(c),
            "flame-charge" => self.flame_charge(c),
            "pyro-ball" => self.pyro_ball(c),
            _ => return None,
        })
    }

    pub(super) fn fuego_tick(&mut self, c: &Cast) {
        if c.id == "flame-wheel" {
            self.wheel_tick();
        }
    }

    pub(super) fn fuego_shot_upd(&mut self, p: &mut Shot) -> bool {
        match p.mx.as_ref().map(|m| m.tag) {
            Some("wisp") => self.wisp_upd(p),
            Some("pyro") => self.pyro_upd(p),
            _ => false,
        }
    }

    pub(super) fn fuego_shot_hit(&mut self, p: &mut Shot, ei: usize) -> bool {
        match p.c.id.as_str() {
            "ember" => {
                let c = p.c.clone();
                // ¿Ya ardía? (la quemadura de esta brasa ya está puesta).
                let before = self.enemies[ei].st.burn - c.st.burn;
                if before > 0.0 && self.enemies[ei].hp > 0.0 {
                    self.ember_blast(&c, ei, before);
                }
                if c.evolved && self.uq_val("flare_at") <= self.time {
                    self.uq.insert("flare_at", self.time + 0.2);
                    let at = self.enemies[ei].pos;
                    self.flare(&c, at);
                }
                true
            }
            "will-o-wisp" => {
                let c = p.c.clone();
                if self.enemies[ei].hp > 0.0 {
                    self.stick(&c, ei);
                }
                true
            }
            "pyro-ball" => {
                self.pyro_hit(p, ei);
                true
            }
            _ => false,
        }
    }

    pub(super) fn fuego_looks(&self, f: &Field, mx: &MxF, a: f32, out: &mut Vec<(Look, String, f32)>) {
        match mx.tag {
            "flame" => out.push((Look::Arc { pos: f.pos, r: f.r, dir: mx.a, arc: mx.b * 2.0 }, if f.c.evolved { "electric".into() } else { "fire".into() }, 0.5 * a)),
            "cage" => {
                let typ: String = if f.c.evolved { "electric".into() } else { "fire".into() };
                out.push((Look::Disc { pos: f.pos, r: f.r }, typ.clone(), 0.25 * a));
                let n = f.c.st.count.max(1.0) as i32;
                for i in 0..n {
                    let g = mx.a + i as f32 * TAU / n as f32;
                    out.push((Look::Disc { pos: V2::new(f.pos.x + g.cos() * f.r, f.pos.y + g.sin() * f.r * 0.55 - 10.0), r: 5.0 }, typ.clone(), a));
                }
            }
            "hwave" => out.push((Look::Arc { pos: f.pos, r: f.r, dir: mx.a, arc: mx.b }, "fire".into(), 0.8 * a)),
            "erock" | "lball" => {
                let k = (f.t / mx.a).min(1.0);
                out.push((Look::Disc { pos: f.pos, r: 4.0 + 14.0 * k }, String::new(), 0.15 + 0.3 * k));
            }
            "wisps" => {
                let n = mx.k.max(1);
                let pp = self.player.pos;
                for i in 0..n {
                    if mx.b > 0.0 && mx.pairs.first().is_some_and(|p| p.0 as i32 == i) {
                        continue;
                    }
                    let g = mx.a + i as f32 * TAU / n as f32;
                    out.push((Look::Disc { pos: V2::new(pp.x + g.cos() * 26.0, pp.y + g.sin() * 18.0 - 16.0), r: 4.0 }, if f.c.evolved { "fairy".into() } else { "ghost".into() }, 0.85 * a));
                }
            }
            _ => {}
        }
    }

    /// Las llamas pegadas, sobre su enemigo.
    pub(super) fn stuck_looks(&self, out: &mut Vec<(Look, String, f32)>) {
        for s in &self.stuck {
            if let Some(e) = self.idx_of(s.id).map(|i| &self.enemies[i]) {
                out.push((Look::Disc { pos: V2::new(e.pos.x + 6.0, e.pos.y - e.r * 2.0 - 6.0), r: 3.5 }, if s.c.evolved { "fairy".into() } else { "ghost".into() }, 0.9));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::mech::prueba::*;
    use super::*;

    #[test]
    fn ascuas_llamarada() {
        let mut w = mundo_con("ember", true);
        let a = pon(&mut w, V2::new(80.0, 0.0));
        w.enemies[a].hp = 1e6;
        w.enemies[a].hp_max = 1e6;
        pasos(&mut w, 40);
        assert!(dano(&w, a) > 0.0);
        assert!(w.fields.iter().any(|f| matches!(&f.kind, FieldKind::Mx(m) if m.tag == "zone")));
    }

    #[test]
    fn lanzallamas_sofoco() {
        let mut w = mundo_con("flamethrower", true);
        let a = pon(&mut w, V2::new(60.0, 0.0));
        w.enemies[a].hp = 1e7;
        w.enemies[a].hp_max = 1e7;
        pasos(&mut w, 30);
        assert!(dano(&w, a) > 0.0);
        assert!(w.enemies[a].st.burn > 0.0);
        pasos(&mut w, 200);
        assert!(w.uq_val("fl_combo") < 3.0);
    }

    #[test]
    fn giro_fuego_jaula() {
        let mut w = mundo_con("fire-spin", true);
        let a = pon(&mut w, V2::new(100.0, 0.0));
        w.enemies[a].hp = 1e6;
        w.enemies[a].hp_max = 1e6;
        pasos(&mut w, 30);
        assert!(w.fields.iter().any(|f| matches!(&f.kind, FieldKind::Mx(m) if m.tag == "cage")));
        assert!(dano(&w, a) > 0.0);
    }

    #[test]
    fn onda_ignea_erupcion() {
        let mut w = mundo_con("heat-wave", true);
        let a = pon(&mut w, V2::new(60.0, 0.0));
        w.enemies[a].hp = 1e6;
        w.enemies[a].hp_max = 1e6;
        pasos(&mut w, 60);
        assert!(dano(&w, a) > 0.0);
        assert!(w.fields.iter().any(|f| matches!(&f.kind, FieldKind::Mx(m) if m.z.as_ref().is_some_and(|z| z.elem == "lava"))));
    }

    #[test]
    fn fuego_fatuo_pega() {
        let mut w = mundo_con("will-o-wisp", true);
        let a = pon(&mut w, V2::new(120.0, 0.0));
        w.enemies[a].hp = 1e6;
        w.enemies[a].hp_max = 1e6;
        pasos(&mut w, 120);
        assert!(!w.stuck.is_empty());
        assert!(w.enemies[a].st_has(K::Atkdown));
        // Infierno: cae y la llama salta.
        pon(&mut w, V2::new(160.0, 20.0));
        w.enemies[a].hp = 0.0;
        let n0 = w.shots.iter().filter(|s| s.mx.as_ref().is_some_and(|m| m.tag == "wisp")).count();
        w.tick_stuck();
        let n1 = w.shots.iter().filter(|s| s.mx.as_ref().is_some_and(|m| m.tag == "wisp")).count();
        assert!(n1 > n0);
    }

    #[test]
    fn nitrocarga_pilas() {
        let mut w = mundo_con("flame-charge", false);
        let a = pon(&mut w, V2::new(60.0, 0.0));
        w.enemies[a].hp = 1e6;
        w.enemies[a].hp_max = 1e6;
        pasos(&mut w, 2);
        assert!(dano(&w, a) > 0.0);
        assert!(w.stacks_of("spd", "flame-charge") > 0);
    }

    #[test]
    fn balon_igneo_vuelve() {
        let mut w = mundo_con("pyro-ball", false);
        let a = pon(&mut w, V2::new(120.0, 0.0));
        w.enemies[a].hp = 1e6;
        w.enemies[a].hp_max = 1e6;
        let mut back = false;
        for _ in 0..90 {
            w.step(Input::default());
            back |= w.shots.iter().any(|s| s.mx.as_ref().is_some_and(|m| m.tag == "pyro" && m.c > 0.0));
        }
        assert!(back);
        assert!(dano(&w, a) > 0.0);
    }

    #[test]
    fn voto_fuego_arcoiris() {
        let mut w = mundo_con("fire-pledge", false);
        let a = pon(&mut w, V2::new(80.0, 0.0));
        w.enemies[a].hp = 1e6;
        w.enemies[a].hp_max = 1e6;
        let mut ok = false;
        for _ in 0..90 {
            w.step(Input::default());
            if let Some(f) = w.fields.iter().find(|f| f.c.id == "fire-pledge" && matches!(f.kind, FieldKind::Puddle { .. })) {
                let p = f.pos;
                w.pledge_at(p, "water");
                ok = true;
                break;
            }
        }
        assert!(ok);
        assert!(w.fields.iter().any(|f| matches!(&f.kind, FieldKind::Mx(m) if m.z.as_ref().is_some_and(|z| z.elem == "rainbow"))));
    }
}
