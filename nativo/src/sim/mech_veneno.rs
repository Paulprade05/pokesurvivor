//! Ataques únicos de tipo Veneno (combat.js, bloque «Veneno»): Residuos, Picotazo Veneno, Tóxico, Púas Tóxicas,
//! Bomba Ácida, Veneno X y Búnker.

use super::ataques::{Cast, Field, FieldKind, FxKind, Shot};
use super::estados::K;
use super::mech::{MxF, MxShot};
use super::*;
use std::rc::Rc;

impl World {
    /// Veneno grave (badPoison): el tic crece mientras lo siga sufriendo.
    pub(super) fn bad_poison(&mut self, ei: usize, v: f32) {
        self.st_add(ei, K::Bpoison, 4.0, v, Default::default());
    }

    /// Charco tóxico pequeño (toxPool): veneno y algo de daño cada 0,4 s; con `bp`, también veneno grave.
    pub(super) fn tox_pool(&mut self, c: &Rc<Cast>, at: V2, r: f32, life: f32, dmg: f32, bp: f32) {
        self.mx_field(c, "pool", at, life, r, dmg, MxF { tick: 0.1, b: bp, ..Default::default() });
        self.mx_trim("pool", &c.id, 16);
    }

    pub(super) fn pool_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        mx.tick -= DT;
        if mx.tick <= 0.0 {
            mx.tick = 0.4;
            if mx.b > 0.0 {
                for ei in self.foes_in(f.pos, f.r) {
                    self.bad_poison(ei, mx.b);
                }
            }
            let c = f.c.clone();
            self.area_hit(&c, f.pos, f.r, f.dmg, 0.0);
        }
        false
    }

    // ---------------- Residuos / Bomba Lodo ----------------

    /// Bomba Lodo (Residuos evolucionado): botes que saltan 3 veces dejando charcos.
    pub(super) fn sludge_bomb(&mut self, c: &Rc<Cast>, target: Option<usize>) -> bool {
        if !c.evolved {
            return false;
        }
        let pp = self.player.pos;
        let n = (c.st.count as usize).max(1);
        let near = self.foes_in(pp, 300.0);
        for i in 0..n {
            let e = if i == 0 { target.or(near.first().copied()) } else { near.get((i * 7) % near.len().max(1)).copied() };
            let to = e.map(|e| self.enemies[e].pos).unwrap_or(pp.add_scaled(V2::from_angle(self.player.aim), 200.0));
            self.mx_field(c, "bomb", pp, 1.2, 30.0, c.dmg, MxF { pts: vec![(pp, 0.0), (to, 0.0)], ..Default::default() });
        }
        true
    }

    pub(super) fn bomb_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        let (p0, p1) = (mx.pts[0].0, mx.pts[1].0);
        let k = (f.t / 0.24).min(3.0);
        let i = k.floor() as i32;
        if i > mx.k {
            // Toca el suelo: golpe y charco tóxico.
            mx.k = i;
            let at = p0.add_scaled(p1.sub(p0), i as f32 / 3.0);
            let c = f.c.clone();
            self.area_hit(&c, at, 30.0, f.dmg, 0.0);
            self.tox_pool(&c, at, 30.0, 2.0, f.dmg * 0.15, 0.0);
            if i >= 3 {
                return true;
            }
        }
        f.pos = p0.add_scaled(p1.sub(p0), k / 3.0);
        mx.a = ((k - i as f32) * PI).sin() * if i == 0 { 46.0 } else { 30.0 };
        false
    }

    /// Pringado (slimeOn): gotas tóxicas por donde anda (unos 3 s).
    pub(super) fn slime_on(&mut self, c: &Rc<Cast>, ei: usize) {
        let id = self.enemies[ei].id;
        for f in self.fields.iter_mut() {
            if let FieldKind::Mx(m) = &mut f.kind {
                if m.tag == "slime" && !f.gone && m.ids.first() == Some(&id) {
                    m.a = 3.0;
                    return;
                }
            }
        }
        let at = self.enemies[ei].pos;
        self.mx_field(c, "slime", at, 0.0, 14.0, c.dmg * 0.15, MxF { ids: vec![id], a: 3.0, ..Default::default() });
        self.mx_trim("slime", &c.id, 6);
    }

    pub(super) fn slime_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        mx.a -= DT;
        let e = mx.ids.first().and_then(|&id| self.idx_of(id));
        if let (true, Some(ei)) = (mx.a > 0.0, e) {
            mx.b -= DT;
            if mx.b <= 0.0 {
                mx.b = 0.3;
                let p = self.enemies[ei].pos;
                f.pos = p;
                let d = V2::new(p.x + self.rand(-4.0, 4.0), p.y + self.rand(-3.0, 3.0));
                mx.pts.push((d, 0.0));
                if mx.pts.len() > 10 {
                    mx.pts.remove(0);
                }
            }
        }
        for d in mx.pts.iter_mut() {
            d.1 += DT;
        }
        mx.pts.retain(|d| d.1 <= 1.5);
        mx.tick -= DT;
        if mx.tick <= 0.0 {
            mx.tick = 0.45;
            // Envenena a los demás que pisan las gotas (al pringado, no).
            let c = f.c.clone();
            let me = mx.ids.first().copied();
            for (d, _) in mx.pts.clone() {
                for oi in self.foes_in(d, 14.0) {
                    if Some(self.enemies[oi].id) != me {
                        self.hit(oi, f.dmg, &c, V2::default(), 0.0);
                    }
                }
            }
        }
        f.life = f.t + 1.0; // vive hasta que acaben sus gotas
        mx.a <= 0.0 && mx.pts.is_empty()
    }

    // ---------------- Picotazo Veneno / Puya Nociva ----------------

    /// Dos aguijones paralelos: si los dos dan al mismo, veneno doble (y Puya Nociva estalla en 6 agujas).
    pub(super) fn poison_sting(&mut self, c: &Rc<Cast>) -> bool {
        let pp = self.player.pos;
        let n = (c.st.count as i32).max(1);
        let d = V2::from_angle(self.player.aim);
        self.mx_seq += 1;
        let g = self.mx_seq as f32;
        // La cuenta de a quién han dado, compartida (un campo que vive lo que ellos).
        self.mx_field(c, "pair", pp, c.st.life + 0.5, 0.0, 0.0, MxF { a: g, ..Default::default() });
        for i in 0..n {
            let off = (i as f32 - (n - 1) as f32 / 2.0) * 7.0;
            let at = V2::new(pp.x - d.y * off, pp.y + d.x * off);
            let mut s = Shot::new(c, at, d.scale(c.st.speed.max(100.0)), c.st.life.max(0.3));
            s.mx = Some(MxShot { tag: "sting", a: g, ..Default::default() });
            s.mx_init = true;
            self.shots.push(s);
        }
        true
    }

    fn sting_hit(&mut self, p: &Shot, ei: usize) {
        let Some(g) = p.mx.as_ref().map(|m| m.a) else { return };
        let id = self.enemies[ei].id;
        let mut twice = false;
        for f in self.fields.iter_mut() {
            if let FieldKind::Mx(m) = &mut f.kind {
                if m.tag == "pair" && m.a == g {
                    if m.ids.contains(&id) {
                        twice = true;
                    } else {
                        m.ids.push(id);
                    }
                }
            }
        }
        if !twice || self.enemies[ei].hp <= 0.0 {
            return;
        }
        self.enemies[ei].apply_poison(2.0);
        let c = p.c.clone();
        if c.evolved {
            let (ep, er) = (self.enemies[ei].pos, self.enemies[ei].r);
            for i in 0..6 {
                let a = i as f32 / 6.0 * TAU + 0.3;
                let sp = if c.st.speed > 0.0 { c.st.speed } else { 420.0 } * 0.8;
                let mut s = Shot::new(&c.sub3(), ep.add_scaled(V2::from_angle(a), er + 4.0), V2::from_angle(a).scale(sp), 0.35);
                s.dmg = p.dmg * 0.6;
                s.pierce = 1;
                s.hit.push(id);
                self.shots.push(s);
            }
        }
    }

    // ---------------- Tóxico / Gas Venenoso ----------------

    pub(super) fn toxic(&mut self, c: &Rc<Cast>) -> bool {
        let pp = self.player.pos;
        if c.evolved {
            // Una nube grande que te sigue (si ya está, la alarga).
            for f in self.fields.iter_mut() {
                if !f.gone && f.c.id == c.id && matches!(&f.kind, FieldKind::Mx(m) if m.tag == "gas") {
                    f.life = f.t + 1.2;
                    f.dmg = c.dmg;
                    return true;
                }
            }
            let r = c.st.radius.max(20.0) * 2.7;
            self.mx_field(c, "gas", pp, 1.2, r, c.dmg, MxF { tick: 0.1, ..Default::default() });
            return true;
        }
        // Rastro: un charco nuevo cuando te has movido lo bastante (como mucho 18).
        let r = c.st.radius.max(10.0);
        let last = self.fields.iter().rev().find(|f| !f.gone && f.c.id == c.id && matches!(&f.kind, FieldKind::Mx(m) if m.tag == "patch"));
        if last.is_some_and(|f| f.pos.sub(pp).len() < r * 0.9 && f.t < 1.0) {
            return true;
        }
        let life = if c.st.dur > 0.0 { c.st.dur } else { 3.0 };
        self.mx_field(c, "patch", pp, life, r, c.dmg, MxF::default());
        self.mx_trim("patch", &c.id, 18);
        true
    }

    pub(super) fn patch_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        mx.tick -= DT;
        if mx.tick <= 0.0 {
            mx.tick = 0.5;
            for ei in self.foes_in(f.pos, f.r) {
                self.bad_poison(ei, f.dmg * 0.25);
            }
            let c = f.c.clone();
            self.area_hit(&c, f.pos, f.r, f.dmg, 0.0);
        }
        false
    }

    pub(super) fn gas_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        // Por detrás de ti, despacio.
        let p = &self.player;
        let to = V2::new(p.pos.x - p.face.x * 40.0, p.pos.y - p.face.y * 30.0);
        let k = 1.0 - (-2.2 * DT).exp();
        f.pos = f.pos.add_scaled(to.sub(f.pos), k);
        mx.tick -= DT;
        if mx.tick <= 0.0 {
            mx.tick = 0.5;
            for ei in self.foes_in(f.pos, f.r) {
                self.bad_poison(ei, f.dmg * 0.6);
                self.enemies[ei].apply_slow(0.25, 0.6);
            }
            let c = f.c.clone();
            self.area_hit(&c, f.pos, f.r, f.dmg * 1.3, 0.0);
        }
        false
    }

    // ---------------- Púas Tóxicas / Lanza Mugre ----------------

    pub(super) fn toxic_spikes(&mut self, c: &Rc<Cast>) -> bool {
        let pp = self.player.pos;
        let n = ((c.st.count as i32) - 1).max(1);
        let life = if c.st.dur > 0.0 { c.st.dur } else { 10.0 };
        for i in 0..n {
            let a = self.rand(0.0, TAU);
            let d = if i > 0 { self.rand(50.0, 90.0) } else { 0.0 };
            let at = V2::new(pp.x + a.cos() * d, pp.y + a.sin() * d * 0.8);
            self.tspikes(c, at, c.st.radius.max(20.0), life, c.dmg, true);
        }
        true
    }

    /// Una capa de púas (encima de otra: la segunda, veneno grave). `small`: las de Lanza Mugre.
    fn tspikes(&mut self, c: &Rc<Cast>, at: V2, r: f32, life: f32, dmg: f32, layer: bool) {
        if layer {
            for f in self.fields.iter_mut() {
                if f.gone || f.c.id != c.id || f.pos.sub(at).len() > f.r * 0.6 {
                    continue;
                }
                if let FieldKind::Mx(m) = &mut f.kind {
                    if m.tag == "tsp" && !m.done2 {
                        m.k = (m.k + 1).min(2);
                        f.life = f.t + life;
                        f.dmg = dmg;
                        return;
                    }
                }
            }
        }
        self.mx_field(c, "tsp", at, life, r, dmg, MxF { k: 1, done2: !layer, tick: 0.2, ..Default::default() });
        self.mx_trim("tsp", &c.id, 12);
    }

    pub(super) fn tsp_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        mx.tick -= DT;
        if mx.tick > 0.0 {
            return false;
        }
        mx.tick = 0.4;
        let c = f.c.clone();
        let mut now = vec![];
        for ei in self.foes_in(f.pos, f.r) {
            now.push(self.enemies[ei].id);
            if mx.k >= 2 {
                self.bad_poison(ei, f.dmg * 0.3);
            }
            self.hit(ei, f.dmg * 0.19, &c, V2::default(), 0.0);
        }
        // Lanza Mugre: los que se debilitan encima revientan en capas nuevas.
        if c.evolved && !mx.done2 {
            for (id, _) in mx.pairs.clone() {
                if self.idx_of(id).is_some() {
                    continue;
                }
                let last = mx.pts.iter().find(|q| q.1 == id as f32).map(|q| q.0).unwrap_or(f.pos);
                for k in 0..3 {
                    let a = k as f32 * 2.09 + self.rng.next_f32();
                    let d = self.rand(26.0, 44.0);
                    let q = V2::new(last.x + a.cos() * d, last.y + a.sin() * d * 0.8);
                    self.tspikes(&c, q, 30.0, 4.0, f.dmg, false);
                }
            }
        }
        // Quién está dentro (y dónde, para saber dónde revienta).
        mx.pairs = now.iter().map(|&id| (id, None)).collect();
        mx.pts = now.iter().filter_map(|&id| self.idx_of(id).map(|i| (self.enemies[i].pos, id as f32))).collect();
        false
    }

    // ---------------- Bomba Ácida / Onda Tóxica ----------------

    fn acid_hit(&mut self, p: &Shot, ei: usize) {
        let c = p.c.clone();
        if self.enemies[ei].hp > 0.0 {
            let n = c.num("vuln", 2.0) as u32;
            self.st_stack(ei, K::Vuln, n, 5, 5.0);
        }
        if c.evolved {
            let at = self.enemies[ei].pos;
            let me = self.enemies[ei].id;
            self.fx(FxKind::Ring { r0: 4.0, r: 50.0 }, at, 0.3, "poison");
            for oi in self.foes_in(at, 50.0) {
                if self.enemies[oi].id != me {
                    let d = self.enemies[oi].pos.sub(at);
                    self.hit(oi, p.dmg * 0.4, &c.sub3(), d, 0.0);
                }
            }
        }
    }

    // ---------------- Veneno X / Garra Nociva ----------------

    /// Dos cuchillas desde tus lados que se cruzan sobre el blanco (en el cruce, crítico seguro).
    pub(super) fn cross_poison(&mut self, c: &Rc<Cast>, target: Option<usize>) -> bool {
        let pp = self.player.pos;
        let sp = c.st.speed.max(100.0);
        let rr = sp * c.st.life.max(0.3);
        let pairs = ((c.st.count as i32 + 1) / 2).max(1);
        let mut used: Vec<u32> = vec![];
        for j in 0..pairs {
            let e = if j == 0 { target.filter(|&t| self.enemies[t].pos.sub(pp).len() <= rr).or_else(|| self.nearest(pp, rr)) } else { self.nearest_skip(pp, rr, &used) };
            if let Some(e) = e {
                used.push(self.enemies[e].id);
            }
            let a0 = match e {
                Some(e) => self.enemies[e].pos.sub(pp).angle(),
                None => self.player.aim + if j > 0 { self.rand(-1.0, 1.0) } else { 0.0 },
            };
            let dist = e.map(|e| self.enemies[e].pos.sub(pp).len().clamp(50.0, rr * 0.8)).unwrap_or(150.0);
            let cx = pp.add_scaled(V2::from_angle(a0), dist);
            for sd in [-1.0f32, 1.0] {
                let s0 = V2::new(pp.x - a0.sin() * 34.0 * sd - a0.cos() * 6.0, pp.y + a0.cos() * 34.0 * sd - a0.sin() * 6.0);
                let l = cx.sub(s0).len();
                let mut s = Shot::new(c, s0, cx.sub(s0).norm().scale(sp), l / sp + 0.35);
                s.mx = Some(MxShot { tag: "cross", a: l / sp, b: if sd < 0.0 { 1.0 } else { 0.0 }, v: cx, ..Default::default() });
                s.mx_init = true;
                self.shots.push(s);
            }
        }
        true
    }

    pub(super) fn cross_upd(&mut self, p: &mut Shot) -> bool {
        let Some(mx) = p.mx.as_mut() else { return false };
        if mx.c == 0.0 && p.t >= mx.a {
            mx.c = 1.0;
            if mx.b > 0.0 && p.c.evolved {
                let (at, a, d) = (mx.v, p.vel.angle(), p.dmg);
                let c = p.c.clone();
                let dk = self.player.dur_k();
                let l = 44.0 * self.player.area();
                self.mx_field(&c, "xz", at, 2.0 * dk, l, d * 0.4, MxF { a, tick: 0.1, ..Default::default() });
                self.mx_trim("xz", &c.id, 6);
            }
        }
        false
    }

    /// Crítico seguro de un disparo (el cruce de Veneno X).
    pub(super) fn mech_shot_crit(&self, p: &Shot, ei: usize) -> bool {
        match p.mx.as_ref() {
            Some(m) if m.tag == "cross" => self.enemies[ei].pos.sub(m.v).len() < 24.0 + self.enemies[ei].r,
            _ => false,
        }
    }

    pub(super) fn xz_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        mx.tick -= DT;
        if mx.tick <= 0.0 {
            mx.tick = 0.35;
            let c = f.c.clone();
            let mut done: Vec<u32> = vec![];
            for b in [mx.a + 0.785, mx.a - 0.785] {
                let d = V2::new(b.cos() * f.r, b.sin() * f.r * 0.7);
                for ei in self.on_seg(f.pos.sub(d), f.pos.add_scaled(d, 1.0), 14.0) {
                    let id = self.enemies[ei].id;
                    if !done.contains(&id) {
                        done.push(id);
                        self.hit(ei, f.dmg, &c, d, 0.0);
                    }
                }
            }
        }
        false
    }

    // ---------------- Búnker / Armadura Ácida ----------------

    /// Al parar un golpe (ward): te encierras soltando gas; evolucionado, te licúas y te deslizas al doble.
    pub(super) fn bunker_block(&mut self, c: &Rc<Cast>) {
        let pp = self.player.pos;
        if !c.evolved {
            self.ps.lock = 1.2;
            self.player.iframe = self.player.iframe.max(1.25);
            self.mx_field(c, "bunker", pp, 1.2, 80.0, c.dmg, MxF::default());
            return;
        }
        if self.ps.fast <= 0.0 {
            self.ps.fast = 0.6;
        }
        self.player.iframe = self.player.iframe.max(0.65);
        self.mx_field(c, "acid", pp, 1.3, 95.0, c.dmg, MxF::default());
    }

    pub(super) fn bunker_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        let c = f.c.clone();
        if mx.tag == "acid" {
            f.pos = self.player.pos;
            mx.b -= DT;
            if f.t < 0.65 && mx.b <= 0.0 {
                mx.b = 0.12;
                self.tox_pool(&c, f.pos, 40.0, 3.0, f.dmg * 0.15, f.dmg * 0.3);
            }
        }
        mx.tick -= DT;
        if mx.tick <= 0.0 {
            mx.tick = 0.3;
            for ei in self.foes_in(f.pos, f.r) {
                self.bad_poison(ei, f.dmg * 0.35);
            }
            self.area_hit(&c, f.pos, f.r, f.dmg * 0.15, 0.0);
        }
        false
    }

    /// Los golpes de un disparo de Veneno (onHit).
    pub(super) fn veneno_shot_hit(&mut self, p: &mut Shot, ei: usize) -> bool {
        let c = p.c.clone();
        match c.id.as_str() {
            "sludge" => {
                if self.enemies[ei].hp > 0.0 {
                    self.slime_on(&c, ei);
                }
            }
            "poison-sting" => self.sting_hit(p, ei),
            "acid-spray" => self.acid_hit(p, ei),
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::super::mech::prueba::*;
    use super::*;

    fn hay(w: &World, tag: &str) -> bool {
        w.fields.iter().any(|f| matches!(&f.kind, FieldKind::Mx(m) if m.tag == tag))
    }

    #[test]
    fn residuos_pringa_y_bomba_lodo_bota() {
        let mut w = mundo_con("sludge", false);
        pon(&mut w, V2::new(80.0, 0.0));
        pasos(&mut w, 40);
        assert!(hay(&w, "slime"));
        let mut w = mundo_con("sludge", true);
        let a = pon(&mut w, V2::new(120.0, 0.0));
        pasos(&mut w, 2);
        assert!(hay(&w, "bomb"));
        pasos(&mut w, 60);
        assert!(hay(&w, "pool") && dano(&w, a) > 0.0);
    }

    #[test]
    fn picotazo_doble_envenena() {
        let mut w = mundo_con("poison-sting", false);
        w.player.moves[0].lvl = 3;
        let a = pon(&mut w, V2::new(70.0, 0.0));
        w.enemies[a].r = 20.0;
        let mut ok = false;
        for _ in 0..60 {
            w.step(Input::default());
            ok |= w.enemies[a].st.poison >= 2.0;
        }
        assert!(ok, "los dos aguijones en el mismo: veneno doble");
    }

    #[test]
    fn toxico_deja_rastro_y_gas_sigue() {
        let mut w = mundo_con("toxic", false);
        let a = pon(&mut w, V2::new(10.0, 0.0));
        pasos(&mut w, 40);
        assert!(hay(&w, "patch"));
        assert!(w.enemies[a].st_has(K::Bpoison));
        let mut w = mundo_con("toxic", true);
        pon(&mut w, V2::new(30.0, 0.0));
        pasos(&mut w, 3);
        assert!(hay(&w, "gas"));
    }

    #[test]
    fn puas_dos_capas_veneno_grave() {
        let mut w = mundo_con("toxic-spikes", false);
        let a = pon(&mut w, V2::new(5.0, 0.0));
        pasos(&mut w, 2);
        let c = Rc::new(w.baked(0).unwrap());
        w.tspikes(&c, V2::new(0.0, 0.0), 40.0, 5.0, 10.0, true);
        w.player.moves[0].cd = 99.0;
        pasos(&mut w, 40);
        assert!(w.enemies[a].st_has(K::Bpoison));
    }

    #[test]
    fn veneno_x_critico_en_el_cruce() {
        let mut w = mundo_con("cross-poison", false);
        let a = pon(&mut w, V2::new(120.0, 0.0));
        pasos(&mut w, 2);
        assert_eq!(w.shots.iter().filter(|s| s.mx.as_ref().is_some_and(|m| m.tag == "cross")).count(), 2);
        w.player.moves[0].cd = 99.0;
        pasos(&mut w, 60);
        assert!(dano(&w, a) > 0.0);
    }

    #[test]
    fn bunker_encierra_y_envenena() {
        let mut w = mundo_con("baneful-bunker", false);
        w.player.moves[0].charges = 1;
        let a = pon(&mut w, V2::new(30.0, 0.0));
        assert!(w.ward_block());
        assert!(w.ps.lock > 0.0 && w.player.iframe > 1.0);
        pasos(&mut w, 30);
        assert!(w.enemies[a].st_has(K::Bpoison));
    }

    #[test]
    fn bomba_acida_baja_defensa() {
        let mut w = mundo_con("acid-spray", false);
        let a = pon(&mut w, V2::new(80.0, 0.0));
        let mut ok = false;
        for _ in 0..60 {
            w.step(Input::default());
            ok |= w.enemies[a].st_n(K::Vuln) >= 2;
        }
        assert!(ok);
    }
}
