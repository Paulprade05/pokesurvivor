//! Estados de los enemigos (combat.js `e.sts`: stAdd, stTick, stOver, stUpdate, stHurtK, noTouch, interrupt).
//!
//! Congelado, dormido, paralizado, enraizado, en el aire, lanzado, confuso, marioneta, encandilado, enamorado,
//! con miedo, perdido, aturdido (daze), hundido, mojado, resbala, marcado, maldito, vulnerable, Espada Santa,
//! ataque bajado, frío, barro, agujas y veneno grave. Los usan los ataques únicos (MECH).

use super::{Enemy, World, DT, V2};

/// Los tipos de estado (el orden es el de la tabla de cada enemigo).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum K {
    Freeze,
    Sleep,
    Para,
    Root,
    Air,
    Slide,
    Confuse,
    Control,
    Charm,
    Infat,
    Fear,
    Lost,
    Daze,
    Sink,
    Wet,
    Slip,
    Mark,
    MarkX,
    Curse,
    Vuln,
    Sacred,
    Atkdown,
    Chill,
    Mud,
    Pins,
    Bpoison,
}
pub const N_KINDS: usize = 26;

impl K {
    /// Inmovilizan (tras soltarse, 1,2 s sin volver a quedar inmóvil).
    fn immo(self) -> bool {
        matches!(self, K::Freeze | K::Sleep | K::Root | K::Air)
    }
    /// Control: los jefes lo llevan ×0,35 (y los de NO_BIG, nada).
    fn ctrl(self) -> bool {
        matches!(
            self,
            K::Freeze | K::Sleep | K::Root | K::Air | K::Slide | K::Sink | K::Confuse | K::Charm | K::Infat | K::Fear | K::Control | K::Lost | K::Daze
        )
    }
    fn no_big(self) -> bool {
        matches!(self, K::Air | K::Control | K::Fear | K::Slide)
    }
    /// Se llevan la IA (va a donde diga el estado, no a por ti).
    fn leads(self) -> bool {
        matches!(self, K::Air | K::Slide | K::Control | K::Confuse | K::Fear | K::Charm | K::Lost)
    }
    fn stack_max(self) -> u32 {
        match self {
            K::Vuln => 5,
            K::Mud => 4,
            K::Pins => 9,
            K::Chill => 5,
            _ => 1,
        }
    }
}

/// Lo que cae de «en el aire» (stFall): daño alrededor al caer.
#[derive(Clone, Debug, Default)]
pub struct Fall {
    pub r: f32,
    pub dmg: f32,
    pub typ: String,
}

/// Una entrada de estado. Cada estado usa sólo los campos que le tocan.
#[derive(Clone, Debug, Default)]
pub struct St {
    pub t: f32,
    pub n: u32,
    pub age: f32,
    /// Parálisis: reloj del tirón; contagio.
    pub pt: f32,
    pub spread: bool,
    pub spread_t: f32,
    /// Confuso: la mitad no te toca; rumbo y reloj del rumbo.
    pub nt: bool,
    pub wa: f32,
    pub wt: f32,
    pub cd: f32,
    /// Encandilado: a dónde va. Miedo: de dónde huye. Perdido: a dónde cree que estás.
    pub goal: Option<V2>,
    /// Marioneta: a quién va (id) y cuándo vuelve a mirar.
    pub o: Option<u32>,
    pub look: f32,
    /// Ataque bajado (cuánto) y su daño de antes; veneno grave (cuánto por tic) y su reloj.
    pub v: f32,
    pub dmg0: Option<f32>,
    pub tick: f32,
    /// Resbala: velocidad que lleva.
    pub vel: Option<V2>,
    /// En el aire: altura, tornado (centro, radio, ángulo) o destino; lo que hace al caer.
    pub h: f32,
    pub k: f32,
    pub spin: Option<(V2, f32)>,
    pub ang: f32,
    pub to: Option<V2>,
    pub fall: Option<Fall>,
    /// Lanzado: velocidad (si no va a un sitio).
    pub sv: V2,
    /// Hundido: su arena (centro, radio) y cuánto se ha hundido.
    pub arena: Option<(V2, f32)>,
    pub d: f32,
}

/// La tabla de estados de un enemigo.
#[derive(Clone, Debug, Default)]
pub struct Sts {
    pub s: [Option<St>; N_KINDS],
    /// Hasta cuándo no puede volver a quedar inmóvil.
    pub free_at: f32,
    /// Dónde estaba el fotograma anterior (para Resbala).
    pub last: V2,
}

impl Sts {
    pub fn get(&self, k: K) -> Option<&St> {
        self.s[k as usize].as_ref()
    }
    pub fn get_mut(&mut self, k: K) -> Option<&mut St> {
        self.s[k as usize].as_mut()
    }
    pub fn has(&self, k: K) -> bool {
        self.s[k as usize].is_some()
    }
    fn any(&self) -> bool {
        self.s.iter().any(|x| x.is_some())
    }
}

/// Opciones de stAdd: tope de pilas, contagio, a dónde, altura en el aire...
#[derive(Clone, Debug, Default)]
pub struct StO {
    pub max: Option<u32>,
    pub spread: bool,
    pub at: Option<V2>,
    pub h: Option<f32>,
    pub spin: Option<(V2, f32)>,
    pub fall: Option<Fall>,
    pub vel: Option<V2>,
    pub arena: Option<(V2, f32)>,
}

impl Enemy {
    pub fn st_has(&self, k: K) -> bool {
        self.sts.as_ref().is_some_and(|s| s.has(k))
    }
    pub fn st_n(&self, k: K) -> u32 {
        self.sts.as_ref().and_then(|s| s.get(k)).map_or(0, |x| x.n)
    }
    /// Aturde (enemy.js applyStun).
    pub fn apply_stun(&mut self, dur: f32) {
        self.st.stun_t = self.st.stun_t.max(dur);
    }
    /// Quema (enemy.js applyBurn): pilas hasta 8, 3 s.
    pub fn apply_burn(&mut self, n: f32) {
        self.st.burn = (self.st.burn + n).min(8.0);
        self.st.burn_t = 3.0;
    }
    /// Envenena (enemy.js applyPoison): pilas hasta 8, 4 s.
    pub fn apply_poison(&mut self, n: f32) {
        self.st.poison = (self.st.poison + n).min(8.0);
        self.st.poison_t = 4.0;
    }
    /// Ralentiza (enemy.js applySlow).
    pub fn apply_slow(&mut self, k: f32, dur: f32) {
        self.st.slow = self.st.slow.max(k);
        self.st.slow_t = self.st.slow_t.max(dur);
    }
    /// × al daño que recibe (stHurtK): vulnerable +8 % por pila (hasta 5) y Espada Santa ×1,3.
    pub fn st_hurt_k(&self) -> f32 {
        let Some(s) = &self.sts else { return 1.0 };
        let v = s.get(K::Vuln).map_or(1.0, |x| 1.0 + 0.08 * x.n.min(5) as f32);
        v * if s.has(K::Sacred) { 1.3 } else { 1.0 }
    }
    /// ¿No te toca? (enamorado, encandilado, con miedo, marioneta, en el aire; confuso, la mitad).
    pub fn no_touch(&self) -> bool {
        if self.fa.behavior == "thief" {
            return true;
        }
        let Some(s) = &self.sts else { return false };
        s.has(K::Infat) || s.has(K::Charm) || s.has(K::Fear) || s.has(K::Control) || s.has(K::Air) || s.get(K::Confuse).is_some_and(|c| c.nt)
    }
    /// ¿Se lo lleva un estado (en el aire o lanzado)? Entonces ni piensa ni se mueve solo.
    pub fn st_carried(&self) -> bool {
        self.sts.as_ref().is_some_and(|s| s.has(K::Air) || s.has(K::Slide))
    }
    /// Altura a la que va por «en el aire» (para pintarlo).
    pub fn st_lift(&self) -> f32 {
        self.sts.as_ref().and_then(|s| s.get(K::Air)).map_or(0.0, |a| a.h * (a.k / 0.15).min(1.0))
    }
}

impl World {
    /// Pone (o alarga) un estado (stAdd). → true si le afecta.
    pub(super) fn st_add(&mut self, i: usize, kind: K, dur: f32, v: f32, o: StO) -> bool {
        let now = self.time;
        // Con nieve, congelar dura ×1,5.
        let dur = if kind == K::Freeze && self.wx() == Some("snow") { dur * 1.5 } else { dur };
        let rnd = self.rng.next_f32();
        let e = &mut self.enemies[i];
        if e.hp <= 0.0 || dur.is_nan() || dur <= 0.0 {
            return false;
        }
        let mut dur = dur;
        let big = e.boss;
        if kind.ctrl() {
            if big {
                if kind.no_big() {
                    return false;
                }
                dur *= 0.35;
            }
        }
        let had = e.st_has(kind);
        if kind.immo() && !had && e.sts.as_ref().is_some_and(|s| s.free_at > now) {
            return false;
        }
        let pos = e.pos;
        let dmg = e.dmg;
        let sts = e.sts.get_or_insert_with(|| Box::new(Sts { last: pos, ..Default::default() }));
        let x = sts.s[kind as usize].get_or_insert_with(St::default);
        // Lo que hay que hacer luego en el enemigo (no se puede mientras se tiene su tabla).
        let mut slow: Option<(f32, f32)> = None;
        let mut stun: Option<f32> = None;
        let mut new_dmg: Option<f32> = None;
        let mut freeze = false;
        match kind {
            K::Vuln | K::Mud | K::Pins => {
                x.n = (x.n + (v.max(1.0)) as u32).min(o.max.unwrap_or(kind.stack_max()));
                if kind == K::Mud {
                    dur = dur.max(3.0);
                }
            }
            K::Chill => {
                dur = dur.max(3.0);
                x.n += v.max(1.0) as u32;
                if x.n >= 5 {
                    sts.s[K::Chill as usize] = None;
                    if big {
                        slow = Some((0.5, 1.2));
                    } else {
                        freeze = true;
                    }
                } else {
                    slow = Some(((0.1 * x.n as f32).min(0.5), 1.6));
                }
            }
            K::Atkdown => {
                let k = ((if v > 0.0 { v } else { 0.3 }) * if big { 0.5 } else { 1.0 }).min(0.8);
                if x.dmg0.is_none() {
                    x.dmg0 = Some(dmg);
                }
                x.v = if x.t > 0.0 { x.v.max(k) } else { k };
                new_dmg = Some(x.dmg0.unwrap() * (1.0 - x.v));
            }
            K::Para => {
                if x.pt <= 0.0 {
                    x.pt = 0.5;
                }
                if o.spread {
                    x.spread = true;
                }
                slow = Some((if big { 0.2 } else { 0.4 }, dur.min(1.2)));
            }
            K::Freeze | K::Sleep => {
                x.age = 0.0;
                stun = Some(dur);
            }
            K::Confuse => {
                if !had {
                    x.nt = rnd < 0.5;
                }
            }
            K::Charm | K::Fear | K::Lost => {
                if o.at.is_some() {
                    x.goal = o.at;
                }
            }
            K::Control => x.o = None,
            K::Bpoison => {
                if x.t <= 0.0 {
                    x.age = 0.0;
                    x.tick = 0.6;
                }
                if v > 0.0 {
                    x.v = x.v.max(v);
                }
            }
            _ => {}
        }
        if let Some((k, t)) = slow {
            e.apply_slow(k, t);
        }
        if let Some(t) = stun {
            e.apply_stun(t);
        }
        if let Some(d) = new_dmg {
            e.dmg = d;
        }
        if kind == K::Chill && !e.st_has(K::Chill) {
            if freeze {
                self.st_add(i, K::Freeze, 1.2, 0.0, StO::default());
            }
            return false;
        }
        self.st_set_t(i, kind, dur, &o)
    }

    /// El final de stAdd: alarga la duración y copia las opciones.
    fn st_set_t(&mut self, i: usize, kind: K, dur: f32, o: &StO) -> bool {
        let e = &mut self.enemies[i];
        let Some(x) = e.sts.as_mut().and_then(|s| s.get_mut(kind)) else { return false };
        if dur > x.t {
            x.t = dur;
        }
        if let Some(h) = o.h {
            x.h = h;
        }
        if o.spin.is_some() {
            x.spin = o.spin;
        }
        if o.fall.is_some() {
            x.fall = o.fall.clone();
        }
        if let Some(v) = o.vel {
            x.sv = v;
        }
        if o.arena.is_some() {
            x.arena = o.arena;
        }
        if kind == K::Air || kind == K::Slide {
            if let Some(p) = o.at {
                x.to = Some(p);
            }
            if x.h <= 0.0 {
                x.h = 26.0;
            }
        }
        // En el aire no ataca: pierde lo que preparaba.
        if kind == K::Air {
            self.interrupt(i);
        }
        true
    }

    /// Suma pilas (vulnerable, barro, agujas...) hasta max.
    pub(super) fn st_stack(&mut self, i: usize, kind: K, add: u32, max: u32, dur: f32) -> bool {
        self.st_add(i, kind, dur, add as f32, StO { max: Some(max), ..Default::default() })
    }

    /// Quita un estado ya (stEnd).
    pub(super) fn st_end(&mut self, i: usize, k: K) {
        let Some(x) = self.enemies[i].sts.as_mut().and_then(|s| s.s[k as usize].take()) else { return };
        self.st_over(i, k, x);
    }

    /// Alarga k s todos sus estados (Infortunio).
    pub(super) fn st_extend(&mut self, i: usize, k: f32) {
        let e = &mut self.enemies[i];
        if e.st.burn > 0.0 {
            e.st.burn_t += k;
        }
        if e.st.poison > 0.0 {
            e.st.poison_t += k;
        }
        if e.st.slow_t > 0.0 {
            e.st.slow_t += k;
        }
        if let Some(s) = e.sts.as_mut() {
            for x in s.s.iter_mut().flatten() {
                x.t += k;
            }
        }
    }

    /// Cuántos estados tiene (los de siempre y los nuevos; congelado, dormido y marcado no cuentan).
    pub(super) fn st_count(e: &Enemy) -> u32 {
        let mut n = (e.st.burn > 0.0) as u32 + (e.st.poison > 0.0) as u32 + (e.st.slow > 0.0) as u32 + (e.st.stun_t > 0.0) as u32;
        if let Some(s) = &e.sts {
            for (j, x) in s.s.iter().enumerate() {
                if x.is_some() && j != K::Freeze as usize && j != K::Sleep as usize && j != K::Mark as usize && j != K::MarkX as usize {
                    n += 1;
                }
            }
        }
        n
    }

    /// Lo que pasa al acabar un estado (stOver).
    fn st_over(&mut self, i: usize, k: K, x: St) {
        let now = self.time;
        let e = &mut self.enemies[i];
        if k == K::Air {
            if let Some(s) = e.sts.as_mut() {
                s.free_at = now + 1.2;
            }
            if let Some(f) = x.fall {
                // Cae: daño alrededor.
                let at = e.pos;
                self.fx_ring(at, f.r, "ground");
                for j in 0..self.enemies.len() {
                    let o = &self.enemies[j];
                    if o.hp > 0.0 && o.pos.sub(at).len() < f.r + o.r {
                        self.hurt_foe(j, f.dmg, &f.typ);
                    }
                }
            }
        } else if k.immo() {
            if let Some(s) = e.sts.as_mut() {
                s.free_at = now + 1.2;
            }
        } else if k == K::Atkdown {
            if let Some(d0) = x.dmg0 {
                e.dmg = d0;
            }
        }
    }

    /// Le corta lo que prepara (interrupt): embestida, mecha, lanzamiento de un jefe (como mucho cada 4 s).
    pub(super) fn interrupt(&mut self, i: usize) {
        let now = self.time;
        let e = &mut self.enemies[i];
        if e.hp <= 0.0 {
            return;
        }
        match e.fa.phase {
            1 | 2 => (e.fa.phase, e.fa.pt) = (0, 1.1),
            3 => (e.fa.phase, e.fa.pt, e.flash) = (0, 1.2, 0.0),
            _ => {}
        }
        if let Some(ai) = e.ai.as_mut() {
            if ai.cast.is_some() {
                if ai.int_at <= now {
                    ai.int_at = now + 4.0;
                    ai.cast = None;
                    ai.cd = ai.cd.max(1.2);
                    let id = e.id;
                    self.hazards.retain(|h| h.hit || h.owner != id);
                }
            } else {
                ai.cd += 0.3;
            }
        } else {
            let base = e.shot_cd * 0.6;
            e.cd = e.cd.max(base);
        }
    }

    /// Daño directo a un enemigo desde un estado o un enemigo (sin tus multiplicadores).
    pub(super) fn hurt_foe(&mut self, j: usize, d: f32, _typ: &str) {
        let e = &mut self.enemies[j];
        if e.hp <= 0.0 {
            return;
        }
        let d = d * e.st_hurt_k();
        e.hp -= d;
        e.dmg_in += d;
        e.flash = 0.1;
    }

    /// Un enemigo le pega a otro (confusos y marionetas): con su fuerza, no la tuya.
    fn bump(&mut self, i: usize, j: usize, k: f32) {
        let (a, b) = (&self.enemies[i], &self.enemies[j]);
        let d = (4.0 + a.dmg * 0.5 + a.hp_max * 0.04) * k * if b.boss { 0.5 } else { 1.0 };
        let push = b.pos.sub(a.pos).norm().scale(60.0);
        self.hurt_foe(j, d, "psychic");
        self.enemies[j].kv = self.enemies[j].kv.add_scaled(push, 1.0);
    }

    fn nearest_foe(&self, i: usize, r: f32) -> Option<usize> {
        let p = self.enemies[i].pos;
        let mut best: Option<(usize, f32)> = None;
        for (j, o) in self.enemies.iter().enumerate() {
            if j == i || o.hp <= 0.0 {
                continue;
            }
            let d = o.pos.sub(p).len();
            if d < r && best.is_none_or(|b| d < b.1) {
                best = Some((j, d));
            }
        }
        best.map(|b| b.0)
    }

    /// Cada paso: relojes y lo que hace cada estado mientras dura (stTick).
    pub(super) fn tick_status(&mut self) {
        for i in 0..self.enemies.len() {
            if self.enemies[i].sts.is_none() {
                continue;
            }
            if self.enemies[i].hp <= 0.0 {
                self.st_clear(i);
                continue;
            }
            // Relojes.
            let mut ended = Vec::new();
            {
                let s = self.enemies[i].sts.as_mut().unwrap();
                for (j, slot) in s.s.iter_mut().enumerate() {
                    if let Some(x) = slot {
                        x.t -= DT;
                        if x.t <= 0.0 {
                            ended.push((j, slot.take().unwrap()));
                        }
                    }
                }
            }
            for (j, x) in ended {
                self.st_over(i, KINDS[j], x);
            }
            if !self.enemies[i].sts.as_ref().is_some_and(|s| s.any()) {
                // Sin estados: se borra la tabla cuando ya puede volver a quedar inmóvil.
                if self.enemies[i].sts.as_ref().is_some_and(|s| s.free_at <= self.time) {
                    self.enemies[i].sts = None;
                }
                continue;
            }
            let big = self.enemies[i].boss;
            let rnd = self.rng.next_f32();
            // Parálisis: cada segundo, frena; a veces, un tirón quieto.
            let para = {
                let s = self.enemies[i].sts.as_mut().unwrap();
                match s.get_mut(K::Para) {
                    Some(p) => {
                        p.pt -= DT;
                        if p.pt <= 0.0 {
                            p.pt = 1.0;
                            Some(p.t)
                        } else {
                            None
                        }
                    }
                    None => None,
                }
            };
            if let Some(t) = para {
                let e = &mut self.enemies[i];
                e.apply_slow(if big { 0.2 } else { 0.4 }, (t + 0.1).min(1.1));
                if !big && rnd < 0.3 {
                    e.apply_stun(0.35);
                }
            }
            let e = &mut self.enemies[i];
            let s = e.sts.as_mut().unwrap();
            if let Some(f) = s.get_mut(K::Freeze) {
                f.age += DT;
            }
            // Veneno grave: cada 0,6 s, cada vez más (hasta ×4 a los 6 s).
            let mut bp = None;
            if let Some(b) = s.get_mut(K::Bpoison) {
                b.age += DT;
                b.tick -= DT;
                if b.tick <= 0.0 {
                    b.tick = 0.6;
                    let k = 1.0 + 3.0 * (b.age / 6.0).min(1.0);
                    bp = Some(if b.v > 0.0 { b.v * k * if big { 0.5 } else { 1.0 } } else { e.hp_max * 0.006 * k * if big { 0.25 } else { 1.0 } + 1.0 });
                }
            }
            let mud = s.get(K::Mud).map(|m| m.n);
            let infat = s.has(K::Infat);
            let spread = s.get_mut(K::Para).and_then(|p| {
                if !p.spread {
                    return None;
                }
                p.spread_t -= DT;
                if p.spread_t <= 0.0 {
                    p.spread_t = 0.2;
                    Some(())
                } else {
                    None
                }
            });
            if let Some(d) = bp {
                let e = &mut self.enemies[i];
                e.hp -= d;
                e.dmg_in += d;
                if e.hp <= 0.0 {
                    continue;
                }
            }
            let e = &mut self.enemies[i];
            if let Some(n) = mud {
                e.st.slow = e.st.slow.max((0.12 * n as f32).min(0.6));
                e.st.slow_t = e.st.slow_t.max(0.15);
            }
            if infat {
                e.cd = e.cd.max(0.3);
                if let Some(ai) = e.ai.as_mut() {
                    if ai.cast.is_none() && ai.cd < 0.3 {
                        ai.cd = 0.3;
                    }
                }
            }
            if spread.is_some() {
                // Parálisis que se contagia una vez al primero que toque.
                let (p, r) = (e.pos, e.r);
                let hit = (0..self.enemies.len()).find(|&j| {
                    let o = &self.enemies[j];
                    j != i && o.hp > 0.0 && !o.st_has(K::Para) && o.pos.sub(p).len() < r + 4.0 + o.r
                });
                if let Some(j) = hit {
                    self.st_add(j, K::Para, 2.0, 0.0, StO::default());
                    if let Some(x) = self.enemies[i].sts.as_mut().and_then(|s| s.get_mut(K::Para)) {
                        x.spread = false;
                    }
                }
            }
            // Suelo helado: le cuesta girar y frenar (sigue con la velocidad que llevaba).
            let e = &mut self.enemies[i];
            let pos = e.pos;
            let s = e.sts.as_mut().unwrap();
            let free = !s.has(K::Root) && !s.s.iter().enumerate().any(|(j, x)| x.is_some() && KINDS[j].leads());
            let last = s.last;
            let mut to = None;
            if let Some(x) = s.get_mut(K::Slip) {
                if free {
                    let v = pos.sub(last).scale(1.0 / DT);
                    let old = x.vel.unwrap_or(v);
                    let k = (-2.2 * DT).exp();
                    let nv = v.add_scaled(old.sub(v), k);
                    x.vel = Some(nv);
                    to = Some(last.add_scaled(nv, DT));
                }
            }
            if let Some(n) = to {
                let r = self.enemies[i].r;
                if !self.map.solid_at(n.x, n.y) && !self.map.solid_at(n.x + r * 0.7, n.y) && !self.map.solid_at(n.x - r * 0.7, n.y) {
                    self.enemies[i].pos = n;
                }
            }
            let e = &mut self.enemies[i];
            let p = e.pos;
            if let Some(s) = e.sts.as_mut() {
                s.last = p;
            }
        }
    }

    /// Quita todos sus estados (y le devuelve el ataque que le bajaron).
    fn st_clear(&mut self, i: usize) {
        let e = &mut self.enemies[i];
        if let Some(d0) = e.sts.as_ref().and_then(|s| s.get(K::Atkdown)).and_then(|x| x.dmg0) {
            e.dmg = d0;
        }
        e.sts = None;
    }

    /// Lo de cada paso de un enemigo con estados que se llevan la IA (stUpdate).
    /// → Some(punto al que va en vez de a ti), o None si va a por ti. Si le lleva el estado (en el aire,
    /// lanzado), ya lo ha movido y devuelve Some(su sitio) con `carried`.
    pub(super) fn st_steer(&mut self, i: usize) -> Steer {
        let Some(s) = self.enemies[i].sts.as_ref() else { return Steer::default() };
        let mut out = Steer { root: s.has(K::Root), daze: s.has(K::Daze), ..Default::default() };
        let pos = self.enemies[i].pos;
        if s.has(K::Air) {
            let s = self.enemies[i].sts.as_mut().unwrap();
            let a = s.get_mut(K::Air).unwrap();
            a.k += DT;
            let mut p = pos;
            if let Some((c, r)) = a.spin {
                a.ang += DT * 9.0;
                p = V2::new(c.x + a.ang.cos() * r, c.y + a.ang.sin() * r * 0.6);
            } else if let Some(to) = a.to {
                let k = (DT / a.t.max(0.05)).min(1.0);
                p = pos.add_scaled(to.sub(pos), k);
            }
            self.enemies[i].pos = p;
            self.enemies[i].touch_cd = self.enemies[i].touch_cd.max(0.1);
            out.carried = true;
            return out;
        }
        if s.has(K::Slide) {
            let s = self.enemies[i].sts.as_mut().unwrap();
            let sl = s.get_mut(K::Slide).unwrap();
            let step = if let Some(to) = sl.to {
                let k = (DT / sl.t.max(0.03)).min(1.0);
                to.sub(pos).scale(k)
            } else {
                let st = sl.sv.scale(DT);
                sl.sv = sl.sv.scale(0.02f32.powf(DT));
                st
            };
            let r = self.enemies[i].r;
            let (x, y) = self.map.slide(pos.x, pos.y, step.x, step.y, r * 0.8);
            self.enemies[i].pos = V2::new(x, y);
            out.carried = true;
            return out;
        }
        if self.enemies[i].st.stun_t <= 0.0 {
            let s = self.enemies[i].sts.as_ref().unwrap();
            if s.has(K::Control) {
                // Marioneta: a por el enemigo más cercano y le pega con lo suyo.
                let (o, look) = {
                    let c = s.get(K::Control).unwrap();
                    (c.o, c.look - DT)
                };
                let alive = o.and_then(|id| self.enemies.iter().position(|e| e.id == id && e.hp > 0.0));
                let tgt = if alive.is_none() || look <= 0.0 { self.nearest_foe(i, 320.0) } else { alive };
                let tid = tgt.map(|j| self.enemies[j].id);
                let c = self.enemies[i].sts.as_mut().unwrap().get_mut(K::Control).unwrap();
                if alive.is_none() || look <= 0.0 {
                    c.look = 0.4;
                } else {
                    c.look = look;
                }
                c.o = tid;
                c.cd -= DT;
                let cd = c.cd;
                if let Some(j) = tgt {
                    let (op, orr, r) = (self.enemies[j].pos, self.enemies[j].r, self.enemies[i].r);
                    out.goal = Some(op);
                    if cd <= 0.0 && op.sub(pos).len() < r + orr + 6.0 {
                        self.enemies[i].sts.as_mut().unwrap().get_mut(K::Control).unwrap().cd = 0.6;
                        self.bump(i, j, 1.6);
                    }
                } else {
                    let b = self.time * 1.3 + i as f32;
                    out.goal = Some(V2::new(pos.x + b.cos() * 60.0, pos.y + b.sin() * 40.0));
                }
                self.enemies[i].touch_cd = self.enemies[i].touch_cd.max(0.1);
            } else if s.has(K::Confuse) {
                let r0 = self.rng.next_f32();
                let c = self.enemies[i].sts.as_mut().unwrap().get_mut(K::Confuse).unwrap();
                c.wt -= DT;
                if c.wt <= 0.0 {
                    c.wt = 0.6;
                    c.wa = r0 * std::f32::consts::TAU;
                }
                out.goal = Some(pos.add_scaled(V2::from_angle(c.wa), 200.0));
                c.cd -= DT;
                let nt = c.nt;
                if c.cd <= 0.0 {
                    c.cd = 0.5;
                    let r = self.enemies[i].r;
                    if let Some(j) = self.nearest_foe(i, r + 16.0) {
                        if self.enemies[j].pos.sub(pos).len() < r + self.enemies[j].r + 4.0 {
                            self.bump(i, j, 1.0);
                        }
                    }
                }
                if nt {
                    self.enemies[i].touch_cd = self.enemies[i].touch_cd.max(0.1);
                }
            } else if let Some(f) = s.get(K::Fear) {
                let from = f.goal.unwrap_or(self.player.pos);
                out.goal = Some(pos.add_scaled(pos.sub(from).norm(), 300.0));
            } else if let Some(g) = s.get(K::Charm).and_then(|c| c.goal) {
                out.goal = Some(g);
            } else if let Some(g) = s.get(K::Lost).and_then(|c| c.goal) {
                out.goal = Some(g);
            }
        }
        if out.daze {
            let e = &mut self.enemies[i];
            if e.fa.phase == 1 {
                (e.fa.phase, e.fa.pt) = (0, 0.8);
            }
            e.cd = e.cd.max(0.25);
        }
        out
    }

    /// Tras moverse: hundido no sale de su arena.
    pub(super) fn st_after(&mut self, i: usize) {
        let e = &mut self.enemies[i];
        let p = e.pos;
        let Some(x) = e.sts.as_mut().and_then(|s| s.get_mut(K::Sink)) else { return };
        if let Some((c, r)) = x.arena {
            let d = p.sub(c);
            let dl = d.len();
            let rr = (r - 6.0).max(8.0);
            if dl > rr {
                e.pos = c.add_scaled(d.norm(), rr);
            }
        }
        x.d = (x.d + DT * 10.0).min(12.0);
    }

    /// Lo que se ve en el cuerpo (bloque de hielo, aro de parálisis, burbuja...): figuras con su tipo y su alfa.
    pub fn status_looks(&self) -> Vec<(super::Look, String, f32)> {
        use super::Look;
        let mut out = Vec::new();
        for e in &self.enemies {
            let Some(s) = &e.sts else { continue };
            let lift = e.st_lift();
            let c = V2::new(e.pos.x, e.pos.y - lift - e.r * 0.6);
            if s.has(K::Freeze) {
                out.push((Look::Rect { pos: c, hw: e.r * 1.1, hh: e.r * 1.1 }, "ice".into(), 0.38));
            } else if let Some(ch) = s.get(K::Chill) {
                out.push((Look::Disc { pos: c, r: e.r * 1.1 }, "ice".into(), 0.07 * ch.n as f32));
            }
            if s.has(K::Sleep) {
                out.push((Look::Disc { pos: V2::new(c.x + e.r, c.y - e.r * 1.2), r: 3.0 }, "psychic".into(), 0.7));
            }
            if s.has(K::Para) {
                out.push((Look::Ring { pos: c, r: e.r + 3.0, w: 1.5 }, "electric".into(), 0.6));
            }
            if s.has(K::Root) {
                out.push((Look::Ring { pos: e.pos, r: e.r + 2.0, w: 3.0 }, "grass".into(), 0.6));
            }
            if s.has(K::Wet) {
                out.push((Look::Disc { pos: c, r: e.r * 1.05 }, "water".into(), 0.15));
            }
            if s.has(K::Bpoison) {
                out.push((Look::Ring { pos: c, r: e.r + 2.0, w: 2.0 }, "poison".into(), 0.5));
            }
            if s.has(K::Confuse) || s.has(K::Control) || s.has(K::Charm) || s.has(K::Infat) {
                out.push((Look::Ring { pos: V2::new(c.x, c.y - e.r * 1.4), r: 5.0, w: 1.5 }, "psychic".into(), 0.7));
            }
            if s.has(K::Fear) || s.has(K::Curse) {
                out.push((Look::Ring { pos: V2::new(c.x, c.y - e.r * 1.4), r: 5.0, w: 1.5 }, "ghost".into(), 0.7));
            }
            if s.has(K::Mark) || s.has(K::Vuln) {
                out.push((Look::Ring { pos: e.pos, r: e.r + 6.0, w: 1.5 }, "fighting".into(), 0.5));
            }
            if s.has(K::Mud) || s.has(K::Sink) {
                out.push((Look::Disc { pos: e.pos, r: e.r * 1.2 }, "ground".into(), 0.3));
            }
        }
        out
    }
}

/// Lo que dice el estado sobre cómo se mueve este paso.
#[derive(Clone, Copy, Debug, Default)]
pub struct Steer {
    /// Le lleva el estado: ni piensa ni se mueve solo.
    pub carried: bool,
    /// Va aquí en vez de a por ti.
    pub goal: Option<V2>,
    /// Enraizado: no anda.
    pub root: bool,
    /// Aturdido (daze): no apunta ni dispara.
    pub daze: bool,
}

const KINDS: [K; N_KINDS] = [
    K::Freeze,
    K::Sleep,
    K::Para,
    K::Root,
    K::Air,
    K::Slide,
    K::Confuse,
    K::Control,
    K::Charm,
    K::Infat,
    K::Fear,
    K::Lost,
    K::Daze,
    K::Sink,
    K::Wet,
    K::Slip,
    K::Mark,
    K::MarkX,
    K::Curse,
    K::Vuln,
    K::Sacred,
    K::Atkdown,
    K::Chill,
    K::Mud,
    K::Pins,
    K::Bpoison,
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::World;

    fn mundo() -> World {
        let d = crate::datos::real();
        let mut w = World::new(7, std::rc::Rc::new(d), 25);
        w.enemies.clear();
        w
    }

    fn pon(w: &mut World, x: f32, boss: bool) -> usize {
        let mut e = crate::sim::tests_foe(x, 1000.0, 40.0);
        e.boss = boss;
        e.id = 100 + w.enemies.len() as u32;
        w.enemies.push(e);
        w.enemies.len() - 1
    }

    #[test]
    fn congelar_aturde_y_luego_libra_1_2_s() {
        let mut w = mundo();
        let i = pon(&mut w, 200.0, false);
        assert!(w.st_add(i, K::Freeze, 1.0, 0.0, StO::default()));
        assert!(w.enemies[i].st.stun_t >= 1.0);
        for _ in 0..70 {
            w.tick_status();
            w.time += DT;
        }
        assert!(!w.enemies[i].st_has(K::Freeze));
        // Recién soltado: no vuelve a quedar inmóvil.
        assert!(!w.st_add(i, K::Sleep, 1.0, 0.0, StO::default()));
        w.time += 1.3;
        assert!(w.st_add(i, K::Sleep, 1.0, 0.0, StO::default()));
    }

    #[test]
    fn jefes_aguantan_el_control() {
        let mut w = mundo();
        let b = pon(&mut w, 200.0, true);
        assert!(!w.st_add(b, K::Air, 2.0, 0.0, StO::default()));
        assert!(!w.st_add(b, K::Fear, 2.0, 0.0, StO::default()));
        assert!(w.st_add(b, K::Confuse, 2.0, 0.0, StO::default()));
        let t = w.enemies[b].sts.as_ref().unwrap().get(K::Confuse).unwrap().t;
        assert!((t - 0.7).abs() < 1e-4);
    }

    #[test]
    fn pilas_frio_y_vulnerable() {
        let mut w = mundo();
        let i = pon(&mut w, 200.0, false);
        for _ in 0..7 {
            w.st_add(i, K::Vuln, 2.0, 1.0, StO::default());
        }
        assert_eq!(w.enemies[i].st_n(K::Vuln), 5);
        assert!((w.enemies[i].st_hurt_k() - 1.4).abs() < 1e-5);
        for _ in 0..4 {
            w.st_add(i, K::Chill, 1.0, 1.0, StO::default());
        }
        assert!(w.enemies[i].st.slow >= 0.4 - 1e-6);
        w.st_add(i, K::Chill, 1.0, 1.0, StO::default());
        assert!(w.enemies[i].st_has(K::Freeze), "cinco de frío congelan");
        assert!(!w.enemies[i].st_has(K::Chill));
    }

    #[test]
    fn bajar_ataque_se_devuelve() {
        let mut w = mundo();
        let i = pon(&mut w, 200.0, false);
        let d0 = w.enemies[i].dmg;
        w.st_add(i, K::Atkdown, 0.5, 0.3, StO::default());
        assert!((w.enemies[i].dmg - d0 * 0.7).abs() < 1e-4);
        for _ in 0..40 {
            w.tick_status();
        }
        assert_eq!(w.enemies[i].dmg, d0);
    }

    #[test]
    fn veneno_grave_crece() {
        let mut w = mundo();
        let i = pon(&mut w, 200.0, false);
        w.st_add(i, K::Bpoison, 8.0, 0.0, StO::default());
        let h0 = w.enemies[i].hp;
        for _ in 0..60 {
            w.tick_status();
        }
        let d1 = h0 - w.enemies[i].hp;
        let h1 = w.enemies[i].hp;
        for _ in 0..300 {
            w.tick_status();
        }
        for _ in 0..60 {
            w.tick_status();
        }
        let d2 = h1 - w.enemies[i].hp;
        assert!(d1 > 0.0 && d2 > d1 * 2.0, "{d1} {d2}");
    }

    #[test]
    fn miedo_huye_marioneta_pega_y_confuso_vaga() {
        let mut w = mundo();
        w.player.pos = V2::new(0.0, 0.0);
        let i = pon(&mut w, 100.0, false);
        let j = pon(&mut w, 120.0, false);
        w.st_add(i, K::Fear, 2.0, 0.0, StO::default());
        let g = w.st_steer(i).goal.unwrap();
        assert!(g.x > 300.0, "huye de ti");
        assert!(w.enemies[i].no_touch());
        w.st_end(i, K::Fear);
        w.st_add(i, K::Control, 2.0, 0.0, StO::default());
        let h0 = w.enemies[j].hp;
        let g = w.st_steer(i).goal.unwrap();
        assert_eq!(g.x, 120.0, "va a por el otro");
        assert!(w.enemies[j].hp < h0, "y le pega");
    }

    #[test]
    fn en_el_aire_vuela_y_cae_con_dano() {
        let mut w = mundo();
        let i = pon(&mut w, 100.0, false);
        let j = pon(&mut w, 110.0, false);
        let o = StO { at: Some(V2::new(200.0, 0.0)), fall: Some(Fall { r: 40.0, dmg: 50.0, typ: "ground".into() }), ..Default::default() };
        assert!(w.st_add(i, K::Air, 0.6, 0.0, o));
        for _ in 0..30 {
            assert!(w.st_steer(i).carried);
            w.tick_status();
        }
        assert!(w.enemies[i].pos.x > 150.0);
        let hj = w.enemies[j].hp;
        for _ in 0..10 {
            w.tick_status();
        }
        assert!(!w.enemies[i].st_has(K::Air));
        assert!(w.enemies[i].hp < 1000.0, "cae y se hace daño");
        assert_eq!(w.enemies[j].hp, hj, "el otro ya no estaba cerca");
    }

    #[test]
    fn paralisis_se_contagia() {
        let mut w = mundo();
        let i = pon(&mut w, 100.0, false);
        let j = pon(&mut w, 105.0, false);
        w.st_add(i, K::Para, 3.0, 0.0, StO { spread: true, ..Default::default() });
        for _ in 0..20 {
            w.tick_status();
        }
        assert!(w.enemies[j].st_has(K::Para));
    }
}
