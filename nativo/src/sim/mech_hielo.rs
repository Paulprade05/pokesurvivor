//! Ataques únicos de Hielo (combat.js «mech: hielo»): Rayo Hielo, Nieve Polvo, Granizo, Canto Helado,
//! Liofilización, Chuzos y Rayo Aurora, con sus evoluciones.

use super::ataques::{in_arc, Cast, Field, FieldKind, FxKind, Look};
use super::estados::{K, StO};
use super::mech::MxF;
use super::mech_zona::{ZShape, Zone};
use super::*;
use std::rc::Rc;

impl World {
    /// El mismo ataque como golpe de hielo sin ganchos (ICE_RAW).
    fn ice_raw(c: &Cast) -> Rc<Cast> {
        Rc::new(Cast { typ: "ice".into(), sub: true, ..c.clone() })
    }

    fn chill(&mut self, ei: usize, n: f32) {
        if ei < self.enemies.len() && self.enemies[ei].hp > 0.0 {
            self.st_add(ei, K::Chill, 3.0, n, StO::default());
        }
    }

    pub(super) fn cast_hielo(&mut self, c: &Rc<Cast>, target: Option<usize>) -> Option<bool> {
        let _ = target;
        match c.id.as_str() {
            "ice-beam" => Some(self.ice_beam(c)),
            "hail" => Some(self.hail(c)),
            "ice-shard" => Some(self.ice_shard(c)),
            "icicle-crash" if c.evolved => Some(self.glacial_lance(c)),
            _ => None,
        }
    }

    // ---------------- Rayo Hielo / Ventisca ----------------

    fn ice_beam(&mut self, c: &Rc<Cast>) -> bool {
        // Deja una franja de hielo 3 s: los enemigos resbalan y cogen frío.
        let pp = self.player.pos;
        let aim = self.player.aim;
        let d = V2::from_angle(aim);
        let len = self.ray_len(pp, aim, c.st.radius);
        let (a, b) = (pp.add_scaled(d, 12.0), pp.add_scaled(d, len));
        self.zone(c, pp, 0.0, 3.0, 0.0, Zone { shape: ZShape::Line(a, b), w: c.st.width * 0.9, every: 0.5, slow: 0.2, hook: "slip", ..Zone::of("ice") });
        if c.evolved {
            // Ventisca: el rayo se abre en un cono de ventisca que avanza.
            let r = (if c.st.radius > 0.0 { c.st.radius } else { 220.0 }) * 0.68;
            self.mx_field(c, "bliz", pp, 0.75, 10.0, c.dmg, MxF { a: aim, b: r, ..Default::default() });
        }
        // Y el rayo de siempre (su familia).
        false
    }

    fn bliz_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        const HALF: f32 = 0.873;
        f.r = mx.b.min(10.0 + mx.b * f.t / 0.6);
        let dir = V2::from_angle(mx.a);
        for ei in self.foes_in(f.pos, f.r) {
            let (id, p) = (self.enemies[ei].id, self.enemies[ei].pos);
            if mx.ids.contains(&id) || !in_arc(f.pos, p, mx.a, HALF) {
                continue;
            }
            mx.ids.push(id);
            let c = f.c.clone();
            self.hit(ei, f.dmg, &c, dir, 60.0);
            self.chill(ei, 1.0);
        }
        false
    }

    // ---------------- Nieve Polvo / Viento Hielo ----------------

    fn powder_tick(&mut self, c: &Cast) {
        if !c.evolved {
            return;
        }
        let g = self.uq.get("ps_gust").copied().unwrap_or(0.8) - DT;
        if g > 0.0 {
            self.uq.insert("ps_gust", g);
            return;
        }
        self.uq.insert("ps_gust", 0.8);
        // Viento Hielo: cada 0,8 s, una ráfaga helada en cono hacia donde te mueves.
        let pp = self.player.pos;
        let a = self.player.face.angle();
        let r = c.st.radius * 1.7;
        self.fx(FxKind::Arc { r, dir: a, arc: 1.2 }, pp, 0.3, "ice");
        let raw = Self::ice_raw(c);
        for ei in self.foes_in(pp, r) {
            if !in_arc(pp, self.enemies[ei].pos, a, 0.6) {
                continue;
            }
            self.hit(ei, c.dmg * 0.8, &raw, V2::from_angle(a), 160.0);
            self.chill(ei, 2.0);
        }
    }

    // ---------------- Granizo / Alud ----------------

    fn hail(&mut self, c: &Rc<Cast>) -> bool {
        let life = if c.st.dur > 0.0 { c.st.dur } else { 4.0 };
        if let Some(i) = self.mx_find3("hail", &c.id) {
            let f = &mut self.fields[i];
            f.t = 0.0;
            f.life = life;
            f.c = c.clone();
            return true;
        }
        // Una nube te sigue y suelta granizo al azar a tu alrededor (8 por segundo con 4 de cantidad).
        let pp = self.player.pos;
        self.mx_field(c, "hail", pp, life, 0.0, c.dmg, MxF::default());
        true
    }

    fn hail_rage(&self) -> f32 {
        if self.uq_val("hail_rage") > self.time {
            1.5
        } else {
            1.0
        }
    }

    fn hail_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        if self.player.hp <= 0.0 {
            return true;
        }
        f.pos = self.player.pos;
        let rage = self.hail_rage();
        let snow = if self.wx() == Some("snow") { 2.0 } else { 1.0 };
        mx.a += 8.0 * ((f.c.st.count as i32).max(1) as f32 / 4.0) * snow * rage * DT;
        let mut n = 0;
        while mx.a >= 1.0 && n < 4 {
            n += 1;
            mx.a -= 1.0;
            let aimed = mx.k % 2 == 0;
            mx.k += 1;
            let c = f.c.clone();
            self.hail_stone(&c, aimed, rage);
        }
        false
    }

    fn hail_stone(&mut self, c: &Rc<Cast>, aimed: bool, rage: f32) {
        let r0 = if c.st.radius > 0.0 { c.st.radius } else { 40.0 };
        let big = 4.5 * r0;
        let pp = self.player.pos;
        let near = if aimed { self.foes_in(pp, big) } else { vec![] };
        let at = if !near.is_empty() {
            let i = (self.rng.next_f32() * near.len() as f32) as usize;
            let p = self.enemies[near[i.min(near.len() - 1)]].pos;
            V2::new(p.x + self.rand(-5.0, 5.0), p.y + self.rand(-4.0, 4.0))
        } else {
            let a = self.rand(0.0, TAU);
            let d = self.rng.next_f32().sqrt() * big;
            V2::new(pp.x + a.cos() * d, pp.y + a.sin() * d * 0.8)
        };
        self.mx_field(c, "hstone", at, 0.45, r0 * 0.5, c.dmg * rage, MxF { a: 0.35, ..Default::default() });
    }

    fn hstone_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        if f.t < mx.a {
            return false;
        }
        let c = f.c.clone();
        if mx.k == 1 {
            // Bloque del Alud: más grande, empuja y da 2 de frío.
            let raw = Self::ice_raw(&c);
            self.fx(FxKind::Ring { r0: 4.0, r: 30.0 }, f.pos, 0.3, "ice");
            for ei in self.foes_in(f.pos, f.r) {
                self.chill(ei, 2.0);
            }
            self.area_hit(&raw, f.pos, f.r, f.dmg, 80.0);
        } else {
            self.area_hit(&c, f.pos, f.r, f.dmg, 0.0);
        }
        true
    }

    /// Alud: cada vez que recibes daño, el granizo va ×1,5 3 s y caen 6 bloques de hielo (como mucho 1 vez por segundo).
    pub(super) fn mech_hurt(&mut self) {
        let Some(i) = self.mx_find3("hail", "hail") else { return };
        let c = self.fields[i].c.clone();
        if !c.evolved {
            return;
        }
        self.uq.insert("hail_rage", self.time + 3.0);
        if self.uq_val("hail_ring") > self.time {
            return;
        }
        self.uq.insert("hail_ring", self.time + 1.0);
        let pp = self.player.pos;
        let r = 30.0 * self.player.area();
        for i in 0..6 {
            let a = i as f32 * 1.047 + self.rand(0.0, 0.3);
            let at = V2::new(pp.x + a.cos() * 60.0, pp.y + a.sin() * 42.0);
            self.mx_field(&c, "hstone", at, 0.35 + i as f32 * 0.04 + 0.1, r, c.dmg * 1.5, MxF { a: 0.35 + i as f32 * 0.04, k: 1, ..Default::default() });
        }
    }

    // ---------------- Canto Helado / Carámbano ----------------

    pub(super) fn shard_r(c: &Cast) -> f32 {
        160.0 * (if c.st.size > 0.0 { c.st.size } else { 6.0 }) / 6.0
    }

    fn ice_shot(&mut self, c: &Rc<Cast>, ei: usize) {
        let pp = self.player.pos;
        let ep = self.enemies[ei].pos;
        self.fx(FxKind::Line { b: ep, w: 2.0 }, pp, 0.1, "ice");
        self.hit(ei, c.dmg, c, ep.sub(pp), 30.0);
        if ei < self.enemies.len() {
            self.interrupt(ei);
        }
    }

    fn ice_shard(&mut self, c: &Rc<Cast>) -> bool {
        let pp = self.player.pos;
        let r = Self::shard_r(c);
        // Al enemigo más cercano a ti; con más, a los siguientes.
        let list = self.nearest_n(pp, r, (c.st.count as usize).max(1), None);
        if list.is_empty() {
            return true;
        }
        if !c.evolved {
            let ids: Vec<u32> = list.iter().map(|&i| self.enemies[i].id).collect();
            for id in ids {
                if let Some(ei) = self.idx_of(id) {
                    self.ice_shot(c, ei);
                }
            }
            return true;
        }
        // Carámbano: 3 seguidos al mismo blanco; si aciertan los 3, se congela 1 s.
        let id = self.enemies[list[0]].id;
        self.mx_field(c, "ishard", pp, 0.4, 0.0, c.dmg, MxF { ids: vec![id], ..Default::default() });
        true
    }

    fn ishard_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        while mx.k < 3 && f.t >= mx.k as f32 * 0.09 {
            mx.k += 1;
            let Some(ei) = self.idx_of(mx.ids[0]).filter(|&i| self.enemies[i].hp > 0.0) else { return true };
            let pp = self.player.pos;
            let r = Self::shard_r(&f.c) + 40.0;
            if self.enemies[ei].pos.sub(pp).len() > r {
                continue;
            }
            let c = f.c.clone();
            self.ice_shot(&c, ei);
            mx.b += 1.0;
            if mx.b >= 3.0 {
                if let Some(ei) = self.idx_of(mx.ids[0]).filter(|&i| self.enemies[i].hp > 0.0) {
                    self.st_add(ei, K::Freeze, 1.0, 0.0, StO::default());
                }
            }
        }
        mx.k >= 3
    }

    // ---------------- Liofilización / Frío Polar ----------------

    /// Lo que pasa al caer su zona: ×2 contra empapados, ×4 contra el tipo Agua, y congela.
    pub(super) fn fdry_zone(&mut self, c: &Rc<Cast>, at: V2, r: f32, dmg: f32) {
        let stun = if c.st.stun > 0.0 { c.st.stun } else { 1.0 };
        for ei in self.foes_in(at, r) {
            let id = self.enemies[ei].id;
            let wet = self.enemies[ei].st_has(K::Wet);
            let water = self.enemies[ei].types.iter().any(|t| t == "water");
            let mut k = if wet { 2.0 } else { 1.0 };
            if water {
                k *= 4.0;
            }
            let d = self.enemies[ei].pos.sub(at);
            self.hit(ei, dmg * k, c, d, 0.0);
            let Some(ei) = self.idx_of(id).filter(|&i| self.enemies[i].hp > 0.0) else { continue };
            self.st_add(ei, K::Freeze, (if wet { 1.5 } else { 0.6 }) * stun, 0.0, StO::default());
            if wet {
                self.st_end(ei, K::Wet);
            }
        }
    }

    /// Frío Polar: los congelados con menos del 25 % de vida se hacen añicos; a los jefes, un 5 % (una vez por congelación).
    fn polar_tick(&mut self, c: &Cast) {
        if !c.evolved {
            return;
        }
        let t = self.uq_val("polar_t") - DT;
        if t > 0.0 {
            self.uq.insert("polar_t", t);
            return;
        }
        self.uq.insert("polar_t", 0.1);
        for ei in 0..self.enemies.len() {
            let e = &mut self.enemies[ei];
            if e.hp <= 0.0 {
                continue;
            }
            let (boss, hp, max, pos) = (e.boss, e.hp, e.hp_max, e.pos);
            let Some(fz) = e.sts.as_mut().and_then(|s| s.get_mut(K::Freeze)) else { continue };
            let d = if boss {
                if fz.nt {
                    continue;
                }
                fz.nt = true;
                max * 0.05
            } else if hp < max * 0.25 {
                hp + 10.0
            } else {
                continue;
            };
            self.fx(FxKind::Ring { r0: 4.0, r: 24.0 }, pos, 0.25, "ice");
            self.pure3(ei, d, c);
        }
    }

    // ---------------- Chuzos / Lanza Glacial ----------------

    /// Los carámbanos que no golpean se quedan clavados 3 s como pinchos de hielo que frenan.
    pub(super) fn icicle_strike(&mut self, c: &Rc<Cast>, at: V2, w: f32, h: f32) {
        if c.id != "icicle-crash" || c.sub {
            return;
        }
        let x = at.x + self.rand(-w / 2.0 + 4.0, w / 2.0 - 4.0);
        let y = at.y + self.rand(-h / 2.0, h / 2.0);
        let p = V2::new(x, y);
        if !self.foes_in(p, 14.0).is_empty() {
            return;
        }
        let r = 12.0 * self.player.area();
        self.zone(c, p, r, 3.0, 0.0, Zone { every: 0.4, slow: 0.4, st: Some((K::Chill, 3.0, 1.0)), ..Zone::of("ice") });
    }

    fn glacial_lance(&mut self, c: &Rc<Cast>) -> bool {
        let pp = self.player.pos;
        let at = self.crowd3(pp, 300.0).unwrap_or_else(|| pp.add_scaled(V2::from_angle(self.player.aim), 140.0));
        // Una lanza de hielo gigante cae en el centro del grupo y congela un círculo que crece (0 → 120 px en 2 s).
        self.mx_field(c, "lance", at, 0.45, 50.0 * self.player.area(), c.dmg * 3.0, MxF { a: 0.35, ..Default::default() });
        true
    }

    fn lance_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        if f.t < mx.a {
            return false;
        }
        let c = f.c.clone();
        let big = 120.0 * self.player.area();
        self.fx(FxKind::Ring { r0: 4.0, r: 50.0 }, f.pos, 0.35, "ice");
        self.area_hit(&c, f.pos, f.r, f.dmg, 80.0);
        self.zone(&c, f.pos, 4.0, 2.6, c.dmg * 0.3, Zone { every: 0.25, slow: 0.5, grow: Some((4.0, big, 2.0)), hook: "lance", ..Zone::of("ice") });
        true
    }

    // ---------------- Rayo Aurora / Mundo Gélido ----------------

    fn aurora_after(&mut self, c: &Cast, ei: usize) {
        if self.enemies[ei].hp <= 0.0 {
            return;
        }
        self.st_add(ei, K::Atkdown, 3.0, 0.3, StO::default());
        // La cinta de aurora vuelve a golpear al que cruza (0,35 s después).
        let n = self.fields.iter().filter(|f| !f.gone && matches!(&f.kind, FieldKind::Mx(m) if m.tag == "aur")).count();
        if n < 40 {
            let (id, pos) = (self.enemies[ei].id, self.enemies[ei].pos);
            let rc = Rc::new(c.clone());
            self.mx_field(&rc, "aur", pos, 0.45, 0.0, c.dmg * 0.25, MxF { ids: vec![id], a: 0.35, ..Default::default() });
        }
    }

    fn aur_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        if f.t < mx.a {
            return false;
        }
        let pp = self.player.pos;
        let reach = f.c.st.radius + 30.0;
        if let Some(ei) = self.idx_of(mx.ids[0]).filter(|&i| self.enemies[i].hp > 0.0 && self.enemies[i].pos.sub(pp).len() <= reach) {
            let raw = Self::ice_raw(&f.c);
            self.hit(ei, f.dmg, &raw, V2::default(), 0.0);
        }
        true
    }

    /// Mundo Gélido: tras cada vuelta de la aguja, el círculo barrido se hiela 2 s.
    fn aurora_tick(&mut self, c: &Cast) {
        if !c.evolved {
            return;
        }
        let Some((a, t)) = self.fields.iter().find(|f| !f.gone && f.c.id == c.id).and_then(|f| match &f.kind {
            FieldKind::Sweep { a, .. } => Some((*a, f.t)),
            _ => None,
        }) else {
            return;
        };
        if t < self.uq_val("au_t") || !self.uq.contains_key("au_a0") {
            self.uq.insert("au_a0", a);
        }
        self.uq.insert("au_t", t);
        if a - self.uq_val("au_a0") >= TAU {
            self.uq.insert("au_a0", self.uq_val("au_a0") + TAU);
            let pp = self.player.pos;
            let rc = Rc::new(c.clone());
            self.zone(&rc, pp, c.st.radius, 2.0, 0.0, Zone { every: 0.4, slow: 0.5, hook: "gelid", ..Zone::of("ice") });
        }
    }

    // ---------------- ganchos ----------------

    pub(super) fn hielo_tick(&mut self, c: &Cast) {
        match c.id.as_str() {
            "powder-snow" => self.powder_tick(c),
            "freeze-dry" => self.polar_tick(c),
            "aurora-beam" => self.aurora_tick(c),
            _ => {}
        }
    }

    pub(super) fn hielo_after(&mut self, c: &Cast, ei: usize) {
        if ei >= self.enemies.len() {
            return;
        }
        match c.id.as_str() {
            "ice-beam" => {
                // Con nieve, la Ventisca congela siempre.
                let snow = c.evolved && self.wx() == Some("snow");
                if self.enemies[ei].hp > 0.0 && (snow || self.rng.next_f32() < if c.evolved { 0.3 } else { 0.15 }) {
                    self.st_add(ei, K::Freeze, 1.0, 0.0, StO::default());
                }
            }
            "powder-snow" => self.chill(ei, 1.0),
            "aurora-beam" => self.aurora_after(c, ei),
            _ => {}
        }
    }

    pub(super) fn hielo_field(&mut self, f: &mut Field, mx: &mut MxF) -> Option<bool> {
        Some(match mx.tag {
            "bliz" => self.bliz_upd(f, mx),
            "hail" => self.hail_upd(f, mx),
            "hstone" => self.hstone_upd(f, mx),
            "ishard" => self.ishard_upd(f, mx),
            "lance" => self.lance_upd(f, mx),
            "aur" => self.aur_upd(f, mx),
            _ => return None,
        })
    }

    /// Lo de cada enemigo dentro de una zona de hielo con gancho (each) → false: a ése nada más.
    pub(super) fn hielo_each(&mut self, f: &Field, z: &mut Zone, ei: usize) -> bool {
        match z.hook {
            "slip" => {
                self.st_add(ei, K::Slip, 0.7, 0.0, StO::default());
                z.k = (z.k + 1) % 2;
                if z.k == 0 {
                    self.chill(ei, 1.0);
                }
                true
            }
            "lance" => {
                let id = self.enemies[ei].id;
                if !z.ids.contains(&id) && self.enemies[ei].pos.sub(f.pos).len() >= f.r - 14.0 {
                    z.ids.push(id);
                    self.st_add(ei, K::Freeze, 1.0, 0.0, StO::default());
                }
                true
            }
            "gelid" => {
                let id = self.enemies[ei].id;
                if !z.ids.contains(&id) {
                    z.ids.push(id);
                    self.chill(ei, 2.0);
                }
                true
            }
            _ => true,
        }
    }

    pub(super) fn hielo_looks(&self, f: &Field, mx: &MxF, a: f32, out: &mut Vec<(Look, String, f32)>) {
        match mx.tag {
            "bliz" => out.push((Look::Arc { pos: f.pos, r: f.r, dir: mx.a, arc: 1.746 }, "ice".into(), 0.35 * a)),
            "hail" => {
                for i in -1..=1 {
                    out.push((Look::Disc { pos: V2::new(f.pos.x + i as f32 * 16.0, f.pos.y - 60.0), r: 10.0 }, "steel".into(), 0.7 * a));
                }
            }
            "hstone" | "lance" => {
                let k = (f.t / mx.a.max(0.01)).min(1.0);
                out.push((Look::Ring { pos: f.pos, r: f.r * k, w: 1.5 }, "ice".into(), 0.5));
                let h = (1.0 - k) * if mx.tag == "lance" { 220.0 } else { 140.0 };
                out.push((Look::Disc { pos: V2::new(f.pos.x, f.pos.y - h), r: if mx.tag == "lance" { 10.0 } else { 3.0 } }, "ice".into(), 0.9));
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

    fn zonas(w: &World, hook: &str) -> usize {
        w.fields.iter().filter(|f| !f.gone && matches!(&f.kind, FieldKind::Mx(m) if m.z.as_ref().is_some_and(|z| z.hook == hook))).count()
    }

    #[test]
    fn rayo_hielo_deja_franja_y_ventisca() {
        let mut w = mundo_con("ice-beam", true);
        let a = duro(&mut w, V2::new(100.0, 0.0));
        w.player.aim = 0.0;
        pasos(&mut w, 30);
        assert!(dano(&w, a) > 0.0);
        assert!(zonas(&w, "slip") > 0);
        assert!(w.enemies[a].st_has(K::Slip) || w.enemies[a].st_has(K::Freeze));
    }

    #[test]
    fn nieve_polvo_enfria_y_rafaga() {
        let mut w = mundo_con("powder-snow", true);
        let a = duro(&mut w, V2::new(40.0, 0.0));
        w.player.face = V2::new(1.0, 0.0);
        pasos(&mut w, 70);
        assert!(dano(&w, a) > 0.0);
        assert!(w.enemies[a].st_has(K::Chill) || w.enemies[a].st_has(K::Freeze));
    }

    #[test]
    fn granizo_cae_y_alud() {
        let mut w = mundo_con("hail", true);
        let a = duro(&mut w, V2::new(60.0, 0.0));
        pasos(&mut w, 60);
        assert!(dano(&w, a) > 0.0);
        assert!(w.mx_find3("hail", "hail").is_some());
        w.mech_hurt();
        assert!(w.fields.iter().filter(|f| matches!(&f.kind, FieldKind::Mx(m) if m.tag == "hstone" && m.k == 1)).count() == 6);
    }

    #[test]
    fn carambano_tres_y_congela() {
        let mut w = mundo_con("ice-shard", true);
        let a = duro(&mut w, V2::new(80.0, 0.0));
        pasos(&mut w, 30);
        assert!(dano(&w, a) > 0.0);
        assert!(w.enemies[a].st_has(K::Freeze));
    }

    #[test]
    fn liofilizacion_agua_y_polar() {
        let mut w = mundo_con("freeze-dry", true);
        let a = pon(&mut w, V2::new(80.0, 0.0));
        w.enemies[a].types = vec!["water".into()];
        w.enemies[a].hp = 1e6;
        w.enemies[a].hp_max = 1e6;
        pasos(&mut w, 60);
        assert!(dano(&w, a) > 0.0);
        assert!(w.enemies[a].st_has(K::Freeze));
        let b = pon(&mut w, V2::new(-300.0, 0.0));
        w.enemies[b].hp_max = 1000.0;
        w.enemies[b].hp = 100.0;
        w.st_add(b, K::Freeze, 3.0, 0.0, StO::default());
        pasos(&mut w, 10);
        assert!(w.enemies.iter().all(|e| e.id != w.enemies.get(b).map_or(0, |x| x.id) || e.hp <= 0.0));
    }

    #[test]
    fn lanza_glacial_crece_y_congela() {
        let mut w = mundo_con("icicle-crash", true);
        let a = duro(&mut w, V2::new(100.0, 0.0));
        pasos(&mut w, 40);
        assert!(dano(&w, a) > 0.0);
        assert!(zonas(&w, "lance") > 0);
    }

    #[test]
    fn chuzos_dejan_pinchos() {
        let mut w = mundo_con("icicle-crash", false);
        let _a = duro(&mut w, V2::new(100.0, 0.0));
        pasos(&mut w, 40);
        let n = w.fields.iter().filter(|f| matches!(&f.kind, FieldKind::Mx(m) if m.z.as_ref().is_some_and(|z| z.elem == "ice"))).count();
        assert!(n > 0);
    }

    #[test]
    fn aurora_baja_ataque_y_vuelve() {
        let mut w = mundo_con("aurora-beam", false);
        let a = duro(&mut w, V2::new(100.0, 0.0));
        let mut down = false;
        for _ in 0..200 {
            w.step(Input::default());
            down |= w.enemies[a].st_has(K::Atkdown);
        }
        assert!(down);
    }
}
