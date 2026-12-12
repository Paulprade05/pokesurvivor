//! Ataques únicos de tipo Normal (combat.js, bloque «mech: normal»): Placaje, Ataque Rápido, Danza Espada,
//! Maquinación, Agilidad, Fortaleza, Golpe Cuerpo, Vozarrón, Sustituto, Hiperrayo, Giro Rápido, Meteoros y
//! Canto Mortal.

use super::ataques::{in_arc, Cast, Field, FieldKind, FxKind, Look, Shot, WIPE_H, WIPE_W};
use super::estados::{Fall, K, StO};
use super::jefes::HzKind;
use super::mech::{MxF, MxShot};
use super::*;
use std::rc::Rc;

/// Un enemigo lanzado como un bolo (TOSSED de la web): rueda, golpea a los que toca y (Derribo) estalla.
#[derive(Clone, Debug)]
pub struct Toss {
    pub id: u32,
    pub v: V2,
    pub t: f32,
    pub t0: f32,
    pub k: f32,
    pub chain: i32,
    pub hit: Vec<u32>,
    /// Derribo: radio y × del estallido al chocar.
    pub boom: Option<(f32, f32)>,
    pub c: Rc<Cast>,
    pub dmg: f32,
}

/// Rayo Prisma: los tipos que prueba (el que más daño haga a su blanco).
const PRISM: [&str; 17] =
    ["fire", "water", "grass", "electric", "ice", "fighting", "poison", "ground", "flying", "psychic", "bug", "rock", "ghost", "dragon", "dark", "steel", "fairy"];
const TRI: [&str; 3] = ["fire", "ice", "electric"];

impl World {
    /// Las pilas de un potenciador de este origen.
    pub(super) fn stacks_of(&self, stat: &str, src: &str) -> u32 {
        self.player.buffs.iter().find(|b| b.stat == stat && b.src == src).map_or(0, |b| b.n)
    }

    /// Empuja a un enemigo (shoveE): los jefes no se mueven.
    pub(super) fn shove_e(&mut self, ei: usize, n: V2, k: f32) {
        let e = &mut self.enemies[ei];
        if !e.boss {
            e.kv = e.kv.add_scaled(n, k);
        }
    }

    /// El centro del grupo más apretado a menos de r (crowd).
    pub(super) fn crowd3(&self, p: V2, r: f32) -> Option<V2> {
        let near = self.foes_in(p, r);
        if near.is_empty() {
            return None;
        }
        let step = (near.len() / 12).max(1);
        let (mut best, mut bn) = (near[0], -1i32);
        for &i in near.iter().step_by(step) {
            let n = near.iter().filter(|&&o| self.enemies[o].pos.sub(self.enemies[i].pos).len() < 60.0).count() as i32;
            if n > bn {
                bn = n;
                best = i;
            }
        }
        let bp = self.enemies[best].pos;
        let (mut s, mut c) = (V2::default(), 0.0);
        for &o in &near {
            let q = self.enemies[o].pos;
            if q.sub(bp).len() < 60.0 {
                s = s.add_scaled(q, 1.0);
                c += 1.0;
            }
        }
        Some(s.scale(1.0 / c))
    }

    /// Invulnerable un momento al embestir (invul: menos si embistes seguido).
    pub(super) fn invul3(&mut self, t: f32) {
        let gap = self.player.dash_at.map(|a| self.time - a).unwrap_or(1.0);
        self.player.dash_at = Some(self.time);
        self.player.iframe = self.player.iframe.max(t.min(gap * 0.6));
    }

    /// Lo que puedes avanzar desde tu sitio hacia `a` hasta `max` sin chocar (pathLen).
    pub(super) fn path_len3(&self, a: f32, max: f32) -> f32 {
        let (from, dir) = (self.player.pos, V2::from_angle(a));
        let mut len = 0.0;
        let mut d = 8.0;
        while d <= max {
            let p = from.add_scaled(dir, d);
            if self.map.blocked(p.x, p.y, PLAYER_R * 0.8) {
                break;
            }
            len = d;
            d += 8.0;
        }
        len
    }

    fn lvl_of(&self, id: &str) -> u32 {
        self.player.moves.iter().find(|m| m.id == id).map_or(1, |m| if m.evolved { 5 } else { m.lvl })
    }

    // ---------------- lo de cada paso (tick / idle / bolos) ----------------

    /// Ataque Rápido, Maquinación y Fortaleza evolucionados: lo suyo de cada paso.
    pub(super) fn normal_tick(&mut self, c: &Cast) {
        if !c.evolved {
            return;
        }
        match c.id.as_str() {
            "quick-attack" => self.quick_auto(c),
            "nasty-plot" => self.geomancy(c),
            "harden" => {
                // Defensa Férrea: las pilas no caducan mientras no te golpeen.
                let dur = if c.st.dur > 0.0 { c.st.dur } else { 7.0 };
                let hurt = self.uq.contains_key("hurt_at") && self.uq_val("hurt_at") > self.time - dur;
                if !hurt {
                    if let Some(b) = self.player.buffs.iter_mut().find(|b| b.stat == c.stat && b.src == c.id && b.n > 0) {
                        b.t = b.t.max(dur);
                    }
                }
            }
            _ => {}
        }
    }

    /// Los bolos ruedan (tossTick).
    pub(super) fn tick_toss(&mut self) {
        let mut list = std::mem::take(&mut self.tossed);
        let mut more: Vec<Toss> = vec![];
        list.retain_mut(|q| {
            let Some(ei) = self.idx_of(q.id) else { return false };
            q.t -= DT;
            if self.enemies[ei].hp <= 0.0 || q.t <= 0.0 {
                return false;
            }
            let (pos, r) = (self.enemies[ei].pos, self.enemies[ei].r);
            let np = pos.add_scaled(q.v, DT);
            if self.map.blocked(np.x, np.y, r * 0.7) {
                if let Some(b) = q.boom {
                    self.toss_boom(q, pos, b);
                }
                return false;
            }
            let e = &mut self.enemies[ei];
            e.pos = np;
            e.kv = V2::default();
            q.v = q.v.scale(0.12f32.powf(DT));
            for bi in self.foes_in(np, r + 2.0) {
                let bid = self.enemies[bi].id;
                if bi == ei || q.hit.contains(&bid) {
                    continue;
                }
                q.hit.push(bid);
                let c = q.c.sub3();
                self.hit(bi, q.dmg * q.k, &c, q.v, 40.0);
                if let Some(b) = q.boom {
                    let at = self.enemies[bi].pos;
                    self.toss_boom(q, at, b);
                    return false;
                }
                if q.chain > 0 && !self.enemies[bi].boss && self.enemies[bi].hp > 0.0 {
                    more.push(Toss {
                        id: bid,
                        v: q.v.scale(0.85),
                        t: q.t0 * 0.85,
                        t0: q.t0 * 0.85,
                        chain: q.chain - 1,
                        hit: vec![bid, q.id],
                        ..q.clone()
                    });
                }
            }
            true
        });
        self.tossed = list;
        for q in more {
            self.toss(q);
        }
    }

    fn toss(&mut self, q: Toss) -> bool {
        if let Some(o) = self.tossed.iter_mut().find(|o| o.id == q.id) {
            o.v = q.v;
            o.t = o.t.max(q.t);
            return true;
        }
        if self.tossed.len() >= 12 {
            return false;
        }
        self.tossed.push(q);
        true
    }

    fn toss_boom(&mut self, q: &Toss, at: V2, (r, k): (f32, f32)) {
        let r = r * self.player.area();
        self.fx(FxKind::Ring { r0: 4.0, r }, at, 0.3, "ground");
        let c = q.c.sub3();
        self.area_hit(&c, at, r, q.dmg * k, 60.0);
    }

    // ---------------- Placaje / Derribo ----------------

    fn tackle(&mut self, c: &Rc<Cast>) -> bool {
        let aim = self.player.aim;
        if c.evolved {
            // Derribo: la embestida te lleva 40 px hacia delante.
            let l = self.path_len3(aim, 40.0);
            self.player.pos = self.player.pos.add_scaled(V2::from_angle(aim), l);
        }
        let pp = self.player.pos;
        let s = c.st;
        let half = s.arc.min(TAU) / 2.0;
        self.fx(FxKind::Arc { r: s.radius, dir: aim, arc: s.arc.min(TAU) }, pp, 0.18, &c.typ);
        if c.evolved {
            self.fx(FxKind::Ring { r0: PLAYER_R, r: s.radius }, pp, 0.3, "ground");
        }
        let sp = 380.0 * self.player.pspd_k();
        let chain = if self.lvl_of(&c.id) >= 5 { 2 } else { 1 };
        for ei in self.foes_in(pp, s.radius) {
            let ep = self.enemies[ei].pos;
            if !in_arc(pp, ep, aim, half) {
                continue;
            }
            let n = ep.sub(pp).norm();
            let boss = self.enemies[ei].boss;
            // Los jefes no ruedan (Derribo: les hace ×1,5); los demás salen rodando como bolos.
            self.hit(ei, c.dmg * if c.evolved && boss { 1.5 } else { 1.0 }, c, n, if boss { s.knock } else { 0.0 });
            if !boss && self.enemies[ei].hp > 0.0 {
                let id = self.enemies[ei].id;
                self.toss(Toss {
                    id,
                    v: n.scale(sp),
                    t: 0.3,
                    t0: 0.3,
                    k: 0.5,
                    chain,
                    hit: vec![id],
                    boom: c.evolved.then_some((36.0, 0.6)),
                    c: c.clone(),
                    dmg: c.dmg,
                });
            }
        }
        true
    }

    // ---------------- Ataque Rápido / Velocidad Extrema ----------------

    fn quick_dash(&mut self, c: &Rc<Cast>, k: f32, inv: f32) {
        let aim = self.player.aim;
        let from = self.player.pos;
        let s = c.st;
        // Cruza a través del blanco (un poco más allá), no se queda delante.
        let want = match self.nearest(from, s.radius * 1.3) {
            Some(t) => (s.radius * 1.3).min(self.enemies[t].pos.sub(from).len() + self.enemies[t].r + 26.0),
            None => s.radius,
        };
        let len = self.path_len3(aim, want);
        let dir = V2::from_angle(aim);
        let to = from.add_scaled(dir, len);
        self.player.pos = to;
        self.invul3(inv);
        let w = if s.width > 0.0 { s.width } else { 34.0 };
        self.hit_seg(c, from, to, w, c.dmg * k, s.knock);
        self.fx(FxKind::Line { b: to, w: w * 0.5 }, from, 0.2, if c.evolved { "electric" } else { "normal" });
    }

    /// Velocidad Extrema: se lanza sola si algo va a tocarte (una vez cada 1,2 s).
    fn quick_auto(&mut self, c: &Cast) {
        if self.uq_val("qa_auto") > self.time || self.player.hp <= 0.0 {
            return;
        }
        let pp = self.player.pos;
        let mut ang = None;
        for ei in self.foes_in(pp, PLAYER_R + 24.0) {
            if self.enemies[ei].st.stun_t > 0.0 {
                continue;
            }
            ang = Some(self.enemies[ei].pos.sub(pp).angle());
            break;
        }
        if ang.is_none() {
            // Hacia quien lo disparó.
            ang = self.foe_shots.iter().find(|s| s.pos.sub(pp).len() < 30.0).map(|s| s.vel.scale(-1.0).angle());
        }
        let Some(a) = ang else { return };
        self.uq.insert("qa_auto", self.time + 1.2);
        let a0 = self.player.aim;
        self.player.aim = a;
        self.quick_dash(&Rc::new(c.clone()), 1.5, 0.35);
        self.player.aim = a0;
    }

    // ---------------- Danza Espada / Tambor ----------------

    fn swords_dance(&mut self, c: &Rc<Cast>) -> bool {
        let s = c.st;
        let max = s.stacks as u32;
        // Tambor: con más de la mitad de vida las pilas saltan al máximo.
        if c.evolved && self.player.hp > self.player.hp_max * 0.5 && self.stacks_of(&c.stat, &c.id) + 1 < max {
            for _ in 0..max {
                self.player.add_buff(&c.stat, s.amount, s.dur, max, &c.id);
            }
            let pp = self.player.pos;
            self.fx(FxKind::Ring { r0: PLAYER_R, r: PLAYER_R * 4.0 }, pp, 0.35, "fire");
        }
        self.buff3(c);
        if self.stacks_of(&c.stat, &c.id) >= max {
            let n = if c.evolved { 4 } else { 2 };
            let life = 3.0 * self.player.dur_k();
            if let Some(i) = self.mx_find3("swords", &c.id) {
                let f = &mut self.fields[i];
                f.t = 0.0;
                f.life = life;
                if let FieldKind::Mx(m) = &mut f.kind {
                    m.k = n;
                }
            } else {
                let pp = self.player.pos;
                let dmg = 6.0 * self.atk_for("physical");
                self.mx_field(c, "swords", pp, life, 40.0, dmg, MxF { k: n, ..Default::default() });
            }
        }
        true
    }

    fn buff3(&mut self, c: &Cast) {
        let s = c.st;
        self.player.add_buff(&c.stat, s.amount, s.dur, s.stacks as u32, &c.id);
        let pp = self.player.pos;
        self.fx(FxKind::Ring { r0: PLAYER_R * 2.4, r: PLAYER_R * 1.1 }, pp, 0.35, &c.typ);
    }

    pub(super) fn mx_find3(&self, tag: &str, id: &str) -> Option<usize> {
        self.fields.iter().position(|f| !f.gone && f.c.id == id && matches!(&f.kind, FieldKind::Mx(m) if m.tag == tag))
    }

    fn sword_pts(&self, f: &Field, mx: &MxF) -> Vec<V2> {
        let pp = self.player.pos;
        (0..mx.k.max(1)).map(|i| {
            let a = mx.a + i as f32 * TAU / mx.k.max(1) as f32;
            V2::new(pp.x + a.cos() * 40.0, pp.y + a.sin() * 28.0)
        }).filter(|_| f.life > 0.0).collect()
    }

    pub(super) fn swords_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        if self.player.hp <= 0.0 {
            return true;
        }
        f.pos = self.player.pos;
        mx.a += DT * 5.0;
        let c = f.c.sub3();
        for q in self.sword_pts(f, mx) {
            for ei in self.foes_in(q, 10.0) {
                let id = self.enemies[ei].id;
                if mx.log.iter().any(|&(i, t)| i == id && f.t - t < 0.4) {
                    continue;
                }
                mx.log.retain(|x| x.0 != id);
                mx.log.push((id, f.t));
                let d = self.enemies[ei].pos.sub(self.player.pos);
                let cc = Cast { cat: "physical".into(), ..(*c).clone() };
                self.hit(ei, f.dmg, &cc, d, 30.0);
            }
        }
        if mx.log.len() > 200 {
            mx.log.clear();
        }
        false
    }

    // ---------------- Maquinación / Geocontrol ----------------

    fn nasty_plot(&mut self, c: &Rc<Cast>) -> bool {
        self.buff3(c);
        // Al máximo (y cada 4 s mientras dure): el siguiente golpe especial, crítico seguro.
        if self.stacks_of(&c.stat, &c.id) >= c.st.stacks as u32 && self.uq_val("next_sp") == 0.0 && self.uq_val("plan_at") <= self.time {
            self.uq.insert("next_sp", 1.0);
            self.uq.insert("plan_at", self.time + 4.0);
            let pp = self.player.pos;
            self.fx(FxKind::Ring { r0: 2.0, r: 22.0 }, pp, 0.35, "psychic");
        }
        true
    }

    /// Geocontrol: quieto 1,5 s, runas en el suelo y tres estadísticas de golpe (moverte cancela la carga).
    fn geomancy(&mut self, c: &Cast) {
        let g = if self.pl_v < 24.0 { self.uq_val("geo") + DT } else { 0.0 };
        self.uq.insert("geo", g);
        if g >= 1.5 {
            self.uq.insert("geo", 0.0);
            self.player.add_buff("satk", c.st.amount, 8.0, 1, "geomancy");
            for _ in 0..2 {
                self.player.add_buff("spd", 0.1, 8.0, 2, "geomancy");
                self.player.add_buff("def", 0.07, 8.0, 2, "geomancy");
            }
            let pp = self.player.pos;
            self.fx(FxKind::Ring { r0: PLAYER_R, r: PLAYER_R * 5.0 }, pp, 0.5, "grass");
        }
    }

    // ---------------- Agilidad / Cambio de Marcha ----------------

    fn agility(&mut self, c: &Rc<Cast>) -> bool {
        self.buff3(c);
        let t = self.time;
        // Al máximo: a veces esquivas (mx_dodge).
        if self.stacks_of(&c.stat, &c.id) >= c.st.stacks as u32 {
            self.uq.insert("dodge_k", 0.2);
            self.uq.insert("dodge_t", t + c.st.dur);
        }
        if c.evolved {
            // Cambio de Marcha: la velocidad de más se vuelve daño (gear_k) mientras dure.
            self.uq.insert("gear_t", t + c.st.dur);
        }
        true
    }

    /// Cambio de Marcha: +1 % de daño por cada 2 % de velocidad de más (hasta +40 %).
    pub(super) fn gear_k(&self) -> f32 {
        if self.uq_val("gear_t") <= self.time {
            return 1.0;
        }
        1.0 + ((self.player.spd_mul() - 1.0).max(0.0) / 2.0).min(0.4)
    }

    /// Agilidad al máximo y Doble Equipo: a veces esquivas (antes que los escudos).
    pub(super) fn mx_dodge(&mut self) -> bool {
        let t = self.time;
        let mut k = 0.0;
        if self.uq_val("dodge_t") > t {
            k = self.uq_val("dodge_k");
        }
        if self.uq_val("team_t") > t {
            k = f32::max(k, 0.15);
        }
        if k <= 0.0 || self.rng.next_f32() >= k {
            return false;
        }
        self.player.iframe = self.player.iframe.max(0.3);
        let pp = self.player.pos;
        self.fx(FxKind::Ring { r0: PLAYER_R, r: PLAYER_R * 2.0 }, pp, 0.25, "flying");
        true
    }

    /// Maquinación: ¿este golpe es el crítico seguro? (lo gasta).
    pub(super) fn plan_crit(&mut self, c: &Cast) -> bool {
        if c.cat == "special" && self.uq_val("next_sp") > 0.0 {
            self.uq.insert("next_sp", 0.0);
            return true;
        }
        false
    }

    // ---------------- Fortaleza / Defensa Férrea ----------------

    fn harden(&mut self, c: &Rc<Cast>) -> bool {
        self.buff3(c);
        if c.evolved {
            // Dos pilas por uso.
            self.player.add_buff(&c.stat, c.st.amount, c.st.dur, c.st.stacks as u32, &c.id);
        }
        true
    }

    /// Te tocan con Fortaleza: al máximo rebotan aturdidos; Defensa Férrea con más de 3 pilas, les devuelves el 25 %.
    pub(super) fn harden_touched(&mut self, ei: usize) {
        let Some(i) = self.player.moves.iter().position(|m| m.id == "harden") else { return };
        let Some(c) = self.baked(i) else { return };
        let n = self.stacks_of(&c.stat, &c.id);
        if n == 0 || self.enemies[ei].hp <= 0.0 {
            return;
        }
        let nv = self.enemies[ei].pos.sub(self.player.pos).norm();
        if n >= c.st.stacks as u32 {
            let e = &mut self.enemies[ei];
            e.apply_stun(0.2 * if e.boss { 0.35 } else { 1.0 });
            self.shove_e(ei, nv, 220.0);
            self.ps.slow = 0.0;
        }
        if c.evolved && n > 3 {
            let d = (self.enemies[ei].dmg * 0.25).max(1.0);
            let e = &mut self.enemies[ei];
            e.hp -= d;
            e.dmg_in += d;
            e.flash = 0.1;
            let id = e.id;
            self.note_dmg(id, d);
        }
    }

    // ---------------- Golpe Cuerpo / Gigaimpacto ----------------

    fn body_slam(&mut self, c: &Rc<Cast>) -> bool {
        let pp = self.player.pos;
        let (t, h) = if c.evolved { (0.5, 80.0) } else { (0.35, 40.0) };
        // Al centro del grupo cercano (como mucho 90 px; Gigaimpacto, 110).
        let mut to = pp;
        if let Some(q) = self.crowd3(pp, 150.0) {
            let d = q.sub(pp);
            let l = d.len();
            if l > 1.0 {
                let len = self.path_len3(d.angle(), l.min(if c.evolved { 110.0 } else { 90.0 }));
                to = pp.add_scaled(d.norm(), len);
            }
        }
        self.invul3(t + 0.05);
        self.mx_field(c, "slam", to, t + 0.4, 0.0, c.dmg, MxF { a: t, b: h, pts: vec![(pp, 0.0)], ..Default::default() });
        true
    }

    pub(super) fn slam_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        if self.player.hp <= 0.0 {
            return true;
        }
        let k = (f.t / mx.a).min(1.0);
        let from = mx.pts[0].0;
        // Tu Pokémon salta (va por el suelo; la altura sólo se pinta).
        self.player.pos = from.add_scaled(f.pos.sub(from), k);
        if k >= 1.0 && !mx.done {
            mx.done = true;
            self.slam_land(&f.c.clone(), f.pos);
        }
        mx.done
    }

    fn slam_land(&mut self, c: &Rc<Cast>, at: V2) {
        let evo = c.evolved;
        let r = c.st.radius * if evo { 1.65 } else { 1.05 };
        self.fx(FxKind::Ring { r0: 6.0, r }, at, 0.35, if evo { "ghost" } else { "normal" });
        let dmg = c.dmg;
        for ei in self.foes_in(at, r) {
            let d = self.enemies[ei].pos.sub(at);
            self.hit(ei, dmg, c, d, if evo { 0.0 } else { c.st.knock });
            if self.enemies[ei].hp <= 0.0 {
                continue;
            }
            // Gigaimpacto: los lanza al aire 0,6 s y al caer dañan a su alrededor.
            if evo {
                let fall = Fall { r: 24.0, dmg: dmg * 0.4, typ: c.typ.clone() };
                self.st_add(ei, K::Air, 0.6, 0.0, StO { fall: Some(fall), ..Default::default() });
            } else if self.rng.next_f32() < 0.3 {
                self.st_add(ei, K::Para, 2.0, 0.0, StO::default());
            }
        }
    }

    // ---------------- Vozarrón / Alboroto ----------------

    fn voice_ring(&mut self, c: &Rc<Cast>, k: f32, count: bool) {
        let s = c.st;
        let r1 = 170.0 * (if s.size > 0.0 { s.size } else { 7.0 }) / 7.0;
        let t = 0.5 / ((if s.speed > 0.0 { s.speed } else { 260.0 }) / 260.0);
        let dmg = c.dmg * k * (s.count.max(1.0) / 9.0).powf(0.7);
        let pp = self.player.pos;
        self.mx_field(c, "voice", pp, t + 0.15, 20.0, dmg, MxF { a: r1, b: t, k: count as i32, ..Default::default() });
    }

    pub(super) fn voice_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        f.r = 20.0 + (mx.a - 20.0) * (f.t / mx.b).min(1.0);
        if f.t > mx.b {
            return false;
        }
        // Atraviesa paredes (es sonido): a cada uno, una vez, cuando le llega el anillo.
        let c = f.c.clone();
        for ei in self.foes_in(f.pos, f.r + 6.0) {
            let id = self.enemies[ei].id;
            if mx.ids.contains(&id) {
                continue;
            }
            mx.ids.push(id);
            let d = self.enemies[ei].pos.sub(f.pos);
            self.hit(ei, f.dmg, &c, d, 40.0);
            if self.enemies[ei].hp <= 0.0 {
                continue;
            }
            if d.len() < 50.0 + self.enemies[ei].r {
                self.interrupt(ei);
            }
            if mx.k > 0 {
                let n = self.voice_cnt.entry(id).or_insert(0);
                *n += 1;
                if *n >= 3 {
                    *n = 0;
                    self.st_add(ei, K::Confuse, 2.0, 0.0, StO::default());
                }
            }
        }
        if self.voice_cnt.len() > 300 {
            self.voice_cnt.clear();
        }
        false
    }

    fn hyper_voice(&mut self, c: &Rc<Cast>) -> bool {
        if !c.evolved {
            self.voice_ring(c, 0.95, false);
            return true;
        }
        // Alboroto: 2,4 s de anillos (uno cada 0,4 s) desde donde estés; con 3, confusos.
        if let Some(i) = self.mx_find3("uproar", &c.id) {
            self.fields[i].t = 0.0;
            return true;
        }
        self.voice_cnt.clear();
        let pp = self.player.pos;
        self.mx_field(c, "uproar", pp, 2.4, 0.0, 0.0, MxF::default());
        true
    }

    pub(super) fn uproar_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        if self.player.hp <= 0.0 {
            return true;
        }
        f.pos = self.player.pos;
        mx.tick -= DT;
        if mx.tick <= 0.0 {
            mx.tick = 0.4;
            let c = f.c.clone();
            self.voice_ring(&c, 0.75, true);
        }
        false
    }

    // ---------------- Sustituto / Doble Equipo ----------------

    fn substitute(&mut self, c: &Rc<Cast>) -> bool {
        if c.evolved {
            self.double_team(c);
        } else {
            self.doll(c);
        }
        true
    }

    fn doll(&mut self, c: &Rc<Cast>) {
        let a = self.player.aim + PI + self.rand(-0.5, 0.5);
        let pp = self.player.pos;
        let at = V2::new(pp.x + a.cos() * 26.0, pp.y + a.sin() * 20.0);
        // El que se quita para dejar sitio al nuevo también estalla.
        let olds: Vec<usize> = (0..self.fields.len()).filter(|&i| {
            let f = &self.fields[i];
            !f.gone && f.c.id == c.id && matches!(&f.kind, FieldKind::Mx(m) if m.tag == "doll")
        }).collect();
        let keep = (c.st.count as usize).max(1) - 1;
        for &i in olds.iter().take(olds.len().saturating_sub(keep)) {
            let (pos, dmg, cc) = (self.fields[i].pos, self.fields[i].dmg, self.fields[i].c.clone());
            self.doll_boom(&cc, pos, dmg);
            self.fields[i].gone = true;
        }
        let dur = if c.st.dur > 0.0 { c.st.dur } else { 6.0 };
        let hp = self.player.hp_max * 0.25;
        let r = 160.0 * (if c.st.range > 0.0 { c.st.range } else { 280.0 }) / 280.0;
        self.mx_field(c, "doll", at, dur + 0.05, r, c.dmg, MxF { a: hp, b: dur, tick: 0.4, ..Default::default() });
    }

    fn doll_boom(&mut self, c: &Rc<Cast>, at: V2, dmg: f32) {
        let r = 70.0 * self.player.area();
        self.fx(FxKind::Ring { r0: 4.0, r }, at, 0.35, "normal");
        let c = c.sub3();
        self.area_hit(&c, at, r, dmg * 2.5, 120.0);
    }

    pub(super) fn doll_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        // Atrae a los de alrededor: van a por él, no a por ti.
        mx.done2 = !mx.done2;
        if (f.t / 0.25).floor() != ((f.t - DT) / 0.25).floor() || f.t <= DT {
            for ei in self.foes_in(f.pos, f.r) {
                self.st_add(ei, K::Charm, 0.45, 0.0, StO { at: Some(f.pos), ..Default::default() });
            }
        }
        // Los que lo tocan le pegan.
        for ei in self.foes_in(f.pos, 12.0) {
            let id = self.enemies[ei].id;
            if mx.log.iter().any(|&(i, t)| i == id && f.t - t < 0.55) {
                continue;
            }
            mx.log.retain(|x| x.0 != id);
            mx.log.push((id, f.t));
            mx.a -= if self.enemies[ei].dmg > 0.0 { self.enemies[ei].dmg } else { 6.0 };
        }
        // Pincha a los que tiene alrededor.
        mx.tick -= DT;
        let c = f.c.clone();
        if mx.tick <= 0.0 {
            mx.tick = (if c.st.rate > 0.0 { c.st.rate } else { 0.4 }) * 1.4;
            let sr = 48.0 * self.player.area();
            self.fx(FxKind::Ring { r0: 4.0, r: sr }, f.pos, 0.2, "normal");
            let s3 = c.sub3();
            self.area_hit(&s3, f.pos, sr, f.dmg * 0.7, 30.0);
        }
        if mx.a <= 0.0 || f.t >= mx.b {
            self.doll_boom(&c, f.pos, f.dmg);
            return true;
        }
        false
    }

    fn double_team(&mut self, c: &Rc<Cast>) {
        for f in &mut self.fields {
            if f.c.id == c.id && matches!(&f.kind, FieldKind::Mx(m) if m.tag == "team") {
                f.gone = true;
            }
        }
        let life = if c.st.dur > 0.0 { c.st.dur } else { 6.0 };
        self.uq.insert("team_t", self.time + life);
        let pp = self.player.pos;
        // pts: cada copia (ángulo, cuándo vuelve; 0 = está).
        let pts = vec![(V2::new(0.0, 0.0), 0.0), (V2::new(PI, 0.0), 0.0)];
        self.mx_field(c, "team", pp, life + 0.05, 0.0, c.dmg, MxF { b: life, pts, ..Default::default() });
    }

    fn team_pos(&self, a: f32) -> V2 {
        let pp = self.player.pos;
        V2::new(pp.x + a.cos() * 60.0, pp.y + a.sin() * 42.0)
    }

    pub(super) fn team_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        if self.player.hp <= 0.0 || f.t >= mx.b {
            self.uq.insert("team_t", 0.0);
            return true;
        }
        f.pos = self.player.pos;
        mx.tick -= DT;
        let lure = mx.tick <= 0.0;
        if lure {
            mx.tick = 0.25;
        }
        let c = f.c.clone();
        let mut alive = 0;
        for k in 0..mx.pts.len() {
            mx.pts[k].0.x += DT * 3.2;
            let (a, back) = (mx.pts[k].0.x, mx.pts[k].1);
            if back > 0.0 {
                // Vuelve a salir 1 s después, mientras dure.
                if f.t < back {
                    continue;
                }
                mx.pts[k].1 = 0.0;
            }
            alive += 1;
            let q = self.team_pos(a);
            if lure {
                let r = 120.0 * self.player.area();
                for ei in self.foes_in(q, r) {
                    self.st_add(ei, K::Charm, 0.45, 0.0, StO { at: Some(q), ..Default::default() });
                }
            }
            // Al tocarla desaparece con un destello que aturde alrededor.
            if !self.foes_in(q, 8.0).is_empty() {
                mx.pts[k].1 = f.t + 1.0;
                self.fx(FxKind::Ring { r0: 4.0, r: 60.0 }, q, 0.3, "normal");
                let s3 = c.sub3();
                for ei in self.foes_in(q, 60.0) {
                    let d = self.enemies[ei].pos.sub(q);
                    self.hit(ei, f.dmg * 3.0, &s3, d, 80.0);
                    let e = &mut self.enemies[ei];
                    if e.hp > 0.0 {
                        e.apply_stun(0.4 * if e.boss { 0.35 } else { 1.0 });
                    }
                }
            }
        }
        // Mientras quede alguna, esquivas el 15 %.
        self.uq.insert("team_t", if alive > 0 { self.time + 0.1 } else { 0.0 });
        false
    }

    // ---------------- Hiperrayo / Rayo Prisma ----------------

    fn best_type(&self, ei: Option<usize>) -> &'static str {
        let Some(ei) = ei else { return "normal" };
        let types = &self.enemies[ei].types;
        let (mut best, mut bk) = ("normal", 1.0);
        for t in PRISM {
            let k = self.datos.type_mult(t, types);
            if k > bk {
                bk = k;
                best = t;
            }
        }
        best
    }

    fn prism_st(&mut self, t: &str, ei: usize) {
        let pp = self.player.pos;
        let boss = self.enemies[ei].boss;
        let o = StO::default();
        match t {
            "fire" => {
                let e = &mut self.enemies[ei];
                e.st.burn = (e.st.burn + 2.0).min(8.0);
                e.st.burn_t = 3.0;
            }
            "water" => {
                self.st_add(ei, K::Wet, 4.0, 0.0, o);
            }
            "ice" => {
                self.st_add(ei, K::Freeze, 0.8, 0.0, o);
            }
            "electric" => {
                self.st_add(ei, K::Para, 2.0, 0.0, o);
            }
            "poison" => self.enemies[ei].apply_poison(2.0),
            "grass" => {
                self.st_add(ei, K::Root, 1.0, 0.0, o);
            }
            "ground" => {
                self.st_add(ei, K::Mud, 3.0, 2.0, o);
            }
            "rock" => self.enemies[ei].apply_stun(if boss { 0.15 } else { 0.4 }),
            "psychic" => {
                self.st_add(ei, K::Confuse, 1.5, 0.0, o);
            }
            "ghost" => {
                self.st_add(ei, K::Fear, 1.2, 0.0, StO { at: Some(pp), ..Default::default() });
            }
            "dark" => {
                self.st_add(ei, K::Atkdown, 3.0, 0.3, o);
            }
            "fairy" => {
                self.st_add(ei, K::Infat, 1.2, 0.0, o);
            }
            "dragon" => {
                self.st_stack(ei, K::Vuln, 2, 5, 4.0);
            }
            "steel" | "fighting" => {
                self.st_stack(ei, K::Vuln, 1, 5, 4.0);
            }
            "bug" => {
                self.st_add(ei, K::Atkdown, 3.0, 0.2, o);
            }
            "flying" => {
                let n = self.enemies[ei].pos.sub(pp).norm();
                self.shove_e(ei, n, 260.0);
            }
            _ => {}
        }
    }

    fn hyper_beam(&mut self, c: &Rc<Cast>) -> bool {
        let at = if c.st.charge > 0.0 { c.st.charge } else { 0.75 };
        let pp = self.player.pos;
        self.fx(FxKind::Ring { r0: PLAYER_R * 3.2, r: PLAYER_R * 0.8 }, pp, at, &c.typ);
        self.mx_field(c, "hbeam", pp, at + 0.6, 0.0, c.dmg, MxF { a: at, ..Default::default() });
        true
    }

    pub(super) fn hbeam_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        if self.player.hp <= 0.0 {
            return true;
        }
        let c = f.c.clone();
        if !mx.done {
            f.pos = self.player.pos;
            if f.t < mx.a {
                return false;
            }
            mx.done = true;
            let ang = self.player.aim;
            let mut typ = "normal";
            if c.evolved {
                // Rayo Prisma: el tipo que más daño hace a su blanco.
                let p0 = self.player.pos.add_scaled(V2::from_angle(ang), 120.0);
                typ = self.best_type(self.nearest(p0, 200.0));
            }
            mx.k = PRISM.iter().position(|&t| t == typ).map_or(-1, |i| i as i32);
            mx.b = ang;
            let len = self.ray_len(self.player.pos, ang, c.st.radius);
            mx.pts = vec![(self.player.pos, len)];
            mx.tick = 0.0;
            mx.ids.clear();
            // Recarga: después vas más lento un momento (Rayo Prisma, no).
            if !c.evolved {
                self.ps.slow = self.ps.slow.max(0.9);
            }
        }
        if f.t - mx.a > 0.4 {
            return true;
        }
        mx.tick -= DT;
        if mx.tick <= 0.0 {
            mx.tick = 0.1;
            let first = mx.ids.is_empty();
            mx.ids.push(0);
            let typ: &str = if mx.k >= 0 { PRISM[mx.k as usize] } else { "normal" };
            let (p0, len) = mx.pts[0];
            let dir = V2::from_angle(mx.b);
            let p1 = p0.add_scaled(dir, len);
            let w = c.st.width;
            self.fx(FxKind::Line { b: p1, w: w * if first { 1.0 } else { 0.8 } }, p0, 0.12, typ);
            let ct = c.as_type(typ);
            let cr = ct.sub3();
            for ei in self.on_seg(p0, p1, w) {
                if first {
                    self.hit(ei, f.dmg, &ct, dir, 0.0);
                    if c.evolved && typ != "normal" && self.enemies[ei].hp > 0.0 {
                        self.prism_st(typ, ei);
                    }
                } else {
                    self.hit(ei, f.dmg * 0.08, &cr, dir, 0.0);
                }
                // Empuja a lo largo del rayo mientras dura.
                if self.enemies[ei].hp > 0.0 {
                    self.shove_e(ei, dir, 130.0);
                }
            }
        }
        false
    }

    // ---------------- Giro Rápido / Triataque ----------------

    fn rapid_spin(&mut self, c: &Rc<Cast>) -> bool {
        let n = (c.st.count as i32).max(1);
        // Mientras gira, un 40 % más rápido.
        self.player.add_buff("spd", 0.4, n as f32 * 0.13 + 0.35, 1, &c.id);
        let pp = self.player.pos;
        let a = self.player.aim;
        self.mx_field(c, "rspin", pp, n as f32 * 0.13 + 0.5, c.st.radius, c.dmg, MxF { k: n, a, ..Default::default() });
        true
    }

    pub(super) fn rspin_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        if self.player.hp <= 0.0 {
            return true;
        }
        let pp = self.player.pos;
        f.pos = pp;
        if mx.k <= 0 {
            return false;
        }
        mx.tick -= DT;
        if mx.tick > 0.0 {
            return false;
        }
        mx.tick = 0.13;
        mx.k -= 1;
        let c = f.c.clone();
        self.fx(FxKind::Arc { r: c.st.radius, dir: mx.a, arc: 3.6 }, pp, 0.15, &c.typ);
        mx.a += 2.2;
        self.area_hit(&c, pp, c.st.radius, f.dmg, 40.0);
        // Te limpias y desarmas los avisos de suelo que pisas.
        self.ps.slow = 0.0;
        let mut gone = vec![];
        self.hazards.retain(|h| {
            if let HzKind::Zone { r } = h.kind {
                if !h.hit && h.pos.sub(pp).len() <= r {
                    gone.push((h.pos, r));
                    return false;
                }
            }
            true
        });
        for (p, r) in gone {
            self.fx(FxKind::Ring { r0: r, r: 4.0 }, p, 0.3, "normal");
        }
        if c.evolved {
            self.tri_orbs(&c, mx.a);
        }
        false
    }

    fn tri_orbs(&mut self, c: &Rc<Cast>, a0: f32) {
        let pp = self.player.pos;
        for (i, t) in TRI.iter().enumerate() {
            let a = a0 + i as f32 * TAU / 3.0;
            let ct = c.as_type(t);
            let mut sh = Shot::new(&ct, V2::new(pp.x + a.cos() * 8.0, pp.y + a.sin() * 6.0), V2::from_angle(a).scale(280.0), 0.5);
            sh.dmg = c.dmg * 0.8;
            sh.r = 6.0;
            sh.pierce = 1;
            sh.curl = 3.0;
            sh.homing = 0.0;
            sh.knock = 0.0;
            sh.mx = Some(MxShot { tag: "tri", a: i as f32, ..Default::default() });
            sh.mx_init = true;
            self.shots.push(sh);
        }
    }

    // ---------------- Meteoros / Teraclúster ----------------

    fn swift(&mut self, c: &Rc<Cast>) -> bool {
        let n = (c.st.count as usize).max(1);
        let pp = self.player.pos;
        let reach = 260f32.max(c.st.speed * c.st.life + 30.0);
        let tg = self.nearest_n(pp, reach, n, None);
        let sp = (if c.st.speed > 0.0 { c.st.speed } else { 300.0 }) * 1.1;
        for i in 0..n {
            let a = self.player.aim + i as f32 * TAU / n as f32;
            let o = V2::new(a.cos() * 22.0, a.sin() * 16.0);
            let mut sh = Shot::new(c, pp.add_scaled(o, 1.0), V2::default(), 1.8);
            sh.curl = 0.0;
            sh.homing = 0.0;
            let ids = if tg.is_empty() { vec![] } else { vec![self.enemies[tg[i % tg.len()]].id] };
            sh.mx = Some(MxShot { tag: "swift", a: if i % 2 == 1 { 1.0 } else { -1.0 }, b: sp, v: o, ids, ..Default::default() });
            sh.mx_init = true;
            self.shots.push(sh);
        }
        self.fx(FxKind::Ring { r0: PLAYER_R, r: PLAYER_R * 2.5 }, pp, 0.25, if c.evolved { "fairy" } else { "electric" });
        true
    }

    fn swift_upd(&mut self, p: &mut Shot) -> bool {
        let pp = self.player.pos;
        let Some(mx) = p.mx.as_mut() else { return false };
        let alive = |w: &World, id: u32| w.idx_of(id).filter(|&i| w.enemies[i].hp > 0.0);
        if mx.c == 0.0 {
            p.pos = pp.add_scaled(mx.v, 1.0);
            p.prev = p.pos;
            if p.t < 0.15 {
                return false;
            }
            mx.c = 1.0;
            // Sale hacia su blanco por un lado (en curva).
            let mut t = mx.ids.first().and_then(|&id| alive(self, id));
            if t.is_none() {
                t = self.nearest(p.pos, 320.0);
            }
            let a = t.map_or(mx.v.angle(), |t| self.enemies[t].pos.sub(p.pos).angle());
            let b = a + mx.a * 1.1;
            p.vel = V2::from_angle(b).scale(mx.b);
            mx.ids = t.map(|t| vec![self.enemies[t].id]).unwrap_or_default();
            return false;
        }
        let mut t = mx.ids.first().and_then(|&id| alive(self, id));
        if t.is_none() {
            t = self.nearest_skip(p.pos, 320.0, &p.hit);
            mx.ids = t.map(|t| vec![self.enemies[t].id]).unwrap_or_default();
        }
        if let Some(t) = t {
            let rate = if mx.d > 0.0 { 9.0 } else { 7.0 };
            let sp = p.vel.len().max(1.0);
            let n = self.enemies[t].pos.sub(p.pos).norm();
            let k = (-rate * DT).exp();
            let v = V2::new(n.x * sp + (p.vel.x - n.x * sp) * k, n.y * sp + (p.vel.y - n.y * sp) * k);
            p.vel = v.scale(sp / v.len().max(1e-3));
        }
        false
    }

    /// Teraclúster: se divide en 3 estrellitas que buscan a otros 3.
    fn swift_split(&mut self, p: &Shot, ei: usize) {
        let e = self.enemies[ei].pos;
        let id = self.enemies[ei].id;
        for t in self.nearest_n(e, 260.0, 3, Some(id)) {
            let a = self.enemies[t].pos.sub(e).angle();
            let mut sh = Shot::new(&p.c, e, V2::from_angle(a).scale(360.0), 0.9);
            sh.dmg = p.dmg * 0.4;
            sh.r = 4.0;
            sh.pierce = 0;
            sh.curl = 0.0;
            sh.homing = 0.0;
            sh.hit = vec![id];
            sh.mx = Some(MxShot { tag: "swift", c: 1.0, d: 1.0, ids: vec![self.enemies[t].id], ..Default::default() });
            sh.mx_init = true;
            self.shots.push(sh);
        }
    }

    // ---------------- Canto Mortal / Estruendo ----------------

    fn perish_song(&mut self, c: &Rc<Cast>) -> bool {
        if c.evolved {
            let d = if c.st.delay > 0.0 { c.st.delay } else { 3.0 } + 0.05;
            let pp = self.player.pos;
            self.mx_field(c, "perish", pp, d + 0.1, 0.0, 0.0, MxF { a: d, ..Default::default() });
        }
        // Y el barrido de su familia.
        false
    }

    pub(super) fn perish_upd(&mut self, f: &mut Field, mx: &mut MxF) -> bool {
        if f.t < mx.a {
            return false;
        }
        if self.player.hp <= 0.0 {
            return true;
        }
        // Estruendo: un anillo hasta el borde de la caja que aparta y confunde.
        let pp = self.player.pos;
        self.fx(FxKind::Ring { r0: PLAYER_R, r: WIPE_W }, pp, 0.6, "electric");
        for ei in 0..self.enemies.len() {
            let e = &self.enemies[ei];
            if e.hp <= 0.0 || (e.pos.x - pp.x).abs() > WIPE_W || (e.pos.y - pp.y).abs() > WIPE_H {
                continue;
            }
            let n = e.pos.sub(pp).norm();
            self.shove_e(ei, n, 320.0);
            self.st_add(ei, K::Confuse, 1.5, 0.0, StO::default());
        }
        true
    }

    // ---------------- ganchos del bloque ----------------

    pub(super) fn cast_normal(&mut self, c: &Rc<Cast>, _target: Option<usize>) -> Option<bool> {
        Some(match c.id.as_str() {
            "tackle" => self.tackle(c),
            "quick-attack" => {
                self.quick_dash(c, 1.0, 0.3);
                true
            }
            "swords-dance" => self.swords_dance(c),
            "nasty-plot" => self.nasty_plot(c),
            "agility" => self.agility(c),
            "harden" => self.harden(c),
            "body-slam" => self.body_slam(c),
            "hyper-voice" => self.hyper_voice(c),
            "substitute" => self.substitute(c),
            "hyper-beam" => self.hyper_beam(c),
            "rapid-spin" => self.rapid_spin(c),
            "swift" => self.swift(c),
            "perish-song" => self.perish_song(c),
            _ => return None,
        })
    }

    pub(super) fn normal_shot_upd(&mut self, p: &mut Shot) -> bool {
        match p.mx.as_ref().map(|m| m.tag) {
            Some("swift") => self.swift_upd(p),
            _ => false,
        }
    }

    pub(super) fn normal_shot_hit(&mut self, p: &mut Shot, ei: usize) -> bool {
        let Some(mx) = p.mx.as_ref() else { return false };
        match mx.tag {
            "tri" => {
                match mx.a as i32 {
                    0 => {
                        let e = &mut self.enemies[ei];
                        e.st.burn = (e.st.burn + 1.0).min(8.0);
                        e.st.burn_t = 3.0;
                    }
                    1 => {
                        self.st_stack(ei, K::Chill, 2, 5, 3.0);
                    }
                    _ => {
                        if self.rng.next_f32() < 0.2 {
                            self.st_add(ei, K::Para, 2.0, 0.0, StO::default());
                        }
                    }
                }
                true
            }
            "swift" => {
                if p.c.evolved && mx.d == 0.0 {
                    let q = p.clone();
                    self.swift_split(&q, ei);
                }
                true
            }
            _ => false,
        }
    }

    /// «Golpea primero»: Ataque Rápido hace ×1,6 a los que aún tienen la vida llena.
    pub(super) fn normal_k(&self, c: &Cast, ei: usize) -> f32 {
        let e = &self.enemies[ei];
        match c.id.as_str() {
            "quick-attack" if e.hp >= e.hp_max * 0.98 => 1.6,
            _ => 1.0,
        }
    }

    pub(super) fn normal_looks(&self, f: &Field, mx: &MxF, a: f32, out: &mut Vec<(Look, String, f32)>) {
        match mx.tag {
            "swords" => {
                for q in self.sword_pts(f, mx) {
                    out.push((Look::Line { a: V2::new(q.x, q.y - 16.0), b: V2::new(q.x, q.y + 4.0), w: 3.0 }, "steel".into(), a));
                }
            }
            "slam" if !mx.done => {
                let k = (f.t / mx.a).min(1.0);
                let r = f.c.st.radius * if f.c.evolved { 1.65 } else { 1.05 } * k;
                out.push((Look::Ring { pos: f.pos, r, w: 1.5 }, if f.c.evolved { "ghost".into() } else { "normal".into() }, 0.5 * a));
            }
            "voice" => out.push((Look::Ring { pos: f.pos, r: f.r, w: 2.0 }, if f.c.evolved { "fire".into() } else { "normal".into() }, a * (1.0 - 0.7 * (f.t / mx.b).min(1.0)))),
            "uproar" => out.push((Look::Ring { pos: f.pos, r: PLAYER_R * 1.6, w: 2.0 }, "fire".into(), 0.5 * a)),
            "doll" => {
                out.push((Look::Ring { pos: f.pos, r: f.r, w: 1.0 }, "fairy".into(), 0.18 * a));
                out.push((Look::Disc { pos: V2::new(f.pos.x, f.pos.y - 12.0), r: 9.0 }, if mx.a < self.player.hp_max * 0.125 { "rock".into() } else { "normal".into() }, a));
            }
            "team" => {
                for &(v, back) in &mx.pts {
                    if back == 0.0 {
                        let q = self.team_pos(v.x);
                        out.push((Look::Disc { pos: V2::new(q.x, q.y - 10.0), r: PLAYER_R * 0.9 }, "normal".into(), 0.5 * a));
                    }
                }
            }
            "hbeam" if mx.done && !mx.pts.is_empty() => {
                let (p0, len) = mx.pts[0];
                let typ = if mx.k >= 0 { PRISM[mx.k as usize] } else { "normal" };
                out.push((Look::Line { a: p0, b: p0.add_scaled(V2::from_angle(mx.b), len), w: f.c.st.width * 0.8 }, typ.into(), a));
            }
            "hbeam" => out.push((Look::Ring { pos: f.pos, r: PLAYER_R * (3.2 - 2.4 * (f.t / mx.a).min(1.0)), w: 2.0 }, f.c.typ.clone(), a)),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::mech::prueba::*;
    use super::*;

    #[test]
    fn placaje_lanza_bolos() {
        let mut w = mundo_con("tackle", false);
        let a = pon(&mut w, V2::new(40.0, 0.0));
        let b = pon(&mut w, V2::new(80.0, 0.0));
        pasos(&mut w, 2);
        assert!(dano(&w, a) > 0.0);
        pasos(&mut w, 10);
        assert!(dano(&w, b) > 0.0);
    }

    #[test]
    fn ataque_rapido_primero() {
        let mut w = mundo_con("quick-attack", false);
        let a = pon(&mut w, V2::new(60.0, 0.0));
        let p0 = w.player.pos;
        pasos(&mut w, 2);
        assert!(dano(&w, a) > 0.0);
        assert!(w.player.pos.sub(p0).len() > 40.0);
    }

    #[test]
    fn danza_espada_saca_espadas() {
        let mut w = mundo_con("swords-dance", true);
        pon(&mut w, V2::new(300.0, 0.0));
        pasos(&mut w, 3);
        assert!(w.fields.iter().any(|f| matches!(&f.kind, FieldKind::Mx(m) if m.tag == "swords")));
    }

    #[test]
    fn maquinacion_critico_seguro() {
        let mut w = mundo_con("nasty-plot", false);
        pon(&mut w, V2::new(300.0, 0.0));
        pasos(&mut w, 300);
        assert!(w.uq_val("next_sp") > 0.0);
        let c = Cast { cat: "special".into(), ..w.baked(0).unwrap() };
        assert!(w.plan_crit(&c));
        assert!(!w.plan_crit(&c));
    }

    #[test]
    fn agilidad_esquiva() {
        let mut w = mundo_con("agility", true);
        pon(&mut w, V2::new(300.0, 0.0));
        pasos(&mut w, 600);
        assert!(w.uq_val("dodge_k") > 0.0);
        assert!(w.gear_k() > 1.0);
    }

    #[test]
    fn fortaleza_rebota() {
        let mut w = mundo_con("harden", true);
        let a = pon(&mut w, V2::new(300.0, 0.0));
        pasos(&mut w, 600);
        w.enemies[a].dmg = 20.0;
        w.harden_touched(a);
        assert!(w.enemies[a].st.stun_t > 0.0);
        assert!(dano(&w, a) > 0.0);
    }

    #[test]
    fn golpe_cuerpo_salta() {
        let mut w = mundo_con("body-slam", true);
        let a = pon(&mut w, V2::new(70.0, 0.0));
        pasos(&mut w, 40);
        assert!(dano(&w, a) > 0.0);
        assert!(w.player.pos.x > 10.0);
    }

    #[test]
    fn alboroto_confunde() {
        let mut w = mundo_con("hyper-voice", true);
        let a = pon(&mut w, V2::new(100.0, 0.0));
        w.enemies[a].hp = 1e6;
        w.enemies[a].hp_max = 1e6;
        let mut ok = false;
        for _ in 0..200 {
            w.step(Input::default());
            ok |= w.enemies[a].st_has(K::Confuse);
        }
        assert!(ok);
    }

    #[test]
    fn sustituto_atrae_y_estalla() {
        let mut w = mundo_con("substitute", false);
        // (Quietos: el señuelo sale detrás de ti y estalla al acabar.)
        let a = pon(&mut w, V2::new(30.0, 0.0));
        pasos(&mut w, 3);
        assert!(w.enemies[a].st_has(K::Charm));
        pasos(&mut w, 420);
        assert!(dano(&w, a) > 0.0);
    }

    #[test]
    fn doble_equipo_esquiva() {
        let mut w = mundo_con("substitute", true);
        pon(&mut w, V2::new(300.0, 0.0));
        pasos(&mut w, 3);
        assert!(w.uq_val("team_t") > w.time);
    }

    #[test]
    fn rayo_prisma_tipo() {
        let mut w = mundo_con("hyper-beam", true);
        let a = pon(&mut w, V2::new(100.0, 0.0));
        w.enemies[a].types = vec!["grass".into()];
        pasos(&mut w, 60);
        assert!(dano(&w, a) > 0.0);
        assert!(w.enemies[a].st.burn > 0.0);
    }

    #[test]
    fn triataque_orbes() {
        let mut w = mundo_con("rapid-spin", true);
        let a = pon(&mut w, V2::new(50.0, 0.0));
        pasos(&mut w, 3);
        assert!(w.shots.iter().any(|s| s.mx.as_ref().is_some_and(|m| m.tag == "tri")));
        pasos(&mut w, 30);
        assert!(dano(&w, a) > 0.0);
    }

    #[test]
    fn meteoros_teracluster() {
        let mut w = mundo_con("swift", true);
        let a = pon(&mut w, V2::new(120.0, 0.0));
        w.enemies[a].hp = 1e6;
        w.enemies[a].hp_max = 1e6;
        pon(&mut w, V2::new(160.0, 40.0));
        let mut kids = false;
        for _ in 0..90 {
            w.step(Input::default());
            kids |= w.shots.iter().any(|s| s.mx.as_ref().is_some_and(|m| m.tag == "swift" && m.d > 0.0));
        }
        assert!(dano(&w, a) > 0.0);
        assert!(kids);
    }

    #[test]
    fn estruendo_confunde() {
        let mut w = mundo_con("perish-song", true);
        let mut v = vec![];
        for i in 0..4 {
            v.push(pon(&mut w, V2::new(100.0 + 30.0 * i as f32, 0.0)));
        }
        for &i in &v {
            w.enemies[i].hp = 1e6;
            w.enemies[i].hp_max = 1e6;
        }
        let mut ok = false;
        for _ in 0..260 {
            w.step(Input::default());
            ok |= w.enemies[v[0]].st_has(K::Confuse);
        }
        assert!(ok);
    }
}
