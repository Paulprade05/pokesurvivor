//! Habilidades (data/ability-fx.js): qué hace cada una en la partida.
//!
//! Cada habilidad es un `Fx` con los mismos ganchos que la web (todos opcionales). Se traducen
//! una a una en `hab_fx.rs`; aquí van el motor (temporizadores, ondas, rayos, auras, barrera, marcas)
//! y las llamadas desde el combate.
//!
//!   start      al empezar la partida            mon        cambia los stats de la fase (también al evolucionar)
//!   out        × al daño que haces              hit        has golpeado a un enemigo
//!   in_mul     × al daño que recibes            absorb     ese tipo te cura en vez de dañar
//!   dodge      probabilidad de esquivar         hurt       te acaban de golpear
//!   taken      lo que quita al final un golpe   fall       ibas a caer: true si te salvas
//!   contact    te han golpeado cuerpo a cuerpo  tick       cada paso
//!   kill       ha caído un enemigo              speed      × a tu velocidad

use super::ataques::{Cast, FxKind};
use super::{World, DT};
use std::collections::HashMap;
use std::rc::Rc;

pub type OutF = Box<dyn Fn(&World, &Cast, Option<usize>) -> f32>;
pub type InF = Box<dyn Fn(&mut World, &str, char, Option<usize>) -> f32>;
pub type DodgeF = Box<dyn Fn(&World, &str, char) -> f32>;
pub type TickF = Box<dyn Fn(&mut World)>;
pub type HitF = Box<dyn Fn(&mut World, usize, &Cast)>;
pub type EnemyF = Box<dyn Fn(&mut World, usize)>;
pub type HurtF = Box<dyn Fn(&mut World, &str, char, Option<usize>)>;
pub type TakenF = Box<dyn Fn(&mut World, f32, Option<usize>) -> f32>;
pub type FallF = Box<dyn Fn(&mut World) -> bool>;
pub type SpeedF = Box<dyn Fn(&World) -> f32>;
/// Cambia [pa, sa, df, sd] de la fase.
pub type MonF = Box<dyn Fn(&mut [f32; 4])>;

#[derive(Default)]
pub struct Fx {
    pub out: Option<OutF>,
    pub in_mul: Option<InF>,
    pub dodge: Option<DodgeF>,
    pub tick: Option<TickF>,
    pub start: Option<TickF>,
    pub hit: Option<HitF>,
    pub kill: Option<EnemyF>,
    pub contact: Option<EnemyF>,
    pub hurt: Option<HurtF>,
    pub taken: Option<TakenF>,
    pub fall: Option<FallF>,
    pub speed: Option<SpeedF>,
    pub mon: Option<MonF>,
    pub regen_k: f32,
    pub hp_mul: f32,
    pub cd_mul: f32,
    pub heal_mul: f32,
    pub status_cd: f32,
    pub crit_mul: f32,
    pub absorb: &'static str,
    pub summon: &'static str,
    pub steady: bool,
    pub levitate: bool,
    pub lava_proof: bool,
    pub trap_proof: bool,
    pub damp: bool,
    pub sheer: bool,
    pub serene: bool,
    pub touch_poison: bool,
    pub sturdy: bool,
    pub generic: bool,
}

impl Fx {
    pub fn new() -> Fx {
        Fx { hp_mul: 1.0, cd_mul: 1.0, heal_mul: 1.0, status_cd: 1.0, ..Default::default() }
    }
}

/// Estado de la habilidad en la partida (pl.abS y compañía).
#[derive(Default)]
pub struct AbState {
    pub id: String,
    pub fx: Option<Rc<Fx>>,
    /// Temporizadores y contadores (pl.abS de la web y los pl.xxxK sueltos).
    pub s: HashMap<&'static str, f32>,
    /// Un tipo apuntado (Calco, Cambio Color...).
    pub t: HashMap<&'static str, String>,
    /// Barrera: vida de más que se gasta antes que la de verdad.
    pub shield: f32,
    /// Marca de cada enemigo (id → (×, hasta)) y otros «hasta» por enemigo.
    pub marks: HashMap<u32, (f32, f32)>,
    pub until: HashMap<(u32, &'static str), f32>,
    /// El golpe que se está recibiendo es cuerpo a cuerpo (pl.touchHit).
    pub touch: bool,
    /// El enemigo que pega (src de la web), si se sabe.
    pub src: Option<usize>,
    /// Vida de cada segundo (Retroceso Temporal).
    pub hist: Vec<f32>,
    /// Azar para los ganchos que no pueden tocar el generador (out).
    pub roll: std::cell::Cell<u32>,
}

/// Lo que se le hace a cada enemigo alcanzado (los `fn` de nova, zap, aura...).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Eff {
    None,
    Slow(f32, f32),
    Burn(f32),
    Poison(f32),
    Stun(f32),
    /// Varios a la vez.
    PoisonSlow(f32, f32, f32),
    BurnSlow(f32, f32, f32),
}

impl World {
    // ---------------- ayudas (como las de ability-fx.js) ----------------
    pub(super) fn ab_fx(&self) -> Option<Rc<Fx>> {
        self.ab.fx.clone()
    }
    pub(super) fn half(&self) -> bool {
        self.player.hp < self.player.hp_max / 2.0
    }
    pub(super) fn near_full(&self) -> bool {
        self.player.hp >= self.player.hp_max * 0.95
    }
    pub(super) fn ab_touch(&self) -> bool {
        self.ab.touch
    }
    /// Cura k de la vida máxima.
    pub(super) fn ab_heal(&mut self, k: f32) {
        let p = &mut self.player;
        p.hp = (p.hp + p.hp_max * k).min(p.hp_max);
    }
    pub(super) fn sget(&self, k: &'static str) -> f32 {
        self.ab.s.get(k).copied().unwrap_or(0.0)
    }
    pub(super) fn sset(&mut self, k: &'static str, v: f32) {
        self.ab.s.insert(k, v);
    }
    /// Suma a un contador con tope.
    pub(super) fn sadd(&mut self, k: &'static str, v: f32, max: f32) {
        let n = (self.sget(k) + v).min(max);
        self.sset(k, n);
    }
    /// Cada s segundos (acumula DT): cuántas veces toca en este paso.
    pub(super) fn every(&mut self, key: &'static str, s: f32) -> u32 {
        let o = self.ab.s.entry(key).or_insert(0.0);
        *o += DT;
        if *o < s {
            return 0;
        }
        let n = (*o / s).floor();
        *o -= n * s;
        n as u32
    }
    /// Una vez cada s segundos de partida: true si ya toca (y lo apunta).
    pub(super) fn cool(&mut self, key: &'static str, s: f32) -> bool {
        let t = self.time;
        if let Some(v) = self.ab.s.get(key) {
            if t - v < s {
                return false;
            }
        }
        self.ab.s.insert(key, t);
        true
    }
    /// Segundos desde que se apuntó `key` (1e9 si nunca).
    pub(super) fn ago(&self, key: &'static str) -> f32 {
        self.ab.s.get(key).map(|v| self.time - v).unwrap_or(1e9)
    }
    pub(super) fn now_mark(&mut self, key: &'static str) {
        self.ab.s.insert(key, self.time);
    }
    pub(super) fn ab_live(&self) -> bool {
        self.player.hp > 0.0
    }
    /// Daño de una habilidad: k «golpes» de su nivel (pow).
    pub(super) fn ab_pow(&self, k: f32) -> f32 {
        let p = &self.player;
        k * p.atk * p.atk_mul() * (10.0 + p.level as f32 * 0.9)
    }
    /// Golpe de la habilidad a e.
    pub(super) fn strike(&mut self, ei: usize, k: f32, knock: f32) {
        if ei >= self.enemies.len() || self.enemies[ei].hp <= 0.0 {
            return;
        }
        let d = self.ab_pow(k);
        let dir = self.enemies[ei].pos.sub(self.player.pos);
        let hp0 = self.enemies[ei].hp.max(0.0);
        self.hurt_raw(ei, d, dir, knock);
        let dealt = hp0 - self.enemies[ei].hp.max(0.0);
        let id = self.enemies[ei].id;
        self.note_dmg(id, dealt);
    }
    pub(super) fn eff(&mut self, ei: usize, f: Eff) {
        if ei >= self.enemies.len() || self.enemies[ei].hp <= 0.0 {
            return;
        }
        let e = &mut self.enemies[ei];
        match f {
            Eff::None => {}
            Eff::Slow(k, d) => e.apply_slow(k, d),
            Eff::Burn(n) => e.apply_burn(n),
            Eff::Poison(n) => e.apply_poison(n),
            Eff::Stun(d) => e.apply_stun(d),
            Eff::PoisonSlow(n, k, d) => {
                e.apply_poison(n);
                e.apply_slow(k, d);
            }
            Eff::BurnSlow(n, k, d) => {
                e.apply_burn(n);
                e.apply_slow(k, d);
            }
        }
    }
    /// Enemigos vivos a menos de r de p.
    pub(super) fn ab_foes(&self, p: V2, r: f32) -> Vec<usize> {
        self.foes_in(p, r)
    }
    /// Onda alrededor: daña (k) a todo lo que hay a menos de r y le pasa f. → los alcanzados.
    pub(super) fn nova(&mut self, r: f32, k: f32, typ: &str, f: Eff, knock: f32) -> Vec<usize> {
        if !self.ab_live() {
            return vec![];
        }
        let pp = self.player.pos;
        self.fx(FxKind::Ring { r0: 8.0, r }, pp, 0.45, typ);
        let l = self.ab_foes(pp, r);
        for &ei in &l {
            if k > 0.0 {
                self.strike(ei, k, knock);
            }
            self.eff(ei, f);
        }
        l
    }
    /// Rayos del cielo a n enemigos a menos de r (al azar o los más cercanos). → los alcanzados.
    pub(super) fn zap(&mut self, n: usize, r: f32, k: f32, typ: &str, f: Eff, near: bool) -> Vec<usize> {
        if !self.ab_live() {
            return vec![];
        }
        let pp = self.player.pos;
        let mut l = self.ab_foes(pp, r);
        if near {
            l.sort_by(|a, b| self.enemies[*a].pos.sub(pp).len().total_cmp(&self.enemies[*b].pos.sub(pp).len()));
        } else {
            for i in (1..l.len()).rev() {
                let j = self.rng.below(i + 1);
                l.swap(i, j);
            }
        }
        l.truncate(n);
        for &ei in &l {
            let ep = self.enemies[ei].pos;
            self.fx(FxKind::Line { b: ep, w: 8.0 }, V2::new(ep.x, ep.y - 220.0), 0.3, typ);
            self.fx(FxKind::Ring { r0: 4.0, r: 34.0 }, ep, 0.3, typ);
            if k > 0.0 {
                self.strike(ei, k, 60.0);
            }
            self.eff(ei, f);
        }
        l
    }
    /// Hacia donde apuntas (el último sitio al que mirabas).
    pub(super) fn pl_aim(&self) -> f32 {
        let f = self.player.face;
        f.y.atan2(f.x)
    }
    /// Rayo recto hacia donde apuntas: daña a todo lo que toca.
    pub(super) fn lance(&mut self, len: f32, w: f32, k: f32, typ: &str, f: Eff) {
        if !self.ab_live() {
            return;
        }
        let a = self.pl_aim();
        let (ca, sa) = (a.cos(), a.sin());
        let pp = self.player.pos;
        self.fx(FxKind::Line { b: V2::new(pp.x + ca * len, pp.y + sa * len), w }, pp, 0.35, typ);
        for ei in self.ab_foes(pp, len) {
            let e = &self.enemies[ei];
            let (dx, dy) = (e.pos.x - pp.x, e.pos.y - pp.y);
            let t = dx * ca + dy * sa;
            if t < 0.0 || t > len || (dx * sa - dy * ca).abs() > w / 2.0 + e.r {
                continue;
            }
            self.strike(ei, k, 80.0);
            self.eff(ei, f);
        }
    }
    /// Le pasa f (y k golpes) a los enemigos a menos de r cada s segundos.
    pub(super) fn aura(&mut self, key: &'static str, s: f32, r: f32, k: f32, f: Eff, knock: f32) {
        if !self.ab_live() {
            return;
        }
        for _ in 0..self.every(key, s) {
            for ei in self.ab_foes(self.player.pos, r) {
                if k > 0.0 {
                    self.strike(ei, k, knock);
                }
                self.eff(ei, f);
            }
        }
    }
    /// Barrera: k de la vida máxima que se gasta antes.
    pub(super) fn ab_shield(&mut self, k: f32) {
        self.ab.shield = self.ab.shield.max(self.player.hp_max * k);
        let pp = self.player.pos;
        self.fx(FxKind::Ring { r0: 31.0, r: 17.0 }, pp, 0.4, "ice");
    }
    /// Marca a e: recibe ×k de tus golpes durante dur s.
    pub(super) fn mark(&mut self, ei: usize, k: f32, dur: f32) {
        let id = self.enemies[ei].id;
        let t = self.time + dur;
        let m = self.ab.marks.entry(id).or_insert((1.0, 0.0));
        m.0 = m.0.max(k);
        m.1 = t;
    }
    pub(super) fn marked(&self, ei: Option<usize>) -> f32 {
        let Some(ei) = ei else { return 1.0 };
        match self.ab.marks.get(&self.enemies[ei].id) {
            Some((k, t)) if *t > self.time => *k,
            _ => 1.0,
        }
    }
    /// El que pega, si es un enemigo vivo.
    pub(super) fn foe_of(&self, src: Option<usize>) -> Option<usize> {
        src.filter(|&i| i < self.enemies.len() && self.enemies[i].hp > 0.0)
    }
    pub(super) fn near_src(&self, src: Option<usize>, r: f32) -> bool {
        self.foe_of(src).is_some_and(|i| self.enemies[i].pos.sub(self.player.pos).len() <= r)
    }
    pub(super) fn super_eff(&self, typ: &str) -> bool {
        !typ.is_empty() && self.datos.type_mult(typ, &self.player.types) > 1.0
    }
    pub(super) fn mult_vs(&self, typ: &str, ei: Option<usize>) -> f32 {
        ei.map(|i| self.datos.type_mult(typ, &self.enemies[i].types)).unwrap_or(1.0)
    }

    /// Un número de 0 a 1 sin tocar el generador de la partida (para out, que no cambia nada).
    pub(super) fn ab_roll(&self) -> f32 {
        let mut x = self.ab.roll.get().wrapping_add(0x9E37_79B9) ^ (self.time.to_bits());
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.ab.roll.set(x);
        (x >> 8) as f32 / 16_777_216.0
    }
    /// Rompe el escudo de un enemigo (Allanamiento, Puño Invisible).
    pub(super) fn break_shield(&mut self, ei: usize) {
        if let Some(e) = self.enemies.get_mut(ei) {
            if e.fa.shield > 0.0 {
                e.fa.shield = 0.0;
                e.fa.shield_t = 0.0;
            }
        }
    }
    /// Suelta una Pokémoneda de `n`.
    pub(super) fn drop_coin(&mut self, p: V2, n: u32) {
        self.gems.push(super::Gem { pos: p, xp: 0.0, pulled: false, kind: super::Pick::Coin(n) });
    }
    /// Un golpe suelto a un enemigo (e.hurt de la web): d de daño y empujón.
    pub(super) fn foe_hurt(&mut self, ei: usize, d: f32, knock: f32) {
        if ei >= self.enemies.len() || self.enemies[ei].hp <= 0.0 {
            return;
        }
        let dir = self.enemies[ei].pos.sub(self.player.pos);
        self.hurt_raw(ei, d, dir, knock);
    }

    // ---------------- la partida ----------------
    /// Pone la habilidad `id` (al empezar: begin de ability-fx.js).
    pub fn set_ability(&mut self, id: &str) {
        let fx = Rc::new(super::hab_fx::of(id, &self.player.types));
        self.ab = AbState { id: id.to_string(), fx: Some(fx.clone()), ..Default::default() };
        let p = &mut self.player;
        p.cd_k *= fx.cd_mul;
        if fx.hp_mul != 1.0 {
            p.hp_max = (p.hp_max * fx.hp_mul).round();
            p.hp = p.hp_max;
        }
        if let Some(m) = self.datos.poke(self.player.dex).cloned() {
            self.form_stats(&m);
        }
        if let Some(f) = &fx.start {
            f(self);
        }
    }

    /// × al daño de tu golpe (out) con la marca de Comandante incluida en su propio out.
    pub(super) fn ab_out(&self, c: &Cast, ei: usize) -> f32 {
        match self.ab.fx.as_ref().and_then(|f| f.out.as_ref()) {
            Some(f) => f(self, c, Some(ei)),
            None => 1.0,
        }
    }
    pub(super) fn ab_hit(&mut self, ei: usize, c: &Cast) {
        if let Some(fx) = self.ab_fx() {
            if let Some(f) = &fx.hit {
                f(self, ei, c);
            }
            // Toque Veneno: sus ataques cuerpo a cuerpo y embestidas envenenan.
            if fx.touch_poison && (c.kind == "melee" || c.kind == "dash") && ei < self.enemies.len() {
                self.enemies[ei].apply_poison(1.0);
            }
        }
    }
    pub(super) fn ab_kill(&mut self, ei: usize) {
        if let Some(fx) = self.ab_fx() {
            if let Some(f) = &fx.kill {
                f(self, ei);
            }
        }
    }
    pub(super) fn ab_contact(&mut self, ei: usize) {
        if let Some(fx) = self.ab_fx() {
            if let Some(f) = &fx.contact {
                f(self, ei);
            }
        }
    }
    pub(super) fn ab_tick(&mut self) {
        if let Some(fx) = self.ab_fx() {
            if fx.regen_k > 0.0 && self.player.hp > 0.0 {
                self.ab_heal(fx.regen_k * DT);
            }
            if let Some(f) = &fx.tick {
                f(self);
            }
            // Pone su clima al empezar y cada 3 min (si no hay otro).
            if !fx.summon.is_empty() && self.wx().is_none() && self.cool("summon", 180.0) {
                self.wx_start(fx.summon, 60.0);
            }
        }
    }
    pub fn ab_speed(&self) -> f32 {
        match self.ab.fx.as_ref().and_then(|f| f.speed.as_ref()) {
            Some(f) => f(self),
            None => 1.0,
        }
    }

    /// Antes del golpe (Player.hurt): absorber el tipo, esquivar o × al daño. None: no entra nada.
    pub(super) fn ab_before(&mut self, amount: f32, typ: &str, physical: bool, src: Option<usize>) -> Option<f32> {
        let Some(fx) = self.ab_fx() else { return Some(amount) };
        let cls = if physical { 'p' } else { 's' };
        if !typ.is_empty() && fx.absorb == typ {
            self.player.iframe = self.player.iframe.max(0.3);
            self.ab_heal(0.03);
            return None;
        }
        if let Some(f) = &fx.dodge {
            if self.rng.next_f32() < f(self, typ, cls) {
                self.player.iframe = self.player.iframe.max(0.3);
                return None;
            }
        }
        Some(match &fx.in_mul {
            Some(f) => amount * f(self, typ, cls, src),
            None => amount,
        })
    }
    /// Lo que queda del golpe (taken) y la barrera. 0: la barrera lo paró entero.
    pub(super) fn ab_after(&mut self, d: f32, src: Option<usize>) -> f32 {
        let mut d = d;
        if let Some(f) = self.ab_fx().as_ref().and_then(|x| x.taken.as_ref()) {
            d = f(self, d, src).max(1.0);
        }
        if self.ab.shield > 0.0 {
            let a = self.ab.shield.min(d);
            self.ab.shield -= a;
            d -= a;
            if d <= 0.0 {
                self.player.iframe = self.player.iframe.max(0.3);
                return 0.0;
            }
        }
        d
    }
    /// Después del golpe: salvarse de caer (fall) y reaccionar (hurt).
    pub(super) fn ab_hurt_after(&mut self, typ: &str, physical: bool, src: Option<usize>) {
        let Some(fx) = self.ab_fx() else { return };
        if self.player.hp <= 0.0 {
            if let Some(f) = &fx.fall {
                if f(self) {
                    self.player.hp = self.player.hp.max(1.0);
                }
            }
        }
        if self.player.hp > 0.0 {
            if let Some(f) = &fx.hurt {
                f(self, typ, if physical { 'p' } else { 's' }, src);
            }
        }
    }
    /// Lo de la fase (Potencia...) al empezar y al evolucionar.
    pub(super) fn ab_mon(&self, s: &mut [f32; 4]) {
        if let Some(f) = self.ab.fx.as_ref().and_then(|x| x.mon.as_ref()) {
            f(s);
        }
    }
}

use super::V2;

#[cfg(test)]
mod tests {
    use super::super::{datos, Input, World};
    use std::rc::Rc;

    fn quieto() -> Input {
        Input::default()
    }

    #[test]
    fn todas_las_habilidades_existen_y_aguantan() {
        let d = Rc::new(datos::real());
        let mut ids: Vec<String> = d.dex_abil.values().flat_map(|l| l.iter().cloned()).filter(|x| !x.is_empty()).collect();
        ids.sort();
        ids.dedup();
        assert!(ids.len() > 300);
        for id in &ids {
            let mut w = World::new(7, d.clone(), 25);
            w.set_ability(id);
            let fx = w.ab.fx.clone().expect("con efecto");
            assert!(!fx.generic, "{id} sin traducir");
            // Un rato de partida con golpes: ningún gancho revienta.
            for i in 0..900 {
                w.step(quieto());
                if i % 60 == 0 && w.player.hp > 0.0 {
                    w.player.iframe = 0.0;
                    w.hurt_player(5.0, "water", true);
                }
                w.offer = None;
            }
        }
    }

    #[test]
    fn habilidades_cambian_cosas() {
        let d = Rc::new(datos::real());
        // Potencia: más ataque físico.
        let mut a = World::new(7, d.clone(), 25);
        let pa0 = a.player.pa;
        a.set_ability("huge-power");
        assert!(a.player.pa > pa0 * 1.1, "{} → {}", pa0, a.player.pa);
        // Absorbe Agua: el agua no entra.
        let mut b = World::new(7, d.clone(), 25);
        b.set_ability("water-absorb");
        b.player.iframe = 0.0;
        assert_eq!(b.hurt_player(20.0, "water", false), 0.0);
        b.player.iframe = 0.0;
        assert!(b.hurt_player(20.0, "fire", false) > 0.0);
    }
}
