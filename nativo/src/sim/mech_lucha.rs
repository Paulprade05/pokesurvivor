//! Ataques únicos de tipo Lucha (combat.js, bloque «Lucha»): Golpe Kárate, Esfera Aural, Patada Giro,
//! Onda Vacío, Puño Dinámico, Tajo Cruzado y Gancho Alto.

use super::ataques::{Cast, Field, FxKind, Shot};
use super::estados::{K, StO};
use super::mech::{MxF, MxShot};
use super::*;
use std::rc::Rc;

impl World {
    /// Su recarga, ya (como mucho `t`).
    fn cd_at_most(&mut self, id: &str, t: f32) {
        if let Some(m) = self.player.moves.iter_mut().find(|m| m.id == id) {
            m.cd = m.cd.min(t);
        }
    }

    /// Un contador por ataque (los m.uqX de la web).
    fn uq_get(&self, k: &str) -> f32 {
        self.uq.get(k).copied().unwrap_or(0.0)
    }

    // ---------------- Golpe Kárate / A Bocajarro ----------------

    fn karate_chop(&mut self, c: &Rc<Cast>) -> bool {
        let pp = self.player.pos;
        let l = c.st.radius * 1.12;
        let aim = self.player.aim;
        if c.evolved {
            // Seis golpes rapidísimos al frente: cada uno, la sexta parte.
            self.mx_field(c, "cc", pp, 0.45, l, c.dmg / 6.0, MxF::default());
            return true;
        }
        let e = pp.add_scaled(V2::from_angle(aim), l);
        self.fx(FxKind::Line { b: e, w: 8.0 }, pp, 0.16, "fighting");
        self.uq.insert("kc_crit", 0.0);
        self.hit_seg(c, pp, e, 26.0, c.dmg, c.st.knock);
        // Un crítico: otro golpe ya (como mucho 3 seguidos).
        if self.uq_get("kc_crit") > 0.0 {
            let n = self.uq_get("kc_chain") + 1.0;
            self.uq.insert("kc_chain", n);
            if n <= 3.0 {
                self.cd_at_most(&c.id, 0.08);
            }
        } else {
            self.uq.insert("kc_chain", 0.0);
        }
        true
    }

    pub(super) fn cc_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        let pp = self.player.pos;
        let aim = self.player.aim;
        let c = f.c.clone();
        while mx.k < 6 && f.t >= mx.k as f32 * 0.067 {
            mx.k += 1;
            let e = pp.add_scaled(V2::from_angle(aim), f.r);
            let a = aim + self.rand(-0.25, 0.25);
            let d = self.rand(0.4, 1.0) * f.r;
            self.fx(FxKind::Ring { r0: 2.0, r: 10.0 }, pp.add_scaled(V2::from_angle(a), d), 0.1, "fighting");
            self.hit_seg(&c, pp, e, 34.0, f.dmg, 30.0);
        }
        false
    }

    // ---------------- Esfera Aural / Onda Certera ----------------

    /// La esfera que pega más cuanto más lejos va (hasta ×2,5).
    pub(super) fn trav_k(mx: &MxShot) -> f32 {
        (1.0 + 0.5 * mx.a / 100.0).min(2.5)
    }

    fn focus_blast(&mut self, c: &Rc<Cast>) -> bool {
        let a = self.player.aim;
        let sp = c.st.speed * 0.45;
        let mut s = Shot::new(c, self.player.pos, V2::from_angle(a).scale(sp), 2.8);
        s.r = c.st.size.max(3.0) * 3.0;
        s.pierce = 0;
        s.homing = 3.0;
        s.air = true;
        s.mx = Some(MxShot { tag: "focus", ..Default::default() });
        s.mx_init = true;
        self.shots.push(s);
        true
    }

    /// Esfera Aural: cuenta lo que ha recorrido; Onda Certera, además, arrastra hacia su camino.
    pub(super) fn trav_upd(&mut self, p: &mut Shot) -> bool {
        let Some(mx) = p.mx.as_mut() else { return false };
        p.air = true;
        mx.a += p.vel.len() * DT;
        if mx.tag == "focus" {
            let at = p.pos;
            for ei in self.foes_in(at, 90.0) {
                let e = &mut self.enemies[ei];
                if e.boss || e.st_carried() {
                    continue;
                }
                let d = at.sub(e.pos);
                let l = d.len();
                if l > 6.0 {
                    e.pos = e.pos.add_scaled(d.norm(), l.min(150.0 * DT));
                }
            }
        }
        false
    }

    /// El estallido de Onda Certera (en el blanco o al acabarse).
    pub(super) fn focus_boom(&mut self, c: &Rc<Cast>, at: V2, dmg: f32, mx: &MxShot) {
        if mx.d > 0.0 {
            return;
        }
        let k = Self::trav_k(mx);
        self.fx(FxKind::Ring { r0: 6.0, r: 70.0 }, at, 0.35, "fighting");
        self.area_hit(&c.sub3(), at, 70.0, dmg * k, 120.0);
    }

    // ---------------- Patada Giro / Patada Salto Alta ----------------

    fn rolling_kick(&mut self, c: &Rc<Cast>, target: Option<usize>) -> bool {
        // Avanzas 80 px girando hacia el blanco (además, el giro de su familia).
        let pp = self.player.pos;
        let a = target.map(|t| self.enemies[t].pos.sub(pp).angle()).unwrap_or(self.player.aim);
        let n = (c.st.count as i32).max(1) as f32;
        self.mx_field(c, "roll", pp, n * 0.13 + 0.05, 0.0, c.dmg, MxF { a, b: 80.0, ..Default::default() });
        if c.evolved {
            self.mx_field(c, "hjkw", pp, n * 0.13 + 0.1, 0.0, c.dmg, MxF { tick: n * 0.13 + 0.05, ..Default::default() });
        }
        false
    }

    pub(super) fn roll_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        if mx.b <= 0.0 {
            return true;
        }
        let n = (f.c.st.count as i32).max(1) as f32;
        let rate = 80.0 / (n * 0.13);
        let s = mx.b.min(rate * DT);
        mx.b -= s;
        let to = self.player.pos.add_scaled(V2::from_angle(mx.a), s);
        self.move_player_to(to);
        false
    }

    pub(super) fn hjkw_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        if f.t < mx.tick {
            return false;
        }
        // Al más grande a tiro: jefe, élite o el de más vida.
        let pp = self.player.pos;
        let mut best: Option<(usize, f32)> = None;
        for ei in self.foes_in(pp, 320.0) {
            let e = &self.enemies[ei];
            let s = if e.boss { 1e9 } else { 0.0 } + if e.elite { 1e8 } else { 0.0 } + e.hp_max;
            if best.is_none_or(|b| s > b.1) {
                best = Some((ei, s));
            }
        }
        if let Some((ei, _)) = best {
            self.player.iframe = self.player.iframe.max(0.5);
            let (id, at) = (self.enemies[ei].id, self.enemies[ei].pos);
            let c = f.c.clone();
            self.mx_field(&c, "hjk", pp, 0.5, 0.0, f.dmg, MxF { ids: vec![id], pts: vec![(pp, 0.0), (at, 0.0)], ..Default::default() });
        }
        true
    }

    pub(super) fn hjk_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        if mx.done {
            return false;
        }
        if let Some(i) = mx.ids.first().and_then(|&id| self.idx_of(id)) {
            mx.pts[1].0 = self.enemies[i].pos;
        }
        let k = (f.t / 0.42).min(1.0);
        let (s, t) = (mx.pts[0].0, mx.pts[1].0);
        self.move_player_to(s.add_scaled(t.sub(s), k));
        f.pos = self.player.pos;
        // Lo alto del salto (para el dibujo).
        mx.a = (k * PI).sin() * 48.0;
        if k < 1.0 {
            return false;
        }
        mx.done = true;
        mx.a = 0.0;
        let pp = self.player.pos;
        let c = f.c.sub3();
        self.fx(FxKind::Ring { r0: 4.0, r: 50.0 }, pp, 0.3, "fighting");
        let tgt = mx.ids.first().and_then(|&id| self.idx_of(id)).filter(|&i| self.enemies[i].pos.sub(pp).len() < self.enemies[i].r + 44.0);
        let skip = tgt.map(|i| self.enemies[i].id);
        if let Some(i) = tgt {
            self.hit(i, f.dmg * 5.0, &c, V2::new(0.0, 1.0), 120.0);
        }
        for ei in self.foes_in(pp, 70.0) {
            if Some(self.enemies[ei].id) != skip {
                let d = self.enemies[ei].pos.sub(pp);
                self.hit(ei, f.dmg * 1.5, &c, d, 80.0);
            }
        }
        false
    }

    // ---------------- Onda Vacío / Puño Incremento ----------------

    fn vacuum_wave(&mut self, c: &Rc<Cast>, target: Option<usize>) -> bool {
        let pp = self.player.pos;
        let aim = self.player.aim;
        let t = target.filter(|&t| self.enemies[t].pos.sub(pp).len() <= 130.0).or_else(|| self.nearest(pp, 130.0));
        let k = c.st.radius / 88.0;
        let d = t.map(|t| self.enemies[t].pos.sub(pp).len().min(70.0)).unwrap_or(70.0);
        let l = self.ray_len(pp, aim, d);
        let at = pp.add_scaled(V2::from_angle(aim), l);
        let r = 110.0 * k;
        self.fx(FxKind::Ring { r0: r, r: 6.0 }, at, 0.22, "fighting");
        for ei in self.foes_in(at, r) {
            if self.enemies[ei].boss {
                continue;
            }
            let to = V2::new(at.x + self.rand(-10.0, 10.0), at.y + self.rand(-8.0, 8.0));
            self.st_add(ei, K::Slide, 0.2, 0.0, StO { at: Some(to), ..Default::default() });
        }
        self.mx_field(c, "vac", at, 0.3, 60.0 * k, c.dmg, MxF::default());
        true
    }

    pub(super) fn vac_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        if mx.done || f.t < 0.2 {
            return false;
        }
        mx.done = true;
        let c = f.c.clone();
        self.fx(FxKind::Ring { r0: 4.0, r: f.r }, f.pos, 0.25, "fighting");
        let knock = 60.0 * if c.st.knock > 0.0 { c.st.knock } else { 330.0 } / 330.0;
        let n = self.area_hit(&c, f.pos, f.r, f.dmg, knock).len();
        if c.evolved && n > 0 {
            let dur = 5.0 * self.player.dur_k();
            for _ in 0..n {
                self.player.add_buff("patk", 0.06, dur, 6, "vacuum-wave");
            }
        }
        false
    }

    // ---------------- Puño Dinámico / Megapuño ----------------

    fn dynamic_punch(&mut self, c: &Rc<Cast>, target: Option<usize>) -> bool {
        let pp = self.player.pos;
        let reach = c.st.range.max(260.0);
        let Some(t) = target.or_else(|| self.nearest(pp, reach)) else { return true };
        let ok = c.evolved || self.rng.next_f32() < 0.6;
        let at = self.enemies[t].pos;
        self.mx_field(c, "dp", at, 0.5, c.st.radius.max(20.0), c.dmg, MxF { done2: ok, ..Default::default() });
        true
    }

    pub(super) fn dp_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        if mx.done || f.t < 0.45 {
            return false;
        }
        mx.done = true;
        let c = f.c.clone();
        if !mx.done2 {
            // Falla: sólo una onda pequeña.
            self.fx(FxKind::Ring { r0: 4.0, r: f.r * 0.5 }, f.pos, 0.25, "fighting");
            self.area_hit(&c, f.pos, f.r * 0.5, f.dmg * 0.25, 0.0);
            return false;
        }
        self.fx(FxKind::Ring { r0: 4.0, r: f.r }, f.pos, 0.35, "fighting");
        let hit = self.area_hit(&c, f.pos, f.r, f.dmg, 60.0);
        let t = if c.st.stun > 0.0 { c.st.stun } else { 2.0 };
        for ei in hit {
            if self.enemies[ei].hp > 0.0 {
                self.st_add(ei, K::Confuse, t, 0.0, StO::default());
            }
        }
        if c.evolved {
            let life = 2.0 * self.player.dur_k();
            self.mx_field(&c, "crater", f.pos, life, f.r, f.dmg, MxF::default());
        }
        false
    }

    pub(super) fn crater_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        mx.tick -= DT;
        if mx.tick <= 0.0 {
            mx.tick = 0.3;
            for ei in self.foes_in(f.pos, f.r) {
                self.st_add(ei, K::Confuse, 1.0, 0.0, StO::default());
            }
        }
        false
    }

    // ---------------- Tajo Cruzado / Espada Santa ----------------

    fn cross_chop(&mut self, c: &Rc<Cast>) -> bool {
        if !c.evolved || self.fields.iter().any(|f| !f.gone && f.c.id == c.id && matches!(&f.kind, super::ataques::FieldKind::Mx(m) if m.tag == "holy")) {
            return false;
        }
        let left = self.uq_get("holy") - c.st.cd.max(0.05);
        self.uq.insert("holy", left);
        if left > 0.0 {
            return false;
        }
        self.uq.insert("holy", 4.0);
        let pp = self.player.pos;
        let aim = self.player.aim;
        let r = 80.0 * self.player.area().sqrt();
        let pts = (0..4)
            .map(|i| {
                let a = aim + i as f32 * PI / 2.0 + 0.785;
                (V2::new(pp.x + a.cos() * r, pp.y + a.sin() * r * 0.7), 0.0)
            })
            .collect();
        let life = 4.0 * self.player.dur_k();
        self.mx_field(c, "holy", pp, life, r, c.dmg, MxF { pts, ..Default::default() });
        // Los tajos en cruz de siempre, además.
        false
    }

    /// Al acabar un tajo, se queda girando como aspas.
    pub(super) fn mill_at(&mut self, c: &Rc<Cast>, at: V2, r: f32, dmg: f32, vel: V2) {
        let r = 22.0 * (r / 9.0);
        self.mx_field(c, "mill", at, 0.4, r, dmg * 0.45, MxF { a: vel.angle(), ..Default::default() });
    }

    pub(super) fn mill_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        let c = f.c.sub3();
        let now = f.t;
        for ei in self.foes_in(f.pos, f.r) {
            let id = self.enemies[ei].id;
            if let Some(x) = mx.pairs.iter_mut().find(|x| x.0 == id) {
                // (el segundo número: la vez, en centésimas)
                if now - x.1.unwrap_or(0) as f32 / 100.0 < 0.15 {
                    continue;
                }
                x.1 = Some((now * 100.0) as u32);
            } else {
                mx.pairs.push((id, Some((now * 100.0) as u32)));
            }
            let d = self.enemies[ei].pos.sub(f.pos);
            self.hit(ei, f.dmg, &c, d, 20.0);
        }
        false
    }

    pub(super) fn holy_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        let c = f.c.sub3();
        if !mx.done && f.t >= 0.2 {
            mx.done = true;
            for (s, _) in mx.pts.clone() {
                self.fx(FxKind::Ring { r0: 3.0, r: 22.0 }, s, 0.25, "electric");
                self.area_hit(&c, s, 28.0, f.dmg, 40.0);
            }
        }
        mx.tick -= DT;
        if mx.tick <= 0.0 {
            mx.tick = 0.25;
            for ei in self.foes_in(f.pos, f.r) {
                self.st_add(ei, K::Sacred, 0.35, 0.0, StO::default());
            }
        }
        false
    }

    // ---------------- Gancho Alto / Puño Certero ----------------

    fn sky_uppercut(&mut self, c: &Rc<Cast>, target: Option<usize>) -> bool {
        // La columna de su familia; aquí, quien la sigue para levantar y dejar caer.
        let pp = self.player.pos;
        let follow = c.anchor != "target";
        let at = if follow { pp } else { target.map(|t| self.enemies[t].pos).unwrap_or(pp.add_scaled(V2::from_angle(self.player.aim), 140.0)) };
        let s = c.st;
        self.mx_field(c, "jug", at, s.life + 0.3, 0.0, c.dmg, MxF { a: s.width, b: s.height, done2: follow, tick: s.life, ..Default::default() });
        if c.evolved {
            self.mx_field(c, "focus", pp, 0.85, 0.0, c.dmg, MxF::default());
        }
        false
    }

    pub(super) fn jug_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        if mx.done2 {
            f.pos = self.player.pos;
        }
        let (hw, hh) = (mx.a / 2.0, mx.b / 2.0);
        let hl = mx.tick;
        if f.t < hl {
            for ei in self.foes_in(f.pos, hw.hypot(hh)) {
                let e = &self.enemies[ei];
                if (e.pos.x - f.pos.x).abs() > hw + e.r || (e.pos.y - f.pos.y).abs() > hh || e.boss {
                    continue;
                }
                let id = e.id;
                if self.st_add(ei, K::Air, (hl - f.t + 0.05).max(0.05), 0.0, StO { h: Some(30.0), ..Default::default() }) && !mx.ids.contains(&id) {
                    mx.ids.push(id);
                }
            }
            return false;
        }
        if mx.done {
            return false;
        }
        // Caen todos a la vez, con daño.
        mx.done = true;
        let c = f.c.sub3();
        for id in mx.ids.clone() {
            if let Some(i) = self.idx_of(id) {
                self.hit(i, f.dmg * 0.4, &c, V2::new(0.0, 1.0), 0.0);
            }
        }
        false
    }

    pub(super) fn focus_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        f.pos = self.player.pos;
        if mx.done || f.t < 0.7 {
            return false;
        }
        mx.done = true;
        let pp = self.player.pos;
        let a = self.player.aim;
        let l = self.ray_len(pp, a, 140.0);
        let e = pp.add_scaled(V2::from_angle(a), l);
        self.fx(FxKind::Line { b: e, w: 30.0 }, pp, 0.25, "normal");
        self.fx(FxKind::Ring { r0: 4.0, r: 40.0 }, e, 0.3, "normal");
        let c = f.c.sub3();
        self.hit_seg(&c, pp, e, 44.0, f.dmg * 5.0, 160.0);
        false
    }

    // ---------------- ganchos del bloque ----------------

    pub(super) fn cast_lucha(&mut self, c: &Rc<Cast>, target: Option<usize>) -> Option<bool> {
        Some(match c.id.as_str() {
            "karate-chop" => self.karate_chop(c),
            "aura-sphere" if c.evolved => self.focus_blast(c),
            "rolling-kick" => self.rolling_kick(c, target),
            "vacuum-wave" => self.vacuum_wave(c, target),
            "dynamic-punch" => self.dynamic_punch(c, target),
            "cross-chop" => self.cross_chop(c),
            "sky-uppercut" => self.sky_uppercut(c, target),
            _ => return None,
        })
    }

    pub(super) fn lucha_after(&mut self, c: &Cast, ei: usize, crit: bool) {
        match c.id.as_str() {
            "karate-chop" if crit => {
                self.uq.insert("kc_crit", 1.0);
            }
            "rolling-kick" => self.interrupt(ei),
            _ => {}
        }
    }

    /// Un disparo de Onda Certera: golpea (con su ×) y estalla ya.
    pub(super) fn lucha_shot_hit(&mut self, p: &mut Shot, _ei: usize) -> bool {
        let Some(mx) = p.mx.as_mut().filter(|m| m.tag == "focus") else { return false };
        let m2 = mx.clone();
        mx.d = 1.0;
        let c = p.c.clone();
        self.focus_boom(&c, p.pos, p.dmg, &m2);
        p.life = -1.0;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::super::ataques::FieldKind;
    use super::super::mech::prueba::*;
    use super::*;

    fn tiene(w: &World, tag: &str) -> bool {
        w.fields.iter().any(|f| matches!(&f.kind, FieldKind::Mx(m) if m.tag == tag))
    }

    #[test]
    fn golpe_karate_y_a_bocajarro() {
        let mut w = mundo_con("karate-chop", false);
        let a = pon(&mut w, V2::new(30.0, 0.0));
        pasos(&mut w, 2);
        assert!(dano(&w, a) > 0.0);
        let mut w = mundo_con("karate-chop", true);
        let a = pon(&mut w, V2::new(30.0, 0.0));
        pasos(&mut w, 2);
        w.player.moves[0].cd = 99.0;
        let d1 = dano(&w, a);
        pasos(&mut w, 30);
        assert!(dano(&w, a) > d1 * 3.0, "seis golpes: {} {}", d1, dano(&w, a));
    }

    #[test]
    fn esfera_aural_pega_mas_lejos() {
        let mx = MxShot { a: 300.0, ..Default::default() };
        assert!((World::trav_k(&mx) - 2.5).abs() < 1e-4);
        let mut w = mundo_con("aura-sphere", true);
        let a = pon(&mut w, V2::new(150.0, 0.0));
        pasos(&mut w, 120);
        assert!(dano(&w, a) > 0.0);
    }

    #[test]
    fn patada_giro_avanza() {
        let mut w = mundo_con("rolling-kick", false);
        pon(&mut w, V2::new(60.0, 0.0));
        pasos(&mut w, 2);
        w.player.moves[0].cd = 99.0;
        pasos(&mut w, 60);
        assert!(w.player.pos.x > 50.0, "avanza: {:?}", w.player.pos);
    }

    #[test]
    fn onda_vacio_sube_ataque() {
        let mut w = mundo_con("vacuum-wave", true);
        let a = pon(&mut w, V2::new(50.0, 0.0));
        pasos(&mut w, 30);
        assert!(dano(&w, a) > 0.0);
        assert!(w.player.buff_k("patk") > 0.0);
    }

    #[test]
    fn megapuno_confunde_y_deja_crater() {
        let mut w = mundo_con("dynamic-punch", true);
        let a = pon(&mut w, V2::new(80.0, 0.0));
        pasos(&mut w, 32);
        assert!(dano(&w, a) > 0.0);
        assert!(w.enemies[a].st_has(K::Confuse));
        assert!(tiene(&w, "crater"));
    }

    #[test]
    fn tajo_cruzado_aspas_y_espadas() {
        let mut w = mundo_con("cross-chop", true);
        pon(&mut w, V2::new(60.0, 0.0));
        pasos(&mut w, 2);
        assert!(tiene(&w, "holy"));
        pasos(&mut w, 120);
        assert!(tiene(&w, "mill") || w.shots.iter().any(|s| s.c.id == "cross-chop"));
    }

    #[test]
    fn gancho_alto_levanta_y_puno_certero() {
        let mut w = mundo_con("sky-uppercut", true);
        let a = pon(&mut w, V2::new(20.0, 0.0));
        let mut air = false;
        for _ in 0..30 {
            w.step(Input::default());
            air |= w.enemies[a].st_has(K::Air);
        }
        assert!(air);
        assert!(tiene(&w, "focus"));
        assert!(dano(&w, a) > 0.0);
    }
}
