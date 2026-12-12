//! Zonas elementales (combat.js zone): fuego, lava, agua, vapor, hielo, electricidad, hierba y arcoíris en el suelo.
//! Golpean cada `every` s a los que están dentro y reaccionan entre sí al crearse una encima de otra
//! (fuego + hierba = incendio, fuego + agua = vapor que confunde, electricidad + agua = agua electrificada...).
//! Son campos propios (`FieldKind::Mx`, etiqueta "zone") con su `Zone` en `MxF::z`.

use super::ataques::{seg_dist2, Cast, Field, FieldKind, Look};
use super::estados::{K, StO};
use super::mech::MxF;
use super::*;
use std::rc::Rc;

/// Zonas de un mismo dueño como mucho (ZCAP).
const ZCAP: usize = 24;

#[derive(Clone, Debug, Default)]
pub enum ZShape {
    #[default]
    Circle,
    /// Segmento de a a b (ancho `w`).
    Line(V2, V2),
    /// Brazos desde el centro (ángulos) de largo `len` (ancho `w`).
    Arms(Vec<f32>, f32),
}

#[derive(Clone, Debug)]
pub struct Zone {
    pub elem: &'static str,
    pub shape: ZShape,
    pub w: f32,
    pub every: f32,
    pub tk: f32,
    pub burn: f32,
    pub slow: f32,
    /// Estado que pone a los de dentro (tipo, duración, valor).
    pub st: Option<(K, f32, f32)>,
    /// Va pegada a este enemigo (id; 0: quieta).
    pub follow: u32,
    /// Crece de r0 a r1 en t s.
    pub grow: Option<(f32, f32, f32)>,
    /// Lo suyo de cada paso (tickFn) o a cada enemigo (each), por nombre.
    pub hook: &'static str,
    /// Lo suyo del gancho: un contador y los ya tocados (ids).
    pub k: u32,
    pub ids: Vec<u32>,
}

impl Default for Zone {
    fn default() -> Self {
        Zone { elem: "fire", shape: ZShape::Circle, w: 20.0, every: 0.33, tk: 0.02, burn: 0.0, slow: 0.0, st: None, follow: 0, grow: None, hook: "", k: 0, ids: vec![] }
    }
}

/// El tipo de cada elemento (ELEM_TYPE).
pub fn elem_type(elem: &str) -> &'static str {
    match elem {
        "fire" | "lava" | "sacred" | "whitehot" => "fire",
        "water" | "steam" => "water",
        "ice" => "ice",
        "elec" | "elecwater" => "electric",
        "grass" => "grass",
        _ => "normal",
    }
}
fn hot(elem: &str) -> bool {
    matches!(elem, "fire" | "lava" | "sacred" | "whitehot")
}

impl Zone {
    pub fn of(elem: &'static str) -> Self {
        Zone { elem, ..Default::default() }
    }
    fn reach(&self, r: f32) -> f32 {
        match &self.shape {
            ZShape::Circle => r,
            ZShape::Line(a, b) => b.sub(*a).len() / 2.0 + self.w,
            ZShape::Arms(_, len) => len + self.w,
        }
    }
    fn has(&self, c: V2, r: f32, p: V2, rr: f32) -> bool {
        match &self.shape {
            ZShape::Circle => p.sub(c).len() <= r + rr,
            ZShape::Line(a, b) => seg_dist2(*a, *b, p) <= (self.w / 2.0 + rr).powi(2),
            ZShape::Arms(arms, len) => arms.iter().any(|&a| {
                let e = V2::new(c.x + a.cos() * len, c.y + a.sin() * len * 0.8);
                seg_dist2(c, e, p) <= (self.w / 2.0 + rr).powi(2)
            }),
        }
    }
}

impl World {
    /// Una zona nueva (zone): la pone, quita las más viejas del tope y reacciona con las de debajo.
    pub(super) fn zone(&mut self, c: &Rc<Cast>, pos: V2, r: f32, life: f32, dmg: f32, z: Zone) {
        let pos = match &z.shape {
            ZShape::Line(a, b) => V2::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0),
            _ => pos,
        };
        let mut n = 0;
        for f in self.fields.iter_mut().rev() {
            if !f.gone && matches!(&f.kind, FieldKind::Mx(m) if m.tag == "zone") {
                n += 1;
                if n >= ZCAP {
                    f.gone = true;
                }
            }
        }
        let mut f = Field { kind: FieldKind::Mx(MxF { tag: "zone", z: Some(Box::new(z)), ..Default::default() }), pos, t: 0.0, life, r, dmg, c: c.clone(), gone: false };
        if self.zone_react(&mut f) {
            return;
        }
        self.fields.push(f);
    }

    fn zref(f: &mut Field) -> Option<&mut Zone> {
        match &mut f.kind {
            FieldKind::Mx(m) => m.z.as_deref_mut(),
            _ => None,
        }
    }

    fn zone_set(f: &mut Field, elem: &'static str) {
        if let Some(z) = Self::zref(f) {
            z.elem = elem;
        }
    }

    /// Reacciones al crear una zona encima de otra (zoneReact) → true: la nueva se apaga.
    fn zone_react(&mut self, f: &mut Field) -> bool {
        let Some(nz) = Self::zref(f).cloned() else { return false };
        let fr = nz.reach(f.r);
        let mut steam: Vec<(Rc<Cast>, V2, f32)> = vec![];
        let mut out = false;
        for z in self.fields.iter_mut() {
            if z.gone || (z.life > 0.0 && z.t >= z.life) {
                continue;
            }
            let Some(oz) = Self::zref(z).cloned() else { continue };
            let rr = oz.reach(z.r) + fr;
            if z.pos.sub(f.pos).len() > rr {
                continue;
            }
            let b = oz.elem;
            if hot(nz.elem) && b == "grass" {
                // Incendio: la hierba pasa a fuego, crece y quema más.
                Self::zone_set(z, "fire");
                z.r *= 1.2;
                z.dmg = z.dmg.max(f.dmg) * 1.5;
                z.life = z.t + 2.2;
                if let Some(q) = Self::zref(z) {
                    q.burn = 1.0;
                }
            } else if hot(nz.elem) && (b == "water" || b == "steam") {
                // Vapor: se apagan las dos y queda una nube que confunde un momento.
                z.gone = true;
                steam.push((z.c.clone(), z.pos, z.r.max(30.0)));
                out = true;
                break;
            } else if hot(nz.elem) && b == "ice" {
                Self::zone_set(z, "water");
                z.life = z.t + 2.0;
                if let Some(q) = Self::zref(z) {
                    q.st = Some((K::Wet, 3.0, 0.0));
                    q.slow = 0.0;
                }
            } else if nz.elem == "elec" && (b == "water" || b == "steam") {
                Self::zone_set(z, "elecwater");
                z.dmg = z.dmg.max(f.dmg * 0.5);
                z.life = z.t + 2.0;
                if let Some(q) = Self::zref(z) {
                    q.st = Some((K::Para, 1.5, 0.0));
                }
            } else if nz.elem == "ice" && b == "water" {
                Self::zone_set(z, "ice");
                z.life = z.t + 2.5;
                if let Some(q) = Self::zref(z) {
                    q.st = Some((K::Chill, 0.1, 1.0));
                }
            } else if nz.elem == "water" && (b == "fire" || b == "lava") {
                z.gone = true;
                steam.push((z.c.clone(), z.pos, z.r.max(30.0)));
            }
        }
        for (c, p, r) in steam {
            self.zone(&c, p, r, 2.0, 0.0, Zone { every: 0.5, st: Some((K::Confuse, 0.8, 0.0)), ..Zone::of("steam") });
        }
        out
    }

    /// Un paso de una zona (zoneUpd).
    pub(super) fn zone_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        let Some(mut z) = mx.z.take() else { return true };
        let done = self.zone_step(f, &mut z);
        mx.z = Some(z);
        done
    }

    fn zone_step(&mut self, f: &mut Field, z: &mut Zone) -> bool {
        if z.follow == u32::MAX {
            if self.player.hp <= 0.0 {
                return true;
            }
            f.pos = self.player.pos;
        } else if z.follow != 0 {
            match self.idx_of(z.follow).filter(|&i| self.enemies[i].hp > 0.0) {
                Some(i) => f.pos = self.enemies[i].pos,
                None => return true,
            }
        }
        if let Some((r0, r1, t)) = z.grow {
            f.r = r0 + (r1 - r0) * (f.t / t).min(1.0);
        }
        z.tk -= DT;
        if z.tk <= 0.0 {
            z.tk += z.every;
            let typ = elem_type(z.elem);
            let mut ho = Cast { typ: typ.into(), sub: true, ..(*f.c).clone() };
            ho.st.burn = z.burn;
            ho.st.slow = z.slow;
            ho.st.poison = 0.0;
            if f.dmg > 0.0 && matches!(z.shape, ZShape::Circle) {
                self.props_area(f.pos, f.r, f.dmg);
            }
            for ei in self.foes_in(f.pos, z.reach(f.r) + 20.0) {
                let (p, r) = (self.enemies[ei].pos, self.enemies[ei].r);
                if !z.has(f.pos, f.r, p, r) {
                    continue;
                }
                if !self.zone_each(f, z, ei) {
                    continue;
                }
                if f.dmg > 0.0 {
                    self.hit(ei, f.dmg, &ho, p.sub(f.pos), 0.0);
                } else {
                    let e = &mut self.enemies[ei];
                    if z.slow > 0.0 {
                        e.st.slow = e.st.slow.max(z.slow.min(0.8));
                        e.st.slow_t = e.st.slow_t.max(z.every + 0.3);
                    }
                    if z.burn > 0.0 {
                        e.st.burn = (e.st.burn + z.burn).min(8.0);
                        e.st.burn_t = 3.0;
                    }
                }
                if let Some((k, d, v)) = z.st {
                    if self.enemies[ei].hp > 0.0 {
                        self.st_add(ei, k, d, v, StO::default());
                    }
                }
            }
        }
        self.zone_tick(f, z)
    }

    /// Lo de cada enemigo de dentro (each) → false: a ése no le hace nada.
    fn zone_each(&mut self, f: &Field, z: &mut Zone, ei: usize) -> bool {
        self.hielo_each(f, z, ei)
    }

    /// Lo de cada paso de la zona (tickFn) → true: se acaba.
    fn zone_tick(&mut self, f: &mut Field, z: &mut Zone) -> bool {
        match z.hook {
            "rainbow" => {
                // Arcoíris: dentro, +15 % de crítico y un 1 % de vida por segundo.
                let p = &mut self.player;
                if p.hp > 0.0 && p.pos.sub(f.pos).len() <= f.r {
                    self.uq.insert("crit_k", 0.15);
                    self.uq.insert("crit_t", self.time + 0.3);
                    p.hp = (p.hp + p.hp_max * 0.01 * DT).min(p.hp_max);
                }
                false
            }
            "efield" => {
                // Y a ti no te pueden frenar.
                self.ps.slow = 0.0;
                false
            }
            _ => false,
        }
    }

    /// Crítico de más del arcoíris (critK/critT).
    pub(super) fn rainbow_crit(&self) -> f32 {
        if self.uq_val("crit_t") > self.time {
            self.uq_val("crit_k")
        } else {
            0.0
        }
    }

    pub(super) fn zone_looks(f: &Field, mx: &MxF, a: f32, out: &mut Vec<(Look, String, f32)>) {
        let Some(z) = mx.z.as_deref() else { return };
        let a = a * (f.t * 8.0).min(1.0) * if z.elem == "steam" { 0.7 } else { 1.0 };
        let typ = elem_type(z.elem).to_string();
        match &z.shape {
            ZShape::Circle => {
                out.push((Look::Disc { pos: f.pos, r: f.r }, typ.clone(), 0.3 * a));
                out.push((Look::Ring { pos: f.pos, r: f.r, w: 1.5 }, typ, 0.6 * a));
            }
            ZShape::Line(p, q) => out.push((Look::Line { a: *p, b: *q, w: z.w }, typ, 0.35 * a)),
            ZShape::Arms(arms, len) => {
                for &g in arms {
                    let e = V2::new(f.pos.x + g.cos() * len, f.pos.y + g.sin() * len * 0.8);
                    out.push((Look::Line { a: f.pos, b: e, w: z.w }, typ.clone(), 0.35 * a));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::mech::prueba::*;
    use super::*;

    #[test]
    fn zona_quema_y_reacciona() {
        let mut w = mundo_con("ember", false);
        let a = pon(&mut w, V2::new(200.0, 200.0));
        w.player.moves[0].cd = 99.0;
        let c = Rc::new(w.baked(0).unwrap());
        w.zone(&c, V2::new(200.0, 200.0), 30.0, 2.0, 5.0, Zone { burn: 1.0, ..Zone::of("fire") });
        pasos(&mut w, 30);
        assert!(dano(&w, a) > 0.0);
        assert!(w.enemies[a].st.burn > 0.0);
        // Agua encima: vapor que confunde.
        w.zone(&c, V2::new(200.0, 200.0), 30.0, 2.0, 0.0, Zone::of("water"));
        assert!(w.fields.iter().any(|f| matches!(&f.kind, FieldKind::Mx(m) if m.z.as_ref().is_some_and(|z| z.elem == "steam"))));
        pasos(&mut w, 40);
        assert!(w.enemies[a].st_has(K::Confuse));
    }
}
