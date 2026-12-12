//! Ataques únicos de tipo Volador (combat.js, bloque «Volador»): Tornado, Ataque Ala, Golpe Aéreo, Remolino,
//! Tajo Aéreo, Ala Bis y Danza Pluma.

use super::ataques::{Cast, Field, FxKind, Shot};
use super::estados::{K, StO};
use super::mech::{MxF, MxShot};
use super::*;
use std::rc::Rc;

/// Altura a la que vuelan las aves.
pub const BIRD_H: f32 = 34.0;

impl World {
    // ---------------- Tornado / Vendaval ----------------

    /// Vendaval: un solo remolino grande y más rápido.
    pub(super) fn mech_orbit(&self, c: Cast) -> Cast {
        if c.id == "gust" && c.evolved {
            let mut c = c;
            c.st.count = 1.0;
            c.st.radius = 100.0;
            c.st.size *= if self.wx() == Some("rain") { 4.4 } else { 2.4 };
            c.st.knock = 60.0;
            c.st.speed *= 1.3;
            return c;
        }
        let mut c = c;
        self.leaf_breath(&mut c);
        c
    }

    /// Los disparos enemigos que tocan un remolino cambian de bando y salen contra ellos.
    pub(super) fn gust_reflect(&mut self, c: &Cast) {
        let orbs: Vec<(V2, f32)> = self.shots.iter().filter(|s| s.orb.is_some() && s.c.id == c.id).map(|s| (s.pos, s.r)).collect();
        if orbs.is_empty() {
            return;
        }
        let rc = Rc::new(Cast { kind: "homing".into(), sub: true, ..c.clone() });
        let mut i = 0;
        while i < self.foe_shots.len() {
            let fs = &self.foe_shots[i];
            if !orbs.iter().any(|(p, r)| fs.pos.sub(*p).len() <= r + fs.r + 6.0) {
                i += 1;
                continue;
            }
            let fs = self.foe_shots.swap_remove(i);
            let sp = (fs.vel.len() * 1.3).max(300.0);
            let dir = match self.nearest(fs.pos, 400.0) {
                Some(t) => self.enemies[t].pos.sub(fs.pos).norm(),
                None => fs.vel.scale(-1.0).norm(),
            };
            let mut s = Shot::new(&rc, fs.pos, dir.scale(sp), 1.4);
            s.dmg = c.dmg * 1.2;
            s.homing = 2.0;
            s.pierce = 0;
            s.knock = 40.0;
            s.mx_init = true;
            self.shots.push(s);
            self.fx(FxKind::Ring { r0: 3.0, r: 16.0 }, fs.pos, 0.2, "flying");
        }
    }

    // ---------------- Ataque Ala / Pájaro Osado ----------------

    /// Golpea (la familia) y te aparta hacia atrás; evolucionado, al momento vuelves en picado a través de ellos.
    fn wing_attack(&mut self, c: &Rc<Cast>) -> bool {
        let pp = self.player.pos;
        let back = c.num("back", 40.0);
        let a = self.player.aim;
        self.mx_field(c, "recoil", pp, if c.evolved { 0.62 } else { 0.14 }, back, c.dmg, MxF { a, ..Default::default() });
        false
    }

    pub(super) fn recoil_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        let d = V2::from_angle(mx.a);
        if mx.b < f.r {
            let s = (f.r - mx.b).min(f.r * DT / 0.12);
            mx.b += s;
            self.move_player_to(self.player.pos.add_scaled(d, -s));
        }
        if f.c.evolved && !mx.done && f.t >= 0.3 {
            // Picado en línea a través del blanco (×1,5).
            mx.done = true;
            let s0 = self.player.pos;
            let t = self.nearest(s0, 300.0);
            let a = t.map(|t| self.enemies[t].pos.sub(s0).angle()).unwrap_or(mx.a);
            let l = t.map(|t| self.enemies[t].pos.sub(s0).len() + 50.0).unwrap_or(140.0).max(120.0);
            self.move_player_to(s0.add_scaled(V2::from_angle(a), l));
            self.player.iframe = self.player.iframe.max(0.3);
            let c = f.c.clone();
            let e = self.player.pos;
            self.fx(FxKind::Line { b: e, w: 20.0 }, s0, 0.3, "water");
            self.hit_seg(&c, s0, e, 40.0, f.dmg * 1.5, 80.0);
        }
        false
    }

    /// Mueve al jugador hasta `to` a pasos, chocando con las paredes (movePl).
    pub(super) fn move_player_to(&mut self, to: V2) {
        let p = self.player.pos;
        let d = to.sub(p);
        let n = ((d.len() / (PLAYER_R * 0.5).max(3.0)).ceil() as i32).clamp(1, 40);
        let st = d.scale(1.0 / n as f32);
        for _ in 0..n {
            let q = self.player.pos;
            let (x, y) = self.map.slide(q.x, q.y, st.x, st.y, PLAYER_R);
            self.player.pos = V2::new(x, y);
        }
    }

    // ---------------- Golpe Aéreo / Acróbata ----------------

    /// Aparece detrás de `ei`, mirándole.
    fn blink_behind(&mut self, ei: usize) {
        let pp = self.player.pos;
        let e = &self.enemies[ei];
        let dir = e.pos.sub(pp).norm();
        let d = e.r + PLAYER_R * 0.8 + 8.0;
        let mut to = e.pos.add_scaled(dir, d);
        if self.map.solid_at(to.x, to.y) {
            to = e.pos.add_scaled(dir, -d);
        }
        let ep = e.pos;
        self.player.pos = to;
        self.player.aim = ep.sub(to).angle();
        self.player.face = ep.sub(to).norm();
    }

    fn x_slash(&mut self, c: &Rc<Cast>, ei: usize, dmg: f32) {
        let aim = self.player.aim;
        let ep = self.enemies[ei].pos;
        self.fx(FxKind::Arc { r: 26.0, dir: aim + 0.785, arc: 1.4 }, ep, 0.2, &c.typ);
        self.fx(FxKind::Arc { r: 26.0, dir: aim - 0.785, arc: 1.4 }, ep, 0.2, &c.typ);
        self.hit(ei, dmg, c, V2::from_angle(aim), c.st.knock);
        let me = self.enemies[ei].id;
        let w = if c.st.width > 0.0 { c.st.width } else { 40.0 };
        for oi in self.foes_in(ep, w) {
            if self.enemies[oi].id != me {
                let d = self.enemies[oi].pos.sub(ep);
                self.hit(oi, dmg * 0.7, c, d, 0.0);
            }
        }
        if self.enemies[ei].hp > 0.0 {
            self.st_add(ei, K::Daze, 0.5, 0.0, StO::default());
        }
    }

    fn aerial_ace(&mut self, c: &Rc<Cast>, target: Option<usize>) -> bool {
        let pp = self.player.pos;
        let r = c.st.radius + 60.0;
        let Some(ei) = target.filter(|&t| self.enemies[t].pos.sub(pp).len() <= r).or_else(|| self.nearest(pp, r)) else { return true };
        self.blink_behind(ei);
        self.x_slash(c, ei, c.dmg);
        self.player.iframe = self.player.iframe.max(0.3);
        if c.evolved {
            let id = self.enemies[ei].id;
            self.mx_field(c, "acro", self.player.pos, 0.6, 0.0, c.dmg, MxF { ids: vec![id], k: 1, tick: 0.13, ..Default::default() });
        }
        true
    }

    pub(super) fn acro_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        if mx.k >= 4 {
            return true;
        }
        mx.tick -= DT;
        if mx.tick > 0.0 {
            return false;
        }
        mx.tick = 0.13;
        let pp = self.player.pos;
        let mut best = self.nearest_skip(pp, 170.0, &mx.ids);
        // Sin nadie más cerca, vuelve a por el último (un jefe solo también recibe los saltos).
        if best.is_none() {
            best = mx.ids.last().and_then(|&id| self.idx_of(id)).filter(|&i| self.enemies[i].pos.sub(pp).len() < 170.0);
        }
        let Some(ei) = best else { return true };
        let id = self.enemies[ei].id;
        if !mx.ids.contains(&id) {
            mx.ids.push(id);
        }
        mx.k += 1;
        let c = f.c.clone();
        self.blink_behind(ei);
        self.x_slash(&c, ei, f.dmg * 0.45);
        self.player.iframe = self.player.iframe.max(0.2);
        false
    }

    // ---------------- Remolino / Huracán ----------------

    fn whirlwind(&mut self, c: &Rc<Cast>) -> bool {
        let pp = self.player.pos;
        if c.evolved {
            let r = 56.0 * self.player.area().sqrt();
            self.mx_field(c, "tor", pp, 3.0 * self.player.dur_k(), r, c.dmg, MxF::default());
            self.mx_trim("tor", &c.id, 2);
            return true;
        }
        // Cono de 90° hacia donde apuntas: los manda lejos y les da miedo.
        let half = 0.785;
        let far = 260.0 * (if c.st.knock > 0.0 { c.st.knock } else { 360.0 } / 360.0);
        let aim = self.player.aim;
        self.fx(FxKind::Arc { r: c.st.radius, dir: aim, arc: half * 2.0 }, pp, 0.3, &c.typ);
        for ei in self.foes_in(pp, c.st.radius) {
            let ep = self.enemies[ei].pos;
            let d = ep.sub(pp);
            let da = (d.angle() - aim + PI).rem_euclid(TAU) - PI;
            if da.abs() > half {
                continue;
            }
            self.hit(ei, c.dmg, c, d, 0.0);
            if self.enemies[ei].boss || self.enemies[ei].hp <= 0.0 {
                continue;
            }
            let k = (far - d.len()).max(0.0);
            let n = d.norm();
            self.st_add(ei, K::Slide, 0.45, 0.0, StO { at: Some(V2::new(ep.x + n.x * k, ep.y + n.y * k * 0.85)), ..Default::default() });
            self.st_add(ei, K::Fear, c.num("fear", 1.5), 0.0, StO::default());
        }
        true
    }

    pub(super) fn tor_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        let c = f.c.clone();
        for ei in self.foes_in(f.pos, f.r * 1.8) {
            let e = &self.enemies[ei];
            let d = e.pos.sub(f.pos).len();
            let id = e.id;
            if !e.boss && !e.st_has(K::Air) {
                if d > f.r * 0.6 {
                    // Atrae.
                    let k = d.min(160.0 * DT);
                    let n = f.pos.sub(e.pos).norm();
                    self.enemies[ei].pos = self.enemies[ei].pos.add_scaled(n, k);
                } else if !mx.ids.contains(&id) {
                    // Dentro: gira en el aire y sale lanzado a un sitio al azar.
                    let a = self.rand(0.0, TAU);
                    let rr = self.rand(120.0, 220.0);
                    if self.st_add(ei, K::Air, 0.8, 0.0, StO { h: Some(36.0), spin: Some((f.pos, 16.0)), ..Default::default() }) {
                        let dest = V2::new(f.pos.x + a.cos() * rr, f.pos.y + a.sin() * rr * 0.8);
                        mx.pairs.push((id, Some(0)));
                        mx.pts.push((dest, id as f32));
                    }
                }
            }
            if d <= f.r * 0.6 && !mx.ids.contains(&id) {
                mx.ids.push(id);
                if self.enemies[ei].boss {
                    mx.pairs.push((id, Some(0)));
                }
            }
        }
        // Los levantados: a los 0,6 s salen hacia su sitio; a los 0,82 s, el golpe.
        let mut k = 0;
        while k < mx.pairs.len() {
            let (id, t) = mx.pairs[k];
            let t = t.unwrap_or(0) + (DT * 1000.0) as u32;
            mx.pairs[k].1 = Some(t);
            let ts = t as f32 / 1000.0;
            if ts >= 0.6 && ts < 0.6 + DT * 1.5 {
                if let (Some(ei), Some(dest)) = (self.idx_of(id), mx.pts.iter().find(|p| p.1 == id as f32).map(|p| p.0)) {
                    if let Some(a) = self.enemies[ei].sts.as_mut().and_then(|s| s.get_mut(K::Air)) {
                        a.spin = None;
                        a.to = Some(dest);
                        a.t = 0.22;
                    }
                }
            }
            if ts >= 0.82 {
                mx.pairs.remove(k);
                if let Some(ei) = self.idx_of(id) {
                    self.hit(ei, f.dmg, &c, V2::new(0.0, 1.0), 0.0);
                }
                continue;
            }
            k += 1;
        }
        mx.tick -= DT;
        if mx.tick <= 0.0 {
            mx.tick = 0.4;
            self.area_hit(&c, f.pos, f.r, f.dmg * 0.5, 0.0);
        }
        if mx.ids.len() > 200 {
            mx.ids.clear();
        }
        false
    }

    // ---------------- Tajo Aéreo / Ataque Aéreo ----------------

    fn air_slash(&mut self, c: &Rc<Cast>) -> bool {
        if !c.evolved {
            return false;
        }
        let n = (c.st.count as i32).max(1);
        let dmg = c.dmg * (n.max(2) as f32) * 0.85;
        self.mx_field(c, "aa", self.player.pos, 0.5, 0.0, dmg, MxF::default());
        true
    }

    pub(super) fn aa_upd(&mut self, f: &mut Field, _mx: &mut MxF) -> bool {
        f.pos = self.player.pos;
        if f.t < 0.48 {
            return false;
        }
        let c = f.c.clone();
        let a = self.player.aim;
        let mut s = Shot::new(&c, f.pos, V2::from_angle(a).scale(c.st.speed.max(100.0) * 1.2), 2.4);
        s.dmg = f.dmg;
        s.r = c.st.size.max(3.0) * 2.5;
        s.pierce = 99;
        s.homing = 0.0;
        s.mx = Some(MxShot { tag: "seek", a: 0.4, ..Default::default() });
        s.mx_init = true;
        self.shots.push(s);
        true
    }

    /// Persigue al enemigo más cercano que aún no ha tocado.
    pub(super) fn seek_upd(&mut self, p: &mut Shot) -> bool {
        let mut best: Option<(usize, f32)> = None;
        for (i, e) in self.enemies.iter().enumerate() {
            if e.hp <= 0.0 || p.hit.contains(&e.id) {
                continue;
            }
            let d = e.pos.sub(p.pos).len();
            if d < 420.0 && best.is_none_or(|b| d < b.1) {
                best = Some((i, d));
            }
        }
        if let Some((i, _)) = best {
            let sp = p.vel.len();
            let to = self.enemies[i].pos.sub(p.pos).norm().scale(sp);
            let k = 1.0 - (-10.0 * DT).exp();
            p.vel = p.vel.add_scaled(to.sub(p.vel), k);
        }
        false
    }

    // ---------------- Ala Bis / Ala Mortífera ----------------

    fn dual_wingbeat(&mut self, c: &Rc<Cast>) -> bool {
        let n = (c.st.count as usize).max(1);
        let life = if c.st.dur > 0.0 { c.st.dur } else { 8.0 };
        let aim = self.player.aim;
        for f in self.fields.iter_mut() {
            if f.gone || f.c.id != c.id {
                continue;
            }
            if let super::ataques::FieldKind::Mx(m) = &mut f.kind {
                if m.tag == "birds" {
                    f.t = 0.0;
                    f.life = life;
                    f.dmg = c.dmg;
                    f.c = c.clone();
                    m.pts.truncate(n);
                    while m.pts.len() < n {
                        let i = m.pts.len();
                        m.pts.push((V2::default(), aim + i as f32 * TAU / n as f32));
                    }
                    return true;
                }
            }
        }
        // Aves: pts (pos, ángulo); pairs (id del blanco, estado·1000 + ms): 0 en el aro, 1 espera, 2 picado, 3 vuelta.
        let pts = (0..n).map(|i| (self.player.pos, aim + i as f32 * TAU / n as f32)).collect();
        let pairs = (0..n).map(|_| (0, Some(0))).collect();
        self.mx_field(c, "birds", self.player.pos, life, 0.0, c.dmg, MxF { pts, pairs, tick: 0.4, ..Default::default() });
        true
    }

    pub(super) fn birds_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        let c = f.c.clone();
        let ring = if c.st.ring > 0.0 { c.st.ring } else { 150.0 };
        let sp = if c.st.speed > 0.0 { c.st.speed } else { 1.7 };
        let pp = self.player.pos;
        f.pos = pp;
        while mx.pairs.len() < mx.pts.len() {
            mx.pairs.push((0, Some(0)));
        }
        // Estado de cada ave en `ids` paralelo: (blanco, estado, reloj, desde).
        if mx.ids.len() < mx.pts.len() * 4 {
            mx.ids.resize(mx.pts.len() * 4, 0);
        }
        for b in 0..mx.pts.len() {
            let dir = if b % 2 == 1 { -1.0 } else { 1.0 };
            let a = mx.pts[b].1;
            let rpos = V2::new(pp.x + a.cos() * ring, pp.y + a.sin() * ring * 0.7);
            let st = mx.ids[b * 4 + 1];
            let mut k = f32::from_bits(mx.ids[b * 4 + 2]);
            match st {
                0 => {
                    mx.pts[b] = (rpos, a + sp * dir * DT);
                }
                1 => {
                    k += DT;
                    mx.pts[b] = (rpos, a + sp * dir * DT);
                    if k >= (b % 2) as f32 * 0.08 {
                        mx.ids[b * 4 + 1] = 2;
                        k = 0.0;
                        mx.ids[b * 4 + 3] = (rpos.x.to_bits() as u64 & 0xffff_ffff) as u32;
                        mx.pairs[b].1 = Some(rpos.y.to_bits());
                    }
                }
                2 => {
                    k += DT;
                    let from = V2::new(f32::from_bits(mx.ids[b * 4 + 3]), f32::from_bits(mx.pairs[b].1.unwrap_or(0)));
                    let tgt = self.idx_of(mx.ids[b * 4]).map(|i| self.enemies[i].pos);
                    let to = tgt.unwrap_or(from);
                    let q = (k / 0.22).min(1.0);
                    let p = V2::new(from.x + (to.x - from.x) * q, from.y + (to.y - BIRD_H * 0.3 - from.y) * q * q);
                    mx.pts[b].0 = p;
                    if q >= 1.0 {
                        mx.ids[b * 4 + 1] = 3;
                        k = 0.0;
                        mx.ids[b * 4 + 3] = p.x.to_bits();
                        mx.pairs[b].1 = Some(p.y.to_bits());
                        if let Some(ei) = self.idx_of(mx.ids[b * 4]) {
                            let hp0 = self.enemies[ei].hp;
                            self.hit(ei, f.dmg, &c, V2::new(0.0, 1.0), 30.0);
                            let me = self.enemies[ei].id;
                            for oi in self.foes_in(to, 26.0) {
                                if self.enemies[oi].id != me {
                                    self.hit(oi, f.dmg * 0.6, &c, V2::default(), 0.0);
                                }
                            }
                            if c.evolved {
                                let dealt = (hp0 - self.enemies[ei].hp.max(0.0)).max(1.0);
                                self.player.hp = (self.player.hp + dealt * 0.06).min(self.player.hp_max);
                            }
                        }
                    }
                }
                _ => {
                    k += DT;
                    let from = V2::new(f32::from_bits(mx.ids[b * 4 + 3]), f32::from_bits(mx.pairs[b].1.unwrap_or(0)));
                    let q = (k / 0.3).min(1.0);
                    mx.pts[b] = (from.add_scaled(rpos.sub(from), q), a + sp * dir * DT);
                    if q >= 1.0 {
                        mx.ids[b * 4 + 1] = 0;
                    }
                }
            }
            mx.ids[b * 4 + 2] = k.to_bits();
        }
        // Cada rate·1,1 s una pareja (las que estén en su círculo) baja sobre el enemigo más cercano a ellas.
        mx.tick -= DT;
        if mx.tick <= 0.0 {
            mx.tick = (if c.st.rate > 0.0 { c.st.rate } else { 0.6 }) * 1.1;
            let free: Vec<usize> = (0..mx.pts.len()).filter(|&b| mx.ids[b * 4 + 1] == 0).take(2).collect();
            if !free.is_empty() {
                let m = free.iter().fold(V2::default(), |s, &b| s.add_scaled(mx.pts[b].0, 1.0 / free.len() as f32));
                let e = self.nearest(m, 240.0).or_else(|| self.nearest(pp, ring + 120.0));
                if let Some(e) = e {
                    let id = self.enemies[e].id;
                    for (i, &b) in free.iter().enumerate() {
                        mx.ids[b * 4] = id;
                        mx.ids[b * 4 + 1] = 1;
                        mx.ids[b * 4 + 2] = (-(i as f32) * 0.0).to_bits();
                    }
                }
            }
        }
        false
    }

    // ---------------- Danza Pluma / Aerochorro ----------------

    fn feather_hit(&mut self, c: &Cast, ei: usize) {
        if self.enemies[ei].hp <= 0.0 {
            return;
        }
        self.st_add(ei, K::Atkdown, 3.0, c.num("weak", 0.4), StO::default());
    }

    /// Una pluma de Aerochorro acaba: cada 8, un rayo de aire.
    pub(super) fn feather_end(&mut self, c: &Rc<Cast>) {
        if !c.evolved {
            return;
        }
        self.mx_seq += 1;
        if self.mx_seq % 8 == 0 {
            self.aeroblast(c);
        }
    }

    /// Aerochorro: un rayo de aire desde ti hacia donde hay más enemigos.
    fn aeroblast(&mut self, c: &Rc<Cast>) {
        let pp = self.player.pos;
        let mut best = (self.player.aim, -1);
        for i in 0..12 {
            let a = i as f32 / 12.0 * TAU;
            let n = self.on_seg(pp, pp.add_scaled(V2::from_angle(a), 300.0), 44.0).len() as i32;
            if n > best.1 {
                best = (a, n);
            }
        }
        let l = self.ray_len(pp, best.0, 300.0);
        let e = pp.add_scaled(V2::from_angle(best.0), l);
        self.fx(FxKind::Line { b: e, w: 30.0 }, pp, 0.3, "flying");
        self.hit_seg(&c.sub3(), pp, e, 36.0, c.dmg * 4.0, 60.0);
    }

    // ---------------- ganchos del bloque ----------------

    pub(super) fn cast_volador(&mut self, c: &Rc<Cast>, target: Option<usize>) -> Option<bool> {
        Some(match c.id.as_str() {
            "wing-attack" => self.wing_attack(c),
            "aerial-ace" => self.aerial_ace(c, target),
            "whirlwind" => self.whirlwind(c),
            "air-slash" => self.air_slash(c),
            "dual-wingbeat" => self.dual_wingbeat(c),
            _ => return None,
        })
    }

    pub(super) fn volador_shot_hit(&mut self, p: &mut Shot, ei: usize) -> bool {
        let c = p.c.clone();
        match c.id.as_str() {
            "gust" if c.evolved && p.orb.is_some() => {
                if self.rng.next_f32() < 0.3 {
                    self.st_add(ei, K::Confuse, 1.5, 0.0, StO::default());
                }
            }
            "air-slash" => {
                self.interrupt(ei);
                p.homing = 0.0;
            }
            "feather-dance" => self.feather_hit(&c, ei),
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::super::ataques::FieldKind;
    use super::super::mech::prueba::*;
    use super::*;

    fn hay(w: &World, tag: &str) -> bool {
        w.fields.iter().any(|f| matches!(&f.kind, FieldKind::Mx(m) if m.tag == tag))
    }

    #[test]
    fn tornado_devuelve_disparos() {
        let mut w = mundo_con("gust", false);
        pon(&mut w, V2::new(200.0, 0.0));
        pasos(&mut w, 3);
        let orb = w.shots.iter().find(|s| s.orb.is_some()).unwrap().pos;
        w.foe_shots.push(FoeShot { pos: orb, vel: V2::new(-100.0, 0.0), life: 2.0, dmg: 10.0, r: 6.0, typ: String::new(), physical: false, flags: 0 });
        pasos(&mut w, 1);
        assert!(w.foe_shots.is_empty(), "el remolino se lo queda");
        assert!(w.shots.iter().any(|s| s.orb.is_none() && s.c.id == "gust"));
    }

    #[test]
    fn ataque_ala_te_aparta_y_pajaro_osado_vuelve() {
        let mut w = mundo_con("wing-attack", false);
        let a = pon(&mut w, V2::new(40.0, 0.0));
        pasos(&mut w, 15);
        assert!(dano(&w, a) > 0.0);
        assert!(w.player.pos.x < -10.0, "hacia atrás: {:?}", w.player.pos);
        let mut w = mundo_con("wing-attack", true);
        let a = pon(&mut w, V2::new(40.0, 0.0));
        w.player.moves[0].lvl = 5;
        pasos(&mut w, 30);
        assert!(w.player.pos.x > 40.0, "picado a través: {:?}", w.player.pos);
        assert!(dano(&w, a) > 0.0);
    }

    #[test]
    fn golpe_aereo_detras_y_acrobata() {
        let mut w = mundo_con("aerial-ace", true);
        let a = pon(&mut w, V2::new(100.0, 0.0));
        let b = pon(&mut w, V2::new(160.0, 40.0));
        pasos(&mut w, 2);
        assert!(w.player.pos.x > 100.0, "detrás del blanco");
        assert!(w.enemies[a].st_has(K::Daze));
        pasos(&mut w, 20);
        assert!(dano(&w, b) > 0.0, "salta al siguiente");
    }

    #[test]
    fn remolino_asusta_y_huracan_levanta() {
        let mut w = mundo_con("whirlwind", false);
        let a = pon(&mut w, V2::new(50.0, 0.0));
        pasos(&mut w, 2);
        assert!(w.enemies[a].st_has(K::Fear));
        pasos(&mut w, 30);
        assert!(w.enemies[a].pos.x > 120.0, "lo manda lejos");
        let mut w = mundo_con("whirlwind", true);
        let a = pon(&mut w, V2::new(20.0, 0.0));
        pasos(&mut w, 10);
        assert!(hay(&w, "tor"));
        assert!(w.enemies[a].st_has(K::Air));
    }

    #[test]
    fn ataque_aereo_sale_y_persigue() {
        let mut w = mundo_con("air-slash", true);
        let a = pon(&mut w, V2::new(120.0, 0.0));
        pasos(&mut w, 60);
        assert!(dano(&w, a) > 0.0);
    }

    #[test]
    fn ala_bis_bajan_en_picado() {
        let mut w = mundo_con("dual-wingbeat", false);
        let a = pon(&mut w, V2::new(150.0, 0.0));
        pasos(&mut w, 120);
        assert!(dano(&w, a) > 0.0);
    }

    #[test]
    fn danza_pluma_baja_el_ataque() {
        let mut w = mundo_con("feather-dance", false);
        let a = pon(&mut w, V2::new(60.0, 0.0));
        w.enemies[a].dmg = 10.0;
        let mut ok = false;
        for _ in 0..90 {
            w.step(Input::default());
            ok |= w.enemies[a].st_has(K::Atkdown);
        }
        assert!(ok);
    }
}
