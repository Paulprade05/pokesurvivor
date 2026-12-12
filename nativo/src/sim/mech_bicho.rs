//! Ataques únicos de tipo Bicho (combat.js, bloque «Bicho»): Picadura, Disparo Demora, Zumbido, Rayo Señal,
//! Ida y Vuelta, Pin Misil y Al Ataque.

use super::ataques::{Cast, Field, FieldKind, FxKind, Shot};
use super::estados::{K, StO};
use super::mech::MxF;
use super::*;
use std::rc::Rc;

impl World {
    // ---------------- Picadura / Tijera X ----------------

    /// Cada mordisco cura un 1 % (como mucho un 3 % por segundo); evolucionado, marca para un crítico seguro.
    fn bite_after(&mut self, c: &Cast, ei: usize) {
        let now = self.time;
        if now - self.bite.0 > 1.0 {
            self.bite = (now, 0.0);
        }
        if self.bite.1 < 0.03 {
            self.bite.1 += 0.01;
            self.player.hp = (self.player.hp + self.player.hp_max * 0.01).min(self.player.hp_max);
        }
        if c.evolved && self.enemies[ei].hp > 0.0 {
            self.st_add(ei, K::MarkX, 6.0, 0.0, StO::default());
        }
    }

    // ---------------- Disparo Demora / Red Viscosa ----------------

    /// Ata a varios enemigos entre sí (no se separan más de 60 px) y los frena; evolucionado, además una red.
    fn string_shot(&mut self, c: &Rc<Cast>, target: Option<usize>) -> bool {
        let pp = self.player.pos;
        let n = ((c.st.count as usize) + 1).max(2);
        let Some(first) = target.filter(|&t| self.enemies[t].pos.sub(pp).len() <= 240.0).or_else(|| self.nearest(pp, 240.0)) else { return true };
        let mut list = vec![first];
        while list.len() < n {
            let last = self.enemies[*list.last().unwrap()].pos;
            let skip: Vec<u32> = list.iter().map(|&i| self.enemies[i].id).collect();
            match self.nearest_skip(last, 200.0, &skip) {
                Some(b) => list.push(b),
                None => break,
            }
        }
        let slow = if c.st.slow > 0.0 { c.st.slow } else { 0.5 };
        for &ei in &list {
            let ep = self.enemies[ei].pos;
            self.fx(FxKind::Line { b: ep, w: 1.5 }, pp, 0.2, "normal");
            self.hit(ei, c.dmg, c, V2::default(), 0.0);
            if self.enemies[ei].hp > 0.0 {
                self.enemies[ei].apply_slow(slow, 0.6);
            }
        }
        let ids: Vec<u32> = list.iter().map(|&i| self.enemies[i].id).collect();
        let at = self.enemies[first].pos;
        // Uno solo: queda atado al suelo donde está (pts[0]).
        let pts = if ids.len() == 1 { vec![(at, 1.0)] } else { vec![] };
        let life = if c.st.dur > 0.0 { c.st.dur } else { 4.0 };
        self.mx_field(c, "tie", at, life, 60.0, c.dmg, MxF { ids: ids.clone(), pts, ..Default::default() });
        self.mx_trim("tie", &c.id, 3);
        if c.evolved {
            let cx = list.iter().fold(V2::default(), |s, &i| s.add_scaled(self.enemies[i].pos, 1.0 / list.len() as f32));
            let r = 110.0 * self.player.area().sqrt();
            self.mx_field(c, "web", cx, 6.0 * self.player.dur_k(), r, c.dmg, MxF::default());
            self.mx_trim("web", &c.id, 2);
        }
        true
    }

    pub(super) fn tie_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        // La cadena: el ancla (si hay) y los atados.
        let mut chain: Vec<(Option<usize>, V2)> = mx.pts.iter().map(|p| (None, p.0)).collect();
        for &id in &mx.ids {
            match self.idx_of(id) {
                Some(i) => chain.push((Some(i), self.enemies[i].pos)),
                None => chain.push((None, V2::new(f32::NAN, f32::NAN))),
            }
        }
        let mut alive = 0;
        for k in 0..chain.len().saturating_sub(1) {
            let (a, b) = (chain[k], chain[k + 1]);
            if a.1.x.is_nan() || b.1.x.is_nan() {
                continue;
            }
            alive += 1;
            let pa = a.0.map(|i| self.enemies[i].pos).unwrap_or(a.1);
            let pb = b.0.map(|i| self.enemies[i].pos).unwrap_or(b.1);
            let d = pb.sub(pa);
            let l = d.len();
            if l <= f.r || l < 1.0 {
                continue;
            }
            // Se arrastran: los dos se acercan (un jefe o el suelo no se mueven).
            let ex = (l - f.r) / l;
            let ma = a.0.is_some_and(|i| !self.enemies[i].boss);
            let mb = b.0.is_some_and(|i| !self.enemies[i].boss);
            let (ka, kb) = match (ma, mb) {
                (true, true) => (0.5, 0.5),
                (true, false) => (1.0, 0.0),
                (false, true) => (0.0, 1.0),
                _ => (0.0, 0.0),
            };
            if let Some(i) = a.0 {
                self.enemies[i].pos = pa.add_scaled(d, ex * ka);
            }
            if let Some(i) = b.0 {
                self.enemies[i].pos = pb.add_scaled(d, -ex * kb);
            }
        }
        mx.tick -= DT;
        if mx.tick <= 0.0 {
            mx.tick = 0.5;
            let c = f.c.clone();
            let slow = if c.st.slow > 0.0 { c.st.slow } else { 0.5 };
            for &id in &mx.ids.clone() {
                if let Some(i) = self.idx_of(id) {
                    self.enemies[i].apply_slow(slow, 0.6);
                    self.hit(i, f.dmg * 0.2, &c, V2::default(), 0.0);
                }
            }
        }
        if let Some(Some(i)) = chain.first().map(|x| x.0) {
            f.pos = self.enemies[i].pos;
        }
        alive == 0
    }

    pub(super) fn web_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        mx.tick -= DT;
        if mx.tick > 0.0 {
            return false;
        }
        mx.tick = 0.3;
        for ei in self.foes_in(f.pos, f.r) {
            let id = self.enemies[ei].id;
            if !mx.ids.contains(&id) {
                // El primer paso: atrapado 1 s.
                mx.ids.push(id);
                self.st_add(ei, K::Root, 1.0, 0.0, StO::default());
            }
            self.enemies[ei].apply_slow(0.6, 0.4);
        }
        let c = f.c.clone();
        self.area_hit(&c, f.pos, f.r, f.dmg * 0.12, 0.0);
        false
    }

    // ---------------- Zumbido / Enjambre ----------------

    /// Cada pulso baja la defensa (vulnerable +1, hasta 3); con 3, además los aparta. Enjambre: ×1,6 a esos.
    fn bug_buzz(&mut self, c: &Rc<Cast>) -> bool {
        let pp = self.player.pos;
        let r = c.st.radius.max(20.0);
        self.fx(FxKind::Ring { r0: r * 0.5, r }, pp, 0.28, &c.typ);
        for ei in self.foes_in(pp, r) {
            let full = self.enemies[ei].st_n(K::Vuln) >= 3;
            let d = self.enemies[ei].pos.sub(pp);
            self.hit(ei, c.dmg * if c.evolved && full { 1.6 } else { 1.0 }, c, d, if full { 120.0 } else { 0.0 });
            if self.enemies[ei].hp <= 0.0 {
                continue;
            }
            if !full {
                self.st_stack(ei, K::Vuln, 1, 5, 5.0);
            } else if let Some(v) = self.enemies[ei].sts.as_mut().and_then(|s| s.get_mut(K::Vuln)) {
                v.t = v.t.max(5.0);
            }
        }
        true
    }

    // ---------------- Rayo Señal / Megacuerno ----------------

    fn signal_hit(&mut self, p: &Shot, ei: usize) {
        if self.enemies[ei].hp <= 0.0 {
            return;
        }
        let c = p.c.clone();
        let marked = self.enemies[ei].st_has(K::Mark);
        self.confuse_on(ei, &c, 0.15, 1.5);
        self.st_add(ei, K::Mark, 5.0, 0.0, StO::default());
        if c.evolved {
            // Megacuerno: a los 0,25 s brota un cuerno de luz bajo él que lo lanza al aire.
            let (id, at) = (self.enemies[ei].id, self.enemies[ei].pos);
            self.mx_field(&c, "horn", at, 0.75, 40.0, p.dmg * if marked { 1.5 } else { 1.0 }, MxF { ids: vec![id], ..Default::default() });
        }
    }

    pub(super) fn horn_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        if f.t < 0.25 {
            return false;
        }
        let c = f.c.clone();
        if let Some(ei) = mx.ids.first().and_then(|&id| self.idx_of(id)).filter(|&i| self.enemies[i].pos.sub(f.pos).len() < f.r) {
            self.hit(ei, f.dmg, &c.sub3(), V2::new(0.0, -1.0), 0.0);
            if self.enemies[ei].hp > 0.0 && !self.enemies[ei].boss {
                self.st_add(ei, K::Air, 0.6, 0.0, StO { h: Some(34.0), ..Default::default() });
            }
        }
        true
    }

    // ---------------- Ida y Vuelta / Sanguijuela ----------------

    fn u_turn(&mut self, c: &Rc<Cast>) -> bool {
        let s0 = self.player.pos;
        self.uq_pass = 0;
        let aim = self.player.aim;
        self.dash(c, aim);
        self.leech(c);
        self.mx_field(c, "back", self.player.pos, 0.4, 0.0, c.dmg, MxF { pts: vec![(s0, 0.0)], ..Default::default() });
        true
    }

    /// Sanguijuela: cura un 2 % por enemigo atravesado (hasta 5).
    fn leech(&mut self, c: &Cast) {
        if !c.evolved || self.uq_pass == 0 {
            return;
        }
        let k = self.uq_pass.min(5) as f32;
        self.player.hp = (self.player.hp + self.player.hp_max * 0.02 * k).min(self.player.hp_max);
    }

    pub(super) fn back_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        if f.t < 0.16 {
            return false;
        }
        // De vuelta a donde estabas, golpeando otra vez el camino.
        let x0 = self.player.pos;
        self.move_player_to(mx.pts[0].0);
        self.player.iframe = self.player.iframe.max(0.25);
        let c = f.c.clone();
        self.uq_pass = 0;
        let w = if c.st.width > 0.0 { c.st.width } else { 34.0 };
        let e = self.player.pos;
        self.fx(FxKind::Line { b: e, w: 6.0 }, x0, 0.22, "bug");
        let hit = self.hit_seg(&c, x0, e, w, c.dmg, c.st.knock);
        self.uq_pass = hit.len() as u32;
        self.leech(&c);
        // El siguiente ataque de tu vínculo, ya.
        for m in self.player.moves.iter_mut() {
            if m.id != c.id && m.cd > 0.05 {
                m.cd = 0.05;
            }
        }
        true
    }

    // ---------------- Pin Misil / Aguijón Letal ----------------

    fn pin_hit(&mut self, p: &Shot, ei: usize) {
        let c = p.c.clone();
        if self.pin_ko(&c, ei) {
            return;
        }
        self.st_stack(ei, K::Pins, 1, 9, 4.0);
        let n = self.enemies[ei].st_n(K::Pins);
        if n >= 5 {
            if let Some(x) = self.enemies[ei].sts.as_mut().and_then(|s| s.get_mut(K::Pins)) {
                x.n = 0;
            }
            let at = self.enemies[ei].pos;
            self.fx(FxKind::Ring { r0: 4.0, r: 30.0 }, at, 0.25, "bug");
            let d = p.dmg * 0.6 * n as f32;
            self.hit(ei, d, &c.sub3(), V2::default(), 0.0);
            let me = self.enemies[ei].id;
            for q in self.foes_in(at, 26.0) {
                if self.enemies[q].id != me {
                    let dd = self.enemies[q].pos.sub(at);
                    self.hit(q, d * 0.4, &c.sub3(), dd, 30.0);
                }
            }
            self.pin_ko(&c, ei);
        }
    }

    /// Aguijón Letal: si ha caído, +3 % de ataque físico para toda la partida (hasta 10 veces). → ¿ha caído?
    fn pin_ko(&mut self, c: &Cast, ei: usize) -> bool {
        let ko = self.enemies[ei].hp <= 0.0;
        if ko && c.evolved {
            self.player.add_buff("patk", 0.03, 1e6, 10, "pin-missile*");
        }
        ko
    }

    // ---------------- Al Ataque / Escaramuza ----------------

    /// Las abejas van todas a tu blanco (el último al que le diste).
    pub(super) fn mech_ally_target(&self, c: &Cast) -> Option<u32> {
        if c.id != "attack-order" {
            return None;
        }
        let pp = self.player.pos;
        self.last_hit.filter(|&id| self.idx_of(id).is_some_and(|i| self.enemies[i].pos.sub(pp).len() < 320.0))
    }

    /// Escaramuza: además de las abejas (la familia), una colmena que suelta una cada segundo.
    fn attack_order(&mut self, c: &Rc<Cast>) -> bool {
        if c.evolved && !self.fields.iter().any(|f| !f.gone && f.c.id == c.id && matches!(&f.kind, FieldKind::Mx(m) if m.tag == "hive")) {
            let pp = self.player.pos;
            let at = V2::new(pp.x + self.rand(-20.0, 20.0), pp.y + self.rand(10.0, 20.0));
            self.mx_field(c, "hive", at, 6.0 * self.player.dur_k(), 0.0, c.dmg, MxF { tick: 1.0, ..Default::default() });
        }
        false
    }

    pub(super) fn hive_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        mx.tick -= DT;
        if mx.tick <= 0.0 {
            mx.tick = 1.0;
            let c = f.c.clone();
            let a = self.rand(0.0, TAU);
            let sp = if c.st.speed > 0.0 { c.st.speed } else { 150.0 };
            let r = if c.st.size > 0.0 { c.st.size } else { 7.0 };
            let at = V2::new(f.pos.x, f.pos.y - 8.0);
            self.fields.push(Field {
                kind: FieldKind::Ally { vel: V2::from_angle(a).scale(sp), tgt: None, look: 0.0, wa: a, log: vec![] },
                pos: at,
                t: 0.0,
                life: 3.0,
                r,
                dmg: c.dmg,
                c: c.clone(),
                gone: false,
            });
        }
        false
    }

    // ---------------- ganchos del bloque ----------------

    pub(super) fn cast_bicho(&mut self, c: &Rc<Cast>, target: Option<usize>) -> Option<bool> {
        Some(match c.id.as_str() {
            "string-shot" => self.string_shot(c, target),
            "bug-buzz" => self.bug_buzz(c),
            "u-turn" => self.u_turn(c),
            "attack-order" => self.attack_order(c),
            _ => return None,
        })
    }

    pub(super) fn bicho_after(&mut self, c: &Cast, ei: usize) {
        match c.id.as_str() {
            "bug-bite" => self.bite_after(c, ei),
            "u-turn" => self.uq_pass += 1,
            _ => {}
        }
    }

    pub(super) fn bicho_shot_hit(&mut self, p: &mut Shot, ei: usize) -> bool {
        match p.c.id.as_str() {
            "signal-beam" => self.signal_hit(p, ei),
            "pin-missile" => self.pin_hit(p, ei),
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::super::mech::prueba::*;
    use super::*;

    #[test]
    fn picadura_cura_y_tijera_x_marca() {
        let mut w = mundo_con("bug-bite", true);
        w.player.hp = 1e8;
        let a = pon(&mut w, V2::new(30.0, 0.0));
        pasos(&mut w, 2);
        assert!(w.player.hp > 1e8);
        assert!(dano(&w, a) > 0.0);
    }

    #[test]
    fn disparo_demora_ata() {
        let mut w = mundo_con("string-shot", false);
        let a = pon(&mut w, V2::new(80.0, 0.0));
        let b = pon(&mut w, V2::new(200.0, 0.0));
        pasos(&mut w, 2);
        w.player.moves[0].cd = 99.0;
        pasos(&mut w, 20);
        let d = w.enemies[b].pos.sub(w.enemies[a].pos).len();
        assert!(d <= 61.0, "atados a 60 px: {d}");
    }

    #[test]
    fn zumbido_tres_pilas_y_aparta() {
        let mut w = mundo_con("bug-buzz", false);
        let a = pon(&mut w, V2::new(30.0, 0.0));
        pasos(&mut w, 120);
        assert_eq!(w.enemies[a].st_n(K::Vuln), 3);
    }

    #[test]
    fn ida_y_vuelta_vuelve() {
        let mut w = mundo_con("u-turn", false);
        let a = pon(&mut w, V2::new(60.0, 0.0));
        pasos(&mut w, 2);
        w.player.moves[0].cd = 99.0;
        pasos(&mut w, 30);
        assert!(w.player.pos.len() < 20.0, "vuelves: {:?}", w.player.pos);
        assert!(dano(&w, a) > 0.0);
    }

    #[test]
    fn pin_misil_estalla_a_5() {
        let mut w = mundo_con("pin-missile", false);
        let a = pon(&mut w, V2::new(60.0, 0.0));
        let c = Rc::new(w.baked(0).unwrap());
        let s = Shot::new(&c, V2::default(), V2::default(), 1.0);
        for _ in 0..4 {
            w.pin_hit(&s, a);
        }
        assert_eq!(w.enemies[a].st_n(K::Pins), 4);
        let d = dano(&w, a);
        w.pin_hit(&s, a);
        assert_eq!(w.enemies[a].st_n(K::Pins), 0);
        assert!(dano(&w, a) > d);
    }

    #[test]
    fn rayo_senal_senala() {
        let mut w = mundo_con("signal-beam", false);
        let a = pon(&mut w, V2::new(80.0, 0.0));
        let mut ok = false;
        for _ in 0..60 {
            w.step(Input::default());
            ok |= w.enemies[a].st_has(K::Mark);
        }
        assert!(ok);
    }

    #[test]
    fn escaramuza_pone_colmena() {
        let mut w = mundo_con("attack-order", true);
        pon(&mut w, V2::new(80.0, 0.0));
        pasos(&mut w, 2);
        assert!(w.fields.iter().any(|f| matches!(&f.kind, FieldKind::Mx(m) if m.tag == "hive")));
    }
}
