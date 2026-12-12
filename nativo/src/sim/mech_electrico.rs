//! Ataques únicos de tipo Eléctrico (combat.js, bloque «mech: eléctrico»): Impactrueno, Chispazo, Rayo,
//! Onda Trueno, Bola Voltio, Rayo Carga y Rueda Aural.

use super::ataques::{Cast, Field, FieldKind, FxKind, Look, Shot};
use super::estados::{K, StO};
use super::mech::{MxF, MxShot};
use super::mech_zona::{ZShape, Zone};
use super::*;
use std::rc::Rc;

impl World {
    /// El mismo ataque como golpe eléctrico sin ganchos (ELEC_RAW).
    fn elec_raw(c: &Cast) -> Rc<Cast> {
        Rc::new(Cast { typ: "electric".into(), sub: true, ..c.clone() })
    }

    fn para_chance(&mut self, ei: usize, p: f32) {
        if self.enemies[ei].hp > 0.0 && self.rng.next_f32() < p {
            self.st_add(ei, K::Para, 2.0, 0.0, StO::default());
        }
    }

    fn is_wet(&self, ei: usize) -> bool {
        self.enemies[ei].st_has(K::Wet)
    }

    /// ¿Ha golpeado un ataque de ese tipo hace menos de s segundos? (recentType)
    pub(super) fn recent_type(&self, typ: &str, s: f32) -> bool {
        self.type_at.get(typ).is_some_and(|&t| t > self.time - s)
    }

    // ---------------- Impactrueno / Trueno ----------------

    fn zig_upd(&mut self, p: &mut Shot) -> bool {
        let Some(mut mx) = p.mx.take() else { return false };
        if mx.c == 0.0 {
            mx.c = 1.0;
            mx.a = p.vel.angle();
            mx.b = p.vel.len();
            mx.d = 1.0;
        }
        mx.v.x -= DT;
        if mx.v.x <= 0.0 {
            // Cambia de dirección cada 0,05 s (zigzag alrededor de su rumbo).
            mx.v.x = 0.05;
            mx.d = -mx.d;
            p.vel = V2::from_angle(mx.a + mx.d * 0.6).scale(mx.b);
            // Al pasar a menos de 40 px de otro enemigo le salta un arco (50 %; como mucho 2).
            if mx.v.y < 2.0 {
                if let Some(ei) = self.foes_in(p.pos, 40.0).into_iter().find(|&i| !p.hit.contains(&self.enemies[i].id)) {
                    mx.v.y += 1.0;
                    p.hit.push(self.enemies[ei].id);
                    let to = self.enemies[ei].pos;
                    self.fx(FxKind::Line { b: to, w: 1.5 }, p.pos, 0.12, "electric");
                    let raw = Self::elec_raw(&p.c);
                    self.hit(ei, p.dmg * 0.5, &raw, to.sub(p.pos), 0.0);
                }
            }
        }
        p.mx = Some(mx);
        false
    }

    /// Trueno: un rayo cae del cielo sobre el blanco al instante y salta por los empapados.
    fn sky_bolt(&mut self, c: &Rc<Cast>, ei: usize) {
        let at = self.enemies[ei].pos;
        self.fx(FxKind::Line { b: at, w: 3.0 }, V2::new(at.x, at.y - 230.0), 0.24, "electric");
        self.fx(FxKind::Ring { r0: 4.0, r: 26.0 }, at, 0.25, "electric");
        self.hit(ei, c.dmg, c, V2::new(0.0, 1.0), 0.0);
        let raw = Self::elec_raw(c);
        for o in self.foes_in(at, 26.0) {
            if o != ei {
                let d = self.enemies[o].pos.sub(at);
                self.hit(o, c.dmg * 0.4, &raw, d, 0.0);
            }
        }
        if !self.is_wet(ei) {
            return;
        }
        let mut done = vec![self.enemies[ei].id];
        let mut cur = ei;
        for _ in 0..6 {
            let cp = self.enemies[cur].pos;
            let next = self
                .foes_in(cp, 80.0)
                .into_iter()
                .filter(|&o| !done.contains(&self.enemies[o].id) && self.is_wet(o))
                .min_by(|&a, &b| self.enemies[a].pos.sub(cp).len().total_cmp(&self.enemies[b].pos.sub(cp).len()));
            let Some(nx) = next else { break };
            done.push(self.enemies[nx].id);
            let np = self.enemies[nx].pos;
            self.fx(FxKind::Line { b: np, w: 2.0 }, cp, 0.18, "electric");
            self.hit(nx, c.dmg * 0.7, &raw, V2::default(), 0.0);
            cur = nx;
        }
    }

    fn thunder_shock(&mut self, c: &Rc<Cast>) -> bool {
        if c.evolved {
            let pp = self.player.pos;
            // Con lluvia caen 2 más.
            let n = (c.st.count as usize).max(1) + 1 + if self.wx() == Some("rain") { 2 } else { 0 };
            if let Some(first) = self.nearest(pp, 380.0) {
                let fid = self.enemies[first].id;
                let mut list = vec![first];
                list.extend(self.nearest_n(pp, 380.0, n - 1, Some(fid)));
                for ei in list {
                    if ei < self.enemies.len() && self.enemies[ei].hp > 0.0 {
                        self.sky_bolt(c, ei);
                    }
                }
            }
        }
        // Y la chispa de siempre (su familia, en zigzag).
        false
    }

    // ---------------- Chispazo / Campo Eléctrico ----------------

    /// Cada 60 px que andas, una carga (máx 6); descarga todo al tener a alguien cerca.
    fn discharge_tick(&mut self, c: &Cast) {
        let pp = self.player.pos;
        let prev = self.uq.get("dc_px").map(|&x| V2::new(x, self.uq_val("dc_py")));
        self.uq.insert("dc_px", pp.x);
        self.uq.insert("dc_py", pp.y);
        let mut dist = self.uq_val("dc_d") + prev.map_or(0.0, |q| pp.sub(q).len().min(40.0));
        let mut n = self.uq_val("dc_c");
        let cd = (c.st.cd * self.player.cd_mul()).max(if c.st.cd_min > 0.0 { c.st.cd_min } else { 0.05 });
        let per = 60.0 * (cd / 0.45);
        while dist >= per && n < 6.0 {
            dist -= per;
            n += 1.0;
        }
        if n >= 6.0 {
            dist = 0.0;
        }
        self.uq.insert("dc_d", dist);
        self.uq.insert("dc_c", n);
        if n <= 0.0 {
            return;
        }
        let k = ((if c.st.radius > 0.0 { c.st.radius } else { 70.0 }) / 70.0).sqrt();
        let close = self.nearest(pp, 40.0 * k + PLAYER_R).is_some();
        let far = !close && n >= 6.0 && self.nearest(pp, 120.0 * k).is_some();
        if !close && !far {
            return;
        }
        let rc = Rc::new(c.clone());
        self.discharge_at(&rc, n);
        self.uq.insert("dc_c", 0.0);
    }

    fn discharge_at(&mut self, c: &Rc<Cast>, n: f32) {
        let r = (60.0 + 15.0 * n) * ((if c.st.radius > 0.0 { c.st.radius } else { 70.0 }) / 70.0).sqrt();
        let pp = self.player.pos;
        self.fx(FxKind::Ring { r0: PLAYER_R, r }, pp, 0.2, "electric");
        for ei in self.foes_in(pp, r) {
            let d = self.enemies[ei].pos.sub(pp);
            self.hit(ei, c.dmg * n, c, d, 80.0);
            self.para_chance(ei, 0.3);
        }
        if c.evolved {
            // Campo Eléctrico: un campo de 120 px te sigue 6 s (paraliza; tus eléctricos +30 % dentro; no te frenan).
            for f in &mut self.fields {
                if matches!(&f.kind, FieldKind::Mx(m) if m.z.as_ref().is_some_and(|z| z.hook == "efield")) {
                    f.gone = true;
                }
            }
            let r = 120.0 * self.player.area();
            self.zone(c, pp, r, 6.0, 0.0, Zone { every: 0.5, follow: u32::MAX, st: Some((K::Para, 1.2, 0.0)), hook: "efield", ..Zone::of("elec") });
        }
    }

    /// Dentro del Campo Eléctrico, tus golpes eléctricos ×1,3.
    pub(super) fn efield_k(&self, c: &Cast, ei: usize) -> f32 {
        if c.typ != "electric" {
            return 1.0;
        }
        let p = self.enemies[ei].pos;
        let inside = self.fields.iter().any(|f| !f.gone && f.t < f.life && p.sub(f.pos).len() < f.r && matches!(&f.kind, FieldKind::Mx(m) if m.z.as_ref().is_some_and(|z| z.hook == "efield")));
        if inside {
            1.3
        } else {
            1.0
        }
    }

    // ---------------- Rayo / Electrocañón ----------------

    fn thunderbolt(&mut self, c: &Rc<Cast>, target: Option<usize>) -> bool {
        let pp = self.player.pos;
        let Some(start) = target.or_else(|| self.nearest(pp, 520.0)) else { return true };
        // Conductor: por los empapados salta sin límite (160 px); a los secos, los saltos de siempre.
        let mut cur = Some(start);
        let mut from = pp;
        let mut k = 1.0;
        let mut dry = (c.st.count as i32).max(1);
        let mut done: Vec<u32> = vec![];
        let mut total = 0;
        while let Some(ci) = cur {
            if total >= 30 {
                break;
            }
            done.push(self.enemies[ci].id);
            total += 1;
            let wet = self.is_wet(ci);
            let to = self.enemies[ci].pos;
            self.fx(FxKind::Line { b: to, w: if wet { 3.0 } else { 2.0 } }, from, 0.18, "electric");
            self.hit(ci, c.dmg * k, c, to.sub(from), 0.0);
            if !wet {
                dry -= 1;
                k *= 0.85;
            }
            from = to;
            let mut next = None;
            if wet {
                next = self
                    .foes_in(to, 160.0)
                    .into_iter()
                    .filter(|&o| !done.contains(&self.enemies[o].id) && self.is_wet(o))
                    .min_by(|&a, &b| self.enemies[a].pos.sub(to).len().total_cmp(&self.enemies[b].pos.sub(to).len()));
            }
            if next.is_none() && dry > 0 {
                next = self.nearest_skip(to, c.st.radius, &done);
            }
            cur = next;
        }
        if c.evolved {
            // Electrocañón: una bola lenta y grande que paraliza y lanza rayos a los 2 más cercanos.
            let aim = self.player.aim;
            let mut sh = Shot::new(c, pp, V2::from_angle(aim).scale(120.0), (if c.st.radius > 0.0 { c.st.radius } else { 140.0 }) * 2.2 / 120.0);
            sh.r = 14.0;
            sh.pierce = i32::MAX;
            sh.homing = 0.0;
            sh.mx = Some(MxShot { tag: "zcan", a: 0.3, ..Default::default() });
            sh.mx_init = true;
            self.shots.push(sh);
        }
        true
    }

    fn zcan_upd(&mut self, p: &mut Shot) -> bool {
        let Some(mx) = p.mx.as_mut() else { return false };
        mx.a -= DT;
        if mx.a > 0.0 {
            return false;
        }
        mx.a = 0.3;
        let raw = Self::elec_raw(&p.c);
        for ei in self.nearest_n(p.pos, 120.0, 2, None) {
            let to = self.enemies[ei].pos;
            self.fx(FxKind::Line { b: to, w: 2.0 }, p.pos, 0.14, "electric");
            self.hit(ei, p.dmg * 0.35, &raw, to.sub(p.pos), 0.0);
        }
        false
    }

    // ---------------- Onda Trueno / Voltio Cruel ----------------

    /// La zona de Onda Trueno no aturde: paraliza a todos los de dentro (y se contagia); Voltio Cruel, además, un rayo.
    pub(super) fn twave_zone(&mut self, c: &Rc<Cast>, at: V2, r: f32, dmg: f32) {
        if c.evolved {
            let pp = self.player.pos;
            self.fx(FxKind::Line { b: at, w: 4.0 }, pp, 0.3, "electric");
            self.zone(c, pp, 0.0, 2.0, c.dmg * 0.25, Zone { shape: ZShape::Line(pp, at), w: 22.0, every: 0.4, st: Some((K::Para, 2.0, 0.0)), ..Zone::of("elec") });
            self.hit_seg(c, pp, at, 30.0, c.dmg * 0.6, 40.0);
        }
        let stun = if c.st.stun > 0.0 { c.st.stun } else { 1.0 };
        for ei in self.foes_in(at, r) {
            let d = self.enemies[ei].pos.sub(at);
            self.hit(ei, dmg, c, d, 0.0);
            if self.enemies[ei].hp > 0.0 {
                self.st_add(ei, K::Para, 2.5 * stun, 0.0, StO { spread: true, ..Default::default() });
            }
        }
        self.fx(FxKind::Ring { r0: 4.0, r }, at, 0.35, "electric");
    }

    // ---------------- Bola Voltio / Chispa ----------------

    fn electro_tick(&mut self, c: &Cast) {
        self.uq.insert("eb_mv", if self.pl_v > 30.0 { 1.0 } else { 0.0 });
        let _ = c;
    }

    /// Su daño y su tamaño van con tu velocidad al lanzarla (quieto ×0,6, corriendo ×1,3, con pilas hasta ×2).
    fn electro_k(&self) -> f32 {
        if self.uq_val("eb_mv") > 0.0 {
            (1.3 * self.player.spd_mul().max(1.0)).min(2.0)
        } else {
            0.6
        }
    }

    fn eb_upd(&mut self, p: &mut Shot) -> bool {
        let pp = self.player.pos;
        let k = self.electro_k();
        let Some(mx) = p.mx.as_mut() else { return false };
        if mx.a == 0.0 {
            mx.a = k;
            p.dmg *= k;
            p.r = (if p.c.st.size > 0.0 { p.c.st.size } else { 7.0 }) * (0.7 + 0.4 * k);
        }
        if mx.b == 0.0 {
            return false;
        }
        // De vuelta: a ti, y al llegar te carga 2 s.
        let sp = p.vel.len().max(1.0);
        let n = pp.sub(p.pos).norm();
        let kk = (-14.0 * DT).exp();
        let v = V2::new(n.x * sp + (p.vel.x - n.x * sp) * kk, n.y * sp + (p.vel.y - n.y * sp) * kk);
        p.vel = v.scale(sp / v.len().max(1e-3));
        if pp.sub(p.pos).len() < PLAYER_R + 10.0 {
            let c = p.c.clone();
            match self.mx_find3("spark", &c.id) {
                Some(i) => {
                    self.fields[i].t = 0.0;
                }
                None => self.mx_field(&c, "spark", pp, 2.0, PLAYER_R + 6.0, c.dmg * 0.8, MxF::default()),
            }
            return true;
        }
        false
    }

    /// Chispa: cargado, tu contacto daña y paraliza a quien toques.
    pub(super) fn spark_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        if self.player.hp <= 0.0 {
            return true;
        }
        f.pos = self.player.pos;
        let raw = Self::elec_raw(&f.c);
        for ei in self.foes_in(f.pos, f.r) {
            let id = self.enemies[ei].id;
            if mx.log.iter().any(|&(i, t)| i == id && f.t - t < 0.4) {
                continue;
            }
            mx.log.retain(|x| x.0 != id);
            mx.log.push((id, f.t));
            let d = self.enemies[ei].pos.sub(f.pos);
            self.hit(ei, f.dmg, &raw, d, 80.0);
            self.para_chance(ei, 0.3);
        }
        false
    }

    // ---------------- Rayo Carga / Rayo Fusión ----------------

    /// Cada vuelta completa en la que golpea a alguien: +1 pila de at. esp. (máx 3, 6 s). Rayo Fusión: con Fuego
    /// reciente, estalla en las puntas.
    fn charge_beam_tick(&mut self, c: &Cast) {
        let Some((a, t, n)) = self.fields.iter().find(|f| !f.gone && f.c.id == c.id).and_then(|f| match &f.kind {
            FieldKind::Sweep { a, n, .. } => Some((*a, f.t, *n)),
            _ => None,
        }) else {
            return;
        };
        if t < self.uq_val("cb_t") || !self.uq.contains_key("cb_a0") {
            self.uq.insert("cb_a0", a);
            self.uq.insert("cb_hit", 0.0);
        }
        self.uq.insert("cb_t", t);
        if a - self.uq_val("cb_a0") >= TAU {
            self.uq.insert("cb_a0", self.uq_val("cb_a0") + TAU);
            if self.uq_val("cb_hit") > 0.0 {
                self.player.add_buff("satk", 0.1, 6.0, 3, &c.id);
            }
            self.uq.insert("cb_hit", 0.0);
        }
        if c.evolved && self.recent_type("fire", 3.0) {
            let ft = self.uq_val("cb_ft") - DT;
            self.uq.insert("cb_ft", ft);
            if ft <= 0.0 {
                self.uq.insert("cb_ft", 0.25);
                let pp = self.player.pos;
                let raw = Self::elec_raw(c);
                let r = 30.0 * self.player.area();
                for i in 0..n {
                    let q = pp.add_scaled(V2::from_angle(a + i as f32 * TAU / n as f32), c.st.radius);
                    self.area_hit(&raw, q, r, c.dmg * 0.5, 40.0);
                }
            }
        }
    }

    // ---------------- Rueda Aural / Ataque Fulgor ----------------

    /// Cambia de forma en cada rebote: Saciada (Eléctrico) ↔ Hambrienta (Siniestro); el tipo cambia de verdad.
    pub(super) fn aura_flip(&mut self, p: &mut Shot) {
        let Some(mx) = p.mx.as_mut().filter(|m| m.tag == "aw") else { return };
        mx.a = 1.0 - mx.a;
        mx.b += 1.0;
        let form = mx.a;
        let nb = mx.b as i32;
        p.c = p.c.as_type(if form > 0.0 { "dark" } else { "electric" });
        // Ataque Fulgor: cada 3 rebotes, un rayo a cada enemigo de su caja (máx 8).
        if p.c.evolved && nb % 3 == 0 {
            let pp = self.player.pos;
            let raw = Rc::new(Cast { sub: true, ..(*p.c).clone() });
            let mut n = 0;
            for ei in 0..self.enemies.len() {
                let e = &self.enemies[ei];
                if e.hp <= 0.0 || (e.pos.x - pp.x).abs() > 200.0 || (e.pos.y - pp.y).abs() > 200.0 {
                    continue;
                }
                let to = e.pos;
                self.fx(FxKind::Line { b: to, w: 2.0 }, p.pos, 0.16, if form > 0.0 { "dark" } else { "electric" });
                self.hit(ei, p.dmg * 0.6, &raw, V2::default(), 0.0);
                n += 1;
                if n >= 8 {
                    break;
                }
            }
        }
    }

    // ---------------- ganchos del bloque ----------------

    pub(super) fn cast_electrico(&mut self, c: &Rc<Cast>, target: Option<usize>) -> Option<bool> {
        Some(match c.id.as_str() {
            "thunder-shock" => self.thunder_shock(c),
            "discharge" => true,
            "thunderbolt" => self.thunderbolt(c, target),
            _ => return None,
        })
    }

    pub(super) fn electrico_tick(&mut self, c: &Cast) {
        match c.id.as_str() {
            "discharge" => self.discharge_tick(c),
            "electro-ball" => self.electro_tick(c),
            "charge-beam" => self.charge_beam_tick(c),
            _ => {}
        }
    }

    pub(super) fn electrico_shot_upd(&mut self, p: &mut Shot) -> bool {
        match p.mx.as_ref().map(|m| m.tag) {
            Some("zig") => self.zig_upd(p),
            Some("zcan") => self.zcan_upd(p),
            Some("eb") => self.eb_upd(p),
            _ => false,
        }
    }

    pub(super) fn electrico_shot_hit(&mut self, p: &mut Shot, ei: usize) -> bool {
        match p.c.id.as_str() {
            "thunder-shock" => {
                let ch = if p.c.evolved { 0.3 } else { 0.1 };
                self.para_chance(ei, ch);
                true
            }
            "thunderbolt" => {
                if self.enemies[ei].hp > 0.0 {
                    self.st_add(ei, K::Para, 2.0, 0.0, StO::default());
                }
                true
            }
            "electro-ball" => {
                // Chispa: al dejar de rebotar, la bola vuelve a ti.
                if p.c.evolved && p.bounce <= 0 {
                    if let Some(m) = p.mx.as_mut() {
                        m.b = 1.0;
                    }
                    p.pierce = i32::MAX;
                    p.life = p.t + 3.0;
                }
                true
            }
            "aura-wheel" => {
                if p.mx.as_ref().is_some_and(|m| m.a > 0.0) {
                    self.st_stack(ei, K::Vuln, 1, 5, 5.0);
                } else {
                    self.para_chance(ei, 0.2);
                }
                true
            }
            _ => false,
        }
    }

    pub(super) fn electrico_after(&mut self, c: &Cast, ei: usize) {
        match c.id.as_str() {
            "thunder-shock" => self.para_chance(ei, if c.evolved { 0.3 } else { 0.1 }),
            "charge-beam" => {
                self.uq.insert("cb_hit", 1.0);
            }
            _ => {}
        }
    }

    pub(super) fn electrico_k(&self, c: &Cast) -> f32 {
        match c.id.as_str() {
            "charge-beam" if c.evolved && self.recent_type("fire", 3.0) => 2.0,
            _ => 1.0,
        }
    }

    pub(super) fn electrico_looks(&self, f: &Field, mx: &MxF, a: f32, out: &mut Vec<(Look, String, f32)>) {
        if mx.tag == "spark" {
            out.push((Look::Ring { pos: f.pos, r: f.r, w: 2.0 }, "electric".into(), 0.6 * a));
        }
    }

    /// Las cargas de Chispazo alrededor de ti.
    pub(super) fn discharge_looks(&self, out: &mut Vec<(Look, String, f32)>) {
        let n = self.uq_val("dc_c") as i32;
        let pp = self.player.pos;
        for i in 0..n {
            let g = self.time * 4.0 + i as f32 * TAU / 6.0;
            out.push((Look::Disc { pos: V2::new(pp.x + g.cos() * 16.0, pp.y + g.sin() * 10.0 - 12.0), r: 2.0 }, "electric".into(), 0.9));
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
    fn trueno_cae_y_salta_por_empapados() {
        let mut w = mundo_con("thunder-shock", true);
        let a = duro(&mut w, V2::new(100.0, 0.0));
        let b = duro(&mut w, V2::new(400.0, 300.0));
        let c = duro(&mut w, V2::new(160.0, 40.0));
        w.st_add(a, K::Wet, 9.0, 0.0, StO::default());
        w.st_add(c, K::Wet, 9.0, 0.0, StO::default());
        let _ = b;
        pasos(&mut w, 2);
        assert!(dano(&w, a) > 0.0);
        assert!(dano(&w, c) > 0.0);
    }

    #[test]
    fn chispazo_carga_andando() {
        let mut w = mundo_con("discharge", true);
        let a = duro(&mut w, V2::new(0.0, 0.0));
        w.enemies[a].pos = V2::new(2000.0, 0.0);
        for _ in 0..120 {
            w.step(Input { mv: V2::new(1.0, 0.0), ..Default::default() });
        }
        assert!(w.uq_val("dc_c") >= 1.0);
        let pp = w.player.pos;
        w.enemies[a].pos = pp.add_scaled(V2::new(1.0, 0.0), 20.0);
        pasos(&mut w, 2);
        assert!(dano(&w, a) > 0.0);
        assert!(w.fields.iter().any(|f| matches!(&f.kind, FieldKind::Mx(m) if m.z.as_ref().is_some_and(|z| z.hook == "efield"))));
    }

    #[test]
    fn rayo_conductor_y_canon() {
        let mut w = mundo_con("thunderbolt", true);
        let a = duro(&mut w, V2::new(100.0, 0.0));
        pasos(&mut w, 2);
        assert!(dano(&w, a) > 0.0);
        assert!(w.shots.iter().any(|s| s.mx.as_ref().is_some_and(|m| m.tag == "zcan")));
    }

    #[test]
    fn onda_trueno_paraliza() {
        let mut w = mundo_con("thunder-wave", true);
        let a = duro(&mut w, V2::new(100.0, 0.0));
        pasos(&mut w, 40);
        assert!(w.enemies[a].st_has(K::Para));
    }

    #[test]
    fn bola_voltio_vuelve_y_chispa() {
        let mut w = mundo_con("electro-ball", true);
        let a = duro(&mut w, V2::new(80.0, 0.0));
        let mut spark = false;
        for _ in 0..240 {
            // (Con un solo enemigo no rebota: le quitamos los rebotes para que vuelva.)
            for s in w.shots.iter_mut() {
                s.bounce = 0;
            }
            w.step(Input::default());
            spark |= w.fields.iter().any(|f| matches!(&f.kind, FieldKind::Mx(m) if m.tag == "spark"));
        }
        assert!(dano(&w, a) > 0.0);
        assert!(spark);
    }

    #[test]
    fn rayo_carga_pilas() {
        let mut w = mundo_con("charge-beam", false);
        let a = duro(&mut w, V2::new(100.0, 0.0));
        pasos(&mut w, 150);
        assert!(dano(&w, a) > 0.0);
        assert!(w.stacks_of("satk", "charge-beam") > 0);
    }

    #[test]
    fn rueda_aural_cambia_de_forma() {
        let mut w = mundo_con("aura-wheel", true);
        let a = duro(&mut w, V2::new(100.0, 0.0));
        let mut dark = false;
        for _ in 0..200 {
            w.step(Input::default());
            dark |= w.shots.iter().any(|s| s.c.typ == "dark");
        }
        assert!(dark);
        assert!(dano(&w, a) > 0.0);
    }
}
