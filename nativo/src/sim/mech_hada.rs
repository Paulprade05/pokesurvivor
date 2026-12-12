//! Ataques únicos de tipo Hada (combat.js, bloque «mech: hada»): Viento Feérico, Brillo Mágico, Beso Drenaje,
//! Carantoña, Voz Cautivadora, Cañón Floral y Ciclón Primavera.

use super::ataques::{Cast, Field, FieldKind, FxKind, Shot};
use super::estados::{K, StO};
use super::mech::MxF;
use super::*;
use std::rc::Rc;

/// Lo que rellena el depósito de Beso Drenaje por segundo (parte de tu vida, por nivel) y ×evolucionado.
const DK_RATE: [f32; 6] = [0.0, 0.012, 0.015, 0.018, 0.021, 0.024];
const DK_EVO: f32 = 1.5;

impl World {
    /// El campo propio de esta etiqueta de este ataque, si está.
    fn mx_find(&self, tag: &str, id: &str) -> Option<usize> {
        self.fields.iter().position(|f| !f.gone && f.c.id == id && matches!(&f.kind, FieldKind::Mx(m) if m.tag == tag))
    }

    /// Lo de tu Pokémon cada paso (tickPl3): KO recientes, el escudo de Luz Lunar se gasta, la niebla se acaba.
    pub(super) fn tick_pl3(&mut self) {
        self.tick_kos();
        self.tick_toss();
        self.tick_stuck();
        let pp = self.player.pos;
        self.pl_v = pp.sub(self.pl_prev).len() / DT;
        self.pl_prev = pp;
        self.pl_still = if self.pl_v < 12.0 { self.pl_still + DT } else { 0.0 };
        for c in self.coins.iter_mut() {
            *c -= DT;
        }
        self.coins.retain(|&c| c > 0.0);
        if self.hide_t > 0.0 {
            self.hide_t -= DT;
        }
        self.illusion3();
        if self.pl_shield > 0.0 {
            self.pl_shield = (self.pl_shield - self.player.hp_max * 0.02 * DT).max(0.0);
        }
        if self.mist_t > 0.0 {
            self.mist_t -= DT;
        }
    }

    /// Campo de Niebla y escudo de Luz Lunar sobre un golpe que te llega → lo que entra.
    pub(super) fn pl3_guard(&mut self, d: f32, typ: &str) -> f32 {
        let mut d = d;
        if self.mist_t > 0.0 {
            d *= if typ == "dragon" { 0.5 } else { 0.7 };
        }
        if self.pl_shield > 0.0 {
            let a = self.pl_shield.min(d);
            self.pl_shield -= a;
            d -= a;
        }
        d
    }

    // ---------------- Viento Feérico / Fuerza Lunar ----------------

    fn fairy_wind(&mut self, c: &Rc<Cast>) -> bool {
        if c.evolved && c.num("moon", 0.0) > 0.0 {
            let i = match self.mx_find("moon", &c.id) {
                Some(i) => i,
                None => {
                    let pp = self.player.pos;
                    self.mx_field(c, "moon", pp, 0.0, 0.0, 0.0, MxF { tick: 0.3, ..Default::default() });
                    self.fields.len() - 1
                }
            };
            let f = &mut self.fields[i];
            f.c = c.clone();
            f.dmg = c.dmg * 0.9;
            if let FieldKind::Mx(m) = &mut f.kind {
                m.a = f.t + 3.0;
            }
        }
        // Y la nova de su familia.
        false
    }

    /// Las ráfagas te traen la experiencia que tocan.
    pub(super) fn pk_upd(&mut self, p: &mut Shot) -> bool {
        let Some(mx) = p.mx.as_mut() else { return false };
        mx.a -= DT;
        if mx.a > 0.0 {
            return false;
        }
        mx.a = 0.08;
        for g in self.gems.iter_mut() {
            if !g.pulled && g.pos.sub(p.pos).len() < 26.0 {
                g.pulled = true;
            }
        }
        false
    }

    pub(super) fn moon_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        if f.t >= mx.a {
            return true;
        }
        let pp = self.player.pos;
        f.pos = pp;
        mx.tick -= DT;
        if mx.tick > 0.0 {
            return false;
        }
        mx.tick = 0.5;
        // A por el que más vida tiene.
        let mut best: Option<(usize, f32)> = None;
        for ei in self.foes_in(pp, 300.0) {
            let hp = self.enemies[ei].hp;
            if best.is_none_or(|b| hp > b.1) {
                best = Some((ei, hp));
            }
        }
        let Some((t, _)) = best else { return false };
        let from = V2::new(pp.x, pp.y - 60.0);
        let to = self.enemies[t].pos;
        self.fx(FxKind::Line { b: to, w: 6.0 }, from, 0.2, "fairy");
        let c = f.c.sub3();
        self.hit(t, f.dmg, &c, to.sub(from), 0.0);
        if self.enemies[t].hp > 0.0 {
            self.st_add(t, K::Atkdown, 4.0, 0.3, StO::default());
        }
        false
    }

    // ---------------- Brillo Mágico / Campo de Niebla ----------------

    /// ¿Te mira (1), te da la espalda (-1) o de lado (0)?
    pub(super) fn facing(&self, ei: usize) -> i32 {
        let e = &self.enemies[ei];
        if e.face.len() < 0.01 {
            return 0;
        }
        let d = (self.player.pos.sub(e.pos).angle() - e.face.angle() + PI).rem_euclid(TAU) - PI;
        if d.abs() < 1.2 {
            1
        } else if d.abs() > 1.95 {
            -1
        } else {
            0
        }
    }

    fn dazzling_gleam(&mut self, c: &Rc<Cast>) -> bool {
        let mist = c.num("mist", 0.0);
        if c.evolved && mist > 0.0 {
            let i = match self.mx_find("mist3", &c.id) {
                Some(i) => i,
                None => {
                    let pp = self.player.pos;
                    self.mx_field(c, "mist3", pp, 0.0, 0.0, 0.0, MxF::default());
                    self.fields.len() - 1
                }
            };
            let r = mist * self.player.area().sqrt();
            let f = &mut self.fields[i];
            f.r = r;
            if let FieldKind::Mx(m) = &mut f.kind {
                m.a = f.t + 1.2;
            }
        }
        // Y el aura de su familia.
        false
    }

    pub(super) fn fog_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        if f.t >= mx.a {
            return true;
        }
        f.pos = self.player.pos;
        // Tú dentro: te hacen menos daño (pl3_guard).
        self.mist_t = 0.15;
        false
    }

    // ---------------- Beso Drenaje / Luz Lunar ----------------

    fn kiss_hit(&mut self, c: &Cast, ei: usize) {
        if self.enemies[ei].hp > 0.0 {
            self.st_add(ei, K::Infat, 1.5, 0.0, StO::default());
        }
        let d = self.last_dmg;
        if d <= 0.0 {
            return;
        }
        let lvl = self.player.moves.iter().find(|m| m.id == c.id).map(|m| m.lvl as usize).unwrap_or(1).clamp(1, 5);
        let rate = self.player.hp_max * DK_RATE[lvl] * if c.evolved { DK_EVO } else { 1.0 };
        let (b, t) = self.dk;
        let now = self.time;
        let b = rate.min(if t < 0.0 { rate } else { b + (now - t).max(0.0) * rate });
        let h = (d * 0.5).min(b);
        self.dk = (b - h.max(0.0), now);
        if h <= 0.0 {
            return;
        }
        let lunar = c.num("lunar", 0.0);
        if c.evolved && lunar > 0.0 {
            let room = self.player.hp_max - self.player.hp;
            if h > room {
                self.pl_shield = (self.pl_shield + (h - room)).min(self.player.hp_max * lunar);
            }
        }
        self.player.hp = (self.player.hp + h).min(self.player.hp_max);
    }

    // ---------------- Carantoña / Choque Anímico ----------------

    fn play_rough(&mut self, c: &Rc<Cast>, target: Option<usize>) -> bool {
        let pp = self.player.pos;
        let near = target.filter(|&t| self.enemies[t].pos.sub(pp).len() <= c.st.radius + 60.0);
        let d = near.map(|t| self.enemies[t].pos.sub(pp).len().min(c.st.radius)).unwrap_or(c.st.radius * 0.8);
        let n = (c.st.count as i32).max(1);
        let dir = V2::from_angle(self.player.aim);
        let roll = c.num("roll", 0.0);
        let v = if c.evolved && roll > 0.0 { roll / 0.8 } else { 0.0 };
        self.mx_field(c, "brawl", pp.add_scaled(dir, d), 0.8, c.st.radius * 0.9, c.dmg * 0.4, MxF { k: n, a: 0.8 / n as f32, tick: 0.04, pts: vec![(dir.scale(v), 0.0)], ..Default::default() });
        self.mx_trim("brawl", &c.id, 3);
        true
    }

    pub(super) fn brawl_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        let v = mx.pts[0].0;
        if v.len() > 0.0 {
            let n = f.pos.add_scaled(v, DT);
            if !self.map.blocked(n.x, n.y, 10.0) {
                f.pos = n;
                for ei in self.foes_in(f.pos, f.r) {
                    let e = &mut self.enemies[ei];
                    if !e.boss && !e.st_carried() {
                        e.pos = e.pos.add_scaled(v, DT);
                    }
                }
            } else {
                mx.pts[0].0 = V2::default();
            }
        }
        mx.tick -= DT;
        let c = f.c.clone();
        while mx.tick <= 0.0 && mx.k > 0 {
            mx.tick += mx.a;
            mx.k -= 1;
            let list = self.foes_in(f.pos, f.r);
            if list.is_empty() {
                continue;
            }
            let ei = list[self.rng.below(list.len())];
            let d = self.enemies[ei].pos.sub(f.pos);
            self.hit(ei, f.dmg, &c, d, c.st.knock * 0.3);
        }
        false
    }

    // ---------------- Voz Cautivadora / Encanto ----------------

    fn disarming_voice(&mut self, _c: &Rc<Cast>) -> bool {
        let pp = self.player.pos;
        self.uq.insert("dv_x", pp.x);
        self.uq.insert("dv_y", pp.y);
        // Y el empujón de su familia (los alcanzados, embelesados: voice_after).
        false
    }

    fn voice_after(&mut self, c: &Cast, ei: usize) {
        if self.enemies[ei].hp <= 0.0 {
            return;
        }
        let at = V2::new(self.uq_val("dv_x"), self.uq_val("dv_y"));
        self.st_add(ei, K::Charm, 1.5, 0.0, StO { at: Some(at), ..Default::default() });
        let dis = c.num("disarm", 0.0);
        if c.evolved && dis > 0.0 {
            self.st_add(ei, K::Atkdown, 3.0, dis, StO::default());
        }
    }

    // ---------------- Cañón Floral / Luz Aniquiladora ----------------

    fn fleur_cannon(&mut self, c: &Rc<Cast>) -> bool {
        for f in &mut self.fields {
            if f.c.id == c.id && (matches!(f.kind, FieldKind::Sweep { .. }) || matches!(&f.kind, FieldKind::Mx(m) if m.tag == "fleur")) {
                f.gone = true;
            }
        }
        let n = (c.st.count as i32).max(1);
        // Cada rayo de Réplica reparte el daño en vez de sumarlo entero.
        let rep = (self.player.n("amt").min(self.datos.extra_max) as i32).min(n - 1).max(0);
        let dmg = c.dmg * if rep > 0 { (1.0 - rep as f32 / n as f32).sqrt() } else { 1.0 };
        let life = if c.st.dur > 0.0 { c.st.dur } else { 2.0 };
        let pp = self.player.pos;
        let aim = self.player.aim;
        self.fields.push(Field { kind: FieldKind::Sweep { a: aim, n, logs: vec![vec![]; n as usize] }, pos: pp, t: 0.0, life, r: c.st.radius, dmg, c: c.clone(), gone: false });
        self.mx_field(c, "fleur", pp, life, 0.0, dmg, MxF { a: aim, b: 0.3, k: n, ..Default::default() });
        true
    }

    pub(super) fn fleur_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        let c = f.c.clone();
        let turn = if c.st.turn > 0.0 { c.st.turn } else { 4.0 };
        f.pos = self.player.pos;
        mx.a += turn * DT;
        mx.b += turn * DT;
        while mx.b >= 0.52 {
            mx.b -= 0.52;
            for i in 0..mx.k {
                let a = mx.a + i as f32 * TAU / mx.k as f32;
                let l = c.st.radius * self.rand(0.55, 0.95);
                let at = f.pos.add_scaled(V2::from_angle(a), l);
                let r = 26.0 * self.player.area();
                self.mx_field(&c, "flower", at, 1.3, r, f.dmg * 0.7, MxF::default());
            }
            self.mx_trim("flower", &c.id, 30);
        }
        false
    }

    pub(super) fn flower_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        if mx.done || f.t < 1.0 {
            return false;
        }
        mx.done = true;
        let c = f.c.clone();
        self.fx(FxKind::Ring { r0: 4.0, r: f.r }, f.pos, 0.3, "fairy");
        self.area_hit(&c.sub3(), f.pos, f.r, f.dmg, 0.0);
        if c.evolved && c.num("annihil", 0.0) > 0.0 {
            let pp = self.player.pos;
            self.fx(FxKind::Line { b: pp, w: 8.0 }, f.pos, 0.2, "normal");
            self.hit_seg(&c.sub3().as_type("fairy"), f.pos, pp, 14.0, f.dmg * 0.6, 0.0);
        }
        false
    }

    // ---------------- Ciclón Primavera / Furia Natural ----------------

    fn spring_hit(&mut self, c: &Cast, ei: usize) {
        let low = self.player.hp / self.player.hp_max.max(1.0) < 0.5;
        if low {
            self.player.add_buff("atk", 0.06, 5.0, 5, "springtide-storm");
        } else if self.enemies[ei].hp > 0.0 {
            self.st_add(ei, K::Atkdown, 3.0, 0.3, StO::default());
        }
        let gnaw = c.num("gnaw", 0.0);
        if c.evolved && gnaw > 0.0 && self.enemies[ei].hp > 0.0 {
            // Cada pétalo quita además un % de la vida que le quede (sin tipos ni defensas).
            let now = self.time;
            let e = &mut self.enemies[ei];
            let d = e.hp * if e.boss { gnaw * 0.25 } else { gnaw };
            let id = e.id;
            hit_enemy(e, d / e.def_k.max(0.01), now, &c.st);
            self.note_dmg(id, d);
        }
    }

    // ---------------- ganchos del bloque ----------------

    pub(super) fn cast_hada(&mut self, c: &Rc<Cast>, target: Option<usize>) -> Option<bool> {
        Some(match c.id.as_str() {
            "fairy-wind" => self.fairy_wind(c),
            "dazzling-gleam" => self.dazzling_gleam(c),
            "play-rough" => self.play_rough(c, target),
            "disarming-voice" => self.disarming_voice(c),
            "fleur-cannon" => self.fleur_cannon(c),
            _ => return None,
        })
    }

    pub(super) fn hada_k(&self, c: &Cast, ei: usize) -> f32 {
        match c.id.as_str() {
            "dazzling-gleam" => match self.facing(ei) {
                1 => 1.6,
                -1 => 0.7,
                _ => 1.0,
            },
            _ => 1.0,
        }
    }

    pub(super) fn hada_after(&mut self, c: &Cast, ei: usize) {
        if c.id == "disarming-voice" {
            self.voice_after(c, ei);
        }
    }

    pub(super) fn hada_shot_hit(&mut self, p: &mut Shot, ei: usize) -> bool {
        let c = p.c.clone();
        match c.id.as_str() {
            "draining-kiss" => self.kiss_hit(&c, ei),
            "springtide-storm" => self.spring_hit(&c, ei),
            _ => return false,
        }
        true
    }

    pub(super) fn hada_looks(&self, f: &Field, mx: &MxF, out: &mut Vec<(super::ataques::Look, String, f32)>) {
        use super::ataques::Look;
        match mx.tag {
            "moon" => {
                let a = ((mx.a - f.t) * 3.0).min(f.t * 4.0).clamp(0.0, 1.0);
                out.push((Look::Disc { pos: V2::new(f.pos.x, f.pos.y - 60.0 + (self.time * 2.0).sin() * 2.0), r: 9.0 }, "normal".into(), a));
            }
            "mist3" => {
                let a = ((mx.a - f.t) * 3.0).min(f.t * 4.0).clamp(0.0, 1.0);
                out.push((Look::Disc { pos: f.pos, r: f.r }, "fairy".into(), 0.13 * a));
                out.push((Look::Ring { pos: f.pos, r: f.r, w: 1.5 }, "fairy".into(), 0.35 * a));
            }
            "brawl" => {
                let a = ((f.life - f.t) * 5.0).min(f.t * 10.0).clamp(0.0, 1.0);
                out.push((Look::Disc { pos: V2::new(f.pos.x + (self.time * 30.0).sin() * 1.5, f.pos.y - 14.0), r: f.r * 0.6 }, if f.c.evolved { "fairy".into() } else { "normal".into() }, 0.7 * a));
            }
            "flower" => {
                let k = f.t.min(1.0);
                let a = ((f.life - f.t) * 5.0).clamp(0.0, 1.0);
                out.push((Look::Disc { pos: V2::new(f.pos.x, f.pos.y - 4.0), r: 4.0 + 6.0 * k }, "fairy".into(), a));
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
    fn fuerza_lunar_dispara() {
        let mut w = mundo_con("fairy-wind", true);
        let a = pon(&mut w, V2::new(150.0, 0.0));
        pasos(&mut w, 60);
        assert!(w.mx_find("moon", "fairy-wind").is_some());
        assert!(w.enemies[a].st_has(K::Atkdown));
    }

    #[test]
    fn viento_feerico_trae_la_experiencia() {
        let mut w = mundo_con("fairy-wind", false);
        pon(&mut w, V2::new(150.0, 0.0));
        w.gems.push(Gem { pos: V2::new(40.0, 0.0), xp: 1.0, pulled: false, kind: Pick::Xp });
        w.gems.push(Gem { pos: V2::new(0.0, 40.0), xp: 1.0, pulled: false, kind: Pick::Xp });
        pasos(&mut w, 30);
        assert!(w.gems.len() < 2 || w.gems.iter().any(|g| g.pulled));
    }

    #[test]
    fn campo_de_niebla_protege() {
        let mut w = mundo_con("dazzling-gleam", true);
        pon(&mut w, V2::new(50.0, 0.0));
        pasos(&mut w, 3);
        assert!(w.mist_t > 0.0);
        assert!((w.pl3_guard(100.0, "fire") - 70.0).abs() < 1e-3);
    }

    #[test]
    fn beso_drenaje_cura_y_escudo() {
        let mut w = mundo_con("draining-kiss", true);
        let a = pon(&mut w, V2::new(80.0, 0.0));
        w.player.hp_max = 1000.0;
        w.player.hp = 1000.0;
        pasos(&mut w, 60);
        assert!(dano(&w, a) > 0.0);
        assert!(w.pl_shield > 0.0);
    }

    #[test]
    fn carantona_nube() {
        let mut w = mundo_con("play-rough", true);
        let a = pon(&mut w, V2::new(40.0, 0.0));
        pasos(&mut w, 40);
        assert!(dano(&w, a) > 0.0);
    }

    #[test]
    fn voz_cautivadora_embelesa() {
        let mut w = mundo_con("disarming-voice", true);
        let a = pon(&mut w, V2::new(40.0, 0.0));
        pasos(&mut w, 2);
        assert!(w.enemies[a].st_has(K::Charm));
        assert!(w.enemies[a].st_has(K::Atkdown));
    }

    #[test]
    fn canon_floral_planta_flores() {
        let mut w = mundo_con("fleur-cannon", true);
        let a = pon(&mut w, V2::new(80.0, 0.0));
        pasos(&mut w, 90);
        assert!(dano(&w, a) > 0.0);
        assert!(w.mx_find("flower", "fleur-cannon").is_some());
    }

    #[test]
    fn ciclon_primavera_baja_ataque() {
        let mut w = mundo_con("springtide-storm", false);
        let a = pon(&mut w, V2::new(60.0, 0.0));
        let mut ok = false;
        for _ in 0..120 {
            w.step(Input::default());
            ok |= w.enemies[a].st_has(K::Atkdown);
        }
        assert!(ok);
    }
}
