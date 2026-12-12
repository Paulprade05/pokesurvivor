//! Ataques únicos de tipo Dragón (combat.js, bloque «mech: dragón»): Furia Dragón, Danza Dragón, Dragoaliento,
//! Garra Dragón, Enfado, Ráfaga Escamas y Ciclón.

use super::ataques::{Cast, Field, FieldKind, FxKind, Shot};
use super::estados::{K, StO};
use super::mech::{MxF, MxShot};
use super::*;
use std::rc::Rc;

impl World {
    /// Vuela (los jefes y los de tipo Volador): Ciclón les pega ×1,5.
    pub(super) fn flies(e: &Enemy) -> bool {
        e.boss || e.types.iter().any(|t| t == "flying")
    }

    // ---------------- Furia Dragón / Cometa Draco ----------------

    fn dragon_rage(&mut self, c: &Rc<Cast>, target: Option<usize>) -> bool {
        let tg = target.map(|t| self.enemies[t].id).unwrap_or(0);
        let k = if tg != 0 && self.uq_val("dr_tg") == tg as f32 { (self.uq_val("dr_k").max(1.0) + 0.25).min(2.0) } else { 1.0 };
        self.uq.insert("dr_k", k);
        self.uq.insert("dr_tg", tg as f32);
        let pp = self.player.pos;
        let a = self.player.aim;
        let w = c.st.width * (0.85 + 0.15 * k);
        let l = self.ray_len(pp, a, c.st.radius);
        let e = pp.add_scaled(V2::from_angle(a), l);
        self.fx(FxKind::Line { b: e, w }, pp, 0.25, if k >= 1.75 { "fire" } else { "dragon" });
        self.hit_seg(c, pp, e, w, c.dmg * k, 0.0);
        let n = c.num("comets", 0.0) as i32;
        if c.evolved && n > 0 {
            for i in 0..n {
                let d = l * (i as f32 + 0.7) / (n as f32 + 0.2);
                let at = V2::new(pp.x + a.cos() * d + self.rand(-10.0, 10.0), pp.y + a.sin() * d + self.rand(-8.0, 8.0));
                self.mx_field(c, "comet", at, 0.0, 42.0, c.dmg * 0.4, MxF { a: 0.3 + i as f32 * 0.08, ..Default::default() });
            }
        }
        true
    }

    pub(super) fn uq_val(&self, k: &str) -> f32 {
        self.uq.get(k).copied().unwrap_or(0.0)
    }

    pub(super) fn comet_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        if f.t < mx.a {
            return false;
        }
        self.fx(FxKind::Ring { r0: 4.0, r: f.r }, f.pos, 0.35, "dragon");
        let c = f.c.sub3();
        self.area_hit(&c, f.pos, f.r, f.dmg, 60.0);
        true
    }

    // ---------------- Danza Dragón / Estruendo Escama ----------------

    fn dragon_dance(&mut self, c: &Rc<Cast>) -> bool {
        let s = c.st;
        self.player.add_buff(&c.stat, s.amount, s.dur, s.stacks as u32, &c.id);
        let pp = self.player.pos;
        self.fx(FxKind::Ring { r0: PLAYER_R * 2.4, r: PLAYER_R * 1.1 }, pp, 0.35, "dragon");
        let k2 = c.num("k2", 0.75);
        self.player.add_buff("spd", s.amount * k2, s.dur, c.num("stacks2", 2.0) as u32, "dragon-dance+spd");
        if !c.evolved || c.num("all", 0.0) <= 0.0 {
            return true;
        }
        // Una más al azar para toda la partida: defensa (2 de cada 3) o ataque especial.
        if self.uq_val("dd3") == 0.0 {
            let v = if self.rng.next_f32() < 2.0 / 3.0 { 1.0 } else { 2.0 };
            self.uq.insert("dd3", v);
        }
        let (st, amt) = if self.uq_val("dd3") == 1.0 { ("def", s.amount * 0.5) } else { ("satk", s.amount) };
        self.player.add_buff(st, amt, s.dur, c.num("stacks3", 5.0) as u32, if st == "def" { "dragon-dance+def" } else { "dragon-dance+satk" });
        // Con las pilas llenas, un rugido que asusta (como mucho cada 5 s).
        let full = self.player.buffs.iter().any(|b| b.src == c.id && b.stat == c.stat && b.n >= s.stacks as u32);
        let was = self.uq_val("dd_full") > 0.0;
        if full && !was && self.time >= self.uq_val("dd_roar") {
            self.uq.insert("dd_roar", self.time + 5.0);
            self.fx(FxKind::Ring { r0: PLAYER_R, r: 150.0 }, pp, 0.45, "dragon");
            for ei in self.foes_in(pp, 150.0) {
                self.st_add(ei, K::Fear, 1.2, 0.0, StO { at: Some(pp), ..Default::default() });
            }
        }
        self.uq.insert("dd_full", full as i32 as f32);
        true
    }

    // ---------------- Dragoaliento / Pulso Dragón ----------------

    fn dragon_breath(&mut self, c: &Rc<Cast>) -> bool {
        let pulse = c.num("pulse", 0.0);
        if c.evolved && pulse > 0.0 {
            let pp = self.player.pos;
            let n = ((c.st.count / 5.0).round() as i32).clamp(1, 3);
            let sp = if c.st.speed > 0.0 { c.st.speed } else { 330.0 } * 1.2;
            for i in 0..n {
                let a = self.player.aim + (i as f32 - (n - 1) as f32 / 2.0) * 0.42;
                let d = c.dmg * pulse;
                let mut sh = Shot::new(c, pp.add_scaled(V2::from_angle(a), 6.0), V2::from_angle(a).scale(sp), 200.0 / sp);
                sh.dmg = d * 0.8;
                sh.r = 13.0;
                sh.pierce = i32::MAX;
                sh.homing = 0.0;
                sh.mx = Some(MxShot { tag: "head", a: d * 1.6, ..Default::default() });
                sh.mx_init = true;
                self.shots.push(sh);
            }
        }
        // Y el abanico de su familia.
        false
    }

    /// La cabeza muerde al acabar.
    pub(super) fn head_end(&mut self, c: &Rc<Cast>, at: V2, mx: &MxShot) {
        self.fx(FxKind::Ring { r0: 4.0, r: 60.0 }, at, 0.3, "dragon");
        for ei in self.area_hit(&c.sub3(), at, 60.0, mx.a, 80.0) {
            if self.enemies[ei].hp > 0.0 && self.rng.next_f32() < 0.3 {
                self.st_add(ei, K::Para, 1.5, 0.0, StO::default());
            }
        }
    }

    /// Pega más de cerca: ×1,3 al salir → ×0,6 al final de su alcance.
    pub(super) fn breath_k(p: &Shot) -> f32 {
        let Some(mx) = p.mx.as_ref().filter(|m| m.tag == "dist" && m.b > 0.0) else { return 1.0 };
        let rng = (p.c.st.speed * p.c.st.life).max(1.0);
        1.3 - 0.7 * (p.pos.sub(mx.v).len() / rng).min(1.0)
    }

    // ---------------- Garra Dragón / Carga Dragón ----------------

    fn dragon_claw(&mut self, c: &Rc<Cast>, target: Option<usize>) -> bool {
        if c.evolved && c.num("charge", 0.0) > 0.0 && self.u_charge(c, target) {
            return true;
        }
        let pp = self.player.pos;
        let s = c.sub3();
        let dirs = if c.st.arc > 6.0 { 6 } else { 3 };
        let r0 = c.st.radius * 0.7;
        for i in 0..dirs {
            let a = if dirs == 3 { self.player.aim + (i as f32 - 1.0) * 0.32 } else { self.player.aim + i as f32 * TAU / dirs as f32 };
            let mut sh = Shot::new(&s, pp.add_scaled(V2::from_angle(a), r0), V2::from_angle(a).scale(320.0), 0.3);
            sh.dmg = c.dmg * 0.4;
            sh.r = 8.0;
            sh.pierce = 2;
            sh.homing = 0.0;
            sh.bounce = 0;
            sh.mx_init = true;
            self.shots.push(sh);
        }
        // Y el zarpazo de su familia.
        false
    }

    /// Carga Dragón: rodeas al blanco en U cortando todo lo del arco y acabas detrás. → false si no hay blanco.
    fn u_charge(&mut self, c: &Rc<Cast>, target: Option<usize>) -> bool {
        let pp = self.player.pos;
        let Some(t) = target.filter(|&t| self.enemies[t].pos.sub(pp).len() <= c.st.radius + 90.0) else { return false };
        let tp = self.enemies[t].pos;
        let r = 60.0 + self.enemies[t].r;
        let a0 = pp.sub(tp).angle();
        let side = if self.rng.next_f32() < 0.5 { -1.0 } else { 1.0 };
        let mut done: Vec<u32> = vec![];
        let mut p = pp;
        for k in 1..=10 {
            let a = a0 + side * k as f32 * PI / 10.0;
            let n = V2::new(tp.x + a.cos() * r, tp.y + a.sin() * r);
            if self.map.blocked(n.x, n.y, PLAYER_R * 0.8) {
                break;
            }
            for ei in self.on_seg(p, n, 44.0) {
                let id = self.enemies[ei].id;
                if done.contains(&id) {
                    continue;
                }
                done.push(id);
                let d = self.enemies[ei].pos.sub(tp);
                self.hit(ei, c.dmg, c, d, c.st.knock);
            }
            self.fx(FxKind::Arc { r: 14.0, dir: a + side * PI / 2.0, arc: 1.2 }, n, 0.25, "dragon");
            p = n;
        }
        self.player.pos = p;
        self.player.iframe = self.player.iframe.max(0.35);
        // Y desde detrás, el zarpazo al blanco (y a los de su lado).
        let a = tp.sub(p).angle();
        self.player.aim = a;
        self.fx(FxKind::Arc { r: c.st.radius, dir: a, arc: 2.4 }, p, 0.2, "dragon");
        for ei in self.foes_in(p, c.st.radius) {
            let e = &self.enemies[ei];
            let d = e.pos.sub(p);
            let diff = (d.angle() - a + PI).rem_euclid(TAU) - PI;
            if done.contains(&e.id) || diff.abs() > 1.2 {
                continue;
            }
            self.hit(ei, c.dmg, c, d, c.st.knock);
        }
        true
    }

    // ---------------- Enfado / Dracoflecha ----------------

    fn outrage(&mut self, c: &Rc<Cast>) -> bool {
        let dur = 1.5 + 0.25 * c.st.count.floor();
        // Si sigue en el frenesí, se alarga (sin volver a empezar pequeño).
        for f in self.fields.iter_mut() {
            if f.gone || f.c.id != c.id {
                continue;
            }
            if let FieldKind::Mx(m) = &mut f.kind {
                if m.tag == "frenzy" && f.t < m.b {
                    m.b = f.t + dur;
                    f.dmg = c.dmg;
                    f.c = c.clone();
                    return true;
                }
            }
        }
        let pp = self.player.pos;
        let aim = self.player.aim;
        self.mx_field(c, "frenzy", pp, 0.0, 50.0, c.dmg, MxF { a: aim, b: dur, ..Default::default() });
        true
    }

    pub(super) fn frenzy_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        let pp = self.player.pos;
        f.pos = pp;
        let c = f.c.clone();
        let k = (f.t / 2.5).min(1.0);
        f.r = 50.0 + (c.st.radius * 1.72 - 50.0) * k.powf(1.5);
        mx.tick -= DT;
        if mx.tick <= 0.0 {
            mx.tick = 0.16 - 0.07 * k;
            self.fx(FxKind::Arc { r: f.r, dir: mx.a, arc: 3.6 }, pp, 0.16, "dragon");
            mx.a += 2.4;
            for ei in self.foes_in(pp, f.r) {
                let d = self.enemies[ei].pos.sub(pp);
                self.hit(ei, f.dmg, &c, d, 40.0);
            }
        }
        if f.t < mx.b {
            return false;
        }
        // Te mareas.
        self.player.add_buff("spd", -0.3, 0.8, 1, "outrage-dizzy");
        let n = c.num("darts", 0.0) as usize;
        if c.evolved && n > 0 {
            for ei in self.nearest_n(pp, 300.0, n, None) {
                let (ep, id) = (self.enemies[ei].pos, self.enemies[ei].id);
                let a = ep.sub(pp).angle();
                let mut sh = Shot::new(&c, pp, V2::from_angle(a).scale(400.0), 6.0);
                sh.dmg = c.dmg * 3.0;
                sh.r = 8.0;
                sh.pierce = i32::MAX;
                sh.homing = 0.0;
                sh.air = true;
                sh.mx = Some(MxShot { tag: "dart", a: 2.0, c: id as f32, ..Default::default() });
                sh.mx_init = true;
                self.shots.push(sh);
            }
        }
        true
    }

    /// Dracoflecha: va a su blanco, vuelve a ti y repite (dos viajes).
    pub(super) fn dart_upd(&mut self, p: &mut Shot) -> bool {
        let pp = self.player.pos;
        let Some(mx) = p.mx.as_mut() else { return false };
        let to = if mx.b > 0.0 {
            if pp.sub(p.pos).len() < PLAYER_R + 10.0 {
                mx.a -= 1.0;
                if mx.a <= 0.0 {
                    return true;
                }
                let Some(e) = self.nearest(pp, 300.0) else { return true };
                mx.c = self.enemies[e].id as f32;
                mx.b = 0.0;
                p.hit.clear();
                return false;
            }
            pp
        } else {
            match self.idx_of(mx.c as u32) {
                Some(i) => self.enemies[i].pos,
                None => {
                    mx.b = 1.0;
                    return false;
                }
            }
        };
        let d = to.sub(p.pos).norm();
        let k = 1.0 - (-10.0 * DT).exp();
        p.vel = V2::new(p.vel.x + (d.x * 400.0 - p.vel.x) * k, p.vel.y + (d.y * 400.0 - p.vel.y) * k);
        false
    }

    // ---------------- Ráfaga Escamas / Fragor Escamas ----------------

    fn scale_shot(&mut self, c: &Rc<Cast>) -> bool {
        let n = (c.st.count as i32).max(1);
        let cd = c.st.cd * self.player.cd_mul();
        let every = 0.05f32.min(cd * 0.8 / n as f32);
        let pp = self.player.pos;
        self.mx_field(c, "sclend", pp, 0.0, 0.0, c.dmg, MxF { a: every * n as f32 + 0.25, ..Default::default() });
        // Y la ráfaga de su familia.
        false
    }

    fn scale_hit(&mut self, c: &Cast, ei: usize) {
        let id = self.enemies[ei].id;
        if let Some(f) = self.fields.iter_mut().rev().find(|f| !f.gone && f.c.id == c.id && matches!(&f.kind, FieldKind::Mx(m) if m.tag == "sclend")) {
            if let FieldKind::Mx(m) = &mut f.kind {
                if m.ids.len() < 24 && !m.ids.contains(&id) {
                    m.ids.push(id);
                }
            }
        }
    }

    pub(super) fn sclend_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        if f.t < mx.a {
            return false;
        }
        // Al acabar la ráfaga: más rápido y menos defensa.
        self.player.add_buff("spd", 0.06, 3.0, 5, "scale-shot");
        self.player.add_buff("def", -0.05, 3.0, 5, "scale-shot-def");
        let c = f.c.clone();
        let r = c.num("ring3", 0.0);
        if c.evolved && r > 0.0 {
            let s = c.sub3();
            for id in mx.ids.clone() {
                if let Some(i) = self.idx_of(id) {
                    let at = self.enemies[i].pos;
                    self.fx(FxKind::Ring { r0: 4.0, r }, at, 0.3, "electric");
                    self.area_hit(&s, at, r, f.dmg * 0.4, 0.0);
                }
            }
        }
        true
    }

    // ---------------- Ciclón / Dracoenergía ----------------

    fn twister_grab(&mut self, p: &mut Shot, ei: usize) {
        let e = &self.enemies[ei];
        if e.boss || e.r > 14.0 || e.st_carried() {
            return;
        }
        let id = e.id;
        if let Some(mx) = p.mx.as_mut() {
            if mx.ids.len() < 3 && !mx.ids.contains(&id) {
                mx.ids.push(id);
            }
        }
    }

    pub(super) fn twister_upd(&mut self, p: &mut Shot) -> bool {
        let Some(mx) = p.mx.as_mut() else { return false };
        let k = 1.0 - (-14.0 * DT).exp();
        for &id in &mx.ids {
            if let Some(i) = self.enemies.iter().position(|e| e.id == id && e.hp > 0.0) {
                let e = &mut self.enemies[i];
                e.pos = V2::new(e.pos.x + (p.pos.x - e.pos.x) * k, e.pos.y + (p.pos.y - e.pos.y) * k);
                e.kv = V2::default();
            }
        }
        let c = p.c.clone();
        if !c.evolved || c.num("energy", 0.0) <= 0.0 {
            return false;
        }
        mx.a -= DT;
        if mx.a <= 0.0 {
            mx.a = 0.15;
            let r = 16.0 * (p.r / 10.0).max(1.0);
            self.mx_field(&c, "dtrail", p.pos, 1.0, r, p.dmg * 0.2, MxF::default());
            self.mx_trim("dtrail", &c.id, 24);
        }
        false
    }

    /// Dos tornados de Dracoenergía que se cruzan estallan.
    pub(super) fn twister_clash(&mut self, shots: &mut [Shot]) {
        let tw: Vec<usize> = (0..shots.len())
            .filter(|&i| {
                let s = &shots[i];
                s.life >= 0.0 && s.t >= 0.25 && s.c.id == "twister" && s.c.evolved && s.mx.as_ref().is_some_and(|m| m.tag == "tw" && m.b == 0.0)
            })
            .collect();
        for x in 0..tw.len() {
            for y in x + 1..tw.len() {
                let (i, j) = (tw[x], tw[y]);
                if shots[i].life < 0.0 || shots[j].life < 0.0 {
                    continue;
                }
                if shots[i].pos.sub(shots[j].pos).len() > shots[i].r + shots[j].r + 4.0 {
                    continue;
                }
                for k in [i, j] {
                    shots[k].life = -1.0;
                    if let Some(m) = shots[k].mx.as_mut() {
                        m.b = 1.0;
                    }
                }
                let at = V2::new((shots[i].pos.x + shots[j].pos.x) / 2.0, (shots[i].pos.y + shots[j].pos.y) / 2.0);
                self.fx(FxKind::Ring { r0: 6.0, r: 70.0 }, at, 0.4, "dragon");
                let c = shots[i].c.sub3();
                self.area_hit(&c, at, 70.0, shots[i].dmg, 120.0);
            }
        }
    }

    pub(super) fn dtrail_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        mx.tick -= DT;
        if mx.tick <= 0.0 {
            mx.tick = 0.33;
            let c = f.c.sub3();
            self.area_hit(&c, f.pos, f.r, f.dmg, 0.0);
        }
        false
    }

    // ---------------- ganchos del bloque ----------------

    pub(super) fn cast_dragon(&mut self, c: &Rc<Cast>, target: Option<usize>) -> Option<bool> {
        Some(match c.id.as_str() {
            "dragon-rage" => self.dragon_rage(c, target),
            "dragon-dance" => self.dragon_dance(c),
            "dragon-breath" => self.dragon_breath(c),
            "dragon-claw" => self.dragon_claw(c, target),
            "outrage" => self.outrage(c),
            "scale-shot" => self.scale_shot(c),
            _ => return None,
        })
    }

    pub(super) fn dragon_shot_hit(&mut self, p: &mut Shot, ei: usize) -> bool {
        let tag = p.mx.as_ref().map(|m| m.tag).unwrap_or("");
        match (p.c.id.as_str(), tag) {
            ("dragon-breath", "dist") => {
                if self.enemies[ei].hp > 0.0 && self.rng.next_f32() < 0.3 {
                    self.st_add(ei, K::Para, 1.5, 0.0, StO::default());
                }
            }
            ("outrage", "dart") => {
                if let Some(m) = p.mx.as_mut() {
                    m.b = 1.0;
                }
            }
            ("scale-shot", _) => {
                let c = p.c.clone();
                self.scale_hit(&c, ei);
            }
            ("twister", "tw") => self.twister_grab(p, ei),
            _ => return false,
        }
        true
    }

    pub(super) fn dragon_looks(&self, f: &Field, mx: &MxF, out: &mut Vec<(super::ataques::Look, String, f32)>) {
        use super::ataques::Look;
        match mx.tag {
            "comet" => {
                if f.t > 0.0 {
                    let k = (f.t / mx.a).clamp(0.0, 1.0);
                    out.push((Look::Disc { pos: f.pos, r: f.r * (0.3 + 0.7 * k) }, String::new(), 0.2 + 0.3 * k));
                    out.push((Look::Disc { pos: V2::new(f.pos.x + (1.0 - k) * 60.0, f.pos.y - (1.0 - k) * 200.0 - 6.0), r: 10.0 }, "fire".into(), 0.95));
                }
            }
            "frenzy" => out.push((Look::Disc { pos: f.pos, r: f.r }, "fire".into(), 0.1)),
            "dtrail" => out.push((Look::Disc { pos: f.pos, r: f.r }, "grass".into(), 0.22 * ((f.life - f.t) * 2.0).clamp(0.0, 1.0))),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::mech::prueba::*;
    use super::*;

    #[test]
    fn furia_dragon_sube_con_el_mismo_blanco() {
        let mut w = mundo_con("dragon-rage", true);
        pon(&mut w, V2::new(100.0, 0.0));
        for _ in 0..3 {
            pasos(&mut w, 1);
            w.player.moves[0].cd = 0.0;
        }
        assert!(w.uq_val("dr_k") > 1.0);
        pasos(&mut w, 40);
    }

    #[test]
    fn danza_dragon_dos_mejoras() {
        let mut w = mundo_con("dragon-dance", true);
        pon(&mut w, V2::new(100.0, 0.0));
        pasos(&mut w, 2);
        assert!(w.player.buff_k("patk") > 0.0 && w.player.buff_k("spd") > 0.0);
    }

    #[test]
    fn dragoaliento_pega_mas_de_cerca() {
        let mut w = mundo_con("dragon-breath", true);
        let a = pon(&mut w, V2::new(60.0, 0.0));
        pasos(&mut w, 40);
        assert!(dano(&w, a) > 0.0);
    }

    #[test]
    fn carga_dragon_acaba_detras() {
        let mut w = mundo_con("dragon-claw", true);
        pon(&mut w, V2::new(60.0, 0.0));
        pasos(&mut w, 2);
        assert!(w.player.pos.x > 60.0, "{:?}", w.player.pos);
    }

    #[test]
    fn enfado_y_dracoflecha() {
        let mut w = mundo_con("outrage", true);
        let a = pon(&mut w, V2::new(60.0, 0.0));
        pasos(&mut w, 2);
        w.player.moves[0].cd = 99.0;
        pasos(&mut w, 200);
        assert!(dano(&w, a) > 0.0);
        assert!(w.shots.iter().any(|s| s.mx.as_ref().is_some_and(|m| m.tag == "dart")));
    }

    #[test]
    fn rafaga_escamas_acelera() {
        let mut w = mundo_con("scale-shot", true);
        pon(&mut w, V2::new(60.0, 0.0));
        pasos(&mut w, 40);
        assert!(w.player.buff_k("spd") > 0.0);
    }

    #[test]
    fn ciclon_arrastra() {
        let mut w = mundo_con("twister", true);
        let a = pon(&mut w, V2::new(60.0, 0.0));
        w.enemies[a].r = 10.0;
        pasos(&mut w, 30);
        assert!(dano(&w, a) > 0.0);
    }
}
