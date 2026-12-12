//! Ataques únicos de tipo Tierra (combat.js, bloque «Tierra»): Disparo Lodo, Terratemblor, Huesomerang, Púas,
//! Bucle Arena, Magnitud, Hueso Palo y Bomba Fango.

use super::ataques::{Cast, Field, FxKind, Shot};
use super::estados::{K, StO};
use super::mech::{MxF, MxShot, F_MUD};
use super::*;
use std::rc::Rc;

const QSTEP: f32 = 34.0;
const MAG_K: [f32; 7] = [0.6, 0.8, 1.0, 1.2, 1.45, 1.7, 2.0];
const MAG_P: [f32; 7] = [0.05, 0.15, 0.35, 0.65, 0.85, 0.95, 1.0];

impl World {
    /// Una nova de disparos (la familia nova, para Tierra Viva).
    fn nova_shots(&mut self, c: &Rc<Cast>) {
        let pp = self.player.pos;
        let n = (c.st.count as i32).max(3);
        let sp = if c.st.speed > 0.0 { c.st.speed } else { 300.0 };
        let life = if c.st.life > 0.0 { c.st.life } else { 1.4 };
        for k in 0..n {
            let a = k as f32 / n as f32 * TAU + self.rand(-0.06, 0.06);
            self.shots.push(Shot::new(c, pp.add_scaled(V2::from_angle(a), 3.0), V2::from_angle(a).scale(sp), life));
        }
    }

    // ---------------- Disparo Lodo / Tierra Viva ----------------

    fn mud_hit(&mut self, ei: usize) {
        if self.enemies[ei].hp <= 0.0 {
            return;
        }
        self.st_stack(ei, K::Mud, 1, 4, 3.0);
        if self.enemies[ei].st_n(K::Mud) >= 4 {
            // Atascado: anclado 1 s y vuelve a 0.
            if let Some(x) = self.enemies[ei].sts.as_mut().and_then(|s| s.get_mut(K::Mud)) {
                x.n = 0;
            }
            self.st_add(ei, K::Root, 1.0, 0.0, StO::default());
        }
    }

    /// Tierra Viva: el suelo erupciona bajo los embarrados (además, la nova).
    fn earth_power(&mut self, c: &Rc<Cast>) -> bool {
        if !c.evolved {
            return false;
        }
        self.nova_shots(c);
        let pp = self.player.pos;
        for ei in self.foes_in(pp, 260.0) {
            let n = self.enemies[ei].st_n(K::Mud);
            if n == 0 {
                continue;
            }
            if let Some(x) = self.enemies[ei].sts.as_mut().and_then(|s| s.get_mut(K::Mud)) {
                x.n = 0;
            }
            let (id, at) = (self.enemies[ei].id, self.enemies[ei].pos);
            self.mx_field(c, "erupt", at, 0.55, 30.0, c.dmg * (0.8 + 0.6 * n as f32), MxF { ids: vec![id], k: n as i32, ..Default::default() });
        }
        true
    }

    pub(super) fn erupt_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        if !mx.done && f.t >= 0.25 {
            mx.done = true;
            if let Some(ei) = mx.ids.first().and_then(|&id| self.idx_of(id)) {
                f.pos = self.enemies[ei].pos;
            }
            let c = f.c.clone();
            self.fx(FxKind::Ring { r0: 4.0, r: 30.0 }, f.pos, 0.3, "fire");
            self.area_hit(&c, f.pos, 30.0, f.dmg, 40.0);
        }
        false
    }

    // ---------------- Terratemblor / Terremoto ----------------

    fn bulldoze(&mut self, c: &Rc<Cast>) -> bool {
        let pp = self.player.pos;
        if c.evolved {
            let max_d = (400.0f32 * 400.0 + 260.0 * 260.0).sqrt();
            for ei in 0..self.enemies.len() {
                let e = &self.enemies[ei];
                if e.hp <= 0.0 || (e.pos.x - pp.x).abs() > 400.0 || (e.pos.y - pp.y).abs() > 260.0 {
                    continue;
                }
                let d = e.pos.sub(pp);
                let k = (1.5 - d.len() / max_d * 1.6).clamp(0.5, 1.5);
                self.hit(ei, c.dmg * k, c, d, 0.0);
            }
            self.mx_field(c, "eq", pp, 0.7, 400.0, 0.0, MxF::default());
            return true;
        }
        // Pisotón: un anillo que sale despacio por el suelo.
        let r1 = c.st.radius.max(20.0) * 1.375;
        self.mx_field(c, "stomp", pp, 0.42, r1, c.dmg, MxF::default());
        true
    }

    pub(super) fn stomp_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        let r = f.r * (f.t / 0.4).min(1.0);
        let c = f.c.clone();
        for ei in self.foes_in(f.pos, r + 10.0) {
            let id = self.enemies[ei].id;
            if mx.ids.contains(&id) {
                continue;
            }
            mx.ids.push(id);
            // (Ya estaba dentro al pasar: no.)
            if self.enemies[ei].pos.sub(f.pos).len() < r - 14.0 - self.enemies[ei].r && f.t > 0.05 {
                continue;
            }
            let d = self.enemies[ei].pos.sub(f.pos);
            self.hit(ei, f.dmg, &c, d, 0.0);
        }
        false
    }

    // ---------------- Huesomerang / Ataque Óseo ----------------

    fn bonemerang(&mut self, c: &Rc<Cast>) -> bool {
        let pp = self.player.pos;
        let n = (c.st.count as i32).max(1);
        let sp = if c.st.spread > 0.0 { c.st.spread } else { 0.5 };
        let speed = c.st.speed.max(100.0);
        for i in 0..n {
            let a = self.player.aim + if n == 1 { 0.0 } else { (i as f32 / (n - 1) as f32 - 0.5) * sp * (n.min(3) as f32) };
            let mut s = Shot::new(c, pp, V2::from_angle(a).scale(speed), 6.0);
            s.pierce = 999;
            s.mx = Some(MxShot { tag: "bone", v: pp, a: c.st.radius.max(60.0), b: speed, ..Default::default() });
            s.mx_init = true;
            self.shots.push(s);
        }
        true
    }

    /// Ida hasta su alcance; (evolucionado: hélice quieta 1 s); vuelta al sitio desde donde salió.
    pub(super) fn bone_upd(&mut self, p: &mut Shot) -> bool {
        let o = self.player.pos;
        let c = p.c.clone();
        let Some(mx) = p.mx.as_mut() else { return false };
        // c: fase (0 ida, 1 hélice, 2 vuelta); d: reloj de la hélice; w (en v2 de MxShot no hay): hold en `p.boom`.
        if mx.c == 0.0 {
            if p.pos.sub(mx.v).len() >= mx.a {
                p.hit.clear();
                if c.evolved {
                    mx.c = 1.0;
                    p.prev = p.pos;
                    p.vel = V2::default();
                    p.boom = 0.0;
                } else {
                    mx.c = 2.0;
                }
            }
        } else if mx.c == 1.0 {
            // Hélice: quieta 1 s golpeando alrededor cada 0,15 s.
            p.vel = V2::default();
            p.pos = p.prev;
            mx.d -= DT;
            if mx.d <= 0.0 {
                mx.d = 0.15;
                let (at, r, d) = (p.pos, 30.0 + p.r, p.dmg * 0.55);
                self.area_hit(&c.sub3(), at, r, d, 20.0);
            }
            p.boom += DT;
            if p.boom >= 1.0 {
                mx.c = 2.0;
                p.hit.clear();
            }
        } else {
            // Vuelta al sitio desde donde salió; si estás ahí, lo atrapas (el siguiente sale antes).
            let to = mx.v.sub(p.pos).norm().scale(mx.b * 1.1);
            let k = 1.0 - (-9.0 * DT).exp();
            p.vel = p.vel.add_scaled(to.sub(p.vel), k);
            if p.pos.sub(o).len() < PLAYER_R + 30.0 {
                if let Some(m) = self.player.moves.iter_mut().find(|m| m.id == c.id) {
                    m.cd *= 0.5;
                }
                return true;
            }
            if p.pos.sub(mx.v).len() < 14.0 || p.t > 5.0 {
                return true;
            }
        }
        false
    }

    // ---------------- Púas / Fisura ----------------

    fn spikes(&mut self, c: &Rc<Cast>) -> bool {
        let pp = self.player.pos;
        let n = 4 + (c.st.count as i32).max(0);
        let mut pts = vec![];
        for i in 0..n {
            let a = self.player.aim + if n == 1 { 0.0 } else { (i as f32 / (n - 1) as f32 - 0.5) * 1.2 } + self.rand(-0.06, 0.06);
            let d = self.rand(42.0, 74.0) * self.player.area().sqrt();
            pts.push((pp.add_scaled(V2::from_angle(a), d), 1.0));
        }
        if c.evolved {
            let life = 3.0 * self.player.dur_k();
            self.mx_field(c, "fis", pp, life, 0.0, c.dmg, MxF { pts, ..Default::default() });
            return true;
        }
        let life = if c.st.dur > 0.0 { c.st.dur } else { 8.0 };
        let cr = 8.0 * (if c.st.radius > 0.0 { c.st.radius } else { 60.0 }) / 60.0;
        self.mx_field(c, "cal", pp, life, cr, c.dmg, MxF { pts, ..Default::default() });
        self.mx_trim("cal", &c.id, 4);
        true
    }

    pub(super) fn cal_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        let c = f.c.clone();
        let mut alive = 0;
        for j in 0..mx.pts.len() {
            if mx.pts[j].1 <= 0.0 {
                continue;
            }
            alive += 1;
            let p = mx.pts[j].0;
            if let Some(ei) = self.foes_in(p, f.r).first().copied() {
                mx.pts[j].1 = 0.0;
                self.hit(ei, f.dmg, &c, V2::default(), 0.0);
                if self.enemies[ei].hp > 0.0 {
                    let s = if c.st.slow > 0.0 { c.st.slow } else { 0.6 };
                    self.enemies[ei].apply_slow(s, 1.5);
                }
            }
        }
        alive == 0
    }

    pub(super) fn fis_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        let c = f.c.clone();
        for j in 0..mx.pts.len().saturating_sub(1) {
            let (a, b) = (mx.pts[j].0, mx.pts[j + 1].0);
            for ei in 0..self.enemies.len() {
                let e = &self.enemies[ei];
                if e.hp <= 0.0 || super::ataques::seg_dist2(a, b, e.pos) > (8.0 + e.r * 0.5).powi(2) {
                    continue;
                }
                let id = e.id;
                // Cada 0,8 s como mucho (en `pairs` la última vez, en ms).
                let last = mx.pairs.iter().find(|x| x.0 == id).and_then(|x| x.1).map(|v| v as f32 / 1000.0).unwrap_or(-9.0);
                if f.t - last < 0.8 {
                    continue;
                }
                mx.pairs.retain(|x| x.0 != id);
                mx.pairs.push((id, Some((f.t * 1000.0) as u32)));
                let big = e.boss;
                self.hit(ei, f.dmg * if big { 5.0 } else { 2.5 }, &c, V2::new(0.0, 1.0), 0.0);
                // Los pequeños que quedan tocados caen dentro (como mucho 6 por grieta).
                let e = &mut self.enemies[ei];
                if e.hp > 0.0 && !big && e.fa.behavior != "thief" && mx.k < 6 && e.hp < e.hp_max * 0.4 {
                    mx.k += 1;
                    let d = e.hp + 10.0;
                    e.hp -= d;
                    e.dmg_in += d;
                }
            }
        }
        false
    }

    // ---------------- Bucle Arena / Fuerza Equina ----------------

    fn sand_tomb(&mut self, c: &Rc<Cast>, target: Option<usize>) -> bool {
        let pp = self.player.pos;
        let at = target.map(|t| self.enemies[t].pos).unwrap_or(V2::new(pp.x + self.player.aim.cos() * 120.0, pp.y + self.player.aim.sin() * 100.0));
        let r = c.st.radius.max(20.0);
        let life = if c.st.dur > 0.0 { c.st.dur } else { 3.0 };
        self.fx(FxKind::Ring { r0: r, r: 6.0 }, at, 0.4, "ground");
        self.mx_field(c, "qs", at, life, r, c.dmg, MxF { tick: 0.2, a: 0.5, ..Default::default() });
        // Con tormenta de arena, otra arena movediza sobre otro enemigo (a más de 120 px del primero).
        if self.wx() == Some("sand") {
            let o = (0..self.enemies.len()).find(|&i| {
                let e = &self.enemies[i];
                e.hp > 0.0 && Some(i) != target && e.pos.sub(pp).len() < 300.0 && e.pos.sub(at).len() > 120.0
            });
            if let Some(o) = o {
                let at2 = self.enemies[o].pos;
                self.mx_field(c, "qs", at2, life, r, c.dmg, MxF { tick: 0.2, a: 0.5, ..Default::default() });
            }
        }
        self.mx_trim("qs", &c.id, 2);
        true
    }

    pub(super) fn qs_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        // Los de dentro no salen y se hunden.
        for ei in self.foes_in(f.pos, f.r) {
            if self.st_add(ei, K::Sink, 0.25, 0.0, StO { arena: Some((f.pos, f.r)), ..Default::default() }) {
                self.enemies[ei].apply_slow(0.4, 0.3);
            }
        }
        let c = f.c.clone();
        mx.tick -= DT;
        if mx.tick <= 0.0 {
            mx.tick = 0.4;
            mx.k += 1;
            self.area_hit(&c, f.pos, f.r, f.dmg * (1.0 + 0.2 * (mx.k - 1) as f32), 0.0);
        }
        if c.evolved {
            mx.a -= DT;
            if mx.a <= 0.0 {
                mx.a = 0.5;
                let a = self.rand(0.0, TAU);
                self.mx_field(&c, "hoof", f.pos, 0.5, 0.0, f.dmg * 0.8, MxF { a, ..Default::default() });
            }
        }
        false
    }

    /// Una línea de 5 pisotones (Fuerza Equina, y las ondas de Magnitud).
    pub(super) fn hoof_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        let c = f.c.clone();
        let (n, step, rr, every, knock) = if mx.tag == "mag" { (mx.k, mx.b, f.r, 0.07 / self.player.pspd_k(), c.st.knock) } else { (5, 32.0, 26.0, 0.07, 60.0) };
        mx.tick -= DT;
        while mx.tick <= 0.0 && (mx.pairs.len() as i32) < n {
            mx.tick += every;
            let i = mx.pairs.len() as i32 + 1;
            mx.pairs.push((0, None));
            let at = f.pos.add_scaled(V2::from_angle(mx.a), i as f32 * step);
            if self.map.solid_at(at.x, at.y) {
                return true;
            }
            self.fx(FxKind::Ring { r0: 4.0, r: rr }, at, 0.3, "ground");
            self.area_hit(&c, at, rr, f.dmg, knock);
        }
        mx.pairs.len() as i32 >= n
    }

    // ---------------- Magnitud / Taladradora ----------------

    fn magnitude(&mut self, c: &Rc<Cast>) -> bool {
        let pp = self.player.pos;
        let aim = self.player.aim;
        if c.evolved {
            let l = ((c.st.count as i32) + 3) as f32 * QSTEP;
            let s = self.player.pspd_k();
            self.mx_field(c, "drill", pp, l / (220.0 * s) + 0.2, l, c.dmg, MxF { a: aim, pts: vec![(pp, 0.0)], b: 0.1, ..Default::default() });
            return true;
        }
        let r0 = self.rng.next_f32();
        let i = MAG_P.iter().position(|&p| r0 < p).unwrap_or(6);
        let mag = i as i32 + 4;
        let n = (c.st.count as i32 + mag - 7).max(3);
        let rr = c.st.radius.max(20.0) * (0.75 + (mag - 4) as f32 * 0.09);
        self.banner = Some((Banner::Magnitude(mag as u32), 1.2));
        self.mx_field(c, "mag", pp, 3.0, rr, c.dmg * MAG_K[i], MxF { a: aim, k: n, b: QSTEP * (0.8 + (mag - 4) as f32 * 0.06), ..Default::default() });
        true
    }

    pub(super) fn drill_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        let s = self.player.pspd_k();
        mx.tick = (mx.tick + 220.0 * s * DT).min(f.r);
        let p0 = mx.pts[0].0;
        f.pos = p0.add_scaled(V2::from_angle(mx.a), mx.tick);
        if self.map.solid_at(f.pos.x, f.pos.y) {
            return true;
        }
        let c = f.c.clone();
        mx.k -= 1;
        if mx.k <= 0 {
            mx.k = 6; // cada 0,1 s
            self.area_hit(&c, f.pos, c.st.radius.max(20.0) * 1.3, f.dmg * 0.8, 20.0);
        }
        mx.b -= DT;
        if mx.b <= 0.0 {
            // Piedras a los lados.
            mx.b = 0.2;
            for sd in [-1.0f32, 1.0] {
                let a = mx.a + sd * PI / 2.0 + self.rand(-0.3, 0.3);
                let mut sh = Shot::new(&c.sub3(), f.pos, V2::from_angle(a).scale(260.0), 0.4);
                sh.dmg = f.dmg * 0.4;
                sh.r = 5.0;
                sh.pierce = 0;
                self.shots.push(sh);
            }
        }
        mx.tick >= f.r
    }

    // ---------------- Hueso Palo / Hueso Sombrío ----------------

    /// El hueso (familia lob) se clava de pie donde cae y golpea a los que pasan.
    pub(super) fn plant_upd(&mut self, p: &mut Shot) -> bool {
        let Some(mx) = p.mx.as_mut() else { return false };
        if mx.c == 0.0 {
            // La altura a la que se clava (la de su blanco al salir).
            mx.c = 1.0;
            let pp = self.player.pos;
            mx.a = match self.nearest(pp, 360.0) {
                Some(t) => self.enemies[t].pos.y,
                None => pp.y + self.player.aim.sin() * 220.0,
            };
        }
        if !(p.vel.y > 0.0 && p.pos.y >= mx.a) {
            return false;
        }
        let c = p.c.clone();
        let at = V2::new(p.pos.x, mx.a);
        let r = 26.0 * (p.r / 9.0);
        let life = if c.st.dur > 0.0 { c.st.dur } else { 3.0 };
        self.mx_field(&c, "post", at, life, r, p.dmg * 0.55, MxF { a: 0.5, ..Default::default() });
        self.mx_trim("post", &c.id, 4);
        true
    }

    pub(super) fn post_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        let c = f.c.clone();
        for ei in self.foes_in(f.pos, f.r) {
            let id = self.enemies[ei].id;
            let last = mx.pairs.iter().find(|x| x.0 == id).and_then(|x| x.1).map(|v| v as f32 / 1000.0);
            if last.is_some_and(|l| f.t - l < 0.4) {
                continue;
            }
            mx.pairs.retain(|x| x.0 != id);
            mx.pairs.push((id, Some((f.t * 1000.0) as u32)));
            let d = self.enemies[ei].pos.sub(f.pos);
            self.hit(ei, f.dmg, &c, d, 50.0);
        }
        for ei in self.foes_in(f.pos, f.r + 6.0) {
            self.interrupt(ei);
        }
        if c.evolved {
            // Fuego fantasma: daña (de tipo Fantasma) y, un tic de cada dos, debilita.
            mx.a -= DT;
            if mx.a <= 0.0 {
                mx.a = 0.5;
                self.area_hit(&c.as_type("ghost"), f.pos, 70.0, f.dmg * 0.7, 0.0);
                mx.done = !mx.done;
                if mx.done {
                    for ei in self.foes_in(f.pos, 70.0) {
                        if self.enemies[ei].st_n(K::Vuln) < 3 {
                            self.st_stack(ei, K::Vuln, 1, 5, 3.0);
                        }
                    }
                }
            }
        }
        false
    }

    // ---------------- Bomba Fango / Arenas Ardientes ----------------

    /// En sus charcos, los disparos enemigos salen desviados.
    pub(super) fn mudbomb_upd(&mut self, f: &mut Field) {
        // Al caer: evolucionado, con sol o en el volcán, dura el doble.
        if f.t <= DT * 1.5 && f.c.evolved && (self.wx() == Some("sun") || self.liq_kind() == "lava") {
            f.life *= 2.0;
        }
        if (f.t / 0.2).floor() == ((f.t - DT) / 0.2).floor() {
            return;
        }
        let r2 = f.r * f.r;
        for i in 0..self.foe_shots.len() {
            let a = self.rand(-0.7, 0.7);
            let s = &mut self.foe_shots[i];
            let (dx, dy) = (s.pos.x - f.pos.x, (s.pos.y - f.pos.y) / 0.62);
            if s.flags & F_MUD != 0 || dx * dx + dy * dy > r2 {
                continue;
            }
            s.flags |= F_MUD;
            let (cs, sn) = (a.cos(), a.sin());
            s.vel = V2::new(s.vel.x * cs - s.vel.y * sn, s.vel.x * sn + s.vel.y * cs);
        }
    }

    // ---------------- ganchos del bloque ----------------

    pub(super) fn cast_tierra(&mut self, c: &Rc<Cast>, target: Option<usize>) -> Option<bool> {
        Some(match c.id.as_str() {
            "mud-shot" => self.earth_power(c),
            "bulldoze" => self.bulldoze(c),
            "bonemerang" => self.bonemerang(c),
            "spikes" => self.spikes(c),
            "sand-tomb" => self.sand_tomb(c, target),
            "magnitude" => self.magnitude(c),
            _ => return None,
        })
    }

    pub(super) fn tierra_shot_hit(&mut self, c: &Cast, ei: usize) -> bool {
        match c.id.as_str() {
            "mud-shot" => self.mud_hit(ei),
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
    fn disparo_lodo_atasca_a_4() {
        let mut w = mundo_con("mud-shot", false);
        let a = pon(&mut w, V2::new(60.0, 0.0));
        for _ in 0..4 {
            w.mud_hit(a);
        }
        assert!(w.enemies[a].st_has(K::Root));
        assert_eq!(w.enemies[a].st_n(K::Mud), 0);
    }

    #[test]
    fn terratemblor_solo_andando() {
        let mut w = mundo_con("bulldoze", false);
        let a = pon(&mut w, V2::new(40.0, 0.0));
        pasos(&mut w, 30);
        assert_eq!(dano(&w, a), 0.0, "quieto no pisa");
        for _ in 0..40 {
            w.step(Input { mv: V2::new(0.0, 1.0), ..Default::default() });
        }
        assert!(dano(&w, a) > 0.0);
    }

    #[test]
    fn huesomerang_vuelve_y_ataque_oseo_gira() {
        let mut w = mundo_con("bonemerang", true);
        let a = pon(&mut w, V2::new(90.0, 0.0));
        w.enemies[a].r = 40.0;
        pasos(&mut w, 120);
        assert!(dano(&w, a) > 0.0);
    }

    #[test]
    fn puas_y_fisura() {
        let mut w = mundo_con("spikes", false);
        pon(&mut w, V2::new(60.0, 0.0));
        pasos(&mut w, 2);
        assert!(hay(&w, "cal"));
        let mut w = mundo_con("spikes", true);
        pasos(&mut w, 2);
        assert!(hay(&w, "fis"));
    }

    #[test]
    fn bucle_arena_hunde() {
        let mut w = mundo_con("sand-tomb", false);
        let a = pon(&mut w, V2::new(100.0, 0.0));
        pasos(&mut w, 30);
        assert!(w.enemies[a].st_has(K::Sink));
        assert!(dano(&w, a) > 0.0);
    }

    #[test]
    fn magnitud_y_taladradora() {
        let mut w = mundo_con("magnitude", false);
        let a = pon(&mut w, V2::new(60.0, 0.0));
        pasos(&mut w, 40);
        assert!(dano(&w, a) > 0.0);
        let mut w = mundo_con("magnitude", true);
        let a = pon(&mut w, V2::new(60.0, 0.0));
        pasos(&mut w, 40);
        assert!(dano(&w, a) > 0.0);
    }

    #[test]
    fn hueso_palo_se_clava() {
        let mut w = mundo_con("bone-club", false);
        pon(&mut w, V2::new(120.0, 0.0));
        let mut ok = false;
        for _ in 0..120 {
            w.step(Input::default());
            ok |= hay(&w, "post");
        }
        assert!(ok);
    }
}
