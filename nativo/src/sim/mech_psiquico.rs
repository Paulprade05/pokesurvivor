//! Ataques únicos de tipo Psíquico (combat.js, bloque «Psíquico»): Confusión, Psicorrayo, Psíquico, Psicocorte,
//! Paranormal, Bola Neblina, Géiser Fotónico y Campo Psíquico.

use super::ataques::{Cast, Field, FieldKind, FxKind, Shot};
use super::estados::{K, StO};
use super::mech::{MxF, MxShot, F_MIST, F_TERRAIN};
use super::*;
use std::rc::Rc;

impl World {
    /// Psicorrayo: se tuerce a mitad de camino (dos tramos) y confunde. Premonición: un ojo en cada tocado y, a los
    /// 2 s, un pilar.
    pub(super) fn psybeam(&mut self, c: &Rc<Cast>) -> bool {
        let pp = self.player.pos;
        let w = c.st.width.max(8.0);
        let r = c.st.radius.max(60.0);
        let a1 = self.player.aim;
        let l1 = self.ray_len(pp, a1, r * 0.5);
        let b = pp.add_scaled(V2::from_angle(a1), l1);
        let a2 = a1 + (self.rng.next_f32() * 2.0 - 1.0) * c.num("refr", 0.6);
        let l2 = if l1 < r * 0.5 - 4.0 { 0.0 } else { self.ray_len(b, a2, r - l1) };
        let e = b.add_scaled(V2::from_angle(a2), l2);
        self.fx(FxKind::Line { b, w }, pp, 0.2, &c.typ);
        if l2 > 0.0 {
            self.fx(FxKind::Line { b: e, w: w * 0.85 }, b, 0.2, "psychic");
        }
        let mut list: Vec<usize> = vec![];
        for (x0, x1) in [(pp, b), (b, e)] {
            if x1.sub(x0).len() < 2.0 {
                continue;
            }
            for ei in self.on_seg(x0, x1, w) {
                if !list.contains(&ei) {
                    list.push(ei);
                }
            }
        }
        let dir = V2::from_angle(a1);
        for &ei in &list {
            self.hit(ei, c.dmg, c, dir, 0.0);
            if self.enemies[ei].hp > 0.0 {
                self.confuse_on(ei, c, 0.2, 1.5);
            }
        }
        if c.evolved && !list.is_empty() {
            let ids = list.iter().take(16).map(|&i| self.enemies[i].id).collect();
            self.mx_field(c, "eye", pp, 2.4, 0.0, c.dmg * 2.5, MxF { ids, ..Default::default() });
        }
        true
    }

    pub(super) fn eye_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        if !mx.done && f.t >= 2.0 {
            mx.done = true;
            let c = f.c.clone();
            for id in mx.ids.clone() {
                if let Some(ei) = self.idx_of(id) {
                    let p = self.enemies[ei].pos;
                    self.fx_ring(p, 30.0, "psychic");
                    self.hit(ei, f.dmg, &c, V2::new(0.0, -1.0), 0.0);
                }
            }
        }
        false
    }

    /// Psíquico: levanta a los más cercanos y los lanza contra otros. Vasta Fuerza: toda la pantalla, al suelo.
    pub(super) fn psychic_tk(&mut self, c: &Rc<Cast>) -> bool {
        let pp = self.player.pos;
        let all = c.evolved;
        let range = 260.0 * (c.st.size.max(1.0) / 7.0);
        let mut near: Vec<usize> = if all {
            (0..self.enemies.len())
                .filter(|&i| {
                    let e = &self.enemies[i];
                    e.hp > 0.0 && (e.pos.x - pp.x).abs() <= 400.0 && (e.pos.y - pp.y).abs() <= 260.0
                })
                .collect()
        } else {
            self.foes_in(pp, range)
        };
        near.sort_by(|&a, &b| self.enemies[a].pos.sub(pp).len().total_cmp(&self.enemies[b].pos.sub(pp).len()));
        let n = if all { 40 } else { (c.st.count as usize).max(1) };
        let (mut list, mut bigs) = (vec![], vec![]);
        for ei in near {
            let e = &self.enemies[ei];
            if e.boss || e.fa.behavior == "thief" || e.fa.behavior == "stampede" {
                if bigs.len() < 3 {
                    bigs.push(ei);
                }
                continue;
            }
            if list.len() < n {
                list.push(ei);
            }
        }
        if list.is_empty() && bigs.is_empty() {
            return true;
        }
        let up = if all { 1.0 } else { c.num("lift", 0.6) };
        for &ei in &list {
            self.st_add(ei, K::Air, up + 0.3, 0.0, StO { h: Some(if all { 34.0 } else { 26.0 }), ..Default::default() });
        }
        self.fx(FxKind::Ring { r0: PLAYER_R, r: if all { 280.0 } else { range * 0.6 } }, pp, 0.4, &c.typ);
        for &ei in &bigs {
            self.hit(ei, c.dmg * if all { 2.2 } else { 1.6 }, c, V2::new(0.0, -1.0), 0.0);
            self.enemies[ei].apply_stun(0.2 * 0.35);
        }
        let ids = list.iter().map(|&i| self.enemies[i].id).collect();
        self.mx_field(c, "tk", pp, up + 0.6, 0.0, c.dmg, MxF { ids, a: up, done: false, ..Default::default() });
        true
    }

    pub(super) fn tk_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        let all = f.c.evolved;
        let up = mx.a;
        if !mx.done && f.t >= up {
            mx.done = true;
            for &id in &mx.ids {
                let Some(ei) = self.idx_of(id) else { continue };
                if all {
                    mx.pairs.push((id, None));
                    continue;
                }
                // Contra el enemigo más cercano a él (que no esté también en el aire).
                let o = self.nearest_skip(self.enemies[ei].pos, 220.0, &mx.ids);
                mx.pairs.push((id, o.map(|j| self.enemies[j].id)));
                if let Some(j) = o {
                    let to = self.enemies[j].pos;
                    if let Some(a) = self.enemies[ei].sts.as_mut().and_then(|s| s.get_mut(K::Air)) {
                        a.to = Some(to);
                        a.t = 0.22;
                    }
                }
            }
        }
        if mx.done && !mx.done2 && f.t >= up + if all { 0.05 } else { 0.22 } {
            mx.done2 = true;
            let c = f.c.clone();
            for (id, o) in mx.pairs.clone() {
                let Some(ei) = self.idx_of(id) else { continue };
                let k = if all && self.in_terrain(self.enemies[ei].pos) { 2.0 } else { 1.0 };
                if let Some(a) = self.enemies[ei].sts.as_mut().and_then(|s| s.get_mut(K::Air)) {
                    a.t = 0.01; // cae ya
                }
                let p = self.enemies[ei].pos;
                self.fx_ring(p, self.enemies[ei].r * 2.2, "psychic");
                self.hit(ei, f.dmg * k * if o.is_some() || all { 1.0 } else { 1.2 }, &c, V2::new(0.0, 1.0), 0.0);
                if let Some(j) = o.and_then(|o| self.idx_of(o)) {
                    let d = self.enemies[j].pos.sub(p);
                    self.hit(j, f.dmg, &c, d, 80.0);
                }
            }
        }
        false
    }

    /// ¿Está p dentro de un Campo Psíquico?
    fn in_terrain(&self, p: V2) -> bool {
        self.fields.iter().any(|f| f.c.id == "psychic-terrain" && matches!(f.kind, FieldKind::Puddle { .. }) && f.pos.sub(p).len() < f.r)
    }

    /// Psicocorte: péndulo (delante, a través de ti, detrás y vuelta). Psicocolmillo: rompe escudos y muerde.
    pub(super) fn psycho_cut(&mut self, c: &Rc<Cast>) -> bool {
        let pp = self.player.pos;
        let n = (c.st.count as i32).max(1);
        let sp = if c.st.spread > 0.0 { c.st.spread } else { 0.6 };
        let amp = if c.st.radius > 0.0 { c.st.radius } else { 200.0 };
        let per = 1.6 * (amp / 200.0) / self.player.pspd_k();
        for i in 0..n {
            let a = self.player.aim + if n == 1 { 0.0 } else { (i as f32 / (n - 1) as f32 - 0.5) * sp * (n.min(3) as f32) };
            let mut s = Shot::new(c, pp, V2::from_angle(a), per);
            s.pierce = 999;
            s.air = true;
            s.mx = Some(MxShot { tag: "pend", a, b: amp, c: per, d: 1.0, ..Default::default() });
            s.mx_init = true;
            self.shots.push(s);
        }
        true
    }

    /// Péndulo: una vuelta entera de seno alrededor de ti; en cada extremo puede volver a golpear.
    pub(super) fn pend_upd(&mut self, p: &mut Shot) -> bool {
        let o = self.player.pos;
        let Some(mx) = p.mx.as_mut() else { return false };
        let (pa, amp, per) = (mx.a, mx.b, mx.c);
        let w = TAU / per.max(0.05);
        let s = amp * (w * p.t).sin();
        let v = amp * w * (w * p.t).cos();
        p.pos = V2::new(o.x + pa.cos() * s, o.y + pa.sin() * s * 0.9);
        p.vel = V2::new(pa.cos() * v, pa.sin() * v * 0.9);
        let cc = if v >= 0.0 { 1.0 } else { -1.0 };
        if cc != mx.d {
            mx.d = cc;
            p.hit.clear();
            let c = p.c.clone();
            if c.evolved {
                let (pos, d) = (p.pos, p.dmg);
                self.hit_seg(&c.sub3(), o, pos, 30.0, d * 0.8, 0.0);
            }
        }
        false
    }

    /// Paranormal: teletransporta lejos a los tocados y los aturde. Psicoonda: los junta delante y estalla.
    pub(super) fn extrasensory(&mut self, c: &Rc<Cast>) -> bool {
        let pp = self.player.pos;
        let r = c.st.radius.max(40.0);
        self.fx(FxKind::Ring { r0: PLAYER_R, r }, pp, 0.35, &c.typ);
        let far = (if c.st.knock > 0.0 { c.st.knock } else { 320.0 }) / 320.0;
        let mut at = pp;
        if c.evolved {
            let aim = self.player.aim;
            let l = self.ray_len(pp, aim, 150.0);
            at = pp.add_scaled(V2::from_angle(aim), l);
        }
        for ei in self.foes_in(pp, r) {
            let d = self.enemies[ei].pos.sub(pp);
            self.hit(ei, c.dmg, c, d, 0.0);
            if self.enemies[ei].hp <= 0.0 {
                continue;
            }
            let big = self.enemies[ei].boss;
            let thief = self.enemies[ei].fa.behavior == "thief";
            if !big && !thief {
                let to = if c.evolved {
                    V2::new(at.x + self.rand(-18.0, 18.0), at.y + self.rand(-14.0, 14.0))
                } else {
                    let a = self.rand(0.0, TAU);
                    let dd = self.rand(160.0, 220.0) * far;
                    V2::new(pp.x + a.cos() * dd, pp.y + a.sin() * dd * 0.8)
                };
                self.tp_enemy(ei, to);
                let (p, er) = (self.enemies[ei].pos, self.enemies[ei].r);
                self.fx_ring(p, er * 2.0, "psychic");
            }
            let st = if c.st.stun > 0.0 { c.st.stun } else { 0.3 };
            self.enemies[ei].apply_stun(st * if big { 0.35 } else { 1.0 });
        }
        if c.evolved {
            self.mx_field(c, "wave", at, 0.6, 70.0, c.dmg, MxF::default());
        }
        true
    }

    pub(super) fn esp_wave_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        if !mx.done && f.t >= 0.25 {
            mx.done = true;
            let c = f.c.clone();
            self.fx(FxKind::Ring { r0: 6.0, r: 70.0 }, f.pos, 0.35, "psychic");
            self.area_hit(&c, f.pos, 70.0, f.dmg, 120.0);
        }
        false
    }

    /// Bola Neblina: deja niebla (te pierden y fallan sus disparos). Resplandor: la niebla destella y debilita.
    pub(super) fn mist_at(&mut self, c: &Rc<Cast>, at: V2) {
        let (m0, m1) = (c.arr("mist", 0, 60.0), c.arr("mist", 1, 3.0));
        let life = m1 * self.player.dur_k();
        // Encima de una que ya hay: la alarga (no se apilan).
        for f in self.fields.iter_mut() {
            if !f.gone && f.c.id == c.id && matches!(&f.kind, FieldKind::Mx(m) if m.tag == "mist") && f.pos.sub(at).len() < f.r * 0.6 {
                f.life = f.life.max(f.t + life);
                return;
            }
        }
        let r = m0 * self.player.area();
        self.mx_field(c, "mist", at, life, r, c.dmg * 0.15, MxF { a: 0.5, ..Default::default() });
        self.mx_trim("mist", &c.id, 4);
    }

    pub(super) fn mist_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        mx.tick -= DT;
        if mx.tick <= 0.0 {
            mx.tick = 0.25;
            for ei in self.foes_in(f.pos, f.r) {
                if self.st_add(ei, K::Lost, 0.6, 0.0, StO::default()) {
                    let g = V2::new(f.pos.x + self.rand(-f.r, f.r), f.pos.y + self.rand(-f.r, f.r) * 0.6);
                    if let Some(x) = self.enemies[ei].sts.as_mut().and_then(|s| s.get_mut(K::Lost)) {
                        x.goal.get_or_insert(g);
                    }
                }
            }
            // Los disparos enemigos que salen de dentro, desviados (una vez cada uno).
            for i in 0..self.foe_shots.len() {
                let a = self.rand(-0.7, 0.7);
                let s = &mut self.foe_shots[i];
                if s.flags & F_MIST != 0 || s.pos.sub(f.pos).len() > f.r {
                    continue;
                }
                s.flags |= F_MIST;
                let (cs, sn) = (a.cos(), a.sin());
                s.vel = V2::new(s.vel.x * cs - s.vel.y * sn, s.vel.x * sn + s.vel.y * cs);
            }
        }
        if f.c.evolved {
            mx.a -= DT;
            if mx.a <= 0.0 {
                mx.a = 0.5;
                for ei in self.foes_in(f.pos, f.r) {
                    self.st_stack(ei, K::Vuln, 1, 5, 4.0);
                }
                let c = f.c.clone();
                self.area_hit(&c, f.pos, f.r, f.dmg, 0.0);
            }
        }
        false
    }

    /// Géiser Fotónico: un pilar que se ensancha en cada golpe y al final deslumbra. Psicoataque: persigue.
    pub(super) fn photon_geyser(&mut self, c: &Rc<Cast>, target: Option<usize>) -> bool {
        let pp = self.player.pos;
        let reach = if c.st.range > 0.0 { c.st.range } else { 260.0 };
        let tg = target.or_else(|| self.nearest(pp, reach));
        let at = tg.map(|t| self.enemies[t].pos).unwrap_or(pp.add_scaled(V2::from_angle(self.player.aim), 140.0));
        let n = (c.st.count as i32).max(1);
        let w = c.st.width.max(10.0);
        let pts = (0..n)
            .map(|i| {
                let off = if i == 0 { 0.0 } else { (if i % 2 == 1 { 1.0 } else { -1.0 }) * (w + 12.0) * ((i + 1) / 2) as f32 };
                (V2::new(at.x + off, at.y), 0.0)
            })
            .collect();
        let hl = c.st.life.max(0.25);
        self.mx_field(c, "gey", at, hl + 0.15, 0.0, c.dmg, MxF { pts, a: w * 0.55, b: w * 1.65, k: 0, tick: hl, ..Default::default() });
        true
    }

    pub(super) fn geyser_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        let hl = mx.tick;
        let c = f.c.clone();
        let hh = c.st.height.max(120.0) / 2.0;
        while (mx.k as f32) * 0.25 < hl && f.t >= mx.k as f32 * 0.25 {
            mx.k += 1;
            let w = mx.a + (mx.b - mx.a) * (((mx.k - 1) as f32 * 0.25) / (hl.min(0.6) - 0.25).max(0.25)).min(1.0);
            for j in 0..mx.pts.len() {
                let mut p = mx.pts[j].0;
                // Psicoataque: el pilar va 40 px hacia el enemigo más cercano en cada golpe.
                if c.evolved && mx.k > 1 {
                    if let Some(e) = self.nearest(p, 260.0) {
                        let d = self.enemies[e].pos.sub(p);
                        let s = d.len().min(40.0);
                        if d.len() > 1.0 {
                            p = p.add_scaled(d.norm(), s);
                        }
                    }
                }
                mx.pts[j] = (p, w);
                // El pilar va de p hacia arriba: golpea lo que esté a ±hh de su base.
                for ei in 0..self.enemies.len() {
                    let e = &self.enemies[ei];
                    if e.hp <= 0.0 || (e.pos.x - p.x).abs() > w / 2.0 + e.r || (e.pos.y - p.y).abs() > hh {
                        continue;
                    }
                    self.hit(ei, f.dmg, &c, V2::new(0.0, -1.0), 0.0);
                }
            }
        }
        if !mx.done && f.t >= hl {
            // Destello final: confunde a los de alrededor.
            mx.done = true;
            for (p, _) in mx.pts.clone() {
                self.fx(FxKind::Ring { r0: 6.0, r: 70.0 }, p, 0.3, "electric");
                for ei in self.foes_in(p, 70.0) {
                    self.st_add(ei, K::Confuse, 1.0, 0.0, StO::default());
                }
            }
        }
        false
    }

    /// Campo Psíquico: tus disparos lo cruzan más rápidos y fuertes; los enemigos y los suyos, lentos.
    /// Onda Mental: late cada segundo. (Fundirse dos campos que se tocan: aún no.)
    pub(super) fn terrain_upd(&mut self, f: &mut Field) {
        let r2 = f.r * f.r;
        let inside = |p: V2| {
            let (dx, dy) = (p.x - f.pos.x, (p.y - f.pos.y) / 0.62);
            dx * dx + dy * dy <= r2
        };
        for s in self.shots.iter_mut() {
            if s.orb.is_some() || s.ricochet || s.flags & F_TERRAIN != 0 || !inside(s.pos) {
                continue;
            }
            s.flags |= F_TERRAIN;
            s.vel = s.vel.scale(1.2);
            s.dmg *= 1.3;
        }
        for s in self.foe_shots.iter_mut() {
            if s.flags & F_TERRAIN != 0 || !inside(s.pos) {
                continue;
            }
            s.flags |= F_TERRAIN;
            s.vel = s.vel.scale(0.65);
        }
        if f.c.evolved && (f.t - DT).floor() != f.t.floor() {
            let c = f.c.clone();
            self.fx(FxKind::Ring { r0: 6.0, r: f.r * 1.3 }, f.pos, 0.45, "psychic");
            self.area_hit(&c, f.pos, f.r * 1.3, f.dmg * 1.6, 0.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::mech::prueba::*;
    use super::*;

    #[test]
    fn psicorrayo_y_premonicion() {
        let mut w = mundo_con("psybeam", true);
        let a = pon(&mut w, V2::new(60.0, 0.0));
        pasos(&mut w, 2);
        let d1 = dano(&w, a);
        assert!(d1 > 0.0);
        assert!(w.fields.iter().any(|f| matches!(&f.kind, FieldKind::Mx(m) if m.tag == "eye")));
        w.player.moves[0].cd = 99.0;
        pasos(&mut w, 125);
        assert!(dano(&w, a) > d1 * 2.0, "el pilar de Premonición pega fuerte");
    }

    #[test]
    fn psiquico_levanta_y_lanza_contra_otro() {
        let mut w = mundo_con("psychic", false);
        let a = pon(&mut w, V2::new(100.0, 0.0));
        let b = pon(&mut w, V2::new(300.0, 0.0));
        pasos(&mut w, 2);
        assert!(w.enemies[a].st_has(K::Air));
        w.player.moves[0].cd = 99.0;
        pasos(&mut w, 60);
        assert!(dano(&w, a) > 0.0 && dano(&w, b) > 0.0, "{} {}", dano(&w, a), dano(&w, b));
        assert!(w.enemies[a].pos.x > 200.0, "voló hacia el otro");
    }

    #[test]
    fn psicocorte_va_y_vuelve() {
        let mut w = mundo_con("psycho-cut", false);
        pon(&mut w, V2::new(100.0, 0.0));
        pasos(&mut w, 2);
        let s = w.shots.iter().find(|s| s.mx.as_ref().is_some_and(|m| m.tag == "pend")).expect("péndulo");
        let per = s.life;
        w.player.moves[0].cd = 99.0;
        let mut far: f32 = 0.0;
        for _ in 0..((per / DT) as usize - 2) {
            w.step(Input::default());
            if let Some(s) = w.shots.first() {
                far = far.max(s.pos.sub(w.player.pos).len());
            }
        }
        assert!(far > 150.0);
        assert!(w.shots.first().is_some_and(|s| s.pos.sub(w.player.pos).len() < 40.0), "vuelve a ti");
    }

    #[test]
    fn paranormal_teletransporta() {
        let mut w = mundo_con("extrasensory", false);
        let a = pon(&mut w, V2::new(40.0, 0.0));
        pasos(&mut w, 2);
        assert!(dano(&w, a) > 0.0);
        assert!(w.enemies[a].pos.len() > 120.0, "se lo lleva lejos");
    }

    #[test]
    fn confusion_confunde_y_psicocarga_hace_marionetas() {
        let mut w = mundo_con("confusion", true);
        let a = pon(&mut w, V2::new(80.0, 0.0));
        pon(&mut w, V2::new(80.0, 40.0));
        w.st_add(a, K::Confuse, 5.0, 0.0, StO::default());
        for _ in 0..60 {
            w.step(Input::default());
            if w.enemies[a].st_has(K::Control) {
                return;
            }
        }
        panic!("el confuso tocado debía volverse marioneta");
    }

    #[test]
    fn bola_neblina_deja_niebla() {
        let mut w = mundo_con("mist-ball", false);
        let a = pon(&mut w, V2::new(80.0, 0.0));
        let mut ok = false;
        for _ in 0..90 {
            w.step(Input::default());
            if w.enemies[a].st_has(K::Lost) {
                ok = true;
                break;
            }
        }
        assert!(ok, "en la niebla te pierden");
    }

    #[test]
    fn geiser_pega_varias_veces_y_deslumbra() {
        let mut w = mundo_con("photon-geyser", false);
        let a = pon(&mut w, V2::new(100.0, 0.0));
        pasos(&mut w, 2);
        let d1 = dano(&w, a);
        w.player.moves[0].cd = 99.0;
        pasos(&mut w, 40);
        assert!(dano(&w, a) > d1 * 1.5);
        assert!(w.enemies[a].st_has(K::Confuse));
    }

    #[test]
    fn campo_psiquico_acelera_tus_disparos() {
        let mut w = mundo_con("psychic-terrain", false);
        pon(&mut w, V2::new(60.0, 0.0));
        let charco = |w: &World| w.fields.iter().position(|f| f.c.id == "psychic-terrain" && matches!(f.kind, FieldKind::Puddle { .. }));
        for _ in 0..120 {
            if charco(&w).is_some() {
                break;
            }
            w.step(Input::default());
        }
        let f = &w.fields[charco(&w).expect("sale el campo")];
        let c = f.c.clone();
        let at = f.pos;
        let mut s = Shot::new(&c, at, V2::new(100.0, 0.0), 2.0);
        s.pierce = 999;
        w.shots.push(s);
        pasos(&mut w, 2);
        assert!(w.shots.iter().any(|s| s.flags & F_TERRAIN != 0 && s.vel.x > 110.0));
    }
}
