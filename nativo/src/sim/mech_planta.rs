//! Ataques únicos de tipo Planta (combat.js, bloque «mech: planta»): Látigo Cepa, Hoja Afilada, Tormenta Floral,
//! Gigadrenado, Bomba Germen, Energibola, Rayo Solar, Semilladora y Barrera Espinosa.

use super::ataques::{Cast, Field, FieldKind, FxKind, Look, Shot};
use super::estados::{K, StO};
use super::mech::{MxF, MxShot};
use super::mech_zona::Zone;
use super::*;
use std::rc::Rc;

impl World {
    /// El mismo ataque como golpe de planta sin ganchos (GRASS_RAW).
    fn grass_raw(c: &Cast) -> Rc<Cast> {
        let mut x = Cast { typ: "grass".into(), sub: true, ..c.clone() };
        x.st.burn = 0.0;
        x.st.slow = 0.0;
        Rc::new(x)
    }

    /// Trae a un enemigo hasta (to) en t s (pullTo).
    fn pull_to(&mut self, c: &Rc<Cast>, ei: usize, to: V2, t: f32) {
        let e = &self.enemies[ei];
        if e.boss || e.hp <= 0.0 {
            return;
        }
        let (id, from) = (e.id, e.pos);
        self.mx_field(c, "pull", from, t + 0.05, 0.0, 0.0, MxF { a: t, ids: vec![id], pts: vec![(from, 0.0), (to, 0.0)], ..Default::default() });
    }

    pub(super) fn pull_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        let Some(i) = mx.ids.first().and_then(|&id| self.idx_of(id)).filter(|&i| self.enemies[i].hp > 0.0) else { return true };
        let k = (f.t / mx.a).min(1.0);
        let (a, b) = (mx.pts[0].0, mx.pts[1].0);
        self.enemies[i].pos = a.add_scaled(b.sub(a), k);
        k >= 1.0
    }

    // ---------------- Látigo Cepa / Latigazo ----------------

    fn vine_whip(&mut self, c: &Rc<Cast>) -> bool {
        if c.evolved {
            self.sentinels(c);
            return true;
        }
        let len = c.st.radius * 1.3;
        let pp = self.player.pos;
        // Al máximo (la mejora de 360°), tres lianas: delante y a los lados.
        let dirs: &[f32] = if c.st.arc >= 6.0 { &[0.0, -0.6, 0.6] } else { &[0.0] };
        for &off in dirs {
            let a = self.player.aim + off;
            let dir = V2::from_angle(a);
            let end = pp.add_scaled(dir, len);
            self.fx(FxKind::Line { b: end, w: 4.0 }, pp, 0.28, "grass");
            let list = self.on_seg(pp, end, 20.0);
            for (k, ei) in list.into_iter().enumerate() {
                self.hit(ei, c.dmg, c, dir, 0.0);
                // Tira del primero hasta tus pies (aturdido 0,25 s).
                if k == 0 && self.enemies[ei].hp > 0.0 {
                    let r = self.enemies[ei].r;
                    self.pull_to(c, ei, pp.add_scaled(dir, PLAYER_R + r + 2.0), 0.12);
                    let e = &mut self.enemies[ei];
                    e.apply_stun(0.25 * if e.boss { 0.35 } else { 1.0 });
                }
            }
        }
        true
    }

    /// Latigazo: 4 lianas brotan a 60 px de ti 4 s; azotan al que entra y lo atraen hacia ti.
    fn sentinels(&mut self, c: &Rc<Cast>) {
        if let Some(i) = self.mx_find3("vines", &c.id) {
            self.fields[i].t = 0.0;
            self.fields[i].c = c.clone();
            return;
        }
        let pp = self.player.pos;
        let pts = (0..4).map(|i| (V2::default(), i as f32 * 0.12)).collect();
        self.mx_field(c, "vines", pp, 4.0, 0.0, c.dmg, MxF { pts, ..Default::default() });
    }

    fn vine_base(&self, i: usize) -> V2 {
        let a = 0.785 + i as f32 * 1.5708;
        let pp = self.player.pos;
        V2::new(pp.x + a.cos() * 60.0, pp.y + a.sin() * 42.0)
    }

    pub(super) fn vines_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        if self.player.hp <= 0.0 {
            return true;
        }
        let pp = self.player.pos;
        f.pos = pp;
        let c = f.c.clone();
        let r = 90.0 * self.player.area();
        for i in 0..4 {
            mx.pts[i].1 -= DT;
            if mx.pts[i].1 > 0.0 {
                continue;
            }
            let b = self.vine_base(i);
            let Some(ei) = self.nearest(b, r) else { continue };
            mx.pts[i].1 = 0.45;
            let ep = self.enemies[ei].pos;
            mx.pts[i].0 = ep;
            self.hit(ei, f.dmg * 1.4, &c, ep.sub(b), 0.0);
            if self.enemies[ei].hp > 0.0 {
                let er = self.enemies[ei].r;
                let n = ep.sub(pp).norm();
                let d = (PLAYER_R + er + 4.0).max(ep.sub(pp).len() * 0.45);
                self.pull_to(&c, ei, pp.add_scaled(n, d), 0.12);
            }
        }
        false
    }

    // ---------------- Hoja Afilada / Lluevehojas ----------------

    fn razor_leaf(&mut self, c: &Rc<Cast>) -> bool {
        if c.evolved {
            self.leaf_spiral(c);
        }
        let n = (c.st.count as i32).max(1);
        let pp = self.player.pos;
        let tg = self.nearest(pp, 360.0).map(|t| self.enemies[t].id);
        let life = 1.4 * (if c.st.radius > 0.0 { c.st.radius } else { 210.0 }) / 210.0;
        // Salen hacia los lados y curvan hacia el blanco, sin volver.
        for i in 0..n {
            let side = if i % 2 == 1 { 1.0 } else { -1.0 };
            let k = 1.0 + (i / 2) as f32 * 0.35;
            let a = self.player.aim + side * 0.95 * k;
            let mut sh = Shot::new(c, pp, V2::from_angle(a).scale(c.st.speed), life);
            sh.pierce = 1;
            sh.homing = 0.0;
            sh.mx = Some(MxShot { tag: "leaf", a: 4.5, ids: tg.into_iter().collect(), ..Default::default() });
            sh.mx_init = true;
            self.shots.push(sh);
        }
        true
    }

    fn leaf_upd(&mut self, p: &mut Shot) -> bool {
        let Some(mx) = p.mx.as_mut() else { return false };
        let mut t = mx.ids.first().and_then(|&id| self.idx_of(id)).filter(|&i| self.enemies[i].hp > 0.0);
        if t.is_none() {
            t = self.nearest_skip(p.pos, 300.0, &p.hit);
            mx.ids = t.map(|i| vec![self.enemies[i].id]).unwrap_or_default();
        }
        if let Some(t) = t {
            // Gira hacia el blanco a ritmo fijo: vuela en arco.
            let want = self.enemies[t].pos.sub(p.pos).angle();
            let cur = p.vel.angle();
            let d = (want - cur + PI * 3.0).rem_euclid(TAU) - PI;
            let na = cur + d.clamp(-mx.a * DT, mx.a * DT);
            p.vel = V2::from_angle(na).scale(p.vel.len());
        }
        false
    }

    /// Lluevehojas: 12 hojas en espiral alrededor del blanco que se cierran en 0,8 s.
    fn leaf_spiral(&mut self, c: &Rc<Cast>) {
        let pp = self.player.pos;
        let tg = self.nearest(pp, 360.0);
        let at = tg.map_or(pp.add_scaled(V2::from_angle(self.player.aim), 140.0), |t| self.enemies[t].pos);
        let r = 120.0 * (if c.st.size > 0.0 { c.st.size } else { 6.0 }) / 6.0;
        let n = 12 + ((c.st.count as i32) - 2).max(0) * 2;
        let rot = self.rand(0.0, 6.0);
        let ids = tg.map(|t| vec![self.enemies[t].id]).unwrap_or_default();
        self.mx_field(c, "lspiral", at, 0.9, r, c.dmg * 0.7, MxF { a: r, b: rot, k: n, pairs: ids.iter().map(|&i| (i, None)).collect(), ..Default::default() });
    }

    pub(super) fn lspiral_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        if let Some(t) = mx.pairs.first().and_then(|p| self.idx_of(p.0)).filter(|&i| self.enemies[i].hp > 0.0) {
            let q = self.enemies[t].pos;
            f.pos = f.pos.add_scaled(q.sub(f.pos), (DT * 6.0).min(1.0));
        }
        mx.b += DT * 5.0;
        f.r = mx.a * (1.0 - f.t / 0.8).max(0.0);
        mx.tick -= DT;
        if mx.tick <= 0.0 {
            mx.tick = 0.08;
            let c = f.c.clone();
            for ei in self.foes_in(f.pos, f.r + 12.0) {
                let e = &self.enemies[ei];
                if e.pos.sub(f.pos).len() < f.r - 18.0 - e.r {
                    continue;
                }
                let id = e.id;
                if mx.log.iter().any(|&(i, t)| i == id && f.t - t < 0.3) {
                    continue;
                }
                mx.log.retain(|x| x.0 != id);
                mx.log.push((id, f.t));
                let d = f.pos.sub(self.enemies[ei].pos);
                self.hit(ei, f.dmg, &c, d, 0.0);
            }
        }
        false
    }

    // ---------------- Tormenta Floral / Danza Pétalo ----------------

    /// La órbita respira: se abre y se cierra (40 ↔ 110 px cada 2 s).
    pub(super) fn leaf_breath(&self, c: &mut Cast) {
        if c.id == "leaf-storm" {
            let k = 0.5 + 0.5 * (self.time * PI).sin();
            c.st.radius = (if c.st.radius > 0.0 { c.st.radius } else { 74.0 }) * (0.54 + 0.95 * k);
        }
    }

    /// Danza Pétalo: tres remolinos de pétalos alrededor de ti mientras lo lleves.
    pub(super) fn petal_dance(&mut self, c: &Cast) {
        if c.id != "leaf-storm" || !c.evolved {
            return;
        }
        let pp = self.player.pos;
        match self.mx_find3("petals", &c.id) {
            Some(i) => {
                self.fields[i].t = 0.0;
            }
            None => {
                let rc = Rc::new(c.clone());
                self.mx_field(&rc, "petals", pp, 0.2, 30.0, c.dmg * 0.6, MxF::default());
            }
        }
    }

    fn petal_pts(&self) -> [V2; 3] {
        let (t, pp) = (self.time, self.player.pos);
        std::array::from_fn(|i| {
            let i = i as f32;
            V2::new(
                pp.x + (t * 0.9 + i * 2.1).cos() * 95.0 + (t * 2.3 + i).cos() * 25.0,
                pp.y + (t * 1.3 + i * 2.1).sin() * 64.0 + (t * 2.9 + i).sin() * 16.0,
            )
        })
    }

    pub(super) fn petals_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        if self.player.hp <= 0.0 {
            return true;
        }
        f.pos = self.player.pos;
        let r = 30.0 * self.player.area();
        let raw = Self::grass_raw(&f.c);
        let now = self.time;
        for (i, q) in self.petal_pts().into_iter().enumerate() {
            for ei in self.foes_in(q, r) {
                let key = self.enemies[ei].id * 4 + i as u32;
                if mx.log.iter().any(|&(k, t)| k == key && now - t < 0.4) {
                    continue;
                }
                mx.log.retain(|x| x.0 != key);
                mx.log.push((key, now));
                let d = self.enemies[ei].pos.sub(q);
                self.hit(ei, f.dmg, &raw, d, 30.0);
            }
        }
        if mx.log.len() > 300 {
            mx.log.clear();
        }
        false
    }

    // ---------------- Gigadrenado / Planta Feroz ----------------

    /// Más daño cuanto más grande: pequeños ×0,7, grandes ×1,5, jefes ×2.
    fn size_k3(e: &Enemy) -> f32 {
        if e.boss {
            2.0
        } else if e.r >= 20.0 {
            1.5
        } else if e.r <= 11.0 {
            0.7
        } else {
            1.0
        }
    }

    fn giga_drain(&mut self, c: &Rc<Cast>) -> bool {
        let r = c.st.radius;
        let pp = self.player.pos;
        let n = 4 + if self.lvl_of3(&c.id) >= 5 { 1 } else { 0 };
        self.fx(FxKind::Ring { r0: r * 0.5, r }, pp, 0.28, "grass");
        let t = self.time;
        // Un lazo brota bajo los pies de hasta 4 enemigos cercanos y los hace tropezar.
        for ei in self.nearest_n(pp, r, n, None) {
            let k = Self::size_k3(&self.enemies[ei]);
            self.hit(ei, c.dmg * k, c, V2::default(), 0.0);
            let e = &self.enemies[ei];
            let id = e.id;
            if e.hp > 0.0 && self.trip.get(&id).is_none_or(|&u| u <= t) {
                self.trip.insert(id, t + 1.2);
                let e = &mut self.enemies[ei];
                e.apply_stun(0.3 * if e.boss { 0.35 } else { 1.0 });
            }
        }
        if self.trip.len() > 300 {
            self.trip.retain(|_, u| *u > t);
        }
        // Planta Feroz: cada 2 s, un anillo de raíces gigantes que deja anclados 1 s.
        if c.evolved && self.uq_val("ring_at") <= t {
            self.uq.insert("ring_at", t + 2.0);
            self.mx_field(c, "roots", pp, 0.7, 40.0, c.dmg * 0.6, MxF { a: r * 2.0, ..Default::default() });
        }
        true
    }

    fn lvl_of3(&self, id: &str) -> u32 {
        self.player.moves.iter().find(|m| m.id == id).map_or(1, |m| if m.evolved { 5 } else { m.lvl })
    }

    pub(super) fn roots_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        f.r = 40.0 + (mx.a - 40.0) * (f.t / 0.5).min(1.0);
        let raw = Self::grass_raw(&f.c);
        for ei in self.foes_in(f.pos, f.r) {
            let id = self.enemies[ei].id;
            if mx.ids.contains(&id) {
                continue;
            }
            mx.ids.push(id);
            let d = self.enemies[ei].pos.sub(f.pos);
            self.hit(ei, f.dmg, &raw, d, 0.0);
            if self.enemies[ei].hp > 0.0 {
                self.st_add(ei, K::Root, 1.0, 0.0, StO::default());
            }
        }
        false
    }

    // ---------------- Bomba Germen / Mazazo ----------------

    fn seed_bomb(&mut self, c: &Rc<Cast>) -> bool {
        let n = (c.st.count as usize).max(1);
        let pp = self.player.pos;
        let tgs = self.nearest_n(pp, 360.0, n, None);
        for i in 0..n {
            let a = match tgs.get(i) {
                Some(&t) => self.enemies[t].pos.sub(pp).angle(),
                None => self.player.aim + (i as f32 - (n as f32 - 1.0) / 2.0) * 0.3,
            };
            let mut sh = Shot::new(c, pp, V2::from_angle(a).scale(c.st.speed), 1.1);
            sh.homing = 3.0;
            sh.bounce = 0;
            sh.pierce = 0;
            sh.dmg = c.dmg * 0.4;
            sh.mx = Some(MxShot { tag: "seedb", ..Default::default() });
            sh.mx_init = true;
            self.shots.push(sh);
        }
        true
    }

    /// Semilla que se clava en el enemigo (o en el suelo) y a los 0,8 s brota en una planta que estalla.
    pub(super) fn sprout(&mut self, c: &Rc<Cast>, at: V2, follow: u32) {
        let r = (if c.st.radius > 0.0 { c.st.radius } else { 50.0 }) * (if c.st.size > 0.0 { c.st.size } else { 7.0 }) / 7.0;
        self.mx_field(c, "sprout", at, 0.85, r, c.dmg * 0.9, MxF { ids: if follow != 0 { vec![follow] } else { vec![] }, ..Default::default() });
    }

    pub(super) fn sprout_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        if let Some(i) = mx.ids.first().and_then(|&id| self.idx_of(id)).filter(|&i| self.enemies[i].hp > 0.0) {
            f.pos = self.enemies[i].pos;
        }
        if f.t < 0.8 {
            return false;
        }
        let c = f.c.clone();
        self.fx(FxKind::Ring { r0: 4.0, r: f.r }, f.pos, 0.3, "grass");
        self.area_hit(&c.sub3(), f.pos, f.r, f.dmg, 60.0);
        if c.evolved {
            // Mazazo: del brote crece un tronco que cae hacia el grupo más cercano.
            let a = match self.crowd_near(f.pos, 140.0) {
                Some(q) if q.sub(f.pos).len() > 1.0 => q.sub(f.pos).angle(),
                _ => self.rand(0.0, TAU),
            };
            let l = 120.0 * (if c.st.size > 0.0 { c.st.size } else { 7.0 }) / 7.0;
            let end = V2::new(f.pos.x + a.cos() * l, f.pos.y + a.sin() * l * 0.8);
            self.mx_field(&c, "trunk", f.pos, 0.3, 0.0, c.dmg * 0.8, MxF { a: 0.25, pts: vec![(end, 0.0)], ..Default::default() });
        }
        true
    }

    fn crowd_near(&self, p: V2, r: f32) -> Option<V2> {
        let near = self.foes_in(p, r);
        if near.is_empty() {
            return None;
        }
        let s = near.iter().fold(V2::default(), |a, &i| a.add_scaled(self.enemies[i].pos, 1.0));
        Some(s.scale(1.0 / near.len() as f32))
    }

    pub(super) fn trunk_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        if f.t < mx.a {
            return false;
        }
        let end = mx.pts[0].0;
        let raw = Self::grass_raw(&f.c);
        self.fx(FxKind::Line { b: end, w: 12.0 }, f.pos, 0.3, "ground");
        self.hit_seg(&raw, f.pos, end, 30.0, f.dmg, 320.0);
        true
    }

    // ---------------- Energibola / Gigadrenado ----------------

    fn energy_ball(&mut self, c: &Rc<Cast>) -> bool {
        let n = (c.st.count as i32).max(1);
        let pp = self.player.pos;
        let split = 120.0 * (if c.st.speed > 0.0 { c.st.speed } else { 280.0 }) / 280.0;
        for i in 0..n {
            let off = if n == 1 { 0.0 } else { (i as f32 / (n - 1) as f32 - 0.5) * (if c.st.spread > 0.0 { c.st.spread } else { 0.12 }) * n as f32 };
            let a = self.player.aim + off;
            let mut sh = Shot::new(c, pp, V2::from_angle(a).scale(c.st.speed), c.st.life);
            sh.homing = if c.st.homing > 0.0 { c.st.homing } else { 5.0 };
            sh.mx = Some(MxShot { tag: "eball", b: split, ..Default::default() });
            sh.mx_init = true;
            self.shots.push(sh);
        }
        true
    }

    fn eball_upd(&mut self, p: &mut Shot) -> bool {
        let Some(mx) = p.mx.as_mut() else { return false };
        if mx.d > 0.0 {
            if let Some(t) = mx.ids.first().and_then(|&id| self.idx_of(id)).filter(|&i| self.enemies[i].hp > 0.0) {
                let sp = p.vel.len().max(1.0);
                let n = self.enemies[t].pos.sub(p.pos).norm();
                let k = (-10.0 * DT).exp();
                let v = V2::new(n.x * sp + (p.vel.x - n.x * sp) * k, n.y * sp + (p.vel.y - n.y * sp) * k);
                p.vel = v.scale(sp / v.len().max(1e-3));
            }
            return false;
        }
        mx.a += p.vel.len() * DT;
        if mx.a < mx.b {
            return false;
        }
        // Se divide en 3 que persiguen a 3 enemigos distintos.
        let skip = p.hit.clone();
        let tgs: Vec<usize> = self.nearest_n(p.pos, 320.0, 10, None).into_iter().filter(|&i| !skip.contains(&self.enemies[i].id)).take(3).collect();
        let sp = p.vel.len().max(1.0);
        for i in 0..3 {
            let tg = tgs.get(i).or(tgs.first()).copied();
            let a = tg.map_or(p.vel.angle() + (i as f32 - 1.0) * 0.6, |t| self.enemies[t].pos.sub(p.pos).angle());
            let mut sh = Shot::new(&p.c, p.pos, V2::from_angle(a).scale(sp), 1.4);
            sh.dmg = p.dmg * 0.42;
            sh.r = p.r * 0.7;
            sh.pierce = 0;
            sh.homing = if tg.is_some() { 0.0 } else { 4.0 };
            sh.mx = Some(MxShot { tag: "eball", d: 1.0, ids: tg.map(|t| vec![self.enemies[t].id]).unwrap_or_default(), ..Default::default() });
            sh.mx_init = true;
            self.shots.push(sh);
        }
        true
    }

    /// Gigadrenado: hilos verdes a hasta 5 enemigos a 120 px; les quitan vida y te curan el 20 %.
    fn drain_hit(&mut self, c: &Rc<Cast>, ei: usize) {
        if self.uq_val("drain_at") > self.time - 0.3 && self.uq.contains_key("drain_at") {
            return;
        }
        self.uq.insert("drain_at", self.time);
        self.mx_trim("drain", &c.id, 1);
        let at = self.enemies[ei].pos;
        let ids = self.nearest_n(at, 120.0, 5, None).into_iter().map(|i| self.enemies[i].id).collect();
        self.mx_field(c, "drain", at, 1.5, 0.0, c.dmg * 0.12, MxF { ids, tick: 0.25, ..Default::default() });
    }

    pub(super) fn drain_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        mx.tick -= DT;
        if mx.tick <= 0.0 && self.player.hp > 0.0 {
            mx.tick = 0.25;
            let raw = Self::grass_raw(&f.c);
            for id in mx.ids.clone() {
                if let Some(i) = self.idx_of(id).filter(|&i| self.enemies[i].hp > 0.0) {
                    self.hit(i, f.dmg, &raw, V2::default(), 0.0);
                    mx.a += f.dmg * 0.2;
                }
            }
            if mx.a >= 1.0 {
                let p = &mut self.player;
                p.hp = (p.hp + mx.a.min(p.hp_max * 0.01)).min(p.hp_max);
                mx.a = 0.0;
            }
        }
        false
    }

    // ---------------- Rayo Solar / Cuchilla Solar ----------------

    /// Carga sólo: quieto carga el doble de rápido; suelta según lo cargado al tener a alguien a tiro.
    fn solar_tick(&mut self, c: &Cast) {
        let t = self.uq_val("sb_t");
        if t > 0.0 {
            self.uq.insert("sb_t", t - DT);
            self.uq.insert("sb_c", 0.0);
            return;
        }
        let reach = (if c.st.radius > 0.0 { c.st.radius } else { 290.0 }) + 20.0;
        let pp = self.player.pos;
        if self.nearest(pp, reach).is_none() && self.uq_val("sb_c") == 0.0 {
            return;
        }
        let mv = self.pl_v > 30.0;
        // Con lluvia, niebla o en la cueva, a la mitad; con sol, carga al instante.
        let w = self.wx();
        let cave = self.datos.biome_names.get(self.map.biome).is_some_and(|n| n.to_lowercase().contains("cueva"));
        let rate = 0.85 / if c.st.charge > 0.0 { c.st.charge } else { 0.85 } * if matches!(w, Some("rain" | "fog")) || cave { 0.5 } else { 1.0 };
        let ch = if w == Some("sun") { 2.0 } else { self.uq_val("sb_c") + DT * rate * if mv { 0.5 } else { 1.0 } };
        self.uq.insert("sb_c", ch);
        if !mv && ch >= 0.3 {
            self.uq.insert("sb_still", 1.0);
        }
        let still = self.uq_val("sb_still") > 0.0;
        if ch >= 2.0 || (mv && still && ch >= 0.3) || (mv && ch >= 0.8) {
            let Some(tg) = self.nearest(pp, reach) else { return };
            self.player.aim = self.enemies[tg].pos.sub(pp).angle();
            let k = 0.8 + 1.4 * ((ch.min(2.0) - 0.3) / 1.7).clamp(0.0, 1.0);
            let rc = Rc::new(c.clone());
            self.solar_release(&rc, k);
            self.uq.insert("sb_c", 0.0);
            self.uq.insert("sb_still", 0.0);
            let cd = c.st.cd * self.player.cd_mul();
            self.uq.insert("sb_t", cd.max(if c.st.cd_min > 0.0 { c.st.cd_min } else { 0.05 }));
        }
    }

    fn solar_release(&mut self, c: &Rc<Cast>, k: f32) {
        if c.evolved {
            // Cuchilla Solar: una espada de luz gigante barre 180° por delante en una sola pasada.
            let r = (if c.st.radius > 0.0 { c.st.radius } else { 290.0 }) * 0.55;
            let a0 = self.player.aim - PI / 2.0;
            let pp = self.player.pos;
            self.mx_field(c, "sblade", pp, 0.42, r, c.dmg * k, MxF { a: a0, b: a0, ..Default::default() });
        }
        let aim = self.player.aim;
        let pp = self.player.pos;
        let len = self.ray_len(pp, aim, c.st.radius);
        let w = c.st.width * (0.75 + 0.35 * (k - 0.8) / 1.4);
        let end = pp.add_scaled(V2::from_angle(aim), len);
        self.fx(FxKind::Line { b: end, w }, pp, 0.3, "electric");
        self.hit_seg(c, pp, end, w, c.dmg * k, 0.0);
    }

    pub(super) fn sblade_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        f.pos = self.player.pos;
        let cur = mx.a + PI * (f.t / 0.3).min(1.0);
        let c = f.c.clone();
        for ei in self.foes_in(f.pos, f.r) {
            let e = &self.enemies[ei];
            if mx.ids.contains(&e.id) {
                continue;
            }
            let d = e.pos.sub(f.pos);
            let tol = e.r / d.len().max(1.0);
            let th = (d.angle() - mx.a + PI * 3.0).rem_euclid(TAU) - PI;
            if th < mx.b - mx.a - tol || th > cur - mx.a + tol {
                continue;
            }
            mx.ids.push(e.id);
            self.hit(ei, f.dmg, &c, d, 120.0);
        }
        mx.b = cur;
        false
    }

    // ---------------- Semilladora / Fulgor Semilla ----------------

    fn bullet_seed(&mut self, c: &Rc<Cast>) -> bool {
        // Se calienta: disparando seguido la cadencia sube ×1 → ×2 en 2 s.
        let t = self.time;
        let last = self.uq.get("bs_last").copied().unwrap_or(-9.0);
        let held = if t - last < 0.9 { self.uq_val("bs_held") + (t - last) } else { 0.0 };
        self.uq.insert("bs_held", held);
        self.uq.insert("bs_last", t);
        let heat = 1.0 + (held / 2.0).min(1.0);
        let mut cd = 0.15;
        if let Some(m) = self.player.moves.iter_mut().find(|m| m.id == c.id) {
            m.cd = (m.cd / heat).max(0.15);
            cd = m.cd;
        }
        let n = (c.st.count as i32).max(1);
        let every = 0.05f32.min(cd.max(0.15) * 0.8 / n as f32);
        let aim = self.player.aim;
        let pp = self.player.pos;
        self.mx_field(c, "wburst", pp, 0.0, 0.0, c.dmg, MxF { a: aim, b: every, k: n, pairs: vec![(0, None)], ..Default::default() });
        if c.evolved && self.mx_find3("fulgor", &c.id).is_none() {
            self.mx_field(c, "fulgor", pp, 0.0, 0.0, c.dmg, MxF { tick: 4.0, ..Default::default() });
        }
        true
    }

    /// La semilla que falla se queda 4 s en el suelo y brota hierba (que arde con el fuego).
    pub(super) fn seed_drop(&mut self, s: &Shot) {
        if s.mx.as_ref().is_some_and(|m| m.d > 0.0) {
            return;
        }
        self.zone(&s.c, s.pos, 14.0, 4.0, 0.0, Zone { every: 1.0, hook: "seed", ..Zone::of("grass") });
    }

    pub(super) fn fulgor_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        if self.player.hp <= 0.0 || !self.player.moves.iter().any(|m| m.id == f.c.id) {
            return true;
        }
        f.pos = self.player.pos;
        mx.tick -= DT;
        if mx.tick > 0.0 {
            return false;
        }
        mx.tick = 4.0;
        // Fulgor Semilla: todas tus semillas del suelo estallan a la vez y bajan la defensa especial.
        let pts: Vec<V2> = self
            .fields
            .iter_mut()
            .filter(|z| !z.gone && matches!(&z.kind, FieldKind::Mx(m) if m.z.as_ref().is_some_and(|q| q.hook == "seed")))
            .map(|z| {
                z.gone = true;
                z.pos
            })
            .collect();
        let raw = Self::grass_raw(&f.c);
        for p in pts {
            self.fx(FxKind::Ring { r0: 2.0, r: 30.0 }, p, 0.25, "grass");
            for ei in self.foes_in(p, 30.0) {
                self.st_stack(ei, K::Vuln, 1, 5, 5.0);
            }
            self.area_hit(&raw, p, 30.0, f.dmg * 1.5, 0.0);
        }
        false
    }

    // ---------------- Barrera Espinosa / Cura Selvática ----------------

    /// Mientras tengas escudos, quien te toque recibe daño de espinas (sin gastar escudo).
    pub(super) fn spiky_touched(&mut self, ei: usize) {
        let Some(i) = self.player.moves.iter().position(|m| m.id == "spiky-shield" && m.charges > 0) else { return };
        let Some(c) = self.baked(i) else { return };
        if self.enemies[ei].hp <= 0.0 {
            return;
        }
        let d = self.enemies[ei].pos.sub(self.player.pos);
        self.hit(ei, c.dmg * 0.18, &Self::grass_raw(&c), d, 60.0);
    }

    /// Al parar un golpe: corona de 12 púas (Cura Selvática: y te quita los frenazos).
    pub(super) fn spiky_block(&mut self, c: &Rc<Cast>) {
        let pp = self.player.pos;
        let raw = Self::grass_raw(c);
        for i in 0..12 {
            let a = i as f32 * 0.5236;
            let mut sh = Shot::new(&raw, pp, V2::from_angle(a).scale(320.0), 0.4);
            sh.dmg = c.dmg * 0.25;
            sh.r = 4.0;
            sh.pierce = 1;
            sh.knock = 30.0;
            sh.homing = 0.0;
            self.shots.push(sh);
        }
        if c.evolved {
            self.ps.slow = 0.0;
            self.fx(FxKind::Ring { r0: PLAYER_R, r: 140.0 }, pp, 0.45, "grass");
        }
    }

    // ---------------- ganchos del bloque ----------------

    pub(super) fn cast_planta(&mut self, c: &Rc<Cast>, _target: Option<usize>) -> Option<bool> {
        Some(match c.id.as_str() {
            "vine-whip" => self.vine_whip(c),
            "razor-leaf" => self.razor_leaf(c),
            "giga-drain" => self.giga_drain(c),
            "seed-bomb" => self.seed_bomb(c),
            "energy-ball" => self.energy_ball(c),
            "solar-beam" => true,
            "bullet-seed" => self.bullet_seed(c),
            _ => return None,
        })
    }

    pub(super) fn planta_tick(&mut self, c: &Cast) {
        if c.id == "solar-beam" {
            self.solar_tick(c);
        }
    }

    pub(super) fn planta_shot_upd(&mut self, p: &mut Shot) -> bool {
        match p.mx.as_ref().map(|m| m.tag) {
            Some("leaf") => self.leaf_upd(p),
            Some("eball") => self.eball_upd(p),
            _ => false,
        }
    }

    pub(super) fn planta_shot_hit(&mut self, p: &mut Shot, ei: usize) -> bool {
        match p.c.id.as_str() {
            "seed-bomb" if p.mx.is_some() => {
                if let Some(m) = p.mx.as_mut() {
                    m.d = 1.0;
                }
                let (c, at, id) = (p.c.clone(), self.enemies[ei].pos, self.enemies[ei].id);
                self.sprout(&c, at, id);
                true
            }
            "energy-ball" => {
                if p.c.evolved {
                    let c = p.c.clone();
                    self.drain_hit(&c, ei);
                }
                true
            }
            "bullet-seed" => {
                if let Some(m) = p.mx.as_mut() {
                    m.d = 1.0;
                }
                true
            }
            _ => false,
        }
    }

    pub(super) fn planta_looks(&self, f: &Field, mx: &MxF, a: f32, out: &mut Vec<(Look, String, f32)>) {
        match mx.tag {
            "vines" => {
                for i in 0..4 {
                    let b = self.vine_base(i);
                    let tip = if mx.pts[i].1 > 0.23 { mx.pts[i].0 } else { V2::new(b.x, b.y - 22.0) };
                    out.push((Look::Line { a: b, b: tip, w: 3.0 }, "grass".into(), a));
                }
            }
            "lspiral" => {
                for i in 0..mx.k {
                    let g = mx.b + i as f32 * TAU / mx.k.max(1) as f32;
                    out.push((Look::Disc { pos: V2::new(f.pos.x + g.cos() * f.r, f.pos.y + g.sin() * f.r * 0.7 - 8.0), r: 3.0 }, "grass".into(), a));
                }
            }
            "petals" => {
                for q in self.petal_pts() {
                    out.push((Look::Ring { pos: q, r: 30.0 * self.player.area(), w: 2.0 }, "fairy".into(), 0.7));
                }
            }
            "roots" => out.push((Look::Ring { pos: f.pos, r: f.r, w: 4.0 }, "grass".into(), a)),
            "sprout" => {
                let k = (f.t / 0.8).min(1.0);
                out.push((Look::Ring { pos: f.pos, r: f.r * k, w: 1.5 }, "grass".into(), 0.3 + 0.5 * k));
            }
            "trunk" => out.push((Look::Line { a: f.pos, b: f.pos.add_scaled(mx.pts[0].0.sub(f.pos), (f.t / mx.a).min(1.0)), w: 12.0 }, "ground".into(), a)),
            "drain" => {
                for id in &mx.ids {
                    if let Some(e) = self.idx_of(*id).map(|i| &self.enemies[i]).filter(|e| e.hp > 0.0) {
                        out.push((Look::Line { a: e.pos, b: self.player.pos, w: 1.5 }, "grass".into(), 0.6 * a));
                    }
                }
            }
            "sblade" => {
                let cur = mx.a + PI * (f.t / 0.3).min(1.0);
                out.push((Look::Line { a: f.pos, b: f.pos.add_scaled(V2::from_angle(cur), f.r), w: 12.0 }, "electric".into(), a));
            }
            _ => {}
        }
    }

    /// La carga de Rayo Solar a tus pies.
    pub(super) fn solar_looks(&self, out: &mut Vec<(Look, String, f32)>) {
        let ch = self.uq_val("sb_c");
        if ch > 0.0 {
            let k = (ch / 2.0).min(1.0);
            out.push((Look::Ring { pos: self.player.pos, r: 14.0 + 26.0 * k, w: 2.0 }, "electric".into(), 0.25 + 0.5 * k));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::mech::prueba::*;
    use super::*;

    fn duro(w: &mut World, p: V2) -> usize {
        let a = pon(w, p);
        w.enemies[a].hp = 1e6;
        w.enemies[a].hp_max = 1e6;
        a
    }

    #[test]
    fn latigo_cepa_trae() {
        let mut w = mundo_con("vine-whip", false);
        let a = duro(&mut w, V2::new(90.0, 0.0));
        pasos(&mut w, 15);
        assert!(dano(&w, a) > 0.0);
        assert!(w.enemies[a].pos.x < 60.0);
    }

    #[test]
    fn latigazo_lianas() {
        let mut w = mundo_con("vine-whip", true);
        let a = duro(&mut w, V2::new(90.0, 60.0));
        pasos(&mut w, 30);
        assert!(dano(&w, a) > 0.0);
    }

    #[test]
    fn hoja_afilada_espiral() {
        let mut w = mundo_con("razor-leaf", true);
        let a = duro(&mut w, V2::new(150.0, 0.0));
        pasos(&mut w, 60);
        assert!(dano(&w, a) > 0.0);
    }

    #[test]
    fn danza_petalo() {
        let mut w = mundo_con("leaf-storm", true);
        duro(&mut w, V2::new(300.0, 0.0));
        pasos(&mut w, 5);
        assert!(w.fields.iter().any(|f| matches!(&f.kind, FieldKind::Mx(m) if m.tag == "petals")));
    }

    #[test]
    fn gigadrenado_raices() {
        let mut w = mundo_con("giga-drain", true);
        let a = duro(&mut w, V2::new(50.0, 0.0));
        let mut root = false;
        for _ in 0..40 {
            w.step(Input::default());
            root |= w.enemies[a].st_has(K::Root);
        }
        assert!(dano(&w, a) > 0.0);
        assert!(root);
    }

    #[test]
    fn bomba_germen_brota() {
        let mut w = mundo_con("seed-bomb", true);
        let a = duro(&mut w, V2::new(100.0, 0.0));
        let mut ok = false;
        for _ in 0..90 {
            w.step(Input::default());
            ok |= w.fields.iter().any(|f| matches!(&f.kind, FieldKind::Mx(m) if m.tag == "trunk"));
        }
        assert!(ok);
        assert!(dano(&w, a) > 0.0);
    }

    #[test]
    fn energibola_se_parte_y_drena() {
        let mut w = mundo_con("energy-ball", true);
        let a = duro(&mut w, V2::new(250.0, 0.0));
        duro(&mut w, V2::new(250.0, 40.0));
        let mut kids = false;
        let mut drain = false;
        for _ in 0..90 {
            w.step(Input::default());
            kids |= w.shots.iter().any(|s| s.mx.as_ref().is_some_and(|m| m.tag == "eball" && m.d > 0.0));
            drain |= w.fields.iter().any(|f| matches!(&f.kind, FieldKind::Mx(m) if m.tag == "drain"));
        }
        assert!(kids && drain);
        assert!(dano(&w, a) > 0.0);
    }

    #[test]
    fn rayo_solar_carga_y_suelta() {
        let mut w = mundo_con("solar-beam", true);
        let a = duro(&mut w, V2::new(150.0, 0.0));
        pasos(&mut w, 150);
        assert!(dano(&w, a) > 0.0);
        assert!(w.uq_val("sb_t") > 0.0);
    }

    #[test]
    fn semilladora_siembra_y_fulgor() {
        let mut w = mundo_con("bullet-seed", true);
        // Lejos (fallan): siembran hierba.
        duro(&mut w, V2::new(0.0, 300.0));
        let mut seeds = false;
        for _ in 0..200 {
            w.step(Input::default());
            seeds |= w.fields.iter().any(|f| matches!(&f.kind, FieldKind::Mx(m) if m.z.as_ref().is_some_and(|z| z.hook == "seed")));
        }
        assert!(seeds);
    }

    #[test]
    fn barrera_espinosa_pincha() {
        let mut w = mundo_con("spiky-shield", false);
        let a = duro(&mut w, V2::new(5.0, 0.0));
        w.player.moves[0].charges = 1;
        w.spiky_touched(a);
        assert!(dano(&w, a) > 0.0);
        let c = Rc::new(w.baked(0).unwrap());
        w.spiky_block(&c);
        assert!(w.shots.len() >= 12);
    }
}
