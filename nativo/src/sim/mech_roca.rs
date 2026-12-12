//! Ataques únicos de tipo Roca (combat.js, bloque «mech: roca»): Lanzarrocas, Avalancha, Tumba Rocas,
//! Poder Pasado, Joya de Luz, Pedrada y Rodar.

use super::ataques::{Cast, Field, FxKind, Shot};
use super::mech::{MxF, MxShot};
use super::*;
use std::rc::Rc;

impl World {
    /// Un disparo suelto de un ataque (shot3 de la web).
    fn shot3(&mut self, c: &Rc<Cast>, pos: V2, vel: V2, dmg: f32, r: f32, life: f32, pierce: i32, knock: f32, mx: Option<MxShot>) {
        let mut s = Shot::new(c, pos, vel, life);
        s.dmg = dmg;
        s.r = r;
        s.pierce = pierce;
        s.knock = knock;
        s.homing = 0.0;
        s.bounce = 0;
        s.mx = mx;
        s.mx_init = true;
        self.shots.push(s);
    }

    /// Lo aparta de una piedra (push3).
    fn push_out(&mut self, ei: usize, at: V2, r: f32) {
        let e = &mut self.enemies[ei];
        if e.boss || e.st_carried() {
            return;
        }
        let d = e.pos.sub(at);
        let l = d.len().max(0.01);
        let min = r + e.r * 0.8;
        if l < min {
            e.pos = at.add_scaled(d, min / l);
        }
    }

    // ---------------- Lanzarrocas / Roca Afilada ----------------

    /// La piedra se queda de barricada donde acaba.
    pub(super) fn stone_at(&mut self, c: &Rc<Cast>, at: V2, r: f32, dmg: f32) {
        if self.map.solid_at(at.x, at.y) {
            return;
        }
        let life = c.num("hold", 2.5);
        self.mx_field(c, "stone", at, life, 10.0 * (r / 9.0).max(1.0), dmg, MxF { k: c.num("shards", 0.0) as i32, ..Default::default() });
        self.mx_trim("stone", &c.id, 6);
    }

    fn stone_hit(&mut self, p: &mut Shot, ei: usize) {
        if p.pierce > 0 {
            return;
        }
        let Some(mx) = p.mx.as_mut() else { return };
        if mx.d > 0.0 {
            return;
        }
        mx.d = 1.0;
        let e = &self.enemies[ei];
        let at = e.pos.add_scaled(p.vel.norm(), -(e.r + 6.0));
        let c = p.c.clone();
        self.stone_at(&c, at, p.r, p.dmg);
    }

    pub(super) fn stone_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        if f.t + DT >= f.life {
            if mx.k > 0 {
                // Roca Afilada: estalla en esquirlas que atraviesan.
                let c = f.c.sub3();
                for i in 0..mx.k {
                    let a = i as f32 * TAU / mx.k as f32 + 0.3;
                    self.shot3(&c, f.pos, V2::from_angle(a).scale(300.0), f.dmg * 0.55, 6.0, 0.36, 2, 30.0, None);
                }
                self.fx(FxKind::Ring { r0: 4.0, r: 30.0 }, f.pos, 0.25, "rock");
            }
            return true;
        }
        self.walls3.push((f.pos, f.r));
        for ei in self.foes_in(f.pos, f.r + 4.0) {
            self.push_out(ei, f.pos, f.r);
        }
        false
    }

    // ---------------- Avalancha / Trampa Rocas ----------------

    fn rock_slide(&mut self, c: &Rc<Cast>) -> bool {
        let pp = self.player.pos;
        let n = (c.st.count as i32).max(1);
        let mut near = self.foes_in(pp, 340.0);
        for k in (1..near.len()).rev() {
            let j = self.rng.below(k + 1);
            near.swap(k, j);
        }
        let fall = 0.5 / self.player.pspd_k();
        for i in 0..n as usize {
            let at = match near.get(i) {
                Some(&ei) => {
                    let e = self.enemies[ei].pos;
                    V2::new(e.x + self.rand(-8.0, 8.0), e.y + self.rand(-6.0, 6.0))
                }
                None => V2::new(pp.x + self.rand(-140.0, 140.0), pp.y + self.rand(-110.0, 110.0)),
            };
            self.mx_field(c, "slide", at, 0.0, c.st.radius, c.dmg, MxF { a: fall, ..Default::default() });
            self.fields.last_mut().unwrap().t = -(i as f32) * 0.09;
        }
        true
    }

    pub(super) fn slide_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        if f.t < mx.a {
            return false;
        }
        let c = f.c.clone();
        self.fx(FxKind::Ring { r0: 4.0, r: f.r }, f.pos, 0.35, "rock");
        for ei in self.area_hit(&c, f.pos, f.r, f.dmg, c.st.knock) {
            self.interrupt(ei);
        }
        let trap = c.num("trap", 0.0);
        if trap > 0.0 {
            self.mx_field(&c, "srock", f.pos, trap, f.r * 0.8, f.dmg * 0.45, MxF { tick: 0.1, ..Default::default() });
            self.mx_trim("srock", &c.id, 10);
        } else {
            // Rueda pantalla abajo arrollando (y cortando lo que preparan) a los que pilla.
            let v = c.num("roll", 100.0) / 0.5;
            let vel = V2::new(self.rand(-20.0, 20.0), v);
            self.shot3(&c, f.pos, vel, f.dmg * 0.5, 10.0, 0.5, 99, 40.0, Some(MxShot { tag: "roll3", ..Default::default() }));
        }
        true
    }

    pub(super) fn srock_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        mx.tick -= DT;
        if mx.tick > 0.0 {
            return false;
        }
        mx.tick = 0.25;
        let c = f.c.sub3();
        let now = (f.t * 100.0) as u32;
        for ei in self.foes_in(f.pos, f.r) {
            let id = self.enemies[ei].id;
            match mx.pairs.iter_mut().find(|x| x.0 == id) {
                Some(x) if now.saturating_sub(x.1.unwrap_or(0)) < 80 => continue,
                Some(x) => x.1 = Some(now),
                None => mx.pairs.push((id, Some(now))),
            }
            let d = self.enemies[ei].pos.sub(f.pos);
            self.hit(ei, f.dmg, &c, d, 0.0);
        }
        false
    }

    // ---------------- Tumba Rocas / Testarazo ----------------

    fn rock_tomb(&mut self, c: &Rc<Cast>, target: Option<usize>) -> bool {
        let pp = self.player.pos;
        let Some(t) = target.or_else(|| self.nearest(pp, 300.0)) else { return true };
        self.tomb(c, t);
        // Réplica: una tumba más por carta.
        let mut extra = self.player.n("amt").min(self.datos.extra_max) as i32;
        if extra <= 0 {
            return true;
        }
        let me = self.enemies[t].id;
        for ei in self.foes_in(pp, 300.0) {
            if self.enemies[ei].id != me && extra > 0 {
                extra -= 1;
                self.tomb(c, ei);
            }
        }
        true
    }

    fn tomb(&mut self, c: &Rc<Cast>, ei: usize) {
        let at = self.enemies[ei].pos;
        let r = c.st.radius * 0.9;
        let pts = (0..6)
            .map(|i| {
                let a = i as f32 * 1.0472 + 0.26;
                (V2::new(at.x + a.cos() * r, at.y + a.sin() * r), a)
            })
            .collect();
        let life = 0.45 + c.num("wall", 3.0);
        self.mx_field(c, "tomb", at, life, r, c.dmg, MxF { pts, k: c.num("head", 0.0) as i32, ..Default::default() });
        self.mx_trim("tomb", &c.id, 4);
    }

    pub(super) fn tomb_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        if f.t < 0.45 {
            return false;
        }
        let c = f.c.clone();
        if !mx.done {
            mx.done = true;
            self.fx(FxKind::Ring { r0: 4.0, r: f.r }, f.pos, 0.35, "rock");
            let stun = if c.st.stun > 0.0 { c.st.stun } else { 0.5 };
            let slow = if c.st.slow > 0.0 { c.st.slow } else { 0.4 };
            let wall = c.num("wall", 3.0);
            for ei in self.foes_in(f.pos, f.r) {
                mx.ids.push(self.enemies[ei].id);
                let d = self.enemies[ei].pos.sub(f.pos);
                self.hit(ei, f.dmg, &c, d, 0.0);
                let e = &mut self.enemies[ei];
                if e.hp > 0.0 {
                    let k = if e.boss { 0.35 } else { 1.0 };
                    e.apply_stun(stun * k);
                    e.apply_slow(slow, wall);
                }
            }
        }
        for (p, _) in &mx.pts {
            self.walls3.push((*p, 11.0));
        }
        // Encierro: los de dentro no salen y los de fuera no entran (los jefes rompen el cerco).
        for ei in self.foes_in(f.pos, f.r + 30.0) {
            let inside = mx.ids.contains(&self.enemies[ei].id);
            let e = &mut self.enemies[ei];
            if e.boss || e.st_carried() {
                continue;
            }
            let d = e.pos.sub(f.pos);
            let l = d.len().max(0.01);
            if inside {
                let lim = (f.r - e.r * 0.6).max(4.0);
                if l > lim {
                    e.pos = f.pos.add_scaled(d, lim / l);
                }
            } else {
                let lim = f.r + e.r * 0.6;
                if l < lim {
                    e.pos = f.pos.add_scaled(d, lim / l);
                }
            }
        }
        if mx.k == 1 && f.t >= 0.6 {
            mx.k = 2;
            self.head_tomb(f, mx);
            return true;
        }
        false
    }

    /// Testarazo: te lanzas a la tumba y los muros salen hacia fuera como metralla.
    fn head_tomb(&mut self, f: &Field, mx: &MxF) {
        let c = f.c.sub3();
        let pp = self.player.pos;
        let d = f.pos.sub(pp);
        let l = d.len();
        if l < 300.0 && l > 1.0 {
            let want = (l - f.r * 0.4).max(0.0);
            self.move_player_to(pp.add_scaled(d.norm(), want));
            self.player.iframe = self.player.iframe.max(0.4);
            self.fx(FxKind::Line { b: self.player.pos, w: 10.0 }, pp, 0.22, "rock");
        }
        self.area_hit(&c, f.pos, f.r, f.dmg * 0.8, 140.0);
        for (p, a) in &mx.pts {
            for o in [-0.25, 0.25] {
                let b = a + o;
                self.shot3(&c, *p, V2::from_angle(b).scale(330.0), f.dmg * 0.35, 7.0, 0.4, 1, 40.0, None);
            }
        }
        self.fx(FxKind::Ring { r0: f.r * 0.5, r: f.r * 2.0 }, f.pos, 0.4, "rock");
    }

    // ---------------- Poder Pasado / Tormenta de Diamantes ----------------

    /// Las rocas que orbitan salen disparadas cada 2 s y vuelven a crecer.
    pub(super) fn ancient_orbs(&mut self, c: &Cast) {
        for s in self.shots.iter_mut().filter(|s| s.orb.is_some() && s.c.id == c.id) {
            if let Some(m) = s.mx.as_mut().filter(|m| m.tag == "regrow") {
                m.a -= DT;
                if m.a <= 0.0 {
                    s.mx = None;
                }
            }
        }
        let lt = self.uq.get("ap_lt").copied().unwrap_or(1.0) - DT;
        self.uq.insert("ap_lt", lt);
        if lt > 0.0 {
            return;
        }
        self.uq.insert("ap_lt", 2.0);
        let rc = Rc::new(Cast { kind: "projectile".into(), ..c.clone() });
        let sp = 380.0 * self.player.pspd_k();
        let orbs: Vec<usize> = (0..self.shots.len()).filter(|&i| self.shots[i].orb.is_some() && self.shots[i].c.id == c.id && self.shots[i].mx.is_none()).collect();
        let mut any = false;
        for i in orbs {
            let at = self.shots[i].pos;
            let Some(t) = self.nearest(at, 320.0) else { continue };
            let a = self.enemies[t].pos.sub(at).angle();
            self.shots[i].mx = Some(MxShot { tag: "regrow", a: 0.6, ..Default::default() });
            let r = c.st.size.max(3.0);
            self.shot3(&rc, at, V2::from_angle(a).scale(sp), c.dmg * 0.8, r, 0.9, 0, c.st.knock, Some(MxShot { tag: "launch", ..Default::default() }));
            any = true;
            // 10 %: todo sube 5 s.
            if self.rng.next_f32() < 0.1 {
                for (k, v) in [("patk", 0.08), ("satk", 0.08), ("spd", 0.06), ("def", 0.05)] {
                    self.player.add_buff(k, v, 5.0, 3, "ancient-power+");
                }
                let pp = self.player.pos;
                self.fx(FxKind::Ring { r0: PLAYER_R, r: PLAYER_R * 3.0 }, pp, 0.4, "ice");
            }
        }
        let _ = any;
    }

    fn launch_hit(&mut self, p: &Shot, ei: usize) {
        let c = p.c.clone();
        if !c.evolved || c.num("gems", 0.0) <= 0.0 {
            return;
        }
        let at = self.enemies[ei].pos;
        self.area_hit(&c.sub3(), at, 36.0, p.dmg * 0.4, 0.0);
        self.player.add_buff("def", 0.04, 5.0, 5, "ancient-power");
    }

    // ---------------- Joya de Luz / Rayo Meteórico ----------------

    /// Al golpear, la gema se parte en dos (tantas veces como su rebote).
    fn gem_split(&mut self, p: &mut Shot, ei: usize) {
        let Some(mx) = p.mx.as_mut() else { return };
        mx.c = 1.0;
        let left = mx.a as i32;
        if left <= 0 {
            return;
        }
        let e = &self.enemies[ei];
        let (at, id) = (e.pos, e.id);
        let a = p.vel.angle();
        let sp = if p.vel.len() > 0.0 { p.vel.len() } else { 320.0 };
        let c = p.c.clone();
        for s in [-0.52, 0.52] {
            let b = a + s;
            let mut sh = Shot::new(&c, at, V2::from_angle(b).scale(sp), 0.55);
            sh.dmg = p.dmg * 0.75;
            sh.r = (p.r * 0.9).max(5.0);
            sh.pierce = 0;
            sh.bounce = 0;
            sh.homing = 0.0;
            sh.knock = p.knock;
            sh.hit = vec![id];
            sh.mx = Some(MxShot { tag: "gem", a: (left - 1) as f32, b: 1.0, ..Default::default() });
            sh.mx_init = true;
            self.shots.push(sh);
        }
    }

    /// Las ramas que fallan vuelven a ti (Rayo Meteórico).
    pub(super) fn gem_end(&mut self, c: &Rc<Cast>, at: V2, mx: &MxShot) {
        if !c.evolved || c.num("meteor", 0.0) <= 0.0 || mx.c > 0.0 {
            return;
        }
        self.mx_field(c, "gemback", at, 3.0, 0.0, c.dmg, MxF::default());
        self.mx_trim("gemback", &c.id, 8);
    }

    pub(super) fn gemback_upd(&mut self, f: &mut Field, _mx: &mut MxF) -> bool {
        let pp = self.player.pos;
        let d = pp.sub(f.pos);
        let l = d.len();
        if l > PLAYER_R + 6.0 {
            f.pos = f.pos.add_scaled(d.norm(), l.min(430.0 * DT));
            return false;
        }
        let n = self.uq.get("gems").copied().unwrap_or(0.0) + 1.0;
        self.player.add_buff("satk", 0.05, 6.0, 5, "power-gem");
        if n >= 3.0 {
            self.uq.insert("gems", 0.0);
            // Rayo Meteórico: un rayo con meteoritos.
            let c = f.c.clone();
            let a = self.player.aim;
            let l = self.ray_len(pp, a, 300.0);
            let e = pp.add_scaled(V2::from_angle(a), l);
            self.fx(FxKind::Line { b: e, w: 46.0 }, pp, 0.3, "rock");
            self.hit_seg(&c.sub3(), pp, e, 46.0, c.dmg * 2.2, 0.0);
        } else {
            self.uq.insert("gems", n);
        }
        self.fx(FxKind::Ring { r0: PLAYER_R, r: PLAYER_R * 1.8 }, pp, 0.2, "fairy");
        true
    }

    // ---------------- Pedrada / Hachazo Pétreo ----------------

    fn rock_blast(&mut self, c: &Rc<Cast>, target: Option<usize>) -> bool {
        let pp = self.player.pos;
        let rnd = c.num("rnd", 0.0) as usize;
        let n = (c.st.count as i32).max(1) + self.rng.below(rnd + 1) as i32;
        let ty = match target {
            Some(t) => self.enemies[t].pos.y,
            None => pp.y + self.player.aim.sin() * 220.0,
        };
        let n0 = self.shots.len();
        self.lob(c, target, n);
        for i in n0..self.shots.len() {
            let land = ty + self.rand(-6.0, 6.0);
            let s = &mut self.shots[i];
            s.mx = Some(MxShot { tag: "blast", a: land, ..Default::default() });
            s.mx_init = true;
        }
        true
    }

    /// Bota una vez al caer (y, evolucionada, se parte en dos hachas); a la segunda, se acaba.
    pub(super) fn blast_upd(&mut self, p: &mut Shot) -> bool {
        let Some(mx) = p.mx.as_mut() else { return false };
        if p.vel.y <= 0.0 || p.pos.y < mx.a {
            return false;
        }
        if mx.b > 0.0 {
            return true;
        }
        mx.b = 1.0;
        let land = mx.a;
        p.vel.y = -p.vel.y.abs() * 0.32;
        p.vel.x *= 0.55;
        p.pos.y = land - 1.0;
        let c = p.c.clone();
        if c.evolved && c.num("axes", 0.0) > 0.0 {
            let s = c.sub3();
            for dir in [-1.0, 1.0] {
                self.shot3(&s, V2::new(p.pos.x, land), V2::new(dir * 220.0, 0.0), p.dmg * 0.6, 8.0, 0.4, 3, 50.0, None);
            }
        }
        false
    }

    // ---------------- Rodar / Romperrocas ----------------

    /// Cada golpe seguido dobla el daño (hasta ×8); un segundo sin golpear, vuelve a empezar.
    pub(super) fn rollout_upd(&mut self, p: &mut Shot) -> bool {
        let harden = self.player.buffs.iter().any(|b| b.src == "harden" && b.stat == "def" && b.n > 0);
        let Some(mx) = p.mx.as_mut() else { return false };
        if mx.d == 0.0 {
            // Con Fortaleza, desde ×2.
            mx.d = if harden { 2.0 } else { 1.0 };
            mx.a = mx.d;
        }
        if mx.a > mx.d && p.t - mx.b > 1.0 {
            mx.a = mx.d;
        }
        false
    }

    fn rollout_hit(&mut self, p: &mut Shot) {
        let Some(mx) = p.mx.as_mut() else { return };
        if mx.d == 0.0 {
            mx.d = 1.0;
            mx.a = 1.0;
        }
        mx.b = p.t;
        let crush = p.c.num("crush", 0.0);
        if mx.a >= 8.0 && p.c.evolved && crush > 0.0 {
            mx.a = mx.d;
            let c = p.c.sub3();
            self.fx(FxKind::Ring { r0: 6.0, r: crush }, p.pos, 0.4, "rock");
            self.area_hit(&c, p.pos, crush, p.dmg * 2.0, 140.0);
        } else {
            mx.a = (mx.a * 2.0).min(8.0);
        }
    }

    // ---------------- ganchos del bloque ----------------

    pub(super) fn cast_roca(&mut self, c: &Rc<Cast>, target: Option<usize>) -> Option<bool> {
        Some(match c.id.as_str() {
            "rock-slide" => self.rock_slide(c),
            "rock-tomb" => self.rock_tomb(c, target),
            "rock-blast" => self.rock_blast(c, target),
            _ => return None,
        })
    }

    pub(super) fn roca_shot_hit(&mut self, p: &mut Shot, ei: usize) -> bool {
        let tag = p.mx.as_ref().map(|m| m.tag).unwrap_or("");
        match (p.c.id.as_str(), tag) {
            ("rock-throw", "stone") => self.stone_hit(p, ei),
            ("rock-slide", "roll3") => self.interrupt(ei),
            ("ancient-power", "launch") => self.launch_hit(p, ei),
            ("power-gem", "gem") => self.gem_split(p, ei),
            ("rollout", "roll") => self.rollout_hit(p),
            _ => return false,
        }
        true
    }

    /// Las figuras de sus campos.
    pub(super) fn roca_looks(&self, f: &Field, mx: &MxF, out: &mut Vec<(super::ataques::Look, String, f32)>) {
        use super::ataques::Look;
        let fade = ((f.life - f.t) * 4.0).clamp(0.0, 1.0);
        match mx.tag {
            "stone" => {
                let k = (f.t / 0.12).min(1.0);
                out.push((Look::Disc { pos: f.pos, r: f.r * 1.1 }, String::new(), 0.25 * fade));
                out.push((Look::Disc { pos: V2::new(f.pos.x, f.pos.y - 7.0 - (1.0 - k) * 14.0), r: f.r }, "rock".into(), fade));
            }
            "slide" => {
                if f.t > 0.0 {
                    let k = (f.t / mx.a).clamp(0.0, 1.0);
                    out.push((Look::Disc { pos: f.pos, r: f.r * (0.3 + 0.7 * k) }, String::new(), 0.2 + 0.3 * k));
                    out.push((Look::Disc { pos: V2::new(f.pos.x + (1.0 - k) * 30.0, f.pos.y - (1.0 - k) * 180.0 - 6.0), r: 12.0 }, "rock".into(), 0.95));
                }
            }
            "srock" => {
                let a = ((f.life - f.t) * 2.0).min(f.t * 6.0).clamp(0.0, 1.0);
                out.push((Look::Disc { pos: f.pos, r: f.r }, "ground".into(), 0.25 * a));
                for i in 0..3 {
                    out.push((Look::Disc { pos: V2::new(f.pos.x + (i as f32 - 1.0) * f.r * 0.5, f.pos.y - 4.0), r: 3.5 }, "rock".into(), a));
                }
            }
            "tomb" => {
                let k = (f.t / 0.45).clamp(0.0, 1.0);
                if f.t < 0.45 {
                    out.push((Look::Disc { pos: f.pos, r: f.r * k }, "rock".into(), 0.12 + 0.2 * k));
                    out.push((Look::Ring { pos: f.pos, r: f.r, w: 2.0 }, "rock".into(), 0.8));
                }
                let a = ((f.life - f.t) * 3.0).clamp(0.0, 1.0);
                for (p, _) in &mx.pts {
                    out.push((Look::Disc { pos: V2::new(p.x, p.y - 9.0 - (1.0 - k) * 90.0), r: 11.0 }, "rock".into(), a));
                }
            }
            "gemback" => out.push((Look::Disc { pos: V2::new(f.pos.x, f.pos.y - 10.0), r: 5.0 }, "fairy".into(), 0.95)),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::ataques::FieldKind;
    use super::super::estados::K;
    use super::super::mech::prueba::*;
    use super::*;

    fn tiene(w: &World, tag: &str) -> bool {
        w.fields.iter().any(|f| matches!(&f.kind, FieldKind::Mx(m) if m.tag == tag))
    }

    #[test]
    fn lanzarrocas_deja_piedra_que_para_disparos() {
        let mut w = mundo_con("rock-throw", false);
        let a = pon(&mut w, V2::new(80.0, 0.0));
        let mut ok = false;
        for _ in 0..60 {
            w.step(Input::default());
            ok |= tiene(&w, "stone");
        }
        assert!(ok);
        assert!(dano(&w, a) > 0.0);
    }

    #[test]
    fn avalancha_rueda_y_trampa() {
        let mut w = mundo_con("rock-slide", true);
        let a = pon(&mut w, V2::new(80.0, 0.0));
        pasos(&mut w, 60);
        assert!(dano(&w, a) > 0.0);
        assert!(tiene(&w, "srock"));
    }

    #[test]
    fn tumba_encierra() {
        let mut w = mundo_con("rock-tomb", false);
        let a = pon(&mut w, V2::new(100.0, 0.0));
        pasos(&mut w, 2);
        w.player.moves[0].cd = 99.0;
        pasos(&mut w, 40);
        assert!(dano(&w, a) > 0.0);
        w.enemies[a].pos = V2::new(165.0, 0.0);
        pasos(&mut w, 1);
        assert!(w.enemies[a].pos.x < 150.0, "no sale: {:?}", w.enemies[a].pos);
    }

    #[test]
    fn testarazo_te_lanza() {
        let mut w = mundo_con("rock-tomb", true);
        pon(&mut w, V2::new(150.0, 0.0));
        pasos(&mut w, 2);
        w.player.moves[0].cd = 99.0;
        pasos(&mut w, 50);
        assert!(w.player.pos.x > 80.0, "{:?}", w.player.pos);
    }

    #[test]
    fn poder_pasado_lanza_orbes() {
        let mut w = mundo_con("ancient-power", false);
        pon(&mut w, V2::new(150.0, 0.0));
        let mut ok = false;
        for _ in 0..90 {
            w.step(Input::default());
            ok |= w.shots.iter().any(|s| s.mx.as_ref().is_some_and(|m| m.tag == "launch"));
        }
        assert!(ok);
    }

    #[test]
    fn joya_de_luz_se_parte() {
        let mut w = mundo_con("power-gem", false);
        let a = pon(&mut w, V2::new(80.0, 0.0));
        let c = Rc::new(w.baked(0).unwrap());
        let mut s = Shot::new(&c, V2::default(), V2::new(300.0, 0.0), 1.0);
        s.mx = Some(MxShot { tag: "gem", a: 2.0, ..Default::default() });
        let n0 = w.shots.len();
        w.gem_split(&mut s, a);
        assert_eq!(w.shots.len(), n0 + 2);
    }

    #[test]
    fn rodar_dobla() {
        let mut w = mundo_con("rollout", false);
        let c = Rc::new(w.baked(0).unwrap());
        let mut s = Shot::new(&c, V2::default(), V2::new(300.0, 0.0), 1.0);
        s.mx = Some(MxShot { tag: "roll", ..Default::default() });
        w.rollout_upd(&mut s);
        for _ in 0..4 {
            w.rollout_hit(&mut s);
        }
        assert_eq!(s.mx.as_ref().unwrap().a, 8.0);
    }

    #[test]
    fn pedrada_bota() {
        let mut w = mundo_con("rock-blast", false);
        let a = pon(&mut w, V2::new(120.0, 0.0));
        pasos(&mut w, 90);
        assert!(dano(&w, a) > 0.0);
        let _ = K::Air;
    }
}
