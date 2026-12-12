//! Huevo y compañero de la partida (companion.js) como la web.
//!
//! Chansey te da un huevo (una vez) y Kecleon no los vende (1.5). Lleva la primera fase de una línea que evoluciona (no
//! legendaria); la rareza del huevo (con tu suerte) da líneas más fuertes. Eclosiona al andar (HATCH_D). El compañero te
//! sigue y ataca con UN ataque de su tipo y su lado: físico, un zarpazo en arco; especial, un disparo o un rayo. Hace un
//! TROZO FIJO de tu daño (del 10 % +1 % por rareza al 15 % con su última evolución), con tu daño de los últimos 20 s y sin
//! pasar nunca del tope. Si cae, se levanta a los 20 s. Evoluciona a los 4 min de nacer y 5 min después.

use super::*;

const SHARE: [f32; 2] = [0.10, 0.15];
pub const HATCH_D: f32 = 180.0 * 110.0;
const EVO_AT: [f32; 2] = [240.0, 540.0];
const REVIVE_T: f32 = 20.0;
const HP_K: f32 = 0.7;
const WIN: usize = 20;
const HIT_MAX: f32 = 0.05;
const REGEN_AFTER: f32 = 2.0;
const REGEN: f32 = 0.15;
const GAIN_MAX: f32 = 4.0;
const DEBT_K: f32 = 0.3;
const SIGHT: f32 = 300.0;
const LEASH: f32 = 280.0;
const MELEE_R: f32 = 72.0;
const MELEE_ARC: f32 = 2.4;
const SHOT_R: f32 = 300.0;
const TELE: f32 = 700.0;
const TIER_BST: [f32; 3] = [470.0, 520.0, 580.0];
/// Su ataque: [físico, especial] por tipo.
const MOVE: [(&str, &str, &str); 18] = [
    ("normal", "tackle", "swift"),
    ("fire", "flame-charge", "ember"),
    ("water", "waterfall", "water-gun"),
    ("electric", "aura-wheel", "thunder-shock"),
    ("grass", "vine-whip", "energy-ball"),
    ("ice", "ice-shard", "ice-beam"),
    ("fighting", "karate-chop", "aura-sphere"),
    ("poison", "poison-sting", "sludge"),
    ("ground", "bone-club", "mud-shot"),
    ("flying", "wing-attack", "air-slash"),
    ("psychic", "psycho-cut", "confusion"),
    ("bug", "bug-bite", "signal-beam"),
    ("rock", "rock-throw", "power-gem"),
    ("ghost", "lick", "shadow-ball"),
    ("dragon", "dragon-claw", "dragon-rage"),
    ("dark", "bite", "dark-pulse"),
    ("steel", "metal-claw", "flash-cannon"),
    ("fairy", "play-rough", "draining-kiss"),
];

fn k_of(s: f32) -> f32 {
    s / (1.0 - s)
}

/// Lo de los últimos 20 s, por segundo: tu daño, el suyo, lo que quiso hacer y lo que habría hecho sin recorte.
#[derive(Clone, Debug, Default)]
pub struct Win {
    own: [f32; WIN],
    comp: [f32; WIN],
    plan: [f32; WIN],
    hit: [f32; WIN],
    old: f32,
    i: usize,
    t: f32,
    n: usize,
}

/// Un disparo suyo (sigue al blanco).
#[derive(Clone, Debug)]
pub struct CShot {
    pub pos: V2,
    pub vel: V2,
    pub life: f32,
    tgt: Option<u32>,
    dmg: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Comp {
    pub dex: u32,
    pub r: u8,
    pub egg: bool,
    pub walked: f32,
    pub stage: u32,
    pub max_stage: u32,
    pub dead: bool,
    pub dealt: f32,
    last_pl: V2,
    pub pos: V2,
    pub face: V2,
    pub moving: bool,
    pub t: f32,
    cd: f32,
    hit_cd: f32,
    pub down: f32,
    hits_k: f32,
    gain: f32,
    want: f32,
    pub flash: f32,
    look: f32,
    tgt: Option<u32>,
    stuck: f32,
    calm: f32,
    pub hp: f32,
    pub hp_max: f32,
    pub typ: String,
    physical: bool,
    pub mv: String,
    beam: bool,
    win: Win,
    last_own: f32,
    own0: f32,
    pub aim: f32,
    /// Lo que se ve de su último golpe: (zarpazo o rayo, cuánto le queda).
    pub swing: (bool, f32),
    pub shots: Vec<CShot>,
}

impl Comp {
    /// Objetivo de su trozo del daño.
    fn share(&self) -> f32 {
        let b = SHARE[1].min(SHARE[0] + 0.01 * self.r as f32);
        if self.max_stage > 0 {
            b + (SHARE[1] - b) * self.stage as f32 / self.max_stage as f32
        } else {
            SHARE[1]
        }
    }
    fn cd_base(&self) -> f32 {
        if self.physical { 1.4 } else { 1.6 }
    }
}

impl World {
    fn comp_side(&self, dex: u32) -> bool {
        self.datos.poke(dex).is_none_or(|m| m.sa <= m.pa)
    }

    /// El ataque de ese Pokémon (id de los ataques).
    pub fn comp_move(&self, dex: u32) -> String {
        let t = self.datos.poke(dex).and_then(|m| m.types.first().cloned()).unwrap_or_else(|| "normal".into());
        let row = MOVE.iter().find(|r| r.0 == t).unwrap_or(&MOVE[0]);
        (if self.comp_side(dex) { row.1 } else { row.2 }).to_string()
    }

    fn evo_stages_from(&self, dex: u32) -> u32 {
        let mut n = 0;
        let mut d = dex;
        while n < 2 {
            let k = self.datos.evo_kids(d);
            let Some(&f) = k.first() else { break };
            d = f;
            n += 1;
        }
        n
    }

    /// Un huevo nuevo (rollEgg): primera fase no legendaria que evoluciona, por la fuerza de su línea y la rareza.
    pub fn roll_egg(&mut self) -> (u32, u8) {
        let mut pool: [Vec<u32>; 4] = Default::default();
        for p in &self.datos.dex {
            if p.leg || self.datos.evo_rule(p.dex).is_some() || self.datos.evo_kids(p.dex).is_empty() {
                continue;
            }
            let top = self.datos.evo_family(p.dex).iter().filter_map(|&d| self.datos.poke(d)).map(|m| m.bst).fold(0.0f32, f32::max);
            let tier = if top < TIER_BST[0] { 0 } else if top < TIER_BST[1] { 1 } else if top < TIER_BST[2] { 2 } else { 3 };
            pool[tier].push(p.dex);
        }
        let mut r = self.roll_rar();
        while r > 0 && pool[r as usize].is_empty() {
            r -= 1;
        }
        let list = if pool[r as usize].is_empty() { pool.iter().find(|l| !l.is_empty()).cloned().unwrap_or_default() } else { pool[r as usize].clone() };
        if list.is_empty() {
            return (1, 0);
        }
        (list[self.rng.below(list.len())], r)
    }

    /// Coges un huevo (sustituye al que llevaras).
    pub fn give_egg(&mut self, dex: u32, r: u8) {
        let max_stage = self.evo_stages_from(dex);
        self.comp = Some(Comp { dex, r, egg: true, max_stage, last_pl: self.player.pos, ..Default::default() });
        self.say("¡Tienes un huevo! Anda para que eclosione".into(), "You got an egg! Walk to hatch it".into());
    }

    fn comp_form(&mut self) {
        let Some(dex) = self.comp.as_ref().map(|c| c.dex) else { return };
        let typ = self.datos.poke(dex).and_then(|m| m.types.first().cloned()).unwrap_or_else(|| "normal".into());
        let physical = self.comp_side(dex);
        let mv = self.comp_move(dex);
        let beam = !physical && self.datos.mv(&mv).is_some_and(|m| m.kind == "beam");
        let c = self.comp.as_mut().unwrap();
        c.typ = typ;
        c.physical = physical;
        c.mv = mv;
        c.beam = beam;
    }

    fn comp_hatch(&mut self) {
        let own = self.dmg_dealt - self.comp_dealt;
        let pl = self.player.pos;
        let free = self.map.is_free(pl.x - 30.0, pl.y + 10.0, 12.0);
        let hp = (self.player.hp_max * HP_K).round();
        let c = self.comp.as_mut().unwrap();
        c.egg = false;
        c.t = 0.0;
        c.cd = 1.0;
        c.hits_k = 1.5;
        c.gain = 1.0;
        c.pos = if free { V2::new(pl.x - 30.0, pl.y + 10.0) } else { pl };
        c.face = V2::new(0.0, 1.0);
        c.win = Win::default();
        c.last_own = own;
        c.own0 = own;
        c.hp_max = hp;
        c.hp = hp;
        self.comp_form();
        let name = self.comp_name(false);
        let name_en = self.comp_name(true);
        self.say(format!("¡Ha nacido {name}! Te sigue y ataca"), format!("{name_en} hatched! It follows you and attacks"));
    }

    pub fn comp_name(&self, en: bool) -> String {
        let Some(c) = &self.comp else { return String::new() };
        self.datos.poke(c.dex).map(|m| self.datos.tr(&m.name, en).to_string()).unwrap_or_default()
    }

    fn comp_evolve(&mut self) {
        let Some(c) = &self.comp else { return };
        let kids = self.datos.evo_kids(c.dex);
        if kids.is_empty() {
            let c = self.comp.as_mut().unwrap();
            c.max_stage = c.stage;
            return;
        }
        let was = self.comp_name(false);
        let was_en = self.comp_name(true);
        let k = kids[self.rng.below(kids.len())];
        let c = self.comp.as_mut().unwrap();
        let frac = c.hp / c.hp_max.max(1.0);
        c.dex = k;
        c.stage += 1;
        self.comp_form();
        let c = self.comp.as_mut().unwrap();
        c.hp = (c.hp_max * frac.max(0.5)).round();
        let now = self.comp_name(false);
        let now_en = self.comp_name(true);
        self.say(format!("¡{was} ha evolucionado en {now}!"), format!("{was_en} evolved into {now_en}!"));
    }

    /// Cada paso: el huevo o el compañero.
    pub(super) fn tick_comp(&mut self) {
        let Some(c) = self.comp.as_mut() else { return };
        let pl = self.player.pos;
        if c.egg {
            let d = pl.sub(c.last_pl).len();
            c.last_pl = pl;
            if self.player.hp <= 0.0 || d > 200.0 {
                return;
            }
            let was = c.walked / HATCH_D;
            c.walked += d;
            let now = c.walked / HATCH_D;
            if was < 0.8 && now >= 0.8 {
                self.say("¡El huevo se mueve!".into(), "The egg is moving!".into());
            }
            if now >= 1.0 {
                self.comp_hatch();
            }
            return;
        }
        // Ventana de daño (1 s por casilla): lo tuyo y lo suyo.
        let own = self.dmg_dealt - self.comp_dealt;
        let k = k_of(c.share());
        let d_own = (own - c.last_own).max(0.0);
        let w = &mut c.win;
        w.own[w.i] += d_own;
        c.last_own = own;
        if !c.dead {
            c.want += k * d_own;
        }
        w.t += DT;
        if w.t >= 1.0 {
            w.t -= 1.0;
            w.i = (w.i + 1) % WIN;
            w.old = w.comp[w.i];
            w.own[w.i] = 0.0;
            w.comp[w.i] = 0.0;
            w.plan[w.i] = 0.0;
            w.hit[w.i] = 0.0;
            w.n = (w.n + 1).min(WIN);
        }
        c.hp_max = (self.player.hp_max * HP_K).round().max(1.0);
        c.hp = c.hp.min(c.hp_max);
        c.t += DT;
        c.flash = (c.flash - DT).max(0.0);
        c.swing.1 = (c.swing.1 - DT).max(0.0);
        if c.stage < c.max_stage && c.t >= EVO_AT[c.stage as usize] {
            self.comp_evolve();
        }
        self.comp_shots();
        let c = self.comp.as_mut().unwrap();
        if c.dead {
            c.down -= DT;
            if c.down <= 0.0 {
                c.dead = false;
                c.hp = c.hp_max;
                c.cd = 0.8;
                self.comp_teleport();
                let n = self.comp_name(false);
                let ne = self.comp_name(true);
                self.say(format!("¡{n} vuelve a la carga!"), format!("{ne} is back in the fight!"));
            }
            return;
        }
        self.comp_move_step();
        if self.player.hp > 0.0 {
            self.comp_attack();
        }
        self.comp_contact();
    }

    fn comp_teleport(&mut self) {
        let pl = self.player.pos;
        let mut at = pl;
        for _ in 0..8 {
            let a = self.rng.next_f32() * TAU;
            let p = V2::new(pl.x + a.cos() * 40.0, pl.y + a.sin() * 30.0);
            if self.map.is_free(p.x, p.y, 12.0) {
                at = p;
                break;
            }
        }
        let c = self.comp.as_mut().unwrap();
        c.pos = at;
        c.stuck = 0.0;
    }

    fn comp_move_step(&mut self) {
        let pl = self.player.pos;
        let c = self.comp.as_ref().unwrap();
        let dp = c.pos.sub(pl).len();
        if dp > TELE || c.stuck > 2.0 {
            self.comp_teleport();
            return;
        }
        let cpos = c.pos;
        let mut look = c.look - DT;
        let mut tgt = c.tgt;
        if look <= 0.0 {
            look = 0.2;
            let near = self.enemies.iter().filter(|e| e.hp > 0.0 && e.pos.sub(cpos).len() < SIGHT).min_by(|a, b| a.pos.sub(cpos).len2().total_cmp(&b.pos.sub(cpos).len2()));
            tgt = near.filter(|e| e.pos.sub(pl).len() < LEASH + 60.0).map(|e| e.id);
        }
        let tp = tgt.and_then(|id| self.enemies.iter().find(|e| e.id == id && e.hp > 0.0)).map(|e| (e.pos, e.r));
        let c = self.comp.as_ref().unwrap();
        let (goal, keep) = match tp {
            Some((p, r)) if c.physical && p.sub(pl).len() < LEASH => (p, r + 14.0 + 10.0),
            _ => {
                let f = self.player.face;
                let a = f.y.atan2(f.x);
                (V2::new(pl.x - a.cos() * 44.0 + a.sin() * 18.0, pl.y - a.sin() * 34.0 - a.cos() * 12.0), 8.0)
            }
        };
        let d = goal.sub(cpos).len();
        let moving = d > keep;
        let spd = self.player.speed * self.player.spd_mul();
        let mut np = cpos;
        let mut stuck = c.stuck;
        let mut face = c.face;
        if moving {
            let sp = (d - keep).min(130f32.max(spd * 1.25) * if dp > 260.0 { 1.6 } else { 1.0 } * DT);
            let n = goal.sub(cpos).norm();
            let (x, y) = self.map.slide(cpos.x, cpos.y, n.x * sp, n.y * sp, 12.0);
            np = V2::new(x, y);
            let got = np.sub(cpos).len();
            stuck = if got < sp * 0.25 && dp > 160.0 { stuck + DT } else { 0.0 };
            face = n;
        }
        let c = self.comp.as_mut().unwrap();
        c.look = look;
        c.tgt = tgt;
        c.moving = moving;
        c.pos = np;
        c.stuck = stuck;
        c.face = face;
    }

    /// Daño de cada golpe para llevar su trozo (perCast).
    fn comp_per_cast(&mut self) -> f32 {
        let c = self.comp.as_mut().unwrap();
        let k = k_of(c.share());
        let w = &c.win;
        let so: f32 = w.own.iter().sum();
        let own_dps = so / (w.n.max(3) as f32);
        let sp: f32 = w.plan.iter().sum();
        let sh: f32 = w.hit.iter().sum();
        let full = w.n >= WIN;
        if full && sp > 0.0 {
            c.gain = GAIN_MAX.min(1f32.max(c.gain * 0.8 + 0.2 * if sh > 0.0 { sp / sh } else { GAIN_MAX }));
        }
        if c.want - c.dealt > k * so {
            c.want = c.dealt + k * so;
        }
        let total = (k * own_dps * c.cd_base() + DEBT_K * (c.want - c.dealt).max(0.0)) * c.gain;
        c.win.plan[c.win.i] += total;
        let hits = if c.beam || c.physical { c.hits_k.max(1.0) } else { 1.0 };
        total / hits
    }

    /// Un golpe suyo: con tipos y su defensa, recortado para no pasar del tope.
    fn comp_strike(&mut self, ei: usize, dmg: f32, dir: V2) -> f32 {
        let own = self.dmg_dealt - self.comp_dealt;
        let Some(c) = self.comp.as_ref() else { return 0.0 };
        let e = &self.enemies[ei];
        if e.hp <= 0.0 {
            return 0.0;
        }
        let m = self.datos.type_mult(&c.typ, &e.types);
        let m = if e.legend { m.powf(0.5) } else { m };
        let k = m * self.wx_mult(&c.typ) * e.taken(if c.physical { "physical" } else { "special" });
        let kk = k_of(SHARE[1]);
        let w = &c.win;
        let room = (kk * w.own.iter().sum::<f32>() - w.comp.iter().sum::<f32>() - w.old).min(kk * (own - c.own0) - c.dealt);
        let c = self.comp.as_mut().unwrap();
        c.win.hit[c.win.i] += dmg * k;
        let d = (dmg * k).min(room);
        if d < 1.0 {
            return 0.0;
        }
        c.dealt += d;
        c.win.comp[c.win.i] += d;
        self.comp_dealt += d;
        self.hurt_raw(ei, d, dir, 0.0);
        d
    }

    fn comp_attack(&mut self) {
        let c = self.comp.as_mut().unwrap();
        c.cd -= DT;
        if c.cd > 0.0 {
            return;
        }
        let Some(ti) = c.tgt.and_then(|id| self.enemies.iter().position(|e| e.id == id && e.hp > 0.0)) else { return };
        let (tp, tr) = (self.enemies[ti].pos, self.enemies[ti].r);
        let c = self.comp.as_mut().unwrap();
        let d = tp.sub(c.pos).len();
        let reach = if c.physical { MELEE_R + tr } else { SHOT_R };
        if d > reach {
            return;
        }
        c.cd = c.cd_base();
        let aim = (tp.y - c.pos.y).atan2(tp.x - c.pos.x);
        c.aim = aim;
        c.face = V2::from_angle(aim);
        let (physical, beam, cp) = (c.physical, c.beam, c.pos);
        let dmg = self.comp_per_cast();
        if physical {
            let mut n = 0;
            for i in 0..self.enemies.len() {
                if n >= 6 {
                    break;
                }
                let e = &self.enemies[i];
                if e.hp <= 0.0 || e.pos.sub(cp).len() > MELEE_R + 16.0 + e.r {
                    continue;
                }
                let a = (e.pos.y - cp.y).atan2(e.pos.x - cp.x);
                let da = ((a - aim + std::f32::consts::PI * 3.0).rem_euclid(TAU) - std::f32::consts::PI).abs();
                if da > MELEE_ARC / 2.0 {
                    continue;
                }
                let dir = e.pos.sub(cp);
                if self.comp_strike(i, dmg, dir) > 0.0 {
                    n += 1;
                }
            }
            let c = self.comp.as_mut().unwrap();
            c.hits_k += ((n as f32).max(1.0) - c.hits_k) * 0.2;
            c.swing = (true, 0.25);
        } else if beam {
            let (ca, sa) = (aim.cos(), aim.sin());
            let w = 18.0;
            let mut n = 0;
            for i in 0..self.enemies.len() {
                if n >= 6 {
                    break;
                }
                let e = &self.enemies[i];
                if e.hp <= 0.0 {
                    continue;
                }
                let (px, py) = (e.pos.x - cp.x, e.pos.y - cp.y);
                let along = px * ca + py * sa;
                if along < -e.r || along > SHOT_R + e.r || (-px * sa + py * ca).abs() > w / 2.0 + e.r {
                    continue;
                }
                if self.comp_strike(i, dmg, V2::new(ca, sa)) > 0.0 {
                    n += 1;
                }
            }
            let c = self.comp.as_mut().unwrap();
            c.hits_k += ((n as f32).max(1.0) - c.hits_k) * 0.2;
            c.swing = (false, 0.25);
        } else {
            let tgt = self.enemies[ti].id;
            let c = self.comp.as_mut().unwrap();
            let v = V2::from_angle(aim).scale(420.0);
            c.shots.push(CShot { pos: cp.add_scaled(V2::from_angle(aim), 6.0), vel: v, life: SHOT_R / 420.0 + 0.25, tgt: Some(tgt), dmg });
        }
    }

    /// Sus disparos: siguen al blanco y golpean al primero que tocan.
    fn comp_shots(&mut self) {
        let Some(c) = self.comp.as_mut() else { return };
        let mut shots = std::mem::take(&mut c.shots);
        let mut keep = vec![];
        for mut s in shots.drain(..) {
            s.life -= DT;
            if s.life <= 0.0 {
                continue;
            }
            if let Some(t) = s.tgt.and_then(|id| self.enemies.iter().find(|e| e.id == id && e.hp > 0.0)) {
                let want = t.pos.sub(s.pos).norm().scale(420.0);
                let k = (3.0 * DT).min(1.0);
                s.vel = V2::new(s.vel.x + (want.x - s.vel.x) * k, s.vel.y + (want.y - s.vel.y) * k);
            }
            s.pos = s.pos.add_scaled(s.vel, DT);
            if self.map.blocked_wall(s.pos.x, s.pos.y, 4.0) {
                continue;
            }
            if let Some(i) = self.enemies.iter().position(|e| e.hp > 0.0 && e.pos.sub(s.pos).len() < e.r + 7.0) {
                self.comp_strike(i, s.dmg, s.vel);
                continue;
            }
            keep.push(s);
        }
        if let Some(c) = self.comp.as_mut() {
            c.shots = keep;
        }
    }

    /// Los enemigos que lo tocan le hacen daño; sin tocarle un rato, se cura.
    fn comp_contact(&mut self) {
        let red = self.player.dmg_reduce();
        let c = self.comp.as_mut().unwrap();
        c.calm += DT;
        if c.calm >= REGEN_AFTER && c.hp < c.hp_max {
            c.hp = c.hp_max.min(c.hp + c.hp_max * REGEN * DT);
        }
        c.hit_cd -= DT;
        if c.hit_cd > 0.0 {
            return;
        }
        let cp = c.pos;
        let d: f32 = self.enemies.iter().filter(|e| e.hp > 0.0 && e.pos.sub(cp).len() < 14.0 + 4.0 + e.r).map(|e| if e.dmg > 0.0 { e.dmg } else { 5.0 } * 0.35).sum();
        if d <= 0.0 {
            return;
        }
        let c = self.comp.as_mut().unwrap();
        c.hit_cd = 0.5;
        c.calm = 0.0;
        c.hp -= (c.hp_max * HIT_MAX).min(d * (1.0 - red));
        c.flash = 0.1;
        if c.hp <= 0.0 {
            c.hp = 0.0;
            c.dead = true;
            c.down = REVIVE_T;
            c.tgt = None;
            let n = self.comp_name(false);
            let ne = self.comp_name(true);
            self.say(format!("{n} se ha debilitado: se levanta en 20 s"), format!("{ne} fainted: back in 20 s"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn huevo_eclosiona_andando_y_el_companero_pega_su_parte() {
        let mut w = World::new(5, Rc::new(crate::datos::real()), 25);
        w.spawn_off = true;
        w.god = true;
        let (dex, r) = w.roll_egg();
        assert!(w.datos.poke(dex).is_some_and(|p| !p.leg));
        assert!(!w.datos.evo_kids(dex).is_empty());
        w.give_egg(dex, r);
        // Andar lo que pide (a saltos de < 200).
        for _ in 0..200 {
            w.player.pos.x += 120.0;
            w.tick_comp();
        }
        let c = w.comp.as_ref().unwrap();
        assert!(!c.egg, "sigue siendo huevo");
        assert!(!c.mv.is_empty());
        // Su trozo: con tu daño en la ventana, hace daño y no pasa del tope.
        w.player.pos = V2::new(0.0, 0.0);
        w.comp.as_mut().unwrap().pos = V2::new(0.0, 0.0);
        let f = w.datos.cast[0].list[0].clone();
        let mut total_own = 0.0;
        for s in 0..40 * 60 {
            if w.enemies.iter().all(|e| e.hp <= 0.0) || s % 120 == 0 {
                w.enemies.retain(|e| e.hp > 0.0);
                let mut e = w.make_enemy(&f, V2::new(40.0, 0.0), 50.0, 0.0, 0.0, 1.0);
                e.speed = 0.0;
                e.dmg = 0.0;
                w.enemies.push(e);
            }
            // Tu daño: 100 por segundo.
            w.dmg_dealt += 100.0 * DT;
            total_own += 100.0 * DT;
            w.tick_comp();
        }
        let c = w.comp.as_ref().unwrap();
        assert!(c.dealt > 0.0, "el compañero no ha pegado");
        assert!(c.dealt <= total_own * k_of(SHARE[1]) + 1.0, "{} > tope", c.dealt);
    }
}
