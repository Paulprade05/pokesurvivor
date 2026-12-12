//! Ataques únicos de tipo Siniestro (combat.js, bloque «mech: siniestro»): Mordisco, Pulso Umbrío, Tinieblas,
//! Golpe Bajo, Tajo Umbrío, Brecha Negra y Paliza.

use super::ataques::{Cast, Field, FieldKind, FxKind, Shot};
use super::estados::{K, StO};
use super::mech::{MxF, MxShot};
use super::*;
use std::rc::Rc;

/// Bit de `FoeShot::flags`: Tinieblas ya lo ha mirado.
pub const F_REV: u8 = 16;

impl World {
    /// Daño tal cual (sin tipos, defensas ni crítico): cuenta como un golpe tuyo (pure3).
    pub(super) fn pure3(&mut self, ei: usize, d: f32, c: &Cast) {
        if d <= 0.0 || self.enemies[ei].hp <= 0.0 {
            return;
        }
        let now = self.time;
        let e = &mut self.enemies[ei];
        let id = e.id;
        hit_enemy(e, d / e.def_k.max(0.01), now, &c.st);
        self.note_dmg(id, d);
        self.last_hit = Some(id);
    }

    /// ¿Prepara un ataque? (embiste, va a estallar, un jefe carga algo o un tirador está a punto de disparar).
    pub(super) fn prepping(&self, ei: usize) -> bool {
        let e = &self.enemies[ei];
        if e.hp <= 0.0 {
            return false;
        }
        let beh = e.fa.behavior.as_str();
        if (beh == "charger" && e.fa.phase == 1) || (beh == "bomber" && e.fa.phase == 3) {
            return true;
        }
        if e.ai.as_ref().is_some_and(|a| a.winding()) {
            return true;
        }
        !e.boss && e.ranged && e.cd < 0.4 && ["ranged", "fan", "beamer", "zoner", "healer", "summoner"].contains(&beh)
    }

    // ---------------- Mordisco / Triturar ----------------

    fn bite(&mut self, c: &Rc<Cast>) -> bool {
        let pp = self.player.pos;
        let aim = self.player.aim;
        let half = c.st.arc.min(TAU) / 2.0;
        let mut g: Option<(usize, f32)> = None;
        for ei in self.foes_in(pp, c.st.radius) {
            let e = &self.enemies[ei];
            let d = e.pos.sub(pp);
            let diff = (d.angle() - aim + PI).rem_euclid(TAU) - PI;
            if e.boss || e.fa.behavior == "thief" || diff.abs() > half {
                continue;
            }
            if g.is_none_or(|b| d.len() < b.1) {
                g = Some((ei, d.len()));
            }
        }
        if let Some((ei, _)) = g {
            let id = self.enemies[ei].id;
            self.mx_field(c, "grab", pp, 0.5, 0.0, c.dmg * 0.5, MxF { ids: vec![id], k: 2, tick: 0.17, ..Default::default() });
        }
        // Y el mordisco de su familia.
        false
    }

    pub(super) fn grab_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        let Some(ei) = self.idx_of(mx.ids[0]) else { return true };
        let pp = self.player.pos;
        let d = V2::from_angle(self.player.aim);
        let k = 1.0 - (-18.0 * DT).exp();
        let e = &mut self.enemies[ei];
        let to = pp.add_scaled(d, PLAYER_R + e.r + 2.0);
        e.pos = V2::new(e.pos.x + (to.x - e.pos.x) * k, e.pos.y + (to.y - e.pos.y) * k);
        e.kv = V2::default();
        f.pos = e.pos;
        mx.tick -= DT;
        if mx.tick <= 0.0 && mx.k > 0 {
            mx.tick += 0.17;
            mx.k -= 1;
            let c = f.c.clone();
            let crunch = c.evolved && c.num("crunch", 0.0) > 0.0;
            self.hit(ei, f.dmg, &c, d, if mx.k == 0 && crunch { 420.0 } else { 0.0 });
        }
        false
    }

    // ---------------- Pulso Umbrío / Alarido ----------------

    fn dark_pulse(&mut self, c: &Rc<Cast>) -> bool {
        let g = self.uq_val("dp_g") + 1.0;
        self.uq.insert("dp_g", g);
        let pp = self.player.pos;
        self.mx_field(c, "dpw", pp, 6.0, 0.0, 0.0, MxF { a: g, ..Default::default() });
        // Y la nova de su familia (cada disparo, de esta oleada: mech_pp no lo sabe, se lo pone pulse_mark).
        false
    }

    /// Cada alcanzado suelta su propio pulso (se contagia, hasta 20 por oleada).
    fn pulse3(&mut self, c: &Rc<Cast>, g: f32, ei: usize, dmg: f32) {
        let id = self.enemies[ei].id;
        let Some(fi) = self.fields.iter().position(|f| !f.gone && f.c.id == c.id && matches!(&f.kind, FieldKind::Mx(m) if m.tag == "dpw" && m.a == g)) else { return };
        if let FieldKind::Mx(m) = &mut self.fields[fi].kind {
            if m.ids.contains(&id) || m.ids.len() >= 20 {
                return;
            }
            m.ids.push(id);
        }
        let at = self.enemies[ei].pos;
        let r = if c.evolved && c.num("shriek", 0.0) > 0.0 { 80.0 } else { 40.0 };
        self.mx_field(c, "dpulse", at, 0.0, r, dmg, MxF { a: g, ..Default::default() });
    }

    fn pulse_hit(&mut self, p: &mut Shot, ei: usize) {
        let c = p.c.clone();
        if self.enemies[ei].hp > 0.0 && self.rng.next_f32() < 0.2 {
            self.interrupt(ei);
        }
        if c.evolved && c.num("shriek", 0.0) > 0.0 && self.enemies[ei].hp > 0.0 {
            self.st_add(ei, K::Atkdown, 4.0, 0.4, StO::default());
        }
        // La oleada: la del último lanzamiento.
        let g = match p.mx.as_mut() {
            Some(m) if m.a > 0.0 => m.a,
            Some(m) => {
                m.a = self.uq_val("dp_g");
                m.a
            }
            None => return,
        };
        self.pulse3(&c, g, ei, p.dmg * 0.15);
    }

    pub(super) fn dpulse_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        if f.t < 0.12 {
            return false;
        }
        let c = f.c.clone();
        let shriek = c.evolved && c.num("shriek", 0.0) > 0.0;
        self.fx(FxKind::Ring { r0: 4.0, r: f.r }, f.pos, 0.28, if shriek { "fairy" } else { "dark" });
        for ei in self.area_hit(&c.sub3(), f.pos, f.r, f.dmg, 0.0) {
            if self.enemies[ei].hp <= 0.0 {
                continue;
            }
            if shriek {
                self.st_add(ei, K::Atkdown, 4.0, 0.4, StO::default());
            }
            self.pulse3(&c, mx.a, ei, f.dmg * 0.75);
        }
        true
    }

    // ---------------- Tinieblas / Pesadilla ----------------

    fn night_shade(&mut self, c: &Rc<Cast>) -> bool {
        let pp = self.player.pos;
        let r = c.st.radius;
        self.fx(FxKind::Ring { r0: r * 0.5, r }, pp, 0.28, "dark");
        self.shade = (0.6, r);
        // Daño fijo: (4 + nivel) × lo que haya subido de nivel el ataque.
        let base = self.datos.mv(&c.id).and_then(|m| m.lvls.first().map(|s| s.dmg)).unwrap_or(c.st.dmg).max(0.01);
        let d = (4.0 + self.player.level as f32) * c.st.dmg / base;
        let now = self.time;
        let dream = c.evolved && c.num("dream", 0.0) > 0.0;
        for ei in self.foes_in(pp, r) {
            self.pure3(ei, d, c);
            if dream && self.enemies[ei].hp > 0.0 {
                self.dream3(ei, c, now);
            }
        }
        true
    }

    /// Pesadilla: a los 2 s dentro se duermen; dormidos, pierden un 3 % de su vida por segundo.
    fn dream3(&mut self, ei: usize, c: &Cast, now: f32) {
        let id = self.enemies[ei].id;
        let (at, t) = self.dream.get(&id).copied().unwrap_or((-1.0, 0.0));
        let dt = if at >= 0.0 { (now - at).min(0.7) } else { 0.0 };
        let t = if at >= 0.0 && now - at < 1.0 { t + dt } else { 0.0 };
        self.dream.insert(id, (now, t));
        if self.dream.len() > 400 {
            self.dream.retain(|_, v| now - v.0 < 2.0);
        }
        if self.enemies[ei].st_has(K::Sleep) {
            let d = self.enemies[ei].hp_max * 0.03 * dt.max(0.3);
            self.pure3(ei, d, c);
            return;
        }
        if t >= 2.0 && !self.enemies[ei].boss {
            self.dream.insert(id, (now, 0.0));
            self.st_add(ei, K::Sleep, 2.0, 0.0, StO::default());
        }
    }

    /// Tinieblas: el 30 % de los disparos que salen dentro de la sombra van hacia atrás.
    pub(super) fn illusion3(&mut self) {
        if self.shade.0 <= 0.0 {
            return;
        }
        self.shade.0 -= DT;
        let (pp, r) = (self.player.pos, self.shade.1);
        for i in 0..self.foe_shots.len() {
            if self.foe_shots[i].flags & F_REV != 0 {
                continue;
            }
            self.foe_shots[i].flags |= F_REV;
            let roll = self.rng.next_f32();
            let s = &mut self.foe_shots[i];
            if s.pos.sub(pp).len() <= r && roll < 0.3 {
                s.vel = s.vel.scale(-1.0);
            }
        }
    }

    // ---------------- Golpe Bajo / Juego Sucio ----------------

    fn sucker_punch(&mut self, c: &Rc<Cast>, target: Option<usize>) -> bool {
        let pp = self.player.pos;
        let n = (c.st.count as usize).max(1);
        let r = 360.0;
        let mut list: Vec<usize> = self.foes_in(pp, r).into_iter().filter(|&i| self.prepping(i)).collect();
        list.sort_by(|&a, &b| self.enemies[a].pos.sub(pp).len().total_cmp(&self.enemies[b].pos.sub(pp).len()));
        list.truncate(n);
        if list.len() < n {
            if let Some(t) = target.filter(|t| !list.contains(t)) {
                list.push(t);
            }
            for e in self.nearest_n(pp, r, n * 2, None) {
                if list.len() < n && !list.contains(&e) {
                    list.push(e);
                }
            }
        }
        let sp = if c.st.speed > 0.0 { c.st.speed } else { 420.0 };
        for (i, &e) in list.iter().enumerate() {
            let a = self.enemies[e].pos.sub(pp).angle() + if i > 0 { self.rand(-0.25, 0.25) } else { 0.0 };
            let mut sh = Shot::new(c, pp.add_scaled(V2::from_angle(a), 4.0), V2::from_angle(a).scale(sp), if c.st.life > 0.0 { c.st.life } else { 1.6 });
            sh.homing = 0.0;
            sh.pierce = 0;
            sh.mx = Some(MxShot { tag: "lock", c: self.enemies[e].id as f32, d: 1.0, ..Default::default() });
            sh.mx_init = true;
            self.shots.push(sh);
        }
        true
    }

    fn sucker_k(&self, c: &Cast, ei: usize) -> f32 {
        let e = &self.enemies[ei];
        let mut k = if self.prepping(ei) {
            2.0
        } else if self.facing(ei) < 0 {
            1.5
        } else {
            1.0
        };
        if c.evolved && c.num("foul", 0.0) > 0.0 {
            k *= if e.boss { 2.5 } else { (e.dmg / 11.0 * if e.elite { 1.35 } else { 1.0 }).clamp(0.8, 2.0) };
        }
        k
    }

    // ---------------- Tajo Umbrío / Lariat Oscuro ----------------

    fn night_slash(&mut self, c: &Rc<Cast>) -> bool {
        let pp = self.player.pos;
        // Te desvaneces: los de cerca te pierden de vista.
        self.hide_t = 0.5;
        self.player.iframe = self.player.iframe.max(0.5);
        for ei in self.foes_in(pp, 170.0) {
            if !self.enemies[ei].boss {
                self.st_add(ei, K::Confuse, 0.5, 0.0, StO::default());
            }
        }
        if c.evolved && c.num("lariat", 0.0) > 0.0 {
            let dur = c.st.count.floor().max(1.0) * 0.13 + 0.1;
            self.mx_field(c, "lariat", pp, dur, c.st.radius, 0.0, MxF::default());
        }
        // Y el giro de su familia.
        false
    }

    pub(super) fn lariat_upd(&mut self, f: &mut Field, _mx: &mut MxF) -> bool {
        let pp = self.player.pos;
        f.pos = pp;
        for ei in self.foes_in(pp, f.r * 1.3) {
            let e = &mut self.enemies[ei];
            if e.boss || e.st_carried() {
                continue;
            }
            let d = pp.sub(e.pos);
            let l = d.len();
            if l < PLAYER_R + e.r {
                continue;
            }
            e.pos = e.pos.add_scaled(d, (l - PLAYER_R - e.r).min(240.0 * DT) / l);
        }
        // Sin escudos: el giro se los quita.
        for ei in self.foes_in(pp, f.r) {
            self.enemies[ei].fa.shield = 0.0;
        }
        false
    }

    // ---------------- Brecha Negra / Calamidad ----------------

    fn dark_void(&mut self, c: &Rc<Cast>) -> bool {
        let hole = c.num("hole", 0.0);
        if c.evolved && hole > 0.0 {
            let at = c.num("delay", 1.2) + 0.25;
            let pp = self.player.pos;
            self.mx_field(c, "bhole", pp, at + hole, 60.0, c.dmg * 0.3, MxF { a: at, ..Default::default() });
        }
        // Y el barrido de su familia.
        false
    }

    pub(super) fn bhole_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        if f.t < mx.a {
            f.pos = self.player.pos;
            return false;
        }
        // Se traga a los dormidos (y a los aturdidos) de alrededor.
        for ei in self.foes_in(f.pos, 260.0) {
            let e = &mut self.enemies[ei];
            if e.boss || e.st_carried() || !(e.st_has(K::Sleep) || e.st.stun_t > 0.0) {
                continue;
            }
            let d = f.pos.sub(e.pos);
            let l = d.len();
            if l < 6.0 {
                continue;
            }
            e.pos = e.pos.add_scaled(d, l.min(200.0 * DT) / l);
        }
        mx.tick -= DT;
        if mx.tick <= 0.0 {
            mx.tick = 0.3;
            let c = f.c.sub3();
            self.area_hit(&c, f.pos, f.r, f.dmg, 0.0);
        }
        false
    }

    // ---------------- Paliza / Cerco Dimensión ----------------

    fn beat_up(&mut self, c: &Rc<Cast>) -> bool {
        let mut types: Vec<String> = vec![];
        for m in &self.player.moves {
            if let Some(d) = self.datos.mv(&m.id) {
                if d.kind != "buff" && !types.contains(&d.typ) {
                    types.push(d.typ.clone());
                }
            }
        }
        if types.is_empty() {
            types.push(c.typ.clone());
        }
        let n = (types.len().clamp(2, 4) as i32 + (c.st.count as i32 - 2).max(0)) as usize;
        let pp = self.player.pos;
        let aim = self.player.aim;
        let portal = c.evolved && c.num("portal", 0.0) > 0.0;
        let near = if portal { self.nearest_n(pp, 300.0, n, None) } else { vec![] };
        let sp = c.st.speed;
        let life = if c.st.dur > 0.0 { c.st.dur } else { 6.0 };
        let r = if c.st.size > 0.0 { c.st.size } else { 9.0 };
        for i in 0..n {
            let t = &types[i % types.len()];
            let a = aim + i as f32 * TAU / n as f32;
            let mut at = V2::new(pp.x + a.cos() * 18.0, pp.y + a.sin() * 14.0);
            let mut tgt = None;
            if !near.is_empty() {
                let e = near[i % near.len()];
                let (ep, er) = (self.enemies[e].pos, self.enemies[e].r);
                at = ep.add_scaled(ep.sub(pp).norm(), er + 16.0);
                tgt = Some(self.enemies[e].id);
                // Cerco Dimensión: sale de un portal por la espalda del enemigo (y el portal se traga sus disparos).
                self.mx_field(c, "portal", at, 2.2, 18.0, 0.0, MxF::default());
            }
            self.fields.push(Field {
                kind: FieldKind::Ally { vel: V2::from_angle(a).scale(sp), tgt, look: 0.0, wa: a, log: vec![] },
                pos: at,
                t: 0.0,
                life,
                r,
                dmg: c.dmg,
                c: Self::beat_as(c, t),
                gone: false,
            });
        }
        // Quedan las últimas `n` copias.
        let mut seen = 0;
        for f in self.fields.iter_mut().rev() {
            if !f.gone && f.c.id == c.id && matches!(f.kind, FieldKind::Ally { .. }) {
                seen += 1;
                if seen > n {
                    f.gone = true;
                }
            }
        }
        self.mx_trim("portal", &c.id, 8);
        true
    }

    /// La Paliza con el tipo t (quemar, envenenar, frenar o empujar según el tipo).
    fn beat_as(c: &Rc<Cast>, t: &str) -> Rc<Cast> {
        if t == c.typ {
            return c.clone();
        }
        let mut x = (**c).clone();
        x.typ = t.to_string();
        x.st.burn = if t == "fire" { 1.0 } else { 0.0 };
        x.st.poison = if t == "poison" { 1.0 } else { 0.0 };
        x.st.slow = if ["ice", "water", "ground", "bug"].contains(&t) { 0.3 } else { 0.0 };
        if ["flying", "rock", "steel", "fighting"].contains(&t) {
            x.st.knock = 80.0;
        }
        Rc::new(x)
    }

    /// Cada copia, con el estado de su tipo.
    fn beat_after(&mut self, c: &Cast, ei: usize) {
        if self.enemies[ei].hp <= 0.0 {
            return;
        }
        match c.typ.as_str() {
            "electric" => {
                self.st_add(ei, K::Para, 1.2, 0.0, StO::default());
            }
            "ghost" => {
                self.st_add(ei, K::Curse, 2.0, 0.0, StO::default());
            }
            "fairy" => {
                self.st_add(ei, K::Atkdown, 2.0, 0.2, StO::default());
            }
            "dark" => {
                self.st_stack(ei, K::Vuln, 1, 5, 4.0);
            }
            "psychic" => {
                self.st_add(ei, K::Confuse, 1.0, 0.0, StO::default());
            }
            "fighting" => {
                self.interrupt(ei);
            }
            "dragon" => {
                if self.rng.next_f32() < 0.25 {
                    let at = self.enemies[ei].pos.sub(self.enemies[ei].kv);
                    self.st_add(ei, K::Fear, 1.0, 0.0, StO { at: Some(at), ..Default::default() });
                }
            }
            "grass" => {
                self.st_add(ei, K::Root, 0.4, 0.0, StO::default());
            }
            _ => {}
        }
    }

    pub(super) fn portal_upd(&mut self, f: &mut Field, _mx: &mut MxF) -> bool {
        self.walls3.push((f.pos, f.r));
        false
    }

    // ---------------- ganchos del bloque ----------------

    pub(super) fn cast_siniestro(&mut self, c: &Rc<Cast>, target: Option<usize>) -> Option<bool> {
        Some(match c.id.as_str() {
            "bite" => self.bite(c),
            "dark-pulse" => self.dark_pulse(c),
            "night-shade" => self.night_shade(c),
            "sucker-punch" => self.sucker_punch(c, target),
            "night-slash" => self.night_slash(c),
            "dark-void" => self.dark_void(c),
            "beat-up" => self.beat_up(c),
            _ => return None,
        })
    }

    pub(super) fn siniestro_k(&self, c: &Cast, ei: usize) -> f32 {
        match c.id.as_str() {
            "sucker-punch" => self.sucker_k(c, ei),
            "night-slash" if c.evolved && c.num("lariat", 0.0) > 0.0 => {
                let t = self.datos.type_mult(&c.typ, &self.enemies[ei].types);
                if t > 0.0 && t < 1.0 {
                    1.0 / t
                } else {
                    1.0
                }
            }
            _ => 1.0,
        }
    }

    /// Tajo Umbrío: escondido, crítico a los que no te miran.
    pub(super) fn siniestro_crit(&self, c: &Cast, ei: usize) -> f32 {
        if c.id == "night-slash" && self.hide_t > 0.0 && !self.enemies[ei].boss && self.facing(ei) <= 0 {
            1.0
        } else {
            0.0
        }
    }

    pub(super) fn siniestro_after(&mut self, c: &Cast, ei: usize) {
        match c.id.as_str() {
            "bite" => {
                self.interrupt(ei);
                if c.evolved && c.num("crunch", 0.0) > 0.0 && self.enemies[ei].hp > 0.0 {
                    self.st_stack(ei, K::Vuln, 1, 5, 5.0);
                }
            }
            "beat-up" => self.beat_after(c, ei),
            _ => {}
        }
    }

    pub(super) fn siniestro_shot_hit(&mut self, p: &mut Shot, ei: usize) -> bool {
        match p.c.id.as_str() {
            "dark-pulse" => self.pulse_hit(p, ei),
            "sucker-punch" => {
                if self.prepping(ei) {
                    self.interrupt(ei);
                }
            }
            _ => return false,
        }
        true
    }

    pub(super) fn siniestro_looks(&self, f: &Field, mx: &MxF, out: &mut Vec<(super::ataques::Look, String, f32)>) {
        use super::ataques::Look;
        match mx.tag {
            "bhole" if f.t >= mx.a => {
                let a = ((f.life - f.t) * 3.0).min((f.t - mx.a) * 6.0).clamp(0.0, 1.0);
                out.push((Look::Disc { pos: f.pos, r: f.r * 1.4 }, String::new(), 0.35 * a));
                out.push((Look::Disc { pos: V2::new(f.pos.x, f.pos.y - 24.0), r: f.r * 0.35 }, String::new(), a));
                out.push((Look::Arc { pos: V2::new(f.pos.x, f.pos.y - 24.0), r: f.r * 0.37, dir: self.time * 4.0 + 2.25, arc: 4.5 }, "ghost".into(), a));
            }
            "portal" => {
                let a = ((f.life - f.t) * 3.0).min(f.t * 6.0).clamp(0.0, 1.0);
                out.push((Look::Ring { pos: V2::new(f.pos.x, f.pos.y - 10.0), r: f.r, w: 3.0 }, "electric".into(), a));
                out.push((Look::Disc { pos: V2::new(f.pos.x, f.pos.y - 10.0), r: f.r - 2.0 }, "ghost".into(), 0.35 * a));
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
    fn mordisco_arrastra() {
        let mut w = mundo_con("bite", true);
        let a = pon(&mut w, V2::new(40.0, 0.0));
        pasos(&mut w, 2);
        w.player.moves[0].cd = 99.0;
        pasos(&mut w, 30);
        assert!(dano(&w, a) > 0.0);
        assert!(w.enemies[a].st_has(K::Vuln));
    }

    #[test]
    fn pulso_umbrio_contagia() {
        let mut w = mundo_con("dark-pulse", false);
        pon(&mut w, V2::new(60.0, 0.0));
        let b = pon(&mut w, V2::new(85.0, 10.0));
        let mut ok = false;
        for _ in 0..60 {
            w.step(Input::default());
            ok |= w.fields.iter().any(|f| matches!(&f.kind, FieldKind::Mx(m) if m.tag == "dpulse"));
        }
        assert!(ok);
        assert!(dano(&w, b) > 0.0);
    }

    #[test]
    fn tinieblas_dano_fijo_y_pesadilla() {
        let mut w = mundo_con("night-shade", true);
        let a = pon(&mut w, V2::new(40.0, 0.0));
        let mut slept = false;
        for _ in 0..300 {
            w.step(Input::default());
            slept |= w.enemies[a].st_has(K::Sleep);
        }
        assert!(dano(&w, a) > 0.0);
        assert!(slept);
    }

    #[test]
    fn golpe_bajo_al_que_prepara() {
        let mut w = mundo_con("sucker-punch", true);
        let a = pon(&mut w, V2::new(100.0, 0.0));
        pasos(&mut w, 30);
        assert!(dano(&w, a) > 0.0);
    }

    #[test]
    fn tajo_umbrio_esconde() {
        let mut w = mundo_con("night-slash", true);
        let a = pon(&mut w, V2::new(40.0, 0.0));
        pasos(&mut w, 2);
        assert!(w.hide_t > 0.0);
        pasos(&mut w, 20);
        assert!(dano(&w, a) > 0.0);
    }

    #[test]
    fn calamidad_agujero_negro() {
        let mut w = mundo_con("dark-void", true);
        let a = pon(&mut w, V2::new(60.0, 0.0));
        // El barrido sólo sale con 4 enemigos en pantalla.
        for i in 0..3 {
            pon(&mut w, V2::new(-80.0, 30.0 * i as f32));
        }
        pasos(&mut w, 120);
        assert!(dano(&w, a) > 0.0);
        assert!(w.fields.iter().any(|f| matches!(&f.kind, FieldKind::Mx(m) if m.tag == "bhole")));
    }

    #[test]
    fn paliza_copias_y_portales() {
        let mut w = mundo_con("beat-up", true);
        let a = pon(&mut w, V2::new(100.0, 0.0));
        pasos(&mut w, 120);
        assert!(dano(&w, a) > 0.0);
        assert!(w.walls3.len() > 0 || w.fields.iter().any(|f| matches!(&f.kind, FieldKind::Mx(m) if m.tag == "portal")));
    }
}
