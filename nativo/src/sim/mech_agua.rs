//! Ataques únicos de tipo Agua (combat.js, bloque «mech: agua»): Pistola Agua, Burbuja, Hidrobomba, Acua Aro,
//! Rayo Burbuja, Torbellino, Shuriken de Agua y Cascada.

use super::ataques::{in_arc, Cast, Field, FieldKind, FxKind, Look, Shot};
use super::estados::{K, StO};
use super::mech::{MxF, MxShot};
use super::mech_zona::Zone;
use super::*;
use std::rc::Rc;

impl World {
    fn wet(&mut self, ei: usize, t: f32) {
        if self.enemies[ei].hp > 0.0 {
            self.st_add(ei, K::Wet, t, 0.0, StO::default());
        }
    }

    /// El mismo ataque como golpe de agua sin ganchos (WATER_RAW), con lo que frene.
    fn water_raw(c: &Cast, slow: f32) -> Rc<Cast> {
        let mut x = Cast { typ: "water".into(), sub: true, ..c.clone() };
        x.st.slow = slow;
        x.st.burn = 0.0;
        Rc::new(x)
    }

    // ---------------- Pistola Agua / Escaldar ----------------

    fn water_gun_hit(&mut self, c: &Rc<Cast>, ei: usize) {
        self.wet(ei, 4.0);
        // Escaldar: agua hirviendo; deja una nube de vapor que daña.
        if c.evolved && self.uq_val("steam_at") <= self.time {
            self.uq.insert("steam_at", self.time + 0.15);
            let at = self.enemies[ei].pos;
            let r = 30.0 * (if c.st.size > 0.0 { c.st.size } else { 6.0 }) / 6.0 * 0.85;
            self.zone(c, at, r, 1.0, c.dmg * 0.18, Zone { every: 0.25, ..Zone::of("steam") });
        }
    }

    // ---------------- Burbuja / Surf ----------------

    fn bubble(&mut self, c: &Rc<Cast>) -> bool {
        let n = (c.st.count as usize).max(3);
        let pp = self.player.pos;
        let life = (if c.st.life > 0.0 { c.st.life } else { 1.3 }) * 1.6;
        let mut x = (**c).clone();
        x.st.slow = 0.0;
        let x = Rc::new(x);
        for i in 0..n {
            let a = i as f32 / n as f32 * TAU + self.rand(-0.06, 0.06);
            let mut sh = Shot::new(&x, pp.add_scaled(V2::from_angle(a), 6.0), V2::from_angle(a).scale(c.st.speed), life);
            sh.pierce = 0;
            sh.homing = 0.0;
            let ph = self.rand(0.0, TAU);
            sh.mx = Some(MxShot { tag: "bub", a: ph, ..Default::default() });
            sh.mx_init = true;
            self.shots.push(sh);
        }
        self.fx(FxKind::Ring { r0: PLAYER_R, r: PLAYER_R * 3.0 }, pp, 0.3, "water");
        if c.evolved {
            self.surf(c);
        }
        true
    }

    fn bubble_upd(p: &mut Shot) -> bool {
        // A la deriva: se frenan y se balancean.
        let ph = p.mx.as_ref().map_or(0.0, |m| m.a);
        p.vel = p.vel.scale(0.4f32.powf(DT));
        p.pos.x += (p.t * 3.0 + ph).cos() * 18.0 * DT;
        p.pos.y -= 6.0 * DT;
        false
    }

    fn bubble_hit(&mut self, p: &Shot, ei: usize) {
        let e = &mut self.enemies[ei];
        if e.boss {
            // A los jefes sólo los frena.
            e.st.slow = e.st.slow.max(0.45);
            e.st.slow_t = e.st.slow_t.max(1.2);
            return;
        }
        if e.hp <= 0.0 {
            return;
        }
        // Queda dentro: flota 1,2 s y la burbuja revienta empapándolo.
        if !self.st_add(ei, K::Air, 1.2, 0.0, StO::default()) {
            return;
        }
        let id = self.enemies[ei].id;
        let at = self.enemies[ei].pos;
        let c = p.c.clone();
        self.mx_field(&c, "bpop", at, 1.25, 0.0, p.dmg * 1.5, MxF { a: 1.2, ids: vec![id], ..Default::default() });
    }

    pub(super) fn bpop_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        let Some(i) = mx.ids.first().and_then(|&id| self.idx_of(id)).filter(|&i| self.enemies[i].hp > 0.0) else { return true };
        f.pos = self.enemies[i].pos;
        if f.t < mx.a {
            return false;
        }
        let raw = Self::water_raw(&f.c, 0.0);
        self.hit(i, f.dmg, &raw, V2::default(), 0.0);
        self.wet(i, 4.0);
        true
    }

    /// Surf: una ola sale de detrás de ti y avanza 380 px hacia donde apuntas arrastrando a los enemigos.
    fn surf(&mut self, c: &Rc<Cast>) {
        let dir = V2::from_angle(self.player.aim);
        let w = 130.0 * (if c.st.size > 0.0 { c.st.size } else { 8.0 }) / 8.0;
        let sp = 300.0 * (if c.st.speed > 0.0 { c.st.speed } else { 140.0 }) / 140.0;
        let x0 = self.player.pos.add_scaled(dir, -60.0);
        let d = 380.0;
        self.mx_field(c, "surf", x0, d / sp + 0.25, w, c.dmg * 2.2, MxF { a: sp, b: d, pts: vec![(x0, 0.0), (dir, 0.0)], ..Default::default() });
    }

    pub(super) fn surf_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        let (x0, dir) = (mx.pts[0].0, mx.pts[1].0);
        let (sp, dd) = (mx.a, mx.b);
        f.pos = x0.add_scaled(dir, dd.min(sp * f.t));
        if f.t > dd / sp {
            return false;
        }
        let c = f.c.clone();
        for ei in self.foes_in(f.pos, f.r + 30.0) {
            let e = &self.enemies[ei];
            let q = e.pos.sub(f.pos);
            let along = q.x * dir.x + q.y * dir.y;
            let lat = -q.x * dir.y + q.y * dir.x;
            if lat.abs() > f.r + e.r || along < -26.0 - e.r || along > 16.0 + e.r {
                continue;
            }
            if !mx.ids.contains(&e.id) {
                mx.ids.push(e.id);
                self.hit(ei, f.dmg, &c, dir, 0.0);
                self.wet(ei, 4.0);
            }
            // Arrastra a los de delante.
            let e = &self.enemies[ei];
            if e.hp > 0.0 && !e.boss {
                let np = e.pos.add_scaled(dir, sp * DT);
                if !self.map.blocked(np.x, np.y, e.r * 0.7) {
                    self.enemies[ei].pos = np;
                }
            }
        }
        false
    }

    // ---------------- Hidrobomba / Hidrocañón ----------------

    fn hydro_pump(&mut self, c: &Rc<Cast>) -> bool {
        let aim = self.player.aim;
        let dir = V2::from_angle(aim);
        let p0 = self.player.pos;
        let len = self.ray_len(p0, aim, c.st.radius);
        let w = c.st.width;
        let p1 = p0.add_scaled(dir, len);
        self.fx(FxKind::Line { b: p1, w }, p0, 0.3, "water");
        // El chorro dura 0,35 s empujando.
        self.mx_field(c, "jet", p0, 0.35, w, 0.0, MxF { pts: vec![(p0, 0.0), (p1, 0.0)], ..Default::default() });
        for ei in self.on_seg(p0, p1, w) {
            // Presión: ×1,8 pegado a ti, hasta ×0,6 al final.
            let d = self.enemies[ei].pos.sub(p0).len();
            let k = 1.8 - 1.2 * (d / c.st.radius.max(1.0)).clamp(0.0, 1.0);
            self.hit(ei, c.dmg * k, c, dir, 260.0);
            self.wet(ei, 4.0);
        }
        if c.evolved {
            // Hidrocañón: bala de agua gigante que atraviesa; estalla en ola contra pared, jefe o al final.
            let mut sh = Shot::new(c, p0, dir.scale(300.0), (if c.st.radius > 0.0 { c.st.radius } else { 250.0 }) / 300.0 * 1.2);
            sh.r = 18.0;
            sh.pierce = i32::MAX;
            sh.knock = 80.0;
            sh.homing = 0.0;
            sh.air = true;
            sh.mx = Some(MxShot { tag: "cannon", ..Default::default() });
            sh.mx_init = true;
            self.shots.push(sh);
        }
        true
    }

    pub(super) fn jet_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        let (p0, p1) = (mx.pts[0].0, mx.pts[1].0);
        let dir = p1.sub(p0).norm();
        for ei in self.on_seg(p0, p1, f.r) {
            let e = &mut self.enemies[ei];
            if !e.boss && !e.st_carried() {
                e.pos = e.pos.add_scaled(dir, 160.0 * DT);
            }
        }
        false
    }

    pub(super) fn cannon_burst(&mut self, c: &Rc<Cast>, at: V2, dmg: f32) {
        let r = 90.0 * ((if c.st.width > 0.0 { c.st.width } else { 30.0 }) / 30.0).sqrt();
        self.fx(FxKind::Ring { r0: 6.0, r }, at, 0.4, "water");
        let raw = Self::water_raw(c, 0.0);
        for ei in self.foes_in(at, r) {
            let d = self.enemies[ei].pos.sub(at);
            self.hit(ei, dmg * 0.8, &raw, d, 300.0);
            self.wet(ei, 4.0);
        }
    }

    fn cannon_upd(&mut self, p: &mut Shot) -> bool {
        if self.map.solid_at(p.pos.x, p.pos.y) {
            let c = p.c.clone();
            self.cannon_burst(&c, p.pos, p.dmg);
            if let Some(m) = p.mx.as_mut() {
                m.d = 1.0;
            }
            return true;
        }
        false
    }

    // ---------------- Acua Aro / Gota Vital ----------------

    fn aqua_ring(&mut self, c: &Rc<Cast>) -> bool {
        let before = self.stacks_of(&c.stat, &c.id);
        self.player.add_buff(&c.stat, c.st.amount, c.st.dur, c.st.stacks as u32, &c.id);
        // Cada pila nueva te quita los frenazos.
        if self.stacks_of(&c.stat, &c.id) > before {
            self.ps.slow = 0.0;
        }
        let life = if c.st.dur > 0.0 { c.st.dur } else { 8.0 };
        if let Some(i) = self.mx_find3("aring", &c.id) {
            let f = &mut self.fields[i];
            f.t = 0.0;
            f.life = life;
            f.c = c.clone();
            return true;
        }
        let pp = self.player.pos;
        self.mx_field(c, "aring", pp, life, 38.0, 0.0, MxF { b: 2.0, ..Default::default() });
        true
    }

    pub(super) fn aring_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        if self.player.hp <= 0.0 {
            return true;
        }
        f.pos = self.player.pos;
        mx.a += DT * 3.0;
        // Los aros empapan a los que los tocan.
        mx.tick -= DT;
        if mx.tick <= 0.0 {
            mx.tick = 0.4;
            for ei in self.foes_in(f.pos, 38.0) {
                self.st_add(ei, K::Wet, 3.0, 0.0, StO::default());
            }
        }
        // Gota Vital: cada 2 s, un pulso que te cura un 3 %.
        if f.c.evolved {
            mx.b -= DT;
            if mx.b <= 0.0 {
                mx.b = 2.0;
                self.fx(FxKind::Ring { r0: PLAYER_R, r: 140.0 }, f.pos, 0.5, "grass");
                let p = &mut self.player;
                p.hp = (p.hp + p.hp_max * 0.03).min(p.hp_max);
            }
        }
        false
    }

    // ---------------- Rayo Burbuja / Acua Cola ----------------

    fn bubble_beam(&mut self, c: &Rc<Cast>) -> bool {
        let n = (c.st.count as i32).max(2);
        let aim = self.player.aim;
        let dir = V2::from_angle(aim);
        let pp = self.player.pos;
        let life = (if c.st.life > 0.0 { c.st.life } else { 0.45 }) * 1.8;
        for i in 0..n {
            // Cortina de burbujas en ondas que frenan.
            let lat = (i as f32 / (n - 1) as f32 - 0.5) * 34.0;
            let back = (i % 3) as f32 * 7.0;
            let mut sh = Shot::new(c, pp.add_scaled(dir, -back), dir.scale(c.st.speed), life);
            sh.homing = 0.0;
            sh.mx = Some(MxShot { tag: "bwave", a: lat, b: i as f32 * 0.9, ..Default::default() });
            sh.mx_init = true;
            self.shots.push(sh);
        }
        if c.evolved {
            self.mx_field(c, "atail", pp, 0.5, 0.0, c.dmg, MxF { a: 0.45, ..Default::default() });
        }
        true
    }

    fn bwave_upd(p: &mut Shot) -> bool {
        let Some(mx) = p.mx.as_mut() else { return false };
        if mx.c == 0.0 {
            mx.c = 1.0;
            mx.v = p.prev;
        }
        mx.v = mx.v.add_scaled(p.vel, DT);
        let u = p.vel.norm();
        let off = mx.a + (p.t * 9.0 + mx.b).sin() * 14.0;
        p.pos = V2::new(mx.v.x - u.y * off, mx.v.y + u.x * off);
        false
    }

    /// Al final de su recorrido se queda flotando 2 s y revienta (frena) si un enemigo la toca.
    pub(super) fn float_bubble(&mut self, s: &Shot) {
        self.mx_trim("fbub", &s.c.id, 19);
        self.mx_field(&s.c, "fbub", s.pos, 2.0, 10.0, s.dmg, MxF::default());
    }

    fn pop_bubble(&mut self, c: &Cast, at: V2, dmg: f32) {
        let raw = Self::water_raw(c, 0.3);
        self.fx(FxKind::Ring { r0: 2.0, r: 30.0 }, at, 0.2, "water");
        self.area_hit(&raw, at, 30.0, dmg, 0.0);
    }

    pub(super) fn fbub_upd(&mut self, f: &mut Field, _mx: &mut MxF) -> bool {
        if self.foes_in(f.pos, 10.0).is_empty() {
            return false;
        }
        let c = f.c.clone();
        self.pop_bubble(&c, f.pos, f.dmg);
        true
    }

    /// Acua Cola: un coletazo de agua en arco de 220° que empuja y revienta todas tus burbujas.
    pub(super) fn atail_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        if f.t < mx.a {
            return false;
        }
        let c = f.c.clone();
        let pp = self.player.pos;
        let aim = self.player.aim;
        let r = 90.0 * self.player.area();
        let half = 1.92;
        self.fx(FxKind::Arc { r, dir: aim, arc: half * 2.0 }, pp, 0.25, "water");
        let raw = Self::water_raw(&c, 0.0);
        for ei in self.foes_in(pp, r) {
            if !in_arc(pp, self.enemies[ei].pos, aim, half) {
                continue;
            }
            let d = self.enemies[ei].pos.sub(pp);
            self.hit(ei, c.dmg * 1.3, &raw, d, 200.0);
        }
        let pops: Vec<(V2, f32)> = self
            .fields
            .iter_mut()
            .filter(|o| !o.gone && o.c.id == c.id && matches!(&o.kind, FieldKind::Mx(m) if m.tag == "fbub"))
            .map(|o| {
                o.gone = true;
                (o.pos, o.dmg)
            })
            .collect();
        for (p, d) in pops {
            self.pop_bubble(&c, p, d);
        }
        true
    }

    // ---------------- Torbellino / Salmuera ----------------

    fn whirlpool(&mut self, c: &Rc<Cast>, target: Option<usize>) -> bool {
        let pp = self.player.pos;
        let aim = self.player.aim;
        let at = match target.or_else(|| self.nearest(pp, 300.0)) {
            Some(t) => self.enemies[t].pos,
            None => V2::new(pp.x + aim.cos() * 120.0, pp.y + aim.sin() * 100.0),
        };
        self.mx_trim("wpool", &c.id, 1);
        let life = if c.st.dur > 0.0 { c.st.dur } else { 2.6 };
        let pull = if c.st.pull > 0.0 { c.st.pull } else { 150.0 };
        self.mx_field(c, "wpool", at, life + 0.05, c.st.radius, c.dmg, MxF { a: pull, b: life, tick: 0.15, pts: vec![(at, 0.0)], ..Default::default() });
        true
    }

    pub(super) fn wpool_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        // Busca el grupo más denso cada 0,5 s y viaja despacio (40 px/s) hacia él.
        if ((f.t - DT) / 0.5).floor() != (f.t / 0.5).floor() || f.t <= DT {
            if let Some(q) = self.crowd_at(f.pos, 220.0) {
                mx.pts[0].0 = q;
            }
        }
        let d = mx.pts[0].0.sub(f.pos);
        let l = d.len();
        if l > 4.0 {
            f.pos = f.pos.add_scaled(d, (40.0 * DT).min(l) / l);
        }
        for ei in self.foes_in(f.pos, f.r * 1.4) {
            let e = &mut self.enemies[ei];
            if e.st_carried() {
                continue;
            }
            let q = f.pos.sub(e.pos);
            let de = q.len();
            if de < 4.0 {
                continue;
            }
            let k = de.min(mx.a * DT * if e.boss { 0.25 } else { 1.0 });
            e.pos = e.pos.add_scaled(q, k / de);
        }
        mx.tick -= DT;
        let c = f.c.clone();
        if mx.tick <= 0.0 {
            mx.tick = 0.4;
            self.area_hit(&c, f.pos, f.r, f.dmg, 0.0);
        }
        if f.t >= mx.b {
            if c.evolved {
                // Salmuera: al acabar escupe a los atrapados hacia fuera, empapados.
                self.fx(FxKind::Ring { r0: 4.0, r: f.r * 1.4 }, f.pos, 0.35, "water");
                for ei in self.foes_in(f.pos, f.r) {
                    let n = self.enemies[ei].pos.sub(f.pos).norm();
                    self.shove_e(ei, n, 320.0);
                    self.wet(ei, 4.0);
                }
            }
            return true;
        }
        false
    }

    fn crowd_at(&self, p: V2, r: f32) -> Option<V2> {
        let near = self.foes_in(p, r);
        let (mut best, mut bn) = (*near.first()?, 0);
        for &i in near.iter().step_by((near.len() / 12).max(1)) {
            let n = near.iter().filter(|&&o| self.enemies[o].pos.sub(self.enemies[i].pos).len() < 60.0).count();
            if n > bn {
                bn = n;
                best = i;
            }
        }
        let bp = self.enemies[best].pos;
        let pts: Vec<V2> = near.iter().map(|&o| self.enemies[o].pos).filter(|q| q.sub(bp).len() < 60.0).collect();
        let s = pts.iter().fold(V2::default(), |a, q| a.add_scaled(*q, 1.0));
        Some(s.scale(1.0 / pts.len().max(1) as f32))
    }

    // ---------------- Shuriken de Agua / Azote Torrencial ----------------

    fn water_shuriken(&mut self, c: &Rc<Cast>) -> bool {
        let evo = c.evolved;
        let n = if evo { 3 } else { (c.st.count as i32).max(1) };
        let cd = self.player.moves.iter().find(|m| m.id == c.id).map_or(c.st.cd, |m| m.cd);
        let every = 0.05f32.min(cd * 0.8 / n as f32);
        let gid = self.uq_val("ws_gid") + 1.0;
        self.uq.insert("ws_gid", gid);
        self.bursts.push((gid as u32, 0, true, 0, n as u32));
        if self.bursts.len() > 16 {
            self.bursts.remove(0);
        }
        let aim = self.player.aim;
        let pp = self.player.pos;
        self.mx_field(c, "wburst", pp, 0.0, 0.0, c.dmg, MxF { a: aim, b: every, k: n, pairs: vec![(gid as u32, None)], ..Default::default() });
        true
    }

    pub(super) fn wburst_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        if self.player.hp <= 0.0 {
            return true;
        }
        let pp = self.player.pos;
        f.pos = pp;
        let c = f.c.clone();
        let s = c.st;
        mx.tick -= DT;
        let gid = mx.pairs[0].0;
        // (La primera sale al instante.)
        while mx.tick <= 0.0 && (mx.ids.len() as i32) < mx.k {
            mx.tick += mx.b;
            let i = mx.ids.len();
            mx.ids.push(i as u32);
            let a = mx.a + self.rand(-s.spread, s.spread);
            let side = if i % 2 == 1 { 4.0 } else { -4.0 };
            let dir = V2::from_angle(mx.a);
            let p = V2::new(pp.x + dir.x * 4.0 - dir.y * side, pp.y + dir.y * 4.0 + dir.x * side);
            let shur = c.id == "water-shuriken";
            let speed = if c.evolved && shur { s.speed * 0.8 } else { s.speed };
            let mut sh = Shot::new(&c, p, V2::from_angle(a).scale(speed), s.life);
            sh.homing = 0.0;
            if c.evolved && shur {
                sh.r = (if s.size > 0.0 { s.size } else { 5.0 }) * 2.2;
                sh.pierce = 2;
                sh.air = true;
            }
            sh.mx = Some(MxShot { tag: if shur { "wsh" } else { "seed" }, a: i as f32, b: mx.k as f32, c: gid as f32, ..Default::default() });
            sh.mx_init = true;
            self.shots.push(sh);
        }
        mx.ids.len() as i32 >= mx.k
    }

    /// Azote Torrencial: al chocar con una pared se parte en 4 gotas.
    fn wsh_upd(&mut self, p: &mut Shot) -> bool {
        if !p.c.evolved || !self.map.solid_at(p.pos.x, p.pos.y) {
            return false;
        }
        let back = p.vel.scale(-1.0).angle();
        let raw = Self::water_raw(&p.c, 0.0);
        for i in 0..4 {
            let a = back + (i as f32 - 1.5) * 0.6;
            let mut sh = Shot::new(&raw, p.pos.add_scaled(p.vel, -0.02), V2::from_angle(a).scale(260.0), 0.45);
            sh.dmg = p.dmg * 0.35;
            sh.r = 4.0;
            sh.pierce = 0;
            sh.homing = 0.0;
            self.shots.push(sh);
        }
        true
    }

    /// Remate: si todos los de la ráfaga dan al mismo, el último ×2.
    pub(super) fn wsh_k(&self, p: &Shot, ei: usize) -> f32 {
        let Some(mx) = p.mx.as_ref().filter(|m| m.tag == "wsh") else { return 1.0 };
        if p.c.evolved || mx.b < 2.0 {
            return 1.0;
        }
        let Some(b) = self.bursts.iter().find(|b| b.0 == mx.c as u32) else { return 1.0 };
        if mx.a as u32 == b.4 - 1 && b.2 && b.3 == b.4 - 1 && self.enemies[ei].id == b.1 {
            2.0
        } else {
            1.0
        }
    }

    fn wsh_hit(&mut self, p: &Shot, ei: usize) {
        let Some(mx) = p.mx.as_ref() else { return };
        let id = self.enemies[ei].id;
        if let Some(b) = self.bursts.iter_mut().find(|b| b.0 == mx.c as u32) {
            if b.1 == 0 {
                b.1 = id;
            } else if b.1 != id {
                b.2 = false;
            }
            b.3 += 1;
        }
    }

    // ---------------- Cascada / Pulso Primigenio ----------------

    fn waterfall(&mut self, c: &Rc<Cast>) -> bool {
        let aim = self.player.aim;
        self.uq.insert("wf_a", aim);
        self.uq.insert("wf_rot", 0.0);
        // Te impulsa 80 px corriente abajo.
        let pp = self.player.pos;
        self.mx_field(c, "wfall", pp, 0.3, 0.0, 0.0, MxF { a: aim, b: 80.0, ..Default::default() });
        // Y la columna de su familia (sus golpes, en column_strike).
        false
    }

    pub(super) fn wfall_upd(&mut self, _f: &mut Field, mx: &mut MxF) -> bool {
        let step = mx.b.min(420.0 * DT);
        mx.b -= step;
        let np = self.player.pos.add_scaled(V2::from_angle(mx.a), step);
        if !self.map.blocked(np.x, np.y, PLAYER_R * 0.8) {
            self.player.pos = np;
        }
        mx.b <= 0.0
    }

    /// Cada golpe de la columna de Cascada: arrastra corriente abajo, interrumpe el primero y (Pulso Primigenio) rayos.
    pub(super) fn column_strike(&mut self, c: &Rc<Cast>, at: V2, w: f32, h: f32, first: bool) {
        self.icicle_strike(c, at, w, h);
        if c.id != "waterfall" || c.sub {
            return;
        }
        let flow = V2::from_angle(self.uq_val("wf_a"));
        let (hw, hh) = (w / 2.0, h / 2.0);
        for ei in self.foes_in(at, hw.hypot(hh)) {
            let e = &self.enemies[ei];
            if (e.pos.x - at.x).abs() > hw + e.r || (e.pos.y - at.y).abs() > hh {
                continue;
            }
            self.shove_e(ei, flow, 140.0);
            if first {
                self.interrupt(ei);
            }
        }
        if c.evolved {
            let rot = self.uq_val("wf_rot") + 0.39;
            self.uq.insert("wf_rot", rot);
            let raw = Self::water_raw(c, 0.0);
            let l = 140.0 * self.player.area();
            for i in 0..8 {
                let a = rot + i as f32 * 0.785;
                let e = at.add_scaled(V2::from_angle(a), l);
                self.fx(FxKind::Line { b: e, w: 6.0 }, at, 0.2, "water");
                self.hit_seg(&raw, at, e, 12.0, c.dmg * 0.45, 20.0);
            }
        }
    }

    // ---------------- ganchos del bloque ----------------

    pub(super) fn cast_agua(&mut self, c: &Rc<Cast>, target: Option<usize>) -> Option<bool> {
        Some(match c.id.as_str() {
            "bubble" => self.bubble(c),
            "hydro-pump" => self.hydro_pump(c),
            "aqua-ring" => self.aqua_ring(c),
            "bubble-beam" => self.bubble_beam(c),
            "whirlpool" => self.whirlpool(c, target),
            "water-shuriken" => self.water_shuriken(c),
            "waterfall" => self.waterfall(c),
            _ => return None,
        })
    }

    pub(super) fn agua_shot_upd(&mut self, p: &mut Shot) -> bool {
        match p.mx.as_ref().map(|m| m.tag) {
            Some("bub") => Self::bubble_upd(p),
            Some("bwave") => Self::bwave_upd(p),
            Some("cannon") => self.cannon_upd(p),
            Some("wsh") => self.wsh_upd(p),
            _ => false,
        }
    }

    pub(super) fn agua_shot_hit(&mut self, p: &mut Shot, ei: usize) -> bool {
        match p.c.id.as_str() {
            "water-gun" => {
                let c = p.c.clone();
                self.water_gun_hit(&c, ei);
                true
            }
            "bubble" if p.mx.is_some() => {
                let q = p.clone();
                self.bubble_hit(&q, ei);
                true
            }
            "hydro-pump" => {
                if self.enemies[ei].boss {
                    let c = p.c.clone();
                    self.cannon_burst(&c, p.pos, p.dmg);
                    if let Some(m) = p.mx.as_mut() {
                        m.d = 1.0;
                    }
                    p.life = -1.0;
                }
                true
            }
            "water-shuriken" => {
                let q = p.clone();
                self.wsh_hit(&q, ei);
                true
            }
            _ => false,
        }
    }

    pub(super) fn agua_looks(&self, f: &Field, mx: &MxF, a: f32, out: &mut Vec<(Look, String, f32)>) {
        match mx.tag {
            "surf" => {
                let dir = mx.pts[1].0;
                let n = V2::new(-dir.y, dir.x);
                out.push((Look::Line { a: f.pos.add_scaled(n, -f.r), b: f.pos.add_scaled(n, f.r), w: 14.0 }, "water".into(), 0.6 * a));
            }
            "jet" => out.push((Look::Line { a: mx.pts[0].0, b: mx.pts[1].0, w: f.r * 0.6 }, "water".into(), 0.5 * (1.0 - f.t / 0.35).max(0.0))),
            "aring" => {
                out.push((Look::Ring { pos: f.pos, r: 26.0, w: 2.0 }, "water".into(), 0.6 * a));
                out.push((Look::Ring { pos: f.pos, r: 35.0, w: 1.5 }, "water".into(), 0.4 * a));
            }
            "fbub" => out.push((Look::Ring { pos: V2::new(f.pos.x, f.pos.y - 10.0), r: 6.0, w: 1.5 }, "water".into(), a)),
            "bpop" => out.push((Look::Ring { pos: V2::new(f.pos.x, f.pos.y - 14.0), r: 14.0, w: 2.0 }, "water".into(), 0.8)),
            "wpool" => {
                out.push((Look::Disc { pos: f.pos, r: f.r }, "water".into(), 0.22 * a));
                out.push((Look::Ring { pos: f.pos, r: f.r * 0.6, w: 2.0 }, if f.c.evolved { "grass".into() } else { "water".into() }, 0.65 * a));
            }
            _ => {}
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
    fn pistola_agua_empapa_y_escalda() {
        let mut w = mundo_con("water-gun", true);
        let a = duro(&mut w, V2::new(80.0, 0.0));
        pasos(&mut w, 30);
        assert!(w.enemies[a].st_has(K::Wet));
        assert!(w.fields.iter().any(|f| matches!(&f.kind, FieldKind::Mx(m) if m.z.as_ref().is_some_and(|z| z.elem == "steam"))));
    }

    #[test]
    fn burbuja_atrapa_y_surf() {
        let mut w = mundo_con("bubble", true);
        let a = duro(&mut w, V2::new(50.0, 0.0));
        let mut air = false;
        for _ in 0..60 {
            w.step(Input::default());
            air |= w.enemies[a].st_has(K::Air);
        }
        assert!(air);
        assert!(dano(&w, a) > 0.0);
    }

    #[test]
    fn hidrocanon_estalla() {
        let mut w = mundo_con("hydro-pump", true);
        let a = duro(&mut w, V2::new(100.0, 0.0));
        pasos(&mut w, 3);
        assert!(w.shots.iter().any(|s| s.mx.as_ref().is_some_and(|m| m.tag == "cannon")));
        assert!(w.enemies[a].st_has(K::Wet));
    }

    #[test]
    fn gota_vital_cura() {
        let mut w = mundo_con("aqua-ring", true);
        w.player.hp = w.player.hp_max * 0.5;
        let h0 = w.player.hp;
        pon(&mut w, V2::new(300.0, 0.0));
        pasos(&mut w, 200);
        assert!(w.player.hp > h0);
    }

    #[test]
    fn rayo_burbuja_deja_burbujas() {
        let mut w = mundo_con("bubble-beam", true);
        duro(&mut w, V2::new(200.0, 0.0));
        let mut ok = false;
        for _ in 0..90 {
            w.step(Input::default());
            ok |= w.fields.iter().any(|f| matches!(&f.kind, FieldKind::Mx(m) if m.tag == "fbub"));
        }
        assert!(ok);
    }

    #[test]
    fn torbellino_atrae_y_salmuera() {
        let mut w = mundo_con("whirlpool", true);
        let a = duro(&mut w, V2::new(100.0, 0.0));
        let b = duro(&mut w, V2::new(160.0, 0.0));
        let d0 = w.enemies[b].pos.sub(w.enemies[a].pos).len();
        pasos(&mut w, 60);
        assert!(dano(&w, a) > 0.0);
        assert!(w.enemies[b].pos.sub(w.enemies[a].pos).len() < d0);
        w.enemies[a].hp = 1e6 * 0.4;
        assert!(w.mech_k(&w.baked(0).unwrap(), a, 1.0) >= 2.0);
    }

    #[test]
    fn shuriken_remate() {
        let mut w = mundo_con("water-shuriken", false);
        let a = duro(&mut w, V2::new(100.0, 0.0));
        // (Los cuchillos van hacia donde miras.)
        w.player.face = V2::new(1.0, 0.0);
        pasos(&mut w, 30);
        assert!(dano(&w, a) > 0.0);
        assert!(w.bursts.iter().any(|b| b.1 == w.enemies[a].id && b.3 >= 1));
    }

    #[test]
    fn cascada_te_lleva() {
        let mut w = mundo_con("waterfall", true);
        let a = duro(&mut w, V2::new(60.0, 0.0));
        let p0 = w.player.pos;
        pasos(&mut w, 30);
        assert!(w.player.pos.sub(p0).len() > 40.0);
        assert!(dano(&w, a) > 0.0);
    }
}
