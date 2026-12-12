//! Ataques únicos de tipo Acero (combat.js, bloque «mech: acero»): Garra Metal, Foco Resplandor, Puño Meteoro,
//! Disparo Espejo, Giro Bola, Escudo Real, Ala de Acero y Fiebre Dorada.

use super::ataques::{Cast, Field, FieldKind, FxKind, Shot};
use super::mech::{MxF, MxShot};
use super::*;
use std::rc::Rc;

/// Bit de `Shot::flags`: ya pasó por un espejo (o salió de él).
pub const F_MIR: u8 = 8;
/// Caja de la lluvia (RAIN_W × RAIN_H de combat.js).
const RAIN_W: f32 = 300.0;
const RAIN_H: f32 = 260.0;

impl World {
    /// Un enemigo al azar de la caja de la lluvia (rainTarget).
    pub(super) fn rain_target(&mut self) -> Option<usize> {
        let pp = self.player.pos;
        let mut pick = None;
        let mut n = 0.0;
        for i in 0..self.enemies.len() {
            let e = &self.enemies[i];
            if e.hp <= 0.0 || (e.pos.x - pp.x).abs() > RAIN_W || (e.pos.y - pp.y).abs() > RAIN_H {
                continue;
            }
            n += 1.0;
            if self.rng.next_f32() * n < 1.0 {
                pick = Some(i);
            }
        }
        pick
    }

    /// Un enemigo del grupo más grande cerca de ti (group3).
    pub(super) fn group3(&mut self, r: f32) -> Option<usize> {
        let pp = self.player.pos;
        let mut best: Option<(usize, i32)> = None;
        let mut k = 0;
        for i in 0..self.enemies.len() {
            let e = &self.enemies[i];
            if e.hp <= 0.0 || (e.pos.x - pp.x).abs() > r || (e.pos.y - pp.y).abs() > r * 0.8 {
                continue;
            }
            k += 1;
            if k > 24 && self.rng.next_f32() < 0.6 {
                continue;
            }
            let n = self.foes_in(self.enemies[i].pos, 80.0).len() as i32 + if self.enemies[i].boss { 3 } else { 0 };
            if best.is_none_or(|b| n > b.1) {
                best = Some((i, n));
            }
        }
        best.map(|b| b.0)
    }

    /// Golpe en arco desde ti (familia melee) → cuántos.
    fn arc_hit(&mut self, c: &Cast, aim: f32, dmg: f32, knock: f32) -> usize {
        let pp = self.player.pos;
        let half = c.st.arc.min(TAU) / 2.0;
        let mut n = 0;
        for ei in self.foes_in(pp, c.st.radius) {
            let d = self.enemies[ei].pos.sub(pp);
            let diff = (d.angle() - aim + PI).rem_euclid(TAU) - PI;
            if diff.abs() <= half || d.len() < 1.0 {
                self.hit(ei, dmg, c, d, knock);
                n += 1;
            }
        }
        n
    }

    // ---------------- Garra Metal / Cabeza de Hierro ----------------

    fn metal_claw(&mut self, c: &Rc<Cast>) -> bool {
        let aim = self.player.aim;
        let pp = self.player.pos;
        if c.evolved && c.num("head", 0.0) > 0.0 {
            // Embestida corta y cabezazo alrededor que corta lo que preparan (lucha_after... aquí: acero_after).
            let mut len = 0.0;
            let mut d = 8.0;
            while d <= 56.0 {
                let q = pp.add_scaled(V2::from_angle(aim), d);
                if self.map.blocked(q.x, q.y, PLAYER_R * 0.8) {
                    break;
                }
                len = d;
                d += 8.0;
            }
            self.player.pos = pp.add_scaled(V2::from_angle(aim), len);
            self.player.iframe = self.player.iframe.max(0.25);
            let at = self.player.pos;
            self.fx(FxKind::Ring { r0: PLAYER_R, r: c.st.radius }, at, 0.3, "steel");
            self.arc_hit(c, aim, c.dmg, c.st.knock);
            return true;
        }
        self.fx(FxKind::Arc { r: c.st.radius, dir: aim, arc: c.st.arc.min(TAU) }, pp, 0.18, "steel");
        let n = self.arc_hit(c, aim, c.dmg, c.st.knock);
        // La vuelta, a los 0,15 s (crítica si la ida acertó).
        self.mx_field(c, "claw2", pp, 0.0, 0.0, c.dmg, MxF { a: aim, done2: n > 0, ..Default::default() });
        true
    }

    pub(super) fn claw2_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        if f.t < 0.15 {
            return false;
        }
        let c = f.c.clone();
        let pp = self.player.pos;
        self.fx(FxKind::Arc { r: c.st.radius * 0.95, dir: mx.a + 0.3, arc: c.st.arc.min(TAU) }, pp, 0.18, "steel");
        let half = c.st.arc.min(TAU) / 2.0;
        for ei in self.foes_in(pp, c.st.radius) {
            let d = self.enemies[ei].pos.sub(pp);
            let diff = (d.angle() - mx.a + PI).rem_euclid(TAU) - PI;
            if diff.abs() <= half {
                self.force_crit = mx.done2;
                self.hit(ei, f.dmg, &c, d, c.st.knock * 0.5);
                self.force_crit = false;
            }
        }
        true
    }

    // ---------------- Foco Resplandor / Rayo Metálico ----------------

    /// Tramos de un rayo que se refleja en las paredes (hasta `bounces` veces) (trace3).
    pub(super) fn trace3(&self, p: V2, a: f32, len: f32, bounces: i32) -> Vec<(V2, V2)> {
        let mut segs = vec![];
        let (mut ca, mut sa) = (a.cos(), a.sin());
        let mut s = p;
        let mut left = len;
        let mut b = 0;
        let solid = |q: V2| self.map.solid_at(q.x, q.y);
        while left > 8.0 && segs.len() < 6 {
            let mut q = s;
            let mut hit_w = false;
            let mut d = 8.0;
            while d <= left {
                let n = V2::new(s.x + ca * d, s.y + sa * d);
                if solid(n) {
                    hit_w = true;
                    break;
                }
                q = n;
                d += 8.0;
            }
            if !hit_w {
                segs.push((s, V2::new(s.x + ca * left, s.y + sa * left)));
                break;
            }
            segs.push((s, q));
            left -= q.sub(s).len() + 8.0;
            if b >= bounces {
                break;
            }
            b += 1;
            let bx = solid(V2::new(q.x + ca * 8.0, q.y));
            let by = solid(V2::new(q.x, q.y + sa * 8.0));
            if bx || !by {
                ca = -ca;
            }
            if by || !bx {
                sa = -sa;
            }
            s = q;
        }
        segs
    }

    fn flash_cannon(&mut self, c: &Rc<Cast>) -> bool {
        let laser = c.num("laser", 0.0);
        let refl = c.num("reflect", 0.0) as i32;
        let pp = self.player.pos;
        if c.evolved && laser > 0.0 {
            for f in self.fields.iter_mut() {
                if f.c.id == c.id && matches!(&f.kind, FieldKind::Mx(m) if m.tag == "laser") {
                    f.gone = true;
                }
            }
            self.mx_field(c, "laser", pp, laser, c.st.width, c.dmg, MxF { k: refl, ..Default::default() });
            return true;
        }
        let segs = self.trace3(pp, self.player.aim, c.st.radius, refl);
        let mut done: Vec<u32> = vec![];
        for (a, b) in segs {
            if b.sub(a).len() < 2.0 {
                continue;
            }
            self.fx(FxKind::Line { b, w: c.st.width }, a, 0.2, "steel");
            for ei in self.on_seg(a, b, c.st.width) {
                let id = self.enemies[ei].id;
                if done.contains(&id) {
                    continue;
                }
                done.push(id);
                self.hit(ei, c.dmg, c, b.sub(a), 0.0);
            }
        }
        true
    }

    pub(super) fn laser_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        let pp = self.player.pos;
        f.pos = pp;
        mx.tick -= DT;
        if mx.tick > 0.0 {
            return false;
        }
        mx.tick = 0.1;
        let c = f.c.clone();
        let segs = self.trace3(pp, self.player.aim, c.st.radius, mx.k);
        mx.pts = segs.iter().flat_map(|(a, b)| [(*a, 0.0), (*b, 0.0)]).collect();
        let now = (f.t * 100.0) as u32;
        for (a, b) in segs {
            for ei in self.on_seg(a, b, f.r) {
                let id = self.enemies[ei].id;
                match mx.pairs.iter_mut().find(|x| x.0 == id) {
                    Some(x) if now.saturating_sub(x.1.unwrap_or(0)) < 20 => continue,
                    Some(x) => x.1 = Some(now),
                    None => mx.pairs.push((id, Some(now))),
                }
                self.hit(ei, f.dmg, &c, b.sub(a), 0.0);
            }
        }
        false
    }

    // ---------------- Puño Meteoro / Bomba Imán ----------------

    fn meteor_mash(&mut self, c: &Rc<Cast>) -> bool {
        let pp = self.player.pos;
        let n = (c.st.count as i32).max(1) as usize;
        let mut near = self.foes_in(pp, 340.0);
        for k in (1..near.len()).rev() {
            let j = self.rng.below(k + 1);
            near.swap(k, j);
        }
        let magnet = c.num("magnet", 0.0);
        if c.evolved && magnet > 0.0 {
            if near.is_empty() {
                return true;
            }
            // Bombas que se pegan, atraen y estallan (con pocos enemigos, varias en el mismo).
            for i in 0..n {
                let e = near[i % near.len()];
                let (at, id) = (self.enemies[e].pos, self.enemies[e].id);
                self.mx_field(c, "magnet", at, 0.0, c.st.radius * 1.2, c.dmg, MxF { ids: vec![id], a: magnet, ..Default::default() });
            }
            self.mx_trim("magnet", &c.id, 12);
            return true;
        }
        let fall = 0.5 / self.player.pspd_k();
        for i in 0..n {
            let (at, ids) = match near.get(i) {
                Some(&e) => (self.enemies[e].pos, vec![self.enemies[e].id]),
                None => (V2::new(pp.x + self.rand(-140.0, 140.0), pp.y + self.rand(-110.0, 110.0)), vec![]),
            };
            self.mx_field(c, "mash", at, 0.0, c.st.radius, c.dmg, MxF { ids, a: fall, k: c.num("hops", 0.0) as i32, pts: vec![(at, 0.0)], ..Default::default() });
            self.fields.last_mut().unwrap().t = -(i as f32) * 0.09;
        }
        true
    }

    pub(super) fn mash_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        if f.t < mx.a {
            return false;
        }
        let c = if mx.done { f.c.sub3() } else { f.c.clone() };
        self.fx(FxKind::Ring { r0: 4.0, r: f.r }, f.pos, 0.35, "steel");
        self.area_hit(&c, f.pos, f.r, f.dmg, f.c.st.knock);
        if mx.k <= 0 {
            return true;
        }
        // Rebota hacia el siguiente más cercano que aún no ha pisado.
        let Some(b) = self.nearest_skip(f.pos, 170.0, &mx.ids) else { return true };
        mx.ids.push(self.enemies[b].id);
        mx.pts[0].0 = f.pos;
        f.pos = self.enemies[b].pos;
        f.t = 0.0;
        mx.a = 0.32;
        f.dmg *= 0.8;
        mx.k -= 1;
        mx.done = true;
        false
    }

    pub(super) fn magnet_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        let me = mx.ids[0];
        if let Some(i) = self.idx_of(me) {
            f.pos = self.enemies[i].pos;
        }
        for ei in self.foes_in(f.pos, mx.a) {
            let e = &mut self.enemies[ei];
            if e.id == me || e.boss || e.st_carried() {
                continue;
            }
            let d = f.pos.sub(e.pos);
            let l = d.len();
            if l < 10.0 {
                continue;
            }
            e.pos = e.pos.add_scaled(d, (l - 8.0).min(170.0 * DT) / l);
        }
        if f.t < 0.6 {
            return false;
        }
        self.fx(FxKind::Ring { r0: 4.0, r: f.r }, f.pos, 0.35, "fire");
        let c = f.c.clone();
        self.area_hit(&c, f.pos, f.r, f.dmg, 60.0);
        true
    }

    // ---------------- Disparo Espejo / Metaláser ----------------

    fn mirror_shot(&mut self, c: &Rc<Cast>) -> bool {
        for f in self.fields.iter_mut() {
            if f.c.id == c.id && matches!(&f.kind, FieldKind::Mx(m) if m.tag == "mirror") {
                f.gone = true;
            }
        }
        let pp = self.player.pos;
        let a = self.player.aim;
        let two = c.evolved && c.num("laser", 0.0) > 0.0;
        let spots: Vec<(f32, f32)> = if two { vec![(a - 0.75, 80.0), (a + 0.75, 80.0)] } else { vec![(a, 70.0)] };
        let pts = spots.iter().map(|&(b, r)| (pp.add_scaled(V2::from_angle(b), r), 0.0)).collect::<Vec<_>>();
        self.mx_field(c, "mirror", pts[0].0, 3.0, 0.0, c.dmg, MxF { pts, tick: 0.15, ..Default::default() });
        true
    }

    pub(super) fn mirror_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        let c = f.c.clone();
        mx.tick -= DT;
        if mx.tick <= 0.0 {
            mx.tick = 0.6;
            for (m, _) in mx.pts.clone() {
                // Destello: deslumbra (tardan más en disparar) y lanza reflejos.
                for ei in self.foes_in(m, 90.0) {
                    let e = &mut self.enemies[ei];
                    if e.ranged && !e.boss {
                        e.cd += 0.5;
                    }
                }
                let Some(t) = self.nearest(m, 320.0) else { continue };
                let n = (c.st.count as i32).max(1);
                let a0 = self.enemies[t].pos.sub(m).angle();
                let sp = if c.st.speed > 0.0 { c.st.speed } else { 340.0 };
                for i in 0..n {
                    let a = a0 + if n == 1 { 0.0 } else { (i as f32 / (n - 1) as f32 - 0.5) * 0.5 };
                    let mut sh = Shot::new(&c, m, V2::from_angle(a).scale(sp), if c.st.life > 0.0 { c.st.life } else { 1.6 });
                    sh.flags |= F_MIR;
                    sh.dmg = f.dmg;
                    self.shots.push(sh);
                }
            }
        }
        // Lo tuyo que lo cruza sale duplicado (una copia hacia el enemigo más cercano).
        let n0 = self.shots.len();
        for i in 0..n0 {
            let p = &self.shots[i];
            if p.orb.is_some() || p.flags & F_MIR != 0 || p.ricochet || p.air {
                continue;
            }
            let Some(&(m, _)) = mx.pts.iter().find(|(m, _)| p.pos.sub(*m).len() <= 14.0 + p.r) else { continue };
            self.shots[i].flags |= F_MIR;
            let mut d = self.shots[i].clone();
            let sp = if d.vel.len() > 0.0 { d.vel.len() } else { 300.0 };
            let a = match self.nearest(m, 300.0) {
                Some(t) => self.enemies[t].pos.sub(m).angle(),
                None => d.vel.scale(-1.0).angle(),
            };
            d.pos = m;
            d.prev = m;
            d.vel = V2::from_angle(a).scale(sp);
            d.t = d.t.min(d.life * 0.5);
            d.hit.clear();
            d.log.clear();
            if let Some(x) = d.mx.as_mut() {
                x.ids.clear();
            }
            self.shots.push(d);
        }
        // Metaláser: el láser entre los dos espejos.
        if mx.pts.len() > 1 {
            mx.a -= DT;
            if mx.a <= 0.0 {
                mx.a = 0.12;
                let (a, b) = (mx.pts[0].0, mx.pts[1].0);
                let now = (f.t * 100.0) as u32;
                let s = c.sub3();
                for ei in self.on_seg(a, b, 10.0) {
                    let id = self.enemies[ei].id;
                    match mx.pairs.iter_mut().find(|x| x.0 == id) {
                        Some(x) if now.saturating_sub(x.1.unwrap_or(0)) < 40 => continue,
                        Some(x) => x.1 = Some(now),
                        None => mx.pairs.push((id, Some(now))),
                    }
                    self.hit(ei, f.dmg * 0.5, &s, V2::default(), 0.0);
                }
            }
        }
        false
    }

    // ---------------- Giro Bola / Cuerpo Pesado ----------------

    /// Cuanto más lento vas, más daño (quieto ×2, corriendo ×0,6).
    fn gyro_k(&self) -> f32 {
        2.0 - 1.4 * (self.pl_v / self.player.speed.max(1.0)).clamp(0.0, 1.0)
    }

    /// Quieto con Giro Bola evolucionado: te anclas.
    pub(super) fn gyro_anchor(&self) -> Option<Cast> {
        if self.pl_still <= 0.15 {
            return None;
        }
        let i = self.player.moves.iter().position(|m| m.id == "gyro-ball" && m.evolved)?;
        let c = self.baked(i)?;
        (c.num("anchor", 0.0) > 0.0).then_some(c)
    }

    /// Un enemigo te toca (touch3, mxTouched).
    pub(super) fn acero_touched(&mut self, ei: usize) {
        let Some(c) = self.gyro_anchor() else { return };
        let e = &mut self.enemies[ei];
        if e.hp <= 0.0 {
            return;
        }
        let boss = e.boss;
        e.apply_stun(0.3 * if boss { 0.35 } else { 1.0 });
        let d = e.pos.sub(self.player.pos);
        let pp = self.player.pos;
        self.hit(ei, c.dmg, &c, d, if boss { 0.0 } else { 260.0 });
        self.fx(FxKind::Ring { r0: PLAYER_R, r: PLAYER_R * 2.4 }, pp, 0.25, "steel");
    }

    // ---------------- Escudo Real / Embate Supremo ----------------

    pub(super) fn kings_block(&mut self, c: &Rc<Cast>) {
        // Forma Filo: +ataque físico y sin escudos nuevos mientras.
        let t = c.num("blade", 3.0);
        self.player.add_buff("patk", 0.4, t, 1, "kings-shield");
        if let Some(m) = self.player.moves.iter_mut().find(|m| m.id == c.id) {
            m.cd = m.cd.max(0.0) + t;
        }
        let pp = self.player.pos;
        self.fx(FxKind::Ring { r0: PLAYER_R, r: PLAYER_R * 3.0 }, pp, 0.4, "ghost");
        if c.evolved && c.num("sword", 0.0) > 0.0 {
            for f in self.fields.iter_mut() {
                if f.c.id == c.id && matches!(&f.kind, FieldKind::Mx(m) if m.tag == "blade") {
                    f.gone = true;
                }
            }
            let aim = self.player.aim;
            self.mx_field(c, "blade", pp, t, 0.0, c.dmg * 0.35, MxF { a: aim, ..Default::default() });
        }
    }

    pub(super) fn blade_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        let pp = self.player.pos;
        f.pos = pp;
        mx.a += 7.0 * DT;
        let d = V2::from_angle(mx.a);
        let s = f.c.sub3();
        let now = (f.t * 100.0) as u32;
        for ei in self.on_seg(pp.add_scaled(d, 18.0), pp.add_scaled(d, 66.0), 20.0) {
            let id = self.enemies[ei].id;
            match mx.pairs.iter_mut().find(|x| x.0 == id) {
                Some(x) if now.saturating_sub(x.1.unwrap_or(0)) < 30 => continue,
                Some(x) => x.1 = Some(now),
                None => mx.pairs.push((id, Some(now))),
            }
            self.hit(ei, f.dmg, &s, d, 40.0);
        }
        false
    }

    // ---------------- Ala de Acero / Meteoimpacto ----------------

    fn steel_wing(&mut self, c: &Rc<Cast>) -> bool {
        let n = (c.st.count as usize).max(1);
        let rate = if c.st.rate > 0.0 { c.st.rate } else { 1.5 };
        let dur = if c.st.dur > 0.0 { c.st.dur } else { 8.0 };
        let i = match self.fields.iter().position(|f| !f.gone && f.c.id == c.id && matches!(&f.kind, FieldKind::Mx(m) if m.tag == "swing")) {
            Some(i) => i,
            None => {
                let pp = self.player.pos;
                self.mx_field(c, "swing", pp, 0.0, 0.0, c.dmg, MxF::default());
                self.fields.len() - 1
            }
        };
        let f = &mut self.fields[i];
        f.c = c.clone();
        f.t = 0.0;
        f.dmg = c.dmg;
        if let FieldKind::Mx(m) = &mut f.kind {
            m.a = dur;
            m.pts.truncate(n);
            for k in m.pts.len()..n {
                m.pts.push((V2::default(), 0.2 + k as f32 * rate / n as f32));
            }
        }
        true
    }

    pub(super) fn swing_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        if f.t >= mx.a {
            return true;
        }
        let c = f.c.clone();
        let rate = if c.st.rate > 0.0 { c.st.rate } else { 1.5 };
        let crash = c.num("crash", 0.0);
        for b in 0..mx.pts.len() {
            mx.pts[b].1 -= DT;
            if mx.pts[b].1 > 0.0 {
                continue;
            }
            if c.evolved && crash > 0.0 {
                let Some(t) = self.group3(300.0) else {
                    mx.pts[b].1 = 0.3;
                    continue;
                };
                let tp = self.enemies[t].pos;
                mx.pts[b].1 += rate + 0.45;
                self.mx_field(&c, "pass", tp, 0.5, crash, f.dmg, MxF { b: 0.45, pts: vec![(V2::new(tp.x - 120.0, tp.y - 40.0), 0.0), (tp, 0.0)], done2: true, ..Default::default() });
            } else {
                let pp = self.player.pos;
                let Some(t) = self.rain_target().or_else(|| self.nearest(pp, 300.0)) else {
                    mx.pts[b].1 = 0.3;
                    continue;
                };
                let tp = self.enemies[t].pos;
                let a = if self.rng.next_f32() < 0.5 { 0.0 } else { PI } + self.rand(-0.35, 0.35);
                let d = V2::from_angle(a).scale(300.0);
                mx.pts[b].1 += rate + 0.95;
                self.mx_field(&c, "pass", tp, 1.0, 0.0, f.dmg, MxF { b: 0.95, pts: vec![(tp.sub(d), 0.0), (tp.add_scaled(d, 1.0), 0.0)], ..Default::default() });
                if self.rng.next_f32() < 0.1 {
                    self.player.add_buff("def", 0.05, 5.0, 3, "steel-wing");
                }
            }
        }
        false
    }

    pub(super) fn pass_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        let (a, b) = (mx.pts[0].0, mx.pts[1].0);
        let k0 = ((f.t - DT) / mx.b).clamp(0.0, 1.0);
        let k = (f.t / mx.b).min(1.0);
        let c = f.c.clone();
        let p0 = a.add_scaled(b.sub(a), k0);
        let p1 = a.add_scaled(b.sub(a), k);
        mx.a = k;
        if !mx.done2 {
            let w = if c.st.radius > 0.0 { c.st.radius } else { 42.0 } * 0.75;
            for ei in self.on_seg(p0, p1, w) {
                let id = self.enemies[ei].id;
                if mx.ids.contains(&id) {
                    continue;
                }
                mx.ids.push(id);
                self.hit(ei, f.dmg, &c, p1.sub(p0), 60.0);
            }
        }
        if k < 1.0 || mx.done {
            return mx.done;
        }
        mx.done = true;
        if mx.done2 {
            // Meteoimpacto: se estrella en el grupo y deja un cráter de chatarra.
            self.fx(FxKind::Ring { r0: 6.0, r: f.r }, b, 0.4, "steel");
            self.area_hit(&c, b, f.r, f.dmg * 1.2, 120.0);
            for o in self.fields.iter_mut() {
                if o.c.id == c.id && matches!(&o.kind, FieldKind::Mx(m) if m.tag == "scrater") {
                    o.gone = true;
                }
            }
            self.mx_field(&c, "scrater", b, 4.0, 70.0, 0.0, MxF::default());
        }
        true
    }

    pub(super) fn scrater_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        mx.tick -= DT;
        if self.player.pos.sub(f.pos).len() < f.r && mx.tick <= 0.0 {
            mx.tick = 0.5;
            self.player.add_buff("def", 0.12, 0.7, 1, "meteor-crater");
        }
        false
    }

    // ---------------- Fiebre Dorada / Deseo Oculto ----------------

    fn make_it_rain(&mut self, c: &Rc<Cast>) -> bool {
        let n = (c.st.count as i32).max(1);
        let pp = self.player.pos;
        self.mx_field(c, "coinrain", pp, 0.0, 0.0, c.dmg, MxF { k: n, a: 0.8 / n as f32, ..Default::default() });
        // Cada lluvia cansa.
        self.player.add_buff("satk", -0.1, 2.0, 1, "make-it-rain");
        if c.evolved && c.num("wish", 0.0) > 0.0 {
            self.mx_field(c, "wish", pp, 0.0, 100.0, c.dmg * 2.4, MxF::default());
        }
        true
    }

    pub(super) fn coinrain_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        let pp = self.player.pos;
        f.pos = pp;
        let c = f.c.clone();
        mx.tick -= DT;
        while mx.tick <= 0.0 && mx.k > 0 {
            mx.tick += mx.a;
            mx.k -= 1;
            mx.b += 1.0;
            let e = if mx.b as i32 % 2 == 1 { None } else { self.rain_target() };
            let (x, ty) = match e {
                Some(e) => (self.enemies[e].pos.x + self.rand(-6.0, 6.0), self.enemies[e].pos.y),
                None => (pp.x + self.rand(-RAIN_W + 40.0, RAIN_W - 40.0), pp.y + self.rand(-RAIN_H * 0.6, RAIN_H * 0.6)),
            };
            let sp = if c.st.speed > 0.0 { c.st.speed } else { 240.0 } * self.player.pspd_k();
            let mut sh = Shot::new(&c, V2::new(x, ty - 250.0), V2::new(0.0, sp), 3.0);
            sh.air = true;
            sh.pierce = i32::MAX;
            sh.homing = 0.0;
            sh.dmg = f.dmg;
            sh.mx = Some(MxShot { tag: "coin", a: ty, ..Default::default() });
            sh.mx_init = true;
            self.shots.push(sh);
        }
        mx.k <= 0
    }

    /// La moneda bota una vez y se queda en el suelo.
    pub(super) fn coin_upd(&mut self, p: &mut Shot) -> bool {
        let Some(mx) = p.mx.as_mut() else { return false };
        if p.vel.y <= 0.0 || p.pos.y < mx.a {
            return false;
        }
        if mx.b == 0.0 {
            mx.b = 1.0;
            p.vel.y = -p.vel.y.abs() * 0.28;
            p.vel.x = self.rng.next_f32() * 80.0 - 40.0;
            p.pos.y = mx.a - 1.0;
            // (En la web no cae: sin gravedad, la moneda botada se va hacia arriba y nunca se queda en el suelo.
            // Aquí cae, como dice su descripción.)
            p.grav = 700.0;
            return false;
        }
        let c = p.c.clone();
        let at = V2::new(p.pos.x, mx.a);
        self.mx_field(&c, "gcoin", at, 3.0, 0.0, 0.0, MxF::default());
        self.mx_trim("gcoin", &c.id, 24);
        true
    }

    /// Moneda en el suelo: si la pisas, +2 % de crítico 5 s (hasta 5 a la vez).
    pub(super) fn gcoin_upd(&mut self, f: &mut Field, _mx: &mut MxF) -> bool {
        if self.player.pos.sub(f.pos).len() > PLAYER_R + 10.0 {
            return false;
        }
        if self.coins.len() >= 5 {
            self.coins.remove(0);
        }
        self.coins.push(5.0);
        true
    }

    pub(super) fn wish_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        if !mx.done && f.t >= 1.3 {
            mx.done = true;
            f.pos = match self.group3(300.0) {
                Some(g) => self.enemies[g].pos,
                None => {
                    let pp = self.player.pos;
                    let a = self.player.aim;
                    V2::new(pp.x + a.cos() * 120.0, pp.y + a.sin() * 100.0)
                }
            };
        }
        if f.t < 2.0 {
            return false;
        }
        self.fx(FxKind::Ring { r0: 6.0, r: 100.0 }, f.pos, 0.45, "electric");
        let c = f.c.sub3();
        self.area_hit(&c, f.pos, 100.0, f.dmg, 80.0);
        true
    }

    // ---------------- ganchos del bloque ----------------

    pub(super) fn cast_acero(&mut self, c: &Rc<Cast>, _target: Option<usize>) -> Option<bool> {
        Some(match c.id.as_str() {
            "metal-claw" => self.metal_claw(c),
            "flash-cannon" => self.flash_cannon(c),
            "meteor-mash" => self.meteor_mash(c),
            "mirror-shot" => self.mirror_shot(c),
            "gyro-ball" => false,
            "steel-wing" => self.steel_wing(c),
            "make-it-rain" => self.make_it_rain(c),
            _ => return None,
        })
    }

    pub(super) fn acero_k(&self, c: &Cast) -> f32 {
        match c.id.as_str() {
            "gyro-ball" => self.gyro_k(),
            _ => 1.0,
        }
    }

    pub(super) fn acero_after(&mut self, c: &Cast, ei: usize) {
        if c.id == "metal-claw" && c.evolved && c.num("head", 0.0) > 0.0 {
            self.interrupt(ei);
        }
    }

    pub(super) fn acero_looks(&self, f: &Field, mx: &MxF, out: &mut Vec<(super::ataques::Look, String, f32)>) {
        use super::ataques::Look;
        match mx.tag {
            "laser" => {
                for s in mx.pts.chunks(2) {
                    if let [a, b] = s {
                        out.push((Look::Line { a: a.0, b: b.0, w: (f.r / 3.0).max(6.0) }, "steel".into(), 0.85));
                    }
                }
            }
            "mash" => {
                if f.t > 0.0 {
                    let k = (f.t / mx.a).clamp(0.0, 1.0);
                    let p = if mx.done { mx.pts[0].0.add_scaled(f.pos.sub(mx.pts[0].0), k) } else { f.pos };
                    let h = if mx.done { 200.0 * k * (1.0 - k) + 8.0 } else { (1.0 - k) * 170.0 + 6.0 };
                    out.push((Look::Disc { pos: p, r: 8.0 }, String::new(), 0.3));
                    out.push((Look::Disc { pos: V2::new(p.x, p.y - h), r: 9.0 }, "steel".into(), 0.95));
                }
            }
            "magnet" => {
                let k = 1.0 - (f.t / 0.6).min(1.0) * 0.6;
                out.push((Look::Ring { pos: f.pos, r: mx.a * k, w: 1.5 }, "fire".into(), 0.35));
                out.push((Look::Rect { pos: V2::new(f.pos.x, f.pos.y - 28.0), hw: 5.0, hh: 4.0 }, "fire".into(), 0.95));
            }
            "mirror" => {
                let a = ((f.life - f.t) * 4.0).min(f.t * 8.0).clamp(0.0, 1.0);
                if mx.pts.len() > 1 {
                    out.push((Look::Line { a: V2::new(mx.pts[0].0.x, mx.pts[0].0.y - 14.0), b: V2::new(mx.pts[1].0.x, mx.pts[1].0.y - 14.0), w: 3.0 }, "fire".into(), 0.8 * a));
                }
                for (m, _) in &mx.pts {
                    out.push((Look::Rect { pos: V2::new(m.x, m.y - 14.0), hw: 5.0, hh: 9.0 }, "ice".into(), a));
                }
            }
            "blade" => {
                let d = V2::from_angle(mx.a);
                out.push((Look::Line { a: f.pos.add_scaled(d, 18.0), b: f.pos.add_scaled(d, 66.0), w: 5.0 }, "ghost".into(), 0.9));
            }
            "pass" => {
                let (a, b) = (mx.pts[0].0, mx.pts[1].0);
                let p = a.add_scaled(b.sub(a), mx.a);
                let h = if mx.done2 { 70.0 * (1.0 - mx.a) + 10.0 } else { 22.0 };
                out.push((Look::Disc { pos: p, r: 6.0 }, String::new(), 0.25));
                out.push((Look::Arc { pos: V2::new(p.x, p.y - h), r: 10.0, dir: -PI / 2.0, arc: 2.4 }, "steel".into(), 0.95));
            }
            "scrater" => {
                let a = ((f.life - f.t) * 2.0).min(f.t * 8.0).clamp(0.0, 1.0);
                out.push((Look::Disc { pos: f.pos, r: f.r }, "steel".into(), 0.3 * a));
            }
            "gcoin" => {
                if !(f.life - f.t < 0.8 && (self.time * 30.0).sin() > 0.0) {
                    out.push((Look::Disc { pos: V2::new(f.pos.x, f.pos.y - 3.0), r: 3.5 }, "electric".into(), 1.0));
                }
            }
            "wish" => {
                if mx.done {
                    let k = ((f.t - 1.3) / 0.7).clamp(0.0, 1.0);
                    out.push((Look::Ring { pos: f.pos, r: 100.0, w: 2.0 }, "electric".into(), 0.3 + 0.4 * k));
                    out.push((Look::Disc { pos: V2::new(f.pos.x + (1.0 - k) * 80.0, f.pos.y - (1.0 - k) * 260.0 - 10.0), r: 12.0 }, "electric".into(), 1.0));
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::estados::{K, StO};
    use super::super::mech::prueba::*;
    use super::*;

    fn tiene(w: &World, tag: &str) -> bool {
        w.fields.iter().any(|f| matches!(&f.kind, FieldKind::Mx(m) if m.tag == tag))
    }

    #[test]
    fn garra_metal_ida_y_vuelta() {
        let mut w = mundo_con("metal-claw", false);
        let a = pon(&mut w, V2::new(40.0, 0.0));
        pasos(&mut w, 2);
        let d1 = dano(&w, a);
        w.player.moves[0].cd = 99.0;
        pasos(&mut w, 15);
        assert!(dano(&w, a) > d1 && d1 > 0.0);
    }

    #[test]
    fn foco_resplandor_y_laser() {
        let mut w = mundo_con("flash-cannon", true);
        let a = pon(&mut w, V2::new(100.0, 0.0));
        pasos(&mut w, 30);
        assert!(dano(&w, a) > 0.0);
        assert!(tiene(&w, "laser"));
        assert!(!w.trace3(V2::default(), 0.0, 200.0, 2).is_empty());
    }

    #[test]
    fn puno_meteoro_rebota() {
        let mut w = mundo_con("meteor-mash", false);
        let a = pon(&mut w, V2::new(100.0, 0.0));
        let b = pon(&mut w, V2::new(200.0, 0.0));
        pasos(&mut w, 2);
        w.player.moves[0].cd = 99.0;
        pasos(&mut w, 90);
        assert!(dano(&w, a) > 0.0 && dano(&w, b) > 0.0);
    }

    #[test]
    fn bomba_iman_atrae() {
        let mut w = mundo_con("meteor-mash", true);
        let a = pon(&mut w, V2::new(100.0, 0.0));
        let b = pon(&mut w, V2::new(150.0, 0.0));
        pasos(&mut w, 2);
        w.player.moves[0].cd = 99.0;
        let x0 = w.enemies[b].pos.x;
        pasos(&mut w, 20);
        assert!(w.enemies[b].pos.x < x0 || w.enemies[a].pos.x > 100.0);
        pasos(&mut w, 30);
        assert!(dano(&w, a) > 0.0);
    }

    #[test]
    fn disparo_espejo_dispara() {
        let mut w = mundo_con("mirror-shot", true);
        let a = pon(&mut w, V2::new(150.0, 0.0));
        pasos(&mut w, 90);
        assert!(dano(&w, a) > 0.0);
    }

    #[test]
    fn giro_bola_quieto_pega_doble() {
        let w = mundo_con("gyro-ball", false);
        assert!((w.gyro_k() - 2.0).abs() < 1e-3);
    }

    #[test]
    fn escudo_real_forma_filo() {
        let mut w = mundo_con("kings-shield", true);
        w.player.moves[0].charges = 1;
        let c = Rc::new(w.baked(0).unwrap());
        w.kings_block(&c);
        assert!(w.player.buff_k("patk") > 0.3);
        assert!(tiene(&w, "blade"));
    }

    #[test]
    fn ala_de_acero_pasa() {
        let mut w = mundo_con("steel-wing", false);
        let a = pon(&mut w, V2::new(100.0, 0.0));
        pasos(&mut w, 120);
        assert!(dano(&w, a) > 0.0);
    }

    #[test]
    fn fiebre_dorada_monedas() {
        let mut w = mundo_con("make-it-rain", true);
        let a = pon(&mut w, V2::new(60.0, 0.0));
        let mut coin = false;
        for _ in 0..150 {
            w.step(Input::default());
            coin |= tiene(&w, "gcoin");
        }
        assert!(dano(&w, a) > 0.0);
        assert!(coin);
        let _ = (K::Air, StO::default());
    }
}
