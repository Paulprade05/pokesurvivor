//! La horda como `spawner.js` y `enemies.js`: sorteo del elenco y de los jefes en cada partida (rollRun),
//! topes de apoyos y tiradores, jefes en grupo (dúos), sitio y aviso de llegada, y las oleadas
//! (marea, cerco, estampida y enjambre).

use super::*;
use crate::datos::{Boss, CastTier, Foe, Poke};

/// Tramos de la horda (enemies.js TIERS): desde (efectivo), BST, vida, velocidad, daño, experiencia, cuántos.
struct Tier {
    from: f32,
    bst: (f32, f32),
    hp: f32,
    spd: f32,
    dmg: f32,
    xp: f32,
    cast: usize,
}
const TIERS: [Tier; 6] = [
    Tier { from: 0.0, bst: (180.0, 330.0), hp: 17.0, spd: 56.0, dmg: 6.0, xp: 3.5, cast: 7 },
    Tier { from: 70.0, bst: (300.0, 405.0), hp: 32.0, spd: 62.0, dmg: 8.5, xp: 5.0, cast: 7 },
    Tier { from: 160.0, bst: (385.0, 465.0), hp: 52.0, spd: 60.0, dmg: 11.0, xp: 8.0, cast: 7 },
    Tier { from: 260.0, bst: (445.0, 515.0), hp: 88.0, spd: 70.0, dmg: 14.0, xp: 13.0, cast: 7 },
    Tier { from: 380.0, bst: (495.0, 560.0), hp: 150.0, spd: 66.0, dmg: 20.0, xp: 24.0, cast: 7 },
    Tier { from: 500.0, bst: (530.0, 620.0), hp: 250.0, spd: 72.0, dmg: 25.0, xp: 38.0, cast: 7 },
];

/// Franjas de jefe (BOSS_SLOTS): marca, vida, daño, experiencia, BST y cuántos a la vez.
struct Slot {
    at: f32,
    hp: f32,
    dmg: f32,
    xp: f32,
    bst: (f32, f32),
    n: u32,
}
const SLOTS: [Slot; 11] = [
    Slot { at: 150.0, hp: 600.0, dmg: 18.0, xp: 160.0, bst: (490.0, 545.0), n: 1 },
    Slot { at: 300.0, hp: 1370.0, dmg: 24.0, xp: 295.0, bst: (510.0, 570.0), n: 1 },
    Slot { at: 450.0, hp: 2350.0, dmg: 31.0, xp: 460.0, bst: (530.0, 590.0), n: 1 },
    Slot { at: 600.0, hp: 4130.0, dmg: 38.0, xp: 655.0, bst: (555.0, 635.0), n: 1 },
    Slot { at: 750.0, hp: 7500.0, dmg: 45.0, xp: 945.0, bst: (585.0, 700.0), n: 1 },
    Slot { at: 900.0, hp: 13000.0, dmg: 58.0, xp: 1500.0, bst: (600.0, 700.0), n: 1 },
    Slot { at: 1050.0, hp: 17170.0, dmg: 63.0, xp: 1915.0, bst: (585.0, 715.0), n: 1 },
    Slot { at: 1200.0, hp: 20670.0, dmg: 68.0, xp: 2280.0, bst: (580.0, 720.0), n: 1 },
    Slot { at: 1350.0, hp: 21000.0, dmg: 71.0, xp: 2210.0, bst: (570.0, 720.0), n: 1 },
    Slot { at: 1500.0, hp: 21670.0, dmg: 74.0, xp: 2140.0, bst: (560.0, 720.0), n: 2 },
    Slot { at: 1650.0, hp: 25800.0, dmg: 79.0, xp: 2480.0, bst: (560.0, 720.0), n: 2 },
];
const BOSS_JIT: f32 = 22.5;

/// Sin fin (endlessSlots): después del 30, uno cada 2,5 min (dúos cada 5) hasta el 120, cada uno un 20 % más duro.
fn endless_slots() -> Vec<Slot> {
    let last = &SLOTS[SLOTS.len() - 1];
    let mut out = vec![];
    let (mut at, mut k) = (1800.0, 1i32);
    while at <= 7200.0 {
        let m = 1.2f32.powi(k);
        out.push(Slot { at, hp: (last.hp * m).round(), dmg: (last.dmg * 1.08f32.powi(k)).round(), xp: (last.xp * (1.0 + k as f32 * 0.15)).round(), bst: (580.0, 780.0), n: if k % 2 == 1 { 1 } else { 2 } });
        at += 150.0;
        k += 1;
    }
    out
}

const SWARM: [u32; 14] = [41, 415, 165, 193, 12, 15, 527, 278, 333, 425, 267, 742, 92, 81];
const HEAL: [u32; 14] = [35, 36, 113, 173, 183, 184, 242, 301, 440, 531, 594, 700, 764, 858];
const SHIELD: [u32; 14] = [95, 122, 208, 213, 227, 306, 375, 410, 411, 436, 437, 439, 476, 703];
const BOMB: [u32; 12] = [74, 75, 76, 100, 101, 102, 109, 110, 337, 338, 343, 344];
const SUMMON: [(u32, u32); 32] = [
    (15, 13), (18, 16), (24, 23), (28, 27), (31, 29), (34, 32), (42, 41), (51, 50), (53, 52), (57, 56), (59, 58), (62, 60), (68, 66), (73, 72), (78, 77), (82, 81),
    (85, 84), (91, 90), (117, 116), (130, 129), (168, 167), (169, 41), (199, 79), (230, 116), (262, 261), (334, 333), (405, 403), (416, 415), (462, 81), (466, 239), (553, 551), (637, 636),
];
const PLAIN: [&str; 4] = ["chase", "charger", "ranged", "tank"];
const SUPPORT: [&str; 3] = ["healer", "shielder", "summoner"];
const SUPPORT_MAX: usize = 3;
const SHOOT: [&str; 4] = ["ranged", "fan", "beamer", "zoner"];
const SHOOT_K: f32 = 0.12;
pub(super) const MAP_BOSS_MAX: usize = 2;
pub(super) const DUO_DMG: f32 = 0.8;
/// Oleadas: desde cuándo hay de las nuevas y su peso antes y después del minuto 18; sitio por encima del tope.
const WAVE_FROM: f32 = 360.0;
const LATE: f32 = 1080.0;
const WAVES_EARLY: [(&str, f32); 4] = [("surge", 5.5), ("ring", 2.0), ("swarm", 1.5), ("stampede", 1.0)];
const WAVES_LATE: [(&str, f32); 4] = [("surge", 3.0), ("ring", 2.5), ("swarm", 2.0), ("stampede", 2.5)];
const OVER: f32 = 20.0;
/// Aviso de un jefe que sale a la vista.
pub(super) const ARRIVE: f32 = 1.8;
/// Media vista del juego en unidades de mundo (para «¿lo ves?»; la web mira su cámara).
pub(super) const VIEW_HW: f32 = 540.0;
pub(super) const VIEW_HH: f32 = 320.0;

fn base_hp(p: &Poke) -> f32 {
    (p.hp - 70.0) / 0.45
}
fn base_spd(p: &Poke) -> f32 {
    (p.spd - 78.0) / 0.42
}

/// La personalidad de un Pokémon (enemies.js behaviorOf).
pub fn behavior_of(p: &Poke, has_sprite: &dyn Fn(u32) -> bool) -> &'static str {
    let h = jefes::hash(p.dex as i32, 7, 11);
    let has = |xs: &[&str]| xs.iter().any(|x| p.types.iter().any(|t| t == x));
    if HEAL.contains(&p.dex) {
        return "healer";
    }
    if SHIELD.contains(&p.dex) {
        return "shielder";
    }
    if BOMB.contains(&p.dex) {
        return "bomber";
    }
    if SUMMON.iter().any(|&(d, m)| d == p.dex && has_sprite(m)) {
        return "summoner";
    }
    if has(&["bug"]) && (0.6..0.78).contains(&h) {
        return "summoner";
    }
    if has(&["electric", "psychic", "dragon", "ice"]) && h < 0.18 {
        return "beamer";
    }
    if has(&["fire", "ground", "poison"]) && h < 0.18 {
        return "zoner";
    }
    if has(&["water", "grass", "bug", "fairy"]) && (0.18..0.32).contains(&h) {
        return "fan";
    }
    if has(&["fighting", "ground", "normal", "rock"]) && (0.42..0.56).contains(&h) {
        return "jumper";
    }
    if has(&["psychic", "electric", "ghost", "fairy"]) && h < 0.4 {
        return "ranged";
    }
    if has(&["fire", "water", "poison", "ice"]) && h < 0.22 {
        return "ranged";
    }
    if has(&["fighting", "normal", "ground", "rock", "dragon", "steel", "dark"]) && h < 0.4 {
        return "charger";
    }
    if base_hp(p) > 95.0 && base_spd(p) < 50.0 {
        return "tank";
    }
    "chase"
}

/// Definición de enemigo de un Pokémon en un tramo (defFor).
fn def_for(p: &Poke, ti: usize, has_sprite: &dyn Fn(u32) -> bool) -> Foe {
    let tier = &TIERS[ti];
    let hp_k = (base_hp(p) / 65.0).clamp(0.7, 1.6);
    let spd_k = (0.75 + base_spd(p) / 260.0).clamp(0.75, 1.3);
    let behavior = behavior_of(p, has_sprite);
    let tank = behavior == "tank";
    let mut d = Foe {
        dex: p.dex,
        name: p.name.clone(),
        behavior: behavior.into(),
        hp: (tier.hp * hp_k * if tank { 1.5 } else { 1.0 }).round(),
        spd: (tier.spd * spd_k * if tank { 0.7 } else { 1.0 }).round(),
        dmg: (tier.dmg * if tank { 1.2 } else { 1.0 }).round(),
        xp: (tier.xp * if tank { 1.3 } else { 1.0 }).round().max(3.0),
        shot_dmg: 0.0,
        shot_cd: 0.0,
        range: 0.0,
        fan_n: 0,
        zones: 0,
        minion: 0,
    };
    let tf = ti as f32;
    let cd = match behavior {
        "ranged" => Some(2.2 - tf * 0.15),
        "fan" => Some(3.2 - tf * 0.15),
        "beamer" => Some(4.4 - tf * 0.2),
        "zoner" => Some(4.6 - tf * 0.2),
        "healer" => Some(3.5),
        "summoner" => Some(7.0),
        _ => None,
    };
    if let Some(cd) = cd {
        d.shot_dmg = (tier.dmg * if behavior == "fan" { 0.7 } else { 0.8 }).round();
        d.shot_cd = (cd * 100.0).round() / 100.0;
        d.range = match behavior {
            "beamer" => 260.0,
            "healer" | "summoner" => 230.0,
            _ => 190.0,
        } + tf * 6.0;
    }
    if behavior == "summoner" {
        d.minion = SUMMON.iter().find(|x| x.0 == p.dex).map(|x| x.1).unwrap_or(0);
        if d.minion == 0 {
            // (Bichos que llaman a los suyos: a sí mismos.)
            d.minion = p.dex;
        }
    }
    if behavior == "fan" {
        d.fan_n = if ti < 2 { 3 } else { 5 };
    }
    if behavior == "zoner" {
        d.zones = if ti < 2 { 1 } else if ti < 4 { 2 } else { 3 };
    }
    if behavior == "bomber" {
        d.spd = (d.spd * 1.25).round();
        d.hp = (d.hp * 0.8).round();
    }
    d
}

fn pick_n<T: Clone>(rng: &mut Rng, v: &[T], n: usize) -> Vec<T> {
    let mut c = v.to_vec();
    let mut out = vec![];
    while out.len() < n && !c.is_empty() {
        let k = rng.below(c.len());
        out.push(c.remove(k));
    }
    out
}

/// Lo sorteado para una partida.
pub struct Roll {
    pub cast: Vec<CastTier>,
    pub bosses: Vec<Boss>,
    pub swarm: [u32; 2],
}

/// rollRun: el elenco de cada tramo (siempre un apoyo y, desde el segundo, uno con aviso), el corredor de cada tramo,
/// los jefes de cada franja (sin repetir) y los dos voladores del enjambre.
pub fn roll_run(d: &Datos, rng: &mut Rng, endless: bool) -> Roll {
    let has = |dex: u32| d.sprites.contains_key(&dex);
    let mut cast = vec![];
    for (ti, tier) in TIERS.iter().enumerate() {
        let all: Vec<&Poke> = d.dex.iter().filter(|p| p.rarity < 5 && p.bst >= tier.bst.0 && p.bst <= tier.bst.1 && has(p.dex)).collect();
        let kind = |p: &&Poke| behavior_of(p, &has);
        let kinds: Vec<&str> = SUPPORT.iter().copied().filter(|k| all.iter().any(|p| kind(p) == *k)).collect();
        let mut pick: Vec<&Poke> = vec![];
        if !kinds.is_empty() {
            let sk = kinds[rng.below(kinds.len())];
            let pool: Vec<&Poke> = all.iter().copied().filter(|p| kind(p) == sk).collect();
            pick.extend(pick_n(rng, &pool, 1));
        }
        if tier.from > 0.0 {
            let pool: Vec<&Poke> = all.iter().copied().filter(|p| !PLAIN.contains(&kind(p)) && !SUPPORT.contains(&kind(p))).collect();
            pick.extend(pick_n(rng, &pool, 1));
        }
        let rest: Vec<&Poke> = all.iter().copied().filter(|p| !pick.iter().any(|q| q.dex == p.dex) && (tier.from > 0.0 || PLAIN.contains(&kind(p)))).collect();
        let more = tier.cast.saturating_sub(pick.len());
        pick.extend(pick_n(rng, &rest, more));
        let mut list: Vec<Foe> = pick.iter().map(|p| def_for(p, ti, &has)).collect();
        // El corredor: el más rápido de los que van a por ti.
        if let Some(r) = list.iter_mut().filter(|f| matches!(f.behavior.as_str(), "chase" | "charger" | "tank")).max_by(|a, b| a.spd.total_cmp(&b.spd)) {
            r.behavior = "runner".into();
            r.spd = (r.spd * 1.6).round();
            r.hp = (r.hp * 0.7).round();
        }
        cast.push(CastTier { from: tier.from, list });
    }
    let mut used: Vec<u32> = vec![];
    let mut bosses = vec![];
    let ends = if endless { endless_slots() } else { vec![] };
    for s in SLOTS.iter().chain(ends.iter()) {
        let at = ((s.at + (rng.next_f32() * 2.0 - 1.0) * BOSS_JIT) * 10.0).round() / 10.0;
        for _ in 0..s.n {
            let ok = |p: &&Poke, used: &[u32]| !p.leg && has(p.dex) && !used.contains(&p.dex);
            let mut pool: Vec<&Poke> = d.dex.iter().filter(|p| ok(p, &used) && p.bst >= s.bst.0 && p.bst <= s.bst.1).collect();
            for min in [580.0, 500.0] {
                if pool.is_empty() {
                    pool = d.dex.iter().filter(|p| ok(p, &used) && p.bst >= min).collect();
                }
            }
            if pool.is_empty() {
                pool = d.dex.iter().filter(|p| !p.leg && has(p.dex) && p.bst >= 500.0).collect();
            }
            let Some(&p) = pool.get(rng.below(pool.len())) else { continue };
            used.push(p.dex);
            let bs = base_spd(p);
            let beh = if behavior_of(p, &has) == "ranged" { "ranged" } else if bs > 90.0 { "charger" } else { "chase" };
            let foe = Foe {
                dex: p.dex,
                name: p.name.clone(),
                behavior: beh.into(),
                hp: (s.hp * 1.35).round(),
                spd: (40.0 + bs * 0.5).clamp(40.0, 100.0).round(),
                dmg: (s.dmg * 1.2).round(),
                xp: s.xp,
                shot_dmg: (s.dmg * 0.55).round(),
                shot_cd: 1.1,
                range: 260.0,
                fan_n: 0,
                zones: 0,
                minion: 0,
            };
            bosses.push(Boss { at, foe, duo: s.n > 1 });
        }
    }
    let sw: Vec<u32> = SWARM.iter().copied().filter(|x| d.sprites.get(x).copied().unwrap_or(false) && d.poke(*x).is_some()).collect();
    let sw = if sw.is_empty() { vec![41] } else { sw };
    let two = pick_n(rng, &sw, 2);
    let swarm = [two[0], *two.last().unwrap()];
    Roll { cast, bosses, swarm }
}

/// Jefe avisando antes de salir a la vista.
#[derive(Clone, Debug)]
pub struct Arrive {
    pub t: f32,
    pub ring_t: f32,
    pub pos: V2,
    pub b: Boss,
    pub tm: f32,
    pub typ: String,
}

/// Oleadas y llegadas en curso.
#[derive(Clone, Debug)]
pub struct WaveState {
    pub surge_t: f32,
    pub last: &'static str,
    pub arriving: Vec<Arrive>,
    pub swarm: [u32; 2],
}

impl Default for WaveState {
    fn default() -> Self {
        WaveState { surge_t: 32.0, last: "", arriving: vec![], swarm: [41, 41] }
    }
}

impl World {
    /// Sortea elenco, jefes y enjambre de esta partida (cada partida, distinto; la misma semilla, lo mismo).
    pub fn reroll(&mut self, endless: bool) {
        let mut rng = Rng::new(self.seed.wrapping_mul(0x9E37_79B9) ^ 0x51ED_270B);
        let r = roll_run(&self.datos, &mut rng, endless);
        let mut d = (*self.datos).clone();
        d.cast = r.cast;
        d.bosses = r.bosses;
        // Sin fin: la curva sigue pasado el 30.
        if endless {
            let more = d.curve_end.clone();
            d.curve.extend(more);
            // Réplica llega a +6 (EXTRA_MAX_ENDLESS) y no hay topes (noCap).
            d.extra_max = 6.0;
            self.endless = true;
            self.player.nocap = true;
        }
        self.datos = Rc::new(d);
        self.waves.swarm = r.swarm;
    }

    /// ¿Se ve ese punto? (la vista de la web, con margen y más por abajo).
    pub(super) fn seen(&self, p: V2) -> bool {
        let o = self.player.pos;
        (p.x - o.x).abs() < VIEW_HW + 40.0 && p.y > o.y - VIEW_HH - 40.0 && p.y < o.y + VIEW_HH + 90.0
    }

    pub(super) fn flyer(&self, dex: u32) -> bool {
        self.datos.sprites.get(&dex).copied().unwrap_or(false)
    }

    /// Jefes del mapa vivos (sin legendarios).
    pub(super) fn map_bosses(&self) -> usize {
        self.enemies.iter().filter(|e| e.boss && !e.legend && e.hp > 0.0).count()
    }

    /// Topes de la horda (spawnOne): como mucho 3 de cada apoyo y un 12 % del tope de tiradores; si no, otro del elenco.
    pub(super) fn cap_pick(&mut self, f: Foe, bag: &[(Foe, u32)], cap: f32) -> Option<Foe> {
        let mut f = f;
        let pick = |rng: &mut Rng, list: Vec<&(Foe, u32)>| -> Option<Foe> {
            let total: u32 = list.iter().map(|x| x.1).sum();
            if total == 0 {
                return None;
            }
            let mut r = (rng.next_f32() * total as f32) as u32;
            for (foe, w) in &list {
                if r < *w {
                    return Some(foe.clone());
                }
                r -= w;
            }
            list.last().map(|x| x.0.clone())
        };
        if SUPPORT.contains(&f.behavior.as_str()) {
            let full: Vec<&str> = SUPPORT.iter().copied().filter(|k| self.enemies.iter().filter(|e| e.hp > 0.0 && e.fa.behavior == *k).count() >= SUPPORT_MAX).collect();
            if full.contains(&f.behavior.as_str()) {
                let rest: Vec<&(Foe, u32)> = bag.iter().filter(|x| !full.contains(&x.0.behavior.as_str())).collect();
                f = pick(&mut self.rng, rest)?;
            }
        }
        if SHOOT.contains(&f.behavior.as_str()) {
            let max = ((cap * SHOOT_K).round()).max(3.0) as usize;
            let n = self.enemies.iter().filter(|e| e.hp > 0.0 && !e.boss && SHOOT.contains(&e.fa.behavior.as_str())).count();
            if n >= max {
                let rest: Vec<&(Foe, u32)> = bag.iter().filter(|x| !SHOOT.contains(&x.0.behavior.as_str()) && !SUPPORT.contains(&x.0.behavior.as_str())).collect();
                if let Some(o) = pick(&mut self.rng, rest) {
                    f = o;
                }
            }
        }
        Some(f)
    }

    /// Dónde sale un jefe solo (bossSpot): la mitad fuera de la vista; un 30 % junto a un sitio especial; un 20 % los de
    /// Agua del agua y los de Tierra, Roca y Acero del suelo, a la vista. None: como siempre.
    pub(super) fn boss_spot(&mut self, b: &Boss) -> Option<V2> {
        let r = self.rng.next_f32();
        let pp = self.player.pos;
        if r < 0.5 {
            return None;
        }
        if r < 0.8 {
            use crate::map::PropT;
            let sp: Vec<V2> = self
                .map
                .props
                .iter()
                .filter(|p| !p.gone && matches!(p.t, PropT::Altar | PropT::Spring | PropT::Chest | PropT::BigChest))
                .map(|p| p.pos())
                .filter(|q| {
                    let d = q.sub(pp).len();
                    (350.0..=900.0).contains(&d)
                })
                .collect();
            if sp.is_empty() {
                return None;
            }
            let s = sp[self.rng.below(sp.len())];
            for _ in 0..8 {
                let a = self.rng.next_f32() * TAU;
                let d = self.rand(70.0, 130.0);
                let q = s.add_scaled(V2::from_angle(a), d);
                if !self.map.blocked(q.x, q.y, 22.0) && q.sub(pp).len() > 300.0 {
                    return Some(q);
                }
            }
            return None;
        }
        let types = self.datos.poke(b.foe.dex).map(|p| p.types.clone()).unwrap_or_default();
        let water = types.iter().any(|t| t == "water");
        let ground = types.iter().any(|t| matches!(t.as_str(), "ground" | "rock" | "steel"));
        if !water && !ground {
            return None;
        }
        for _ in 0..14 {
            let a = self.rng.next_f32() * TAU;
            let d = self.rand(260.0, 420.0);
            let q = V2::new(pp.x + a.cos() * d, pp.y + a.sin() * d * 0.7);
            let (tx, ty) = crate::map::Map::tile_of(q.x, q.y);
            let ok = if water { self.map.at(tx, ty) == crate::map::LIQUID } else { !self.map.blocked(q.x, q.y, 22.0) };
            if ok {
                return Some(q);
            }
        }
        None
    }

    /// Los que avisan: aros de su color cada 0,3 s y, al acabar el aviso, salen.
    pub(super) fn tick_arrive(&mut self) {
        let mut done = vec![];
        for a in &mut self.waves.arriving {
            a.t -= DT;
            a.ring_t -= DT;
        }
        let rings: Vec<(V2, String)> = self.waves.arriving.iter_mut().filter(|a| a.ring_t <= 0.0 && a.t > 0.0).map(|a| {
            a.ring_t = 0.3;
            (a.pos, a.typ.clone())
        }).collect();
        for (p, typ) in rings {
            self.fx.push(Fx { kind: ataques::FxKind::Ring { r0: 8.0, r: 90.0 }, pos: p, t: 0.0, life: 0.5, typ });
        }
        self.waves.arriving.retain(|a| {
            if a.t <= 0.0 {
                done.push(a.clone());
                false
            } else {
                true
            }
        });
        for a in done {
            self.spawn_boss(&a.b, a.pos, a.tm);
            self.boss_banner(&[a.b.foe.name.clone()]);
        }
    }

    pub(super) fn boss_banner(&mut self, names: &[String]) {
        let en: Vec<String> = names.iter().map(|n| self.datos.tr(n, true).to_string()).collect();
        let (es, en) = if names.len() > 1 {
            (format!("¡{} y {} salvajes aparecieron!", names[0], names[1]), format!("Wild {} and {} appeared!", en[0], en[1]))
        } else {
            (format!("¡{} salvaje apareció!", names[0]), format!("A wild {} appeared!", en[0]))
        };
        let _ = (es, en);
        self.banner = Some((Banner::Boss(names.join(" & ")), 3.0));
    }

    // ---------------- oleadas ----------------

    fn pick_wave(&mut self, t: f32) -> &'static str {
        if t < WAVE_FROM {
            return "surge";
        }
        let table = if t >= LATE { &WAVES_LATE } else { &WAVES_EARLY };
        let last = self.waves.last;
        let opts: Vec<(&'static str, f32)> = table.iter().copied().filter(|(k, _)| *k == "surge" || *k != last).collect();
        let mut r = self.rng.next_f32() * opts.iter().map(|o| o.1).sum::<f32>();
        for (k, w) in opts {
            r -= w;
            if r <= 0.0 {
                return k;
            }
        }
        "surge"
    }

    /// Cada paso (sin jefe vivo): cuenta atrás y, al llegar, una oleada.
    pub(super) fn tick_waves(&mut self, fight: bool) {
        let t = self.time;
        if !fight {
            self.waves.surge_t -= DT;
        }
        if self.waves.surge_t > 0.0 {
            return;
        }
        self.waves.surge_t = if t >= LATE { self.rand(26.0, 38.0) } else { self.rand(38.0, 56.0) };
        let k = self.pick_wave(t);
        self.waves.last = k;
        match k {
            "ring" => self.wave_ring(t),
            "stampede" => self.wave_stampede(t),
            "swarm" => self.wave_swarm(t),
            _ => self.wave_surge(t),
        }
        self.sounds.push(crate::audio::Sfx::new("surge"));
    }

    fn room(&self, t: f32) -> usize {
        (self.datos.curve_at(t).cap + OVER - self.enemies.len() as f32).max(0.0) as usize
    }

    /// Uno del elenco de ahora que vaya a por ti (para el cerco y la estampida; ésta, de los 3 más rápidos).
    fn plain_pick(&mut self, t: f32, fast: bool) -> Option<Foe> {
        const NO: [&str; 8] = ["healer", "shielder", "summoner", "bomber", "ranged", "fan", "beamer", "zoner"];
        let eff = self.datos.curve_at(t).eff;
        let bag: Vec<Foe> = self.datos.bag_at(eff).iter().flat_map(|(f, w)| std::iter::repeat_n((*f).clone(), *w as usize)).collect();
        let ok: Vec<Foe> = bag.iter().filter(|f| !NO.contains(&f.behavior.as_str())).cloned().collect();
        let mut pool = if ok.is_empty() { bag } else { ok };
        if pool.is_empty() {
            return None;
        }
        if !fast {
            return Some(pool[self.rng.below(pool.len())].clone());
        }
        pool.sort_by(|a, b| b.spd.total_cmp(&a.spd));
        let k = self.rng.below(pool.len().min(3));
        Some(pool[k].clone())
    }

    /// Marea: muchos de golpe desde un lado.
    fn wave_surge(&mut self, t: f32) {
        let base = self.rng.next_f32() * TAU;
        let n = self.room(t).min(((14.0 + (t / 22.0).floor()) * 0.4).round() as usize);
        for _ in 0..n {
            let a = base + self.rand(-0.55, 0.55);
            self.spawn_one(t, Some(a), Spawn::default());
        }
        self.say("¡Marea de Pokémon!".into(), "Pokémon tide!".into());
    }

    /// Cerco: un anillo entero alrededor (hasta el minuto 12, con un hueco).
    fn wave_ring(&mut self, t: f32) {
        let n = self.room(t).min((28.0f32.min(10.0 + t / 90.0)).round() as usize);
        if n < 6 {
            return self.wave_surge(t);
        }
        let Some(def) = self.plain_pick(t, false) else { return };
        let fly = self.flyer(def.dex);
        let a0 = self.rng.next_f32() * TAU;
        let gap = if t < 720.0 { 2 } else { 0 };
        let pp = self.player.pos;
        for i in gap..n {
            let a = a0 + i as f32 / n as f32 * TAU;
            let p = V2::new(pp.x + a.cos() * (SPAWN_R + 30.0), pp.y + a.sin() * (SPAWN_R + 30.0) * 0.9);
            if !fly && self.map.blocked(p.x, p.y, 14.0) {
                continue;
            }
            self.make_at(&def, p, t, Spawn { no_champ: true, ..Default::default() });
        }
        self.say("¡Te están rodeando!".into(), "You're being surrounded!".into());
    }

    /// Estampida: una columna que cruza por donde estás en línea recta, con un hueco para colarse.
    fn wave_stampede(&mut self, t: f32) {
        let n = self.room(t).min((20.0f32.min(9.0 + t / 150.0)).round() as usize);
        if n < 6 {
            return self.wave_surge(t);
        }
        let Some(base) = self.plain_pick(t, true) else { return };
        let mut def = base.clone();
        def.behavior = "stampede".into();
        let a = self.rng.next_f32() * TAU;
        let (ca, sa) = (a.cos(), a.sin());
        let d = SPAWN_R + 40.0;
        let pp = self.player.pos;
        let (sx, sy) = (pp.x - ca * d, pp.y - sa * d * 0.9);
        let spd = (base.spd * 2.4).clamp(150.0, 200.0);
        let gap = 1 + self.rng.below(n - 3);
        for i in 0..n + 2 {
            if i == gap || i == gap + 1 {
                continue;
            }
            let off = (i as f32 - (n as f32 + 1.0) / 2.0) * 32.0 + self.rand(-5.0, 5.0);
            let back = self.rand(0.0, 40.0) + (i % 2) as f32 * 20.0;
            let p = V2::new(sx - sa * off - ca * back, sy + ca * off - sa * back);
            let k = self.make_at(&def, p, t, Spawn { no_champ: true, ..Default::default() });
            let e = &mut self.enemies[k];
            e.fa.dash = V2::from_angle(a);
            e.fa.pt = spd;
            e.fa.life = (2.0 * d + 260.0) / spd;
        }
        self.say("¡Estampida!".into(), "Stampede!".into());
    }

    /// Enjambre: muchos voladores débiles y rápidos desde un lado.
    fn wave_swarm(&mut self, t: f32) {
        let n = self.room(t).min((30.0f32.min(14.0 + t / 80.0)).round() as usize);
        let eff = self.datos.curve_at(t).eff;
        let dex = self.waves.swarm[if t < LATE { 0 } else { 1 }];
        let Some(p) = self.datos.poke(dex).cloned() else { return self.wave_surge(t) };
        if n < 8 {
            return self.wave_surge(t);
        }
        let ti = TIERS.iter().rposition(|tr| eff >= tr.from).unwrap_or(0);
        let datos = self.datos.clone();
        let mut def = def_for(&p, ti, &|d| datos.sprites.contains_key(&d));
        def.behavior = "chase".into();
        def.spd = 150.0f32.min((def.spd * 1.35).round());
        let base = self.rng.next_f32() * TAU;
        let pp = self.player.pos;
        for _ in 0..n {
            let a = base + self.rand(-0.5, 0.5);
            let d = SPAWN_R + self.rand(10.0, 70.0);
            let q = V2::new(pp.x + a.cos() * d, pp.y + a.sin() * d * 0.9);
            self.make_at(&def, q, t, Spawn { weak: true, hp: 0.3, dmg: 0.6, xp: 0.35, ..Default::default() });
        }
        self.say("¡Enjambre!".into(), "Swarm!".into());
    }

    /// Estampida: cruza en línea recta sin mirar a nadie; atascada, sigue como uno normal; al terminar de cruzar y
    /// fuera de la vista, se va (sin soltar nada). true: ya está movido.
    pub(super) fn stampede_ai(&mut self, i: usize) -> bool {
        if self.enemies[i].fa.behavior != "stampede" {
            return false;
        }
        let pp = self.player.pos;
        let e = &mut self.enemies[i];
        let s = e.fa.pt * (1.0 - e.st.slow * 0.5);
        let step = e.fa.dash.scale(s * DT);
        let o = e.pos;
        let (x, y) = self.map.slide(e.pos.x + e.kv.x * DT, e.pos.y + e.kv.y * DT, step.x, step.y, e.r * 0.8);
        e.pos = V2::new(x, y);
        e.face = e.fa.dash;
        if e.pos.sub(o).len() < s * DT * 0.35 {
            e.fa.flee_t += DT;
            if e.fa.flee_t > 0.6 {
                e.fa.behavior = "chase".into();
            }
        } else {
            e.fa.flee_t = 0.0;
        }
        e.fa.life -= DT;
        if e.fa.life <= 0.0 && (e.pos.sub(pp).len() > SPAWN_R + 60.0 || e.fa.life < -6.0) {
            e.fa.behavior = "gone".into();
        }
        true
    }
}

/// Opciones de `make` (spawner.js): multiplicadores y sin élite ni campeón.
#[derive(Clone, Copy, Debug)]
pub struct Spawn {
    pub hp: f32,
    pub dmg: f32,
    pub xp: f32,
    pub weak: bool,
    pub no_champ: bool,
}
impl Default for Spawn {
    fn default() -> Self {
        Spawn { hp: 1.0, dmg: 1.0, xp: 1.0, weak: false, no_champ: false }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_sorteo_cambia_con_la_semilla_y_respeta_las_reglas() {
        let d = datos::real();
        let a = roll_run(&d, &mut Rng::new(1), false);
        let b = roll_run(&d, &mut Rng::new(2), false);
        assert_eq!(a.cast.len(), 6);
        assert_eq!(a.bosses.len(), 13, "11 franjas, 2 dúos");
        assert_ne!(a.cast[0].list.iter().map(|f| f.dex).collect::<Vec<_>>(), b.cast[0].list.iter().map(|f| f.dex).collect::<Vec<_>>());
        for (ti, t) in a.cast.iter().enumerate() {
            assert_eq!(t.list.len(), 7, "tramo {ti}");
            assert_eq!(t.list.iter().filter(|f| f.behavior == "runner").count(), 1, "un corredor por tramo");
            assert!(t.list.iter().any(|f| SUPPORT.contains(&f.behavior.as_str())), "un apoyo en el tramo {ti}");
            if ti == 0 {
                assert!(t.list.iter().all(|f| PLAIN.contains(&f.behavior.as_str()) || SUPPORT.contains(&f.behavior.as_str()) || f.behavior == "runner"));
            }
        }
        let mut dex: Vec<u32> = a.bosses.iter().map(|b| b.foe.dex).collect();
        dex.sort();
        dex.dedup();
        assert_eq!(dex.len(), 13, "sin repetir jefe");
        assert!(a.bosses.iter().all(|b| !d.poke(b.foe.dex).unwrap().leg));
        assert!(a.bosses[11].duo && a.bosses[12].duo && a.bosses[11].at == a.bosses[12].at);
        let e = roll_run(&d, &mut Rng::new(3), true);
        assert!(e.bosses.len() > 13 + 40, "sin fin: jefes hasta el 120");
    }

    #[test]
    fn la_estampida_cruza_y_se_va() {
        let mut w = World::new(5, Rc::new(datos::real()), 25);
        w.god = true;
        w.player.moves.clear();
        w.time = 700.0;
        w.wave_stampede(700.0);
        let n = w.enemies.iter().filter(|e| e.fa.behavior == "stampede").count();
        assert!(n >= 6, "{n}");
        for _ in 0..60 * 12 {
            w.step(Input::default());
        }
        assert_eq!(w.enemies.iter().filter(|e| e.fa.behavior == "stampede" || e.fa.behavior == "gone").count(), 0);
    }

    #[test]
    fn oleadas_cerco_y_enjambre() {
        let mut w = World::new(6, Rc::new(datos::real()), 25);
        w.reroll(false);
        w.time = 800.0;
        let n0 = w.enemies.len();
        w.wave_ring(800.0);
        assert!(w.enemies.len() >= n0 + 6, "cerco");
        let n1 = w.enemies.len();
        w.wave_swarm(800.0);
        assert!(w.enemies.len() > n1, "enjambre");
        assert!(w.enemies[n1..].iter().all(|e| !e.elite && !e.champ));
    }
}
