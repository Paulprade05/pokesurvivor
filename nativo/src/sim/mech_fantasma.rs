//! Ataques únicos de tipo Fantasma (combat.js, bloque «mech: fantasma»): Lengüetazo, Bola Sombra, Infortunio,
//! Sombra Vil, Viento Aciago, Homenaje Póstumo y Orbes Espectro.

use super::ataques::{Cast, Field, FieldKind, FxKind, Shot};
use super::estados::{K, StO};
use super::mech::{MxF, MxShot};
use super::*;
use std::rc::Rc;

/// Caja de la lluvia (RAIN_W × RAIN_H de combat.js).
const RAIN_W: f32 = 300.0;
const RAIN_H: f32 = 260.0;

impl World {
    /// Los `n` más cercanos a p a menos de r (sin `skip`) (nearestN).
    pub(super) fn nearest_n(&self, p: V2, r: f32, n: usize, skip: Option<u32>) -> Vec<usize> {
        let mut out: Vec<usize> = self.foes_in(p, r).into_iter().filter(|&i| Some(self.enemies[i].id) != skip).collect();
        out.sort_by(|&a, &b| self.enemies[a].pos.sub(p).len().total_cmp(&self.enemies[b].pos.sub(p).len()));
        out.truncate(n);
        out
    }

    /// KO de los últimos 20 s (Homenaje Póstumo).
    fn recent_ko(&self) -> u32 {
        self.kos.first().map(|&k| self.kills.saturating_sub(k)).unwrap_or(0)
    }

    /// Cada segundo, cuántos KO llevas (para saber los de los últimos 20 s).
    pub(super) fn tick_kos(&mut self) {
        self.ko_t -= DT;
        if self.ko_t <= 0.0 {
            self.ko_t = 1.0;
            self.kos.push(self.kills);
            if self.kos.len() > 21 {
                self.kos.remove(0);
            }
        }
    }

    // ---------------- Lengüetazo / Puño Sombra ----------------

    fn lick(&mut self, c: &Rc<Cast>) -> bool {
        let pp = self.player.pos;
        if c.st.count > 0.0 {
            // Puños desde tu sombra bajo los más cercanos; la sombra salpica a los de al lado.
            let list = self.nearest_n(pp, 240.0, (c.st.count as usize).max(1), None);
            let r = 40.0 * (c.st.radius / 72.0).max(1.0);
            for ei in list {
                let (at, id) = (self.enemies[ei].pos, self.enemies[ei].id);
                self.fx(FxKind::Ring { r0: 4.0, r: r + self.enemies[ei].r }, at, 0.25, "ghost");
                self.hit(ei, c.dmg, c, V2::new(0.0, -1.0), 0.0);
                if self.enemies[ei].hp > 0.0 {
                    self.st_add(ei, K::Para, 1.0, 0.0, StO::default());
                }
                for o in self.foes_in(at, r) {
                    if self.enemies[o].id != id {
                        let d = self.enemies[o].pos.sub(at);
                        self.hit(o, c.dmg * 0.7, &c.sub3(), d, 0.0);
                    }
                }
            }
            return true;
        }
        let len = c.st.radius * 1.7;
        let dirs = if c.st.arc > 6.0 { 4 } else { 1 };
        let para = c.num("para", 2.0);
        for i in 0..dirs {
            let a = self.player.aim + i as f32 * PI / 2.0;
            let e = pp.add_scaled(V2::from_angle(a), len);
            self.fx(FxKind::Line { b: e, w: 9.0 }, pp, 0.18, "ghost");
            // (Atraviesa paredes.)
            for ei in self.on_seg(pp, e, 18.0) {
                self.hit(ei, c.dmg, c, V2::from_angle(a), 0.0);
                if self.enemies[ei].hp > 0.0 {
                    self.st_add(ei, K::Para, para, 0.0, StO::default());
                }
            }
        }
        true
    }

    // ---------------- Bola Sombra / Golpe Fantasma ----------------

    /// Crece con cada enemigo que atraviesa (hasta el doble); a veces, vulnerable.
    fn grow_hit(&mut self, p: &mut Shot, ei: usize) {
        if let Some(mx) = p.mx.as_mut() {
            if mx.a <= 0.0 {
                mx.a = p.r / 1.15;
            }
            if p.r <= mx.a * 2.0 {
                p.r *= 1.15;
                p.dmg *= 1.15;
            }
        }
        if self.rng.next_f32() < 0.15 {
            self.st_stack(ei, K::Vuln, 1, 5, 5.0);
        }
    }

    /// Golpe Fantasma: no golpea por el camino; a `phase` px salta dentro del blanco y estalla (sin escudos).
    pub(super) fn phase_upd(&mut self, p: &mut Shot) -> bool {
        let Some(mx) = p.mx.as_mut() else { return false };
        if mx.b == 0.0 {
            mx.b = 1.0;
            mx.v = p.prev;
        }
        let far = p.c.num("phase", 80.0);
        if p.pos.sub(mx.v).len() < far {
            return false;
        }
        let at = p.pos;
        let tgt = self.last_hit.and_then(|id| self.idx_of(id)).filter(|&i| self.enemies[i].pos.sub(at).len() < 300.0).or_else(|| self.nearest(at, 300.0));
        let Some(t) = tgt else { return false };
        let tp = self.enemies[t].pos;
        self.fx(FxKind::Ring { r0: 4.0, r: 50.0 }, tp, 0.3, "ghost");
        let c = p.c.clone();
        for ei in self.foes_in(tp, 50.0) {
            let sh = self.enemies[ei].fa.shield;
            self.enemies[ei].fa.shield = 0.0;
            let d = self.enemies[ei].pos.sub(tp);
            self.hit(ei, p.dmg, &c, d, 0.0);
            self.enemies[ei].fa.shield = sh;
        }
        true
    }

    // ---------------- Infortunio / Poltergeist ----------------

    fn hex(&mut self, c: &Rc<Cast>, target: Option<usize>) -> bool {
        let pp = self.player.pos;
        let Some(mut cur) = target.or_else(|| self.nearest(pp, 280.0)) else { return true };
        let mut from = pp;
        let mut k = 1.0;
        let mut done: Vec<u32> = vec![];
        let mut got: Vec<usize> = vec![];
        let n = (c.st.count as usize).max(1);
        let hexk = c.num("hex", 1.7);
        for i in 0..n {
            let id = self.enemies[cur].id;
            done.push(id);
            let to = self.enemies[cur].pos;
            self.fx(FxKind::Line { b: to, w: 10.0 }, from, 0.2, "ghost");
            let cursed = World::st_count(&self.enemies[cur]) > 0;
            self.hit(cur, c.dmg * k * if cursed { hexk } else { 1.0 }, c, to.sub(from), 0.0);
            if self.enemies[cur].hp > 0.0 {
                self.st_extend(cur, 1.0);
                self.st_add(cur, K::Curse, 3.0, 0.0, StO::default());
                got.push(cur);
            }
            k *= 0.88;
            from = to;
            // El primer salto contagia a cualquiera; después, sólo a los que ya sufren algo.
            let mut best: Option<(usize, f32)> = None;
            for e in self.foes_in(to, c.st.radius) {
                let x = &self.enemies[e];
                if done.contains(&x.id) || (i > 0 && World::st_count(x) == 0) {
                    continue;
                }
                let d = x.pos.sub(to).len();
                if best.is_none_or(|b| d < b.1) {
                    best = Some((e, d));
                }
            }
            match best {
                Some((b, _)) => cur = b,
                None => break,
            }
        }
        if c.evolved && c.num("polter", 0.0) > 0.0 {
            let mut left = 12;
            for ei in got {
                left -= self.polter(c, ei, left);
            }
        }
        true
    }

    /// Poltergeist: un objeto fantasma por cada estado del enemigo, desde el borde de la caja. → cuántos.
    fn polter(&mut self, c: &Rc<Cast>, ei: usize, left: i32) -> i32 {
        let e = &self.enemies[ei];
        if e.hp <= 0.0 {
            return 0;
        }
        let n = (World::st_count(e) as i32).min(3).min(left);
        let (ep, id) = (e.pos, e.id);
        let s = c.sub3();
        let pp = self.player.pos;
        for _ in 0..n {
            let side = if self.rng.next_f32() < 0.5 { -1.0 } else { 1.0 };
            let at = V2::new(pp.x + side * 330.0, ep.y + self.rand(-140.0, 140.0));
            let a = ep.sub(at).angle();
            let mut sh = Shot::new(&s, at, V2::from_angle(a).scale(380.0), 1.6);
            sh.dmg = c.dmg * 0.45;
            sh.r = 7.0;
            sh.pierce = 0;
            sh.homing = 0.0;
            sh.bounce = 0;
            sh.air = true;
            sh.mx = Some(MxShot { tag: "lock", c: id as f32, d: 1.0, ..Default::default() });
            sh.mx_init = true;
            self.shots.push(sh);
        }
        n
    }

    /// Va a por su blanco; si cae, sigue recto y golpea a cualquiera.
    pub(super) fn lock_upd(&mut self, p: &mut Shot) -> bool {
        let Some(mx) = p.mx.as_mut() else { return false };
        match self.idx_of(mx.c as u32) {
            Some(i) if mx.c >= 0.0 => {
                let d = self.enemies[i].pos.sub(p.pos).norm();
                let sp = if p.vel.len() > 0.0 { p.vel.len() } else { 300.0 };
                let k = 1.0 - (-12.0 * DT).exp();
                p.vel = V2::new(p.vel.x + (d.x * sp - p.vel.x) * k, p.vel.y + (d.y * sp - p.vel.y) * k);
            }
            _ => {
                mx.c = -1.0;
                mx.d = 0.0;
            }
        }
        false
    }

    // ---------------- Sombra Vil / Garra Umbría ----------------

    fn shadow_sneak(&mut self, c: &Rc<Cast>, target: Option<usize>) -> bool {
        let pp = self.player.pos;
        let r = c.num("range", 200.0) + 20.0;
        let Some(first) = target.filter(|&t| self.enemies[t].pos.sub(pp).len() <= r).or_else(|| self.nearest(pp, r)) else { return true };
        let mut list = vec![first];
        list.extend(self.nearest_n(pp, r, (c.st.count as usize).max(1) - 1, Some(self.enemies[first].id)));
        let claws = c.num("claws", 0.0) > 0.0;
        for ei in list {
            let (at, id) = (self.enemies[ei].pos, self.enemies[ei].id);
            self.mx_field(c, "sneak", pp, 0.35, 0.0, 0.0, MxF { pts: vec![(at, 0.0)], ..Default::default() });
            if claws {
                for o in self.foes_in(at, 50.0) {
                    let me = self.enemies[o].id == id;
                    self.force_crit = self.rng.next_f32() < 0.3;
                    let d = self.enemies[o].pos.sub(pp);
                    self.hit(o, c.dmg * if me { 1.35 } else { 0.56 }, c, d, 0.0);
                    self.force_crit = false;
                }
            } else {
                let d = at.sub(pp);
                self.hit(ei, c.dmg, c, d, 0.0);
            }
            if self.enemies[ei].hp > 0.0 {
                self.st_add(ei, K::Root, 0.6, 0.0, StO::default());
            }
        }
        true
    }

    // ---------------- Viento Aciago / Golpe Umbrío ----------------

    fn ominous_wind(&mut self, c: &Rc<Cast>, target: Option<usize>) -> bool {
        let pp = self.player.pos;
        let aim = self.player.aim;
        let at = target.map(|t| self.enemies[t].pos).unwrap_or(V2::new(pp.x + aim.cos() * 120.0, pp.y + aim.sin() * 100.0));
        let dur = if c.st.dur > 0.0 { c.st.dur } else { 2.6 };
        let mut sneak = c.num("sneak", 0.0) > 0.0 && c.evolved;
        if sneak && at.sub(pp).len() > 340.0 {
            sneak = false;
        }
        if sneak {
            // Te escondes en tu sombra 1 s.
            self.player.iframe = self.player.iframe.max(1.0);
        }
        self.mx_field(c, "owind", at, dur, c.st.radius, c.dmg, MxF { a: c.num("pull", 160.0), k: sneak as i32, tick: 0.15, ..Default::default() });
        self.mx_trim("owind", &c.id, 2);
        self.fx(FxKind::Ring { r0: c.st.radius, r: 6.0 }, at, 0.4, "ghost");
        true
    }

    pub(super) fn owind_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        // Centrifugadora: giran alrededor del centro (y se juntan un poco).
        let k = mx.a * DT;
        for ei in self.foes_in(f.pos, f.r * 1.2) {
            let e = &mut self.enemies[ei];
            if e.boss || e.st_carried() {
                continue;
            }
            let d = e.pos.sub(f.pos);
            let l = d.len();
            if l < 3.0 {
                continue;
            }
            let (nx, ny) = (d.x / l, d.y / l);
            e.pos = V2::new(e.pos.x - ny * k - nx * k * 0.12, e.pos.y + nx * k - ny * k * 0.12);
        }
        mx.tick -= DT;
        if mx.tick <= 0.0 {
            mx.tick = 0.4;
            let c = f.c.clone();
            for ei in self.area_hit(&c, f.pos, f.r, f.dmg, 0.0) {
                if self.enemies[ei].hp > 0.0 && self.rng.next_f32() < 0.2 {
                    self.st_add(ei, K::Confuse, 1.5, 0.0, StO::default());
                }
            }
        }
        if mx.k == 1 && f.t >= 1.0 {
            // Golpe Umbrío: reapareces en el centro con un golpe que lanza fuera a todos.
            mx.k = 2;
            let r = f.r * 1.3;
            if !self.map.blocked(f.pos.x, f.pos.y, PLAYER_R * 0.8) {
                self.player.pos = f.pos;
            }
            self.fx(FxKind::Ring { r0: 6.0, r }, f.pos, 0.4, "ghost");
            let c = f.c.sub3();
            self.area_hit(&c, f.pos, r, f.dmg * 2.0, 360.0);
        }
        false
    }

    // ---------------- Homenaje Póstumo / Marcha Espectral ----------------

    fn last_respects(&mut self, c: &Rc<Cast>) -> bool {
        let ko = self.recent_ko();
        let n = (c.st.count as i32).max(1) + (ko / 15).min(4) as i32;
        let dmg = c.dmg * (1.0 + ((ko / 10) as f32 * 0.05).min(0.5));
        let pp = self.player.pos;
        let aim = self.player.aim;
        let life = if c.st.dur > 0.0 { c.st.dur } else { 6.0 };
        let sp = if c.st.speed > 0.0 { c.st.speed } else { 150.0 };
        let r = if c.st.size > 0.0 { c.st.size } else { 7.0 };
        for k in 0..n {
            let a = aim + k as f32 * TAU / n as f32;
            let p = V2::new(pp.x + a.cos() * 18.0, pp.y + a.sin() * 14.0);
            self.fields.push(Field {
                kind: FieldKind::Ally { vel: V2::from_angle(a).scale(sp), tgt: None, look: 0.0, wa: a, log: vec![] },
                pos: p,
                t: 0.0,
                life,
                r,
                dmg,
                c: c.clone(),
                gone: false,
            });
        }
        // Quedan los últimos `n` (los de antes se van).
        let mut seen = 0;
        for f in self.fields.iter_mut().rev() {
            if !f.gone && f.c.id == c.id && !f.c.sub && matches!(f.kind, FieldKind::Ally { .. }) {
                seen += 1;
                if seen > n {
                    f.gone = true;
                }
            }
        }
        true
    }

    /// El golpe del espíritu salpica a los de al lado; Marcha Espectral: los caídos se levantan.
    fn respects_after(&mut self, c: &Cast, ei: usize) {
        let (at, id) = (self.enemies[ei].pos, self.enemies[ei].id);
        let s = c.sub3();
        for o in self.foes_in(at, 64.0) {
            if self.enemies[o].id != id {
                let d = self.enemies[o].pos.sub(at);
                self.hit(o, c.dmg * 0.8, &s, d, 0.0);
            }
        }
        let raise = c.num("raise", 0.0);
        if c.evolved && raise > 0.0 && self.enemies[ei].hp <= 0.0 {
            let n = self.fields.iter().filter(|f| !f.gone && f.c.sub && f.c.id == c.id && matches!(f.kind, FieldKind::Ally { .. })).count();
            if (n as f32) < raise {
                self.fields.push(Field {
                    kind: FieldKind::Ally { vel: V2::default(), tgt: None, look: 0.0, wa: 0.0, log: vec![] },
                    pos: at,
                    t: 0.0,
                    life: 3.0,
                    r: 9.0,
                    dmg: c.dmg * 0.9,
                    c: s,
                    gone: false,
                });
                self.fx(FxKind::Ring { r0: 4.0, r: 26.0 }, at, 0.35, "ghost");
            }
        }
    }

    // ---------------- Orbes Espectro / Rayo Umbrío ----------------

    fn astral_barrage(&mut self, c: &Rc<Cast>) -> bool {
        let pp = self.player.pos;
        let mut best: Option<(usize, f32)> = None;
        for (i, e) in self.enemies.iter().enumerate() {
            if e.hp <= 0.0 || (e.pos.x - pp.x).abs() > RAIN_W || (e.pos.y - pp.y).abs() > RAIN_H {
                continue;
            }
            if best.is_none_or(|b| e.hp > b.1) {
                best = Some((i, e.hp));
            }
        }
        // Sin nadie: la lluvia de su familia.
        let Some((t, _)) = best else { return false };
        let (at, id) = (self.enemies[t].pos, self.enemies[t].id);
        let a0 = self.rand(0.0, TAU);
        self.mx_field(c, "corona", at, 0.0, 0.0, c.dmg, MxF { ids: vec![id], k: (c.st.count as i32).max(1), a: a0, ..Default::default() });
        true
    }

    pub(super) fn corona_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        let id = mx.ids[0];
        if let Some(i) = self.idx_of(id) {
            f.pos = self.enemies[i].pos;
        }
        let c = f.c.clone();
        mx.tick -= DT;
        let i0 = mx.pairs.len() as i32;
        let mut i = i0;
        while mx.tick <= 0.0 && i < mx.k {
            mx.tick += 0.05;
            let a = mx.a + i as f32 * TAU / mx.k as f32;
            let s = V2::new(f.pos.x + a.cos() * 70.0, f.pos.y + a.sin() * 42.0 - 240.0);
            let sp = if c.st.speed > 0.0 { c.st.speed } else { 230.0 };
            let t = 240.0 / (sp * self.player.pspd_k());
            let mut sh = Shot::new(&c, s, f.pos.sub(s).scale(1.0 / t), t + 0.12);
            sh.air = true;
            sh.pierce = i32::MAX;
            sh.homing = 0.0;
            sh.mx = Some(MxShot { tag: "lock", c: id as f32, ..Default::default() });
            sh.mx_init = true;
            self.shots.push(sh);
            mx.pairs.push((0, None));
            i += 1;
        }
        i >= mx.k
    }

    /// Rayo Umbrío: cada orbe deja una grieta que dispara hacia arriba.
    fn crack_hit(&mut self, p: &mut Shot) {
        let c = p.c.clone();
        let Some(mx) = p.mx.as_mut() else { return };
        if !c.evolved || c.num("cracks", 0.0) <= 0.0 || mx.a > 0.0 {
            return;
        }
        mx.a = 1.0;
        self.mx_field(&c, "crack", p.pos, 0.8, 24.0, p.dmg * 0.8, MxF::default());
        self.mx_trim("crack", &c.id, 16);
    }

    pub(super) fn crack_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        if !mx.done && f.t >= 0.5 {
            mx.done = true;
            let c = f.c.sub3();
            self.fx(FxKind::Line { b: V2::new(f.pos.x, f.pos.y - 74.0), w: 10.0 }, f.pos, 0.2, "ghost");
            self.area_hit(&c, f.pos, 24.0, f.dmg, 0.0);
        }
        false
    }

    // ---------------- ganchos del bloque ----------------

    pub(super) fn cast_fantasma(&mut self, c: &Rc<Cast>, target: Option<usize>) -> Option<bool> {
        Some(match c.id.as_str() {
            "lick" => self.lick(c),
            "hex" => self.hex(c, target),
            "shadow-sneak" => self.shadow_sneak(c, target),
            "ominous-wind" => self.ominous_wind(c, target),
            "last-respects" => self.last_respects(c),
            "astral-barrage" => self.astral_barrage(c),
            _ => return None,
        })
    }

    pub(super) fn fantasma_after(&mut self, c: &Cast, ei: usize) {
        if c.id == "last-respects" {
            self.respects_after(c, ei);
        }
    }

    pub(super) fn fantasma_shot_hit(&mut self, p: &mut Shot, ei: usize) -> bool {
        match p.c.id.as_str() {
            "shadow-ball" => self.grow_hit(p, ei),
            "astral-barrage" => self.crack_hit(p),
            _ => return false,
        }
        true
    }

    /// Sólo puede golpear a este (Poltergeist) o a nadie (Golpe Fantasma por el camino).
    pub(super) fn mech_shot_only(p: &Shot) -> Option<u32> {
        let mx = p.mx.as_ref()?;
        match mx.tag {
            "phase" => Some(u32::MAX),
            "pyro" if mx.c != 0.0 => Some(u32::MAX),
            "eb" if mx.b > 0.0 => Some(u32::MAX),
            "lock" if mx.d > 0.0 && mx.c >= 0.0 => Some(mx.c as u32),
            "dart" => Some(if mx.b > 0.0 { u32::MAX } else { mx.c as u32 }),
            _ => None,
        }
    }

    pub(super) fn fantasma_looks(&self, f: &Field, mx: &MxF, out: &mut Vec<(super::ataques::Look, String, f32)>) {
        use super::ataques::Look;
        match mx.tag {
            "sneak" => {
                let a = ((f.life - f.t) * 5.0).clamp(0.0, 1.0);
                if let Some((b, _)) = mx.pts.first() {
                    out.push((Look::Line { a: f.pos, b: *b, w: 7.0 }, String::new(), 0.55 * a));
                    out.push((Look::Disc { pos: *b, r: 12.0 }, "ghost".into(), 0.6 * a));
                }
            }
            "owind" => {
                let a = ((f.life - f.t) * 2.0).min(f.t * 6.0).clamp(0.0, 1.0);
                out.push((Look::Disc { pos: f.pos, r: f.r }, "ghost".into(), 0.22 * a));
                for k in 0..3 {
                    let rr = f.r * (0.3 + k as f32 * 0.3);
                    let a0 = -self.time * (4.0 - k as f32) + k as f32 * 2.0;
                    out.push((Look::Arc { pos: f.pos, r: rr, dir: a0 + 1.3, arc: 2.6 }, "ghost".into(), 0.6 * a));
                }
            }
            "crack" => {
                let a = ((f.life - f.t) * 4.0).min(f.t * 8.0).clamp(0.0, 1.0);
                out.push((Look::Rect { pos: f.pos, hw: 10.0, hh: 2.0 }, "ghost".into(), a));
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::mech::prueba::*;
    use super::*;

    #[test]
    fn lenguetazo_paraliza() {
        let mut w = mundo_con("lick", false);
        let a = pon(&mut w, V2::new(40.0, 0.0));
        pasos(&mut w, 2);
        assert!(dano(&w, a) > 0.0);
        assert!(w.enemies[a].st_has(K::Para));
    }

    #[test]
    fn puno_sombra_salpica() {
        let mut w = mundo_con("lick", true);
        let a = pon(&mut w, V2::new(60.0, 0.0));
        let b = pon(&mut w, V2::new(70.0, 10.0));
        pasos(&mut w, 2);
        assert!(dano(&w, a) > 0.0 && dano(&w, b) > 0.0);
    }

    #[test]
    fn bola_sombra_crece() {
        let mut w = mundo_con("shadow-ball", false);
        let a = pon(&mut w, V2::new(60.0, 0.0));
        let c = Rc::new(w.baked(0).unwrap());
        let mut s = Shot::new(&c, V2::default(), V2::new(300.0, 0.0), 1.0);
        s.mx = Some(MxShot { tag: "hit", ..Default::default() });
        let r0 = s.r;
        w.grow_hit(&mut s, a);
        assert!(s.r > r0);
    }

    #[test]
    fn golpe_fantasma_salta_dentro() {
        let mut w = mundo_con("shadow-ball", true);
        let a = pon(&mut w, V2::new(150.0, 0.0));
        pasos(&mut w, 60);
        assert!(dano(&w, a) > 0.0);
    }

    #[test]
    fn infortunio_pega_mas_con_estado() {
        let mut w = mundo_con("hex", true);
        let a = pon(&mut w, V2::new(60.0, 0.0));
        pon(&mut w, V2::new(120.0, 0.0));
        w.enemies[a].apply_slow(0.5, 5.0);
        pasos(&mut w, 2);
        assert!(w.enemies[a].st_has(K::Curse));
        assert!(w.shots.iter().any(|s| s.mx.as_ref().is_some_and(|m| m.tag == "lock")));
    }

    #[test]
    fn garra_umbria_clava() {
        let mut w = mundo_con("shadow-sneak", true);
        let a = pon(&mut w, V2::new(100.0, 0.0));
        pasos(&mut w, 2);
        assert!(dano(&w, a) > 0.0);
        assert!(w.enemies[a].st_has(K::Root));
    }

    #[test]
    fn viento_aciago_gira_y_golpe_umbrio() {
        let mut w = mundo_con("ominous-wind", true);
        let a = pon(&mut w, V2::new(120.0, 0.0));
        pasos(&mut w, 2);
        w.player.moves[0].cd = 99.0;
        pasos(&mut w, 70);
        assert!(dano(&w, a) > 0.0);
        assert!(w.player.pos.x > 60.0, "sale del remolino: {:?}", w.player.pos);
    }

    #[test]
    fn homenaje_salpica() {
        let mut w = mundo_con("last-respects", false);
        let a = pon(&mut w, V2::new(60.0, 0.0));
        let b = pon(&mut w, V2::new(70.0, 20.0));
        pasos(&mut w, 120);
        assert!(dano(&w, a) > 0.0 && dano(&w, b) > 0.0);
    }

    #[test]
    fn orbes_espectro_caen_en_corona() {
        let mut w = mundo_con("astral-barrage", true);
        let a = pon(&mut w, V2::new(100.0, 0.0));
        pasos(&mut w, 90);
        assert!(dano(&w, a) > 0.0);
        let _ = FieldKind::Patch { tick: 0.0 };
    }
}
