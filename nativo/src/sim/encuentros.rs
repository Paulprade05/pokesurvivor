//! Encuentros del mapa (encounters.js, curse.js, fortune.js, G.Vitamins) como la web.
//!
//! Al empezar, todos en sitios fijos que salen de la semilla del mundo (layout: rejilla de 6 × 6 trozos barajados, a 900
//! como poco entre ellos y a 1400 del inicio). Templos 5, Kecleon 5, santuarios malditos 10, retos 3 y un Smeargle, un
//! Porygon y un Chansey (te da un huevo: companero.rs).
//! - Templo: quedarte 12 s en su círculo (salir lo vuelve a 0) con oleadas cada 3 s; lleno, 1 de 3 vitaminas y +5 % de suerte.
//! - Reto: 30 s en su círculo con élites cada 6 s; superado, +15 % de suerte y 1, 2 o 3 objetos épicos/legendarios a elegir.
//! - Santuario maldito: un nivel más de maldición (enemigos más duros; más experiencia, monedas y suerte). Al tope, la Ofrenda.
//! - Kecleon: gasta las monedas de la partida (purse) en objetos, vitaminas, curarte, suerte, maldición y a veces un vínculo.
//! - Smeargle: olvidas un ataque. Porygon: sube la rareza de un objeto.
//! La suerte (fortune 0-1) mueve todas las rarezas: tabla de 55/30/12/3 a 30/40/23/7.

use super::*;
use super::equipo::ITEMS;
use super::huecos::{BOND_MAX, OVER_MAX};
use super::ataques::FxKind;

const SEP: f64 = 900.0;
const HOME_MIN: f64 = 1400.0;
const GRID: usize = 6;
const EDGE: f64 = 200.0;
pub const ZONE_R: f32 = 220.0;
const TEMPLE_T: f32 = 12.0;
const TEMPLE_WAVE: f32 = 3.0;
const CHALLENGE_T: f32 = 30.0;
const AWAY_T: f32 = 6.0;
const TRAP_T: f32 = 10.0;
const TRAP_WAVE: f32 = 2.5;
const LUCK_TEMPLE: f32 = 0.05;
const LUCK_SHOP: f32 = 0.10;
const LUCK_CHALLENGE: f32 = 0.15;
const RAR_K: [f32; 4] = [1.0, 1.3, 1.7, 2.2];
const MACHINE: [f32; 4] = [0.0, 400.0, 800.0, 1200.0];
/// Lo que se lleva cada vez que compras lo mismo, y del minuto.
const AGAIN_K: f32 = 1.25;
const MIN_K: f32 = 0.05;
/// Maldición: tope y lo que suma cada nivel.
pub const CURSE_MAX: u32 = 5;
pub const CURSE_HP: f32 = 0.08;
pub const CURSE_DMG: f32 = 0.06;
pub const CURSE_RATE: f32 = 0.10;
const CURSE_XP: f32 = 0.09;
const CURSE_COIN: f32 = 0.12;
const CURSE_LUCK: f32 = 0.06;
/// Rareza: tabla normal y con la suerte al tope (G.Rarity.W, W_LUCK).
pub const RAR_W: [f32; 4] = [55.0, 30.0, 12.0, 3.0];
pub const RAR_W_LUCK: [f32; 4] = [30.0, 40.0, 23.0, 7.0];

/// Vitaminas (G.PowerBudget.V15.VIT): Más PS, Proteína, Calcio, Hierro, Zinc, Carburante, Más PP.
#[allow(dead_code)]
pub const VIT_IDS: [&str; 7] = ["hpup", "protein", "calcium", "iron", "zinc", "carbos", "ppup"];
const VIT_STEP: [[f32; 4]; 7] = [
    [0.07, 0.09, 0.11, 0.14],
    [0.06, 0.07, 0.08, 0.10],
    [0.06, 0.07, 0.08, 0.10],
    [0.06, 0.07, 0.08, 0.10],
    [0.06, 0.07, 0.08, 0.10],
    [0.06, 0.07, 0.08, 0.10],
    [1.0, 1.0, 1.0, 1.0],
];
const VIT_CAP: [f32; 7] = [0.5, 0.3, 0.3, 0.3, 0.3, 0.3, 2.0];
const VIT_NAME: [(&str, &str); 7] = [
    ("Más PS", "HP Up"),
    ("Proteína", "Protein"),
    ("Calcio", "Calcium"),
    ("Hierro", "Iron"),
    ("Zinc", "Zinc"),
    ("Carburante", "Carbos"),
    ("Más PP", "PP Up"),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EncT {
    Temple,
    Shop,
    Curse,
    Challenge,
    Egg,
    Smeargle,
    Machine,
    /// Sitios de events.js (Pokémon perdido, ladrón de monedas): sólo guardan su sitio.
    Lost,
    Thief,
}

impl EncT {
    pub fn zone(self) -> f32 {
        match self {
            EncT::Temple | EncT::Curse | EncT::Challenge => ZONE_R,
            _ => 0.0,
        }
    }
    /// El Pokémon que lo lleva.
    pub fn dex(self) -> Option<u32> {
        match self {
            EncT::Shop => Some(352),
            EncT::Smeargle => Some(235),
            EncT::Machine => Some(137),
            EncT::Egg => Some(113),
            _ => None,
        }
    }
    pub fn name(self, en: bool) -> &'static str {
        match (self, en) {
            (EncT::Temple, false) => "Templo de vitaminas",
            (EncT::Temple, true) => "Vitamin temple",
            (EncT::Shop, _) => "Kecleon",
            (EncT::Curse, false) => "Santuario maldito",
            (EncT::Curse, true) => "Cursed shrine",
            (EncT::Challenge, false) => "Santuario de reto",
            (EncT::Challenge, true) => "Challenge shrine",
            (EncT::Egg, _) => "Chansey",
            (EncT::Smeargle, _) => "Smeargle",
            (EncT::Machine, _) => "Porygon",
            (_, _) => "",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ShopK {
    Item,
    Heal,
    Vit,
    Luck,
    Curse,
    Bond,
}

#[derive(Clone, Debug)]
pub struct ShopOff {
    pub kind: ShopK,
    /// Objeto (índice en ITEMS) o vitamina (índice en VIT_IDS).
    pub id: usize,
    pub r: u8,
    pub sold: bool,
    /// Suerte: cuántas veces más se puede comprar.
    pub left: u8,
}

#[derive(Clone, Debug)]
pub struct Enc {
    pub t: EncT,
    pub pos: V2,
    pub zone: f32,
    pub used: bool,
    pub done: bool,
    /// Templo: lo cargado (0-1) y el reloj de su oleada.
    pub charge: f32,
    pub wt: f32,
    /// Reto: su número (1.º, 2.º, 3.º).
    pub nth: u32,
    pub offers: Option<Vec<ShopOff>>,
    /// Chansey: el huevo que te da (se sortea al hablar con ella).
    pub egg: Option<(u32, u8)>,
    /// Número al azar de la semilla (qué Pokémon espera en los sitios de eventos.rs).
    pub k: f32,
}

impl Enc {
    pub fn live(&self) -> bool {
        !self.used && !self.done && !matches!(self.t, EncT::Lost | EncT::Thief)
    }
}

/// El reto en marcha.
#[derive(Clone, Debug)]
pub struct Chal {
    pub e: usize,
    pub t: f32,
    pub away: f32,
    pub wave: u32,
    pub in_t: f32,
}

/// La Ofrenda en marcha (santuario maldito al tope).
#[derive(Clone, Debug)]
pub struct Trap {
    pub e: usize,
    pub t: f32,
    pub wt: f32,
    pub coins: u32,
}

/// Lo que se elige en la pantalla de un encuentro.
#[derive(Clone, Debug, PartialEq)]
pub enum EncCard {
    /// Vitamina (índice en VIT_IDS) con rareza.
    Vit(usize, u8),
    /// Comprar lo i de Kecleon.
    Buy(usize),
    /// Olvidar el ataque i (Smeargle).
    Forget(usize),
    /// Subir la rareza del objeto i (Porygon).
    Upgrade(usize),
    Curse,
    Trap,
    /// Premio del reto: objeto y rareza.
    Reward(usize, u8),
    /// El huevo de Chansey (Pokémon y rareza).
    Egg(u32, u8),
    Leave,
}

/// Qué pantalla de encuentro está abierta.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EncScr {
    Temple,
    Shop,
    Forget,
    Machine,
    Curse,
    Trap,
    Reward,
    Egg,
}

/// Todo lo de los encuentros de una partida.
#[derive(Clone, Debug, Default)]
pub struct EncState {
    pub list: Vec<Enc>,
    pub laid: bool,
    pub chal: Option<Chal>,
    pub chal_n: u32,
    pub trap: Option<Trap>,
    /// El encuentro a tu alcance (su botón) y la pantalla abierta (encuentro, cuál).
    pub near: Option<usize>,
    pub cur: Option<(usize, EncScr)>,
    /// Premio del reto esperando a que no haya otra pantalla.
    pend: Option<(usize, Vec<(usize, u8)>)>,
    /// Lo comprado en esta visita a Kecleon (se da al irte) y si compraste un vínculo.
    gifts: Vec<(usize, u8)>,
    bond: bool,
    /// Nivel de maldición (0-5).
    pub curse: u32,
}

/// mulberry32 (encounters.js seeded): lo mismo que la web con la misma semilla.
pub(crate) struct Mulberry(pub(crate) u32);
impl Mulberry {
    pub(crate) fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6D2B79F5);
        let mut t = self.0;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        ((t ^ (t >> 14)) as f64) / 4294967296.0
    }
}

/// ToInt32 de JavaScript.
fn to_i32(v: f64) -> i32 {
    let m = v.trunc().rem_euclid(4294967296.0);
    m as u32 as i32
}

fn shuffle<T>(a: &mut [T], rnd: &mut Mulberry) {
    for i in (1..a.len()).rev() {
        let j = (rnd.next() * (i + 1) as f64).floor() as usize;
        a.swap(i, j);
    }
}

/// Math.round de JavaScript (la mitad, hacia arriba).
fn js_round(v: f64) -> f64 {
    (v + 0.5).floor()
}

/// Tabla de rareza con suerte f (G.Rarity.table).
pub fn rar_table(f: f32) -> [f32; 4] {
    let k = f.clamp(0.0, 1.0);
    let mut t = [0.0; 4];
    for i in 0..4 {
        t[i] = RAR_W[i] + (RAR_W_LUCK[i] - RAR_W[i]) * k;
    }
    t
}

/// Una rareza con esa tabla (u en 0-1).
pub fn rar_pick(w: &[f32; 4], u: f32) -> u8 {
    let tot: f32 = w.iter().sum();
    let mut acc = 0.0;
    for (i, x) in w.iter().enumerate() {
        acc += x / tot;
        if u < acc {
            return i as u8;
        }
    }
    3
}

/// Dónde va cada uno (layoutOf): [(tipo, x, y)] con la semilla del mundo.
pub fn layout_of(map: &crate::map::Map, seed: i32) -> Vec<(EncT, f32, f32, f32)> {
    let lim = crate::map::HALF as f64 * crate::map::TS as f64;
    let (x0, y0, x1, y1) = (-lim, -lim, lim, lim);
    let mut rnd = Mulberry(to_i32(seed as f64 * 2654435761.0 + 0x5eed as f64) as u32);
    let mut want = vec![];
    for (t, n) in [(EncT::Temple, 5), (EncT::Shop, 5), (EncT::Curse, 10), (EncT::Challenge, 3), (EncT::Egg, 1), (EncT::Smeargle, 1), (EncT::Machine, 1), (EncT::Lost, 3), (EncT::Thief, 3)] {
        for _ in 0..n {
            want.push(t);
        }
    }
    shuffle(&mut want, &mut rnd);
    let mut cells = std::collections::VecDeque::new();
    {
        let mut v = vec![];
        for j in 0..GRID {
            for i in 0..GRID {
                v.push((i, j));
            }
        }
        shuffle(&mut v, &mut rnd);
        cells.extend(v);
    }
    let (cw, chh) = ((x1 - x0) / GRID as f64, (y1 - y0) / GRID as f64);
    let free = |x: f64, y: f64, r: f32| map.is_free(x as f32, y as f32, r);
    let zone_ok = |x: f64, y: f64, r: f64| {
        let mut ok = 0;
        for i in 0..8 {
            let a = i as f64 / 8.0 * 6.2832;
            let (px, py) = (x + a.cos() * r * 0.6, y + a.sin() * r * 0.6);
            if map.is_free(px as f32, py as f32, 16.0) {
                ok += 1;
            }
        }
        ok >= 6
    };
    let mut put: Vec<(EncT, f64, f64, f64, f64)> = vec![];
    for t in want {
        let zone = t.zone() as f64;
        let mut at = None;
        let n = cells.len();
        for _ in 0..n {
            if at.is_some() {
                break;
            }
            let cell = cells.pop_front().unwrap();
            cells.push_back(cell);
            for _ in 0..20 {
                let x = js_round(x0 + (cell.0 as f64 + rnd.next()) * cw);
                let y = js_round(y0 + (cell.1 as f64 + rnd.next()) * chh);
                let m = EDGE + zone;
                let fits = !(x < x0 + m || x > x1 - m || y < y0 + m || y > y1 - m)
                    && x * x + y * y >= (HOME_MIN + zone).powi(2)
                    && !put.iter().any(|p| (p.1 - x).powi(2) + (p.2 - y).powi(2) < SEP.max(p.3 + zone + 200.0).powi(2))
                    && free(x, y, 40.0)
                    && free(x + 30.0, y, 20.0)
                    && free(x - 30.0, y, 20.0)
                    && (zone == 0.0 || zone_ok(x, y, zone));
                if fits {
                    at = Some((t, x, y, zone, rnd.next()));
                    break;
                }
            }
        }
        if let Some(a) = at {
            put.push(a);
        }
    }
    put.into_iter().map(|(t, x, y, _, k)| (t, x as f32, y as f32, k as f32)).collect()
}

impl Player {
    /// Daño de un ataque de ese lado (Proteína / Calcio).
    pub fn vit_atk(&self, cat: &str) -> f32 {
        1.0 + match cat {
            "physical" => self.vit[1],
            "special" => self.vit[2],
            _ => 0.0,
        }
    }
    /// Golpes recibidos de ese lado (Hierro / Zinc).
    pub fn vit_in(&self, physical: bool) -> f32 {
        1.0 - if physical { self.vit[3] } else { self.vit[4] }
    }
    pub fn add_fortune(&mut self, x: f32) {
        self.fortune = (self.fortune + x).clamp(0.0, 1.0);
    }
}

impl World {
    /// Rareza con tu suerte (G.Rarity.roll(G.Fortune.of(pl))).
    pub(super) fn roll_rar(&mut self) -> u8 {
        let w = rar_table(self.player.fortune);
        let u = self.rng.next_f32();
        rar_pick(&w, u)
    }

    pub fn minute(&self) -> f32 {
        self.time / 60.0
    }

    /// Las monedas que te llevarías ahora (lo que se gasta en Kecleon y Porygon).
    pub fn purse(&self) -> u32 {
        let p = &self.player;
        let parts = (self.time / 5.0).floor() + (self.kills as f32 * 0.25).floor() + self.bosses_down as f32 * 80.0 + self.run_coins as f32 + p.bonus_coins as f32;
        ((parts * p.coin_k * (1.0 + p.it("coin"))).round() - p.spent as f32).max(0.0) as u32
    }

    fn r5(v: f32) -> u32 {
        ((v / 5.0).round() * 5.0).max(5.0) as u32
    }

    pub fn shop_price(&self, k: ShopK, r: u8) -> u32 {
        let base = match k {
            ShopK::Heal => 80.0,
            ShopK::Vit => 200.0,
            ShopK::Item => 300.0,
            ShopK::Luck => 250.0,
            ShopK::Curse => 250.0,
            ShopK::Bond => 900.0,
        };
        let n = self.player.enc_buy[k as usize];
        let rk = if matches!(k, ShopK::Item | ShopK::Vit) { RAR_K[r.min(3) as usize] } else { 1.0 };
        Self::r5(base * (1.0 + MIN_K * self.minute()) * rk * AGAIN_K.powi(n as i32))
    }

    pub fn machine_price(&self, r: u8) -> u32 {
        Self::r5(MACHINE[(r as usize + 1).min(3)] * (1.0 + MIN_K * self.minute()))
    }

    // ---------------- vitaminas ----------------
    /// Tus ataques a los que les sirve Más PP (lanzan varios).
    fn pp_moves(&self) -> Vec<usize> {
        (0..self.player.moves.len())
            .filter(|&i| {
                let Some(m) = self.datos.mv(&self.player.moves[i].id) else { return false };
                !matches!(m.kind.as_str(), "buff" | "ward" | "wipe") && self.datos.pass_rules.get(&m.kind).is_some_and(|r| r.n > 0.0)
            })
            .collect()
    }
    fn vit_left(&self, i: usize) -> f32 {
        (VIT_CAP[i] - self.player.vit[i]).max(0.0)
    }
    /// Lo que sumaría una toma de rareza r (ya con el tope).
    pub fn vit_gain(&self, i: usize, r: u8) -> f32 {
        if i == 6 && self.pp_moves().is_empty() {
            return 0.0;
        }
        self.vit_left(i).min(VIT_STEP[i][r.min(3) as usize])
    }
    /// n vitaminas para elegir (G.Vitamins.offer).
    pub fn vit_offer(&mut self, n: usize) -> Vec<(usize, u8)> {
        let atks: Vec<String> = self
            .player
            .moves
            .iter()
            .filter_map(|o| self.datos.mv(&o.id))
            .filter(|m| !matches!(m.kind.as_str(), "buff" | "ward" | "wipe"))
            .map(|m| m.cat.clone())
            .collect();
        let phys = if atks.is_empty() { 0.5 } else { atks.iter().filter(|c| *c == "physical").count() as f32 / atks.len() as f32 };
        let w = [1.5, 0.4 + 2.0 * phys, 0.4 + 2.0 * (1.0 - phys), 1.0, 1.0, 0.8, 1.4];
        let pp_ok = !self.pp_moves().is_empty();
        let mut pool: Vec<usize> = (0..7).filter(|&i| self.vit_left(i) > 1e-6 && (i != 6 || pp_ok)).collect();
        let mut out = vec![];
        while out.len() < n && !pool.is_empty() {
            let tot: f32 = pool.iter().map(|&i| w[i]).sum();
            let mut u = self.rng.next_f32() * tot;
            let mut k = 0;
            while k < pool.len() - 1 {
                u -= w[pool[k]];
                if u <= 0.0 {
                    break;
                }
                k += 1;
            }
            let id = pool.remove(k);
            let r = self.roll_rar();
            out.push((id, r));
        }
        out
    }
    /// Te tomas una vitamina. Devuelve lo sumado.
    pub fn vit_apply(&mut self, i: usize, r: u8) -> f32 {
        let g = self.vit_gain(i, r);
        if g <= 0.0 {
            return 0.0;
        }
        let before = self.player.vit[i];
        self.player.vit[i] = ((before + g) * 1000.0).round() / 1000.0;
        match i {
            0 => {
                let p = &mut self.player;
                let add = (p.hp_max * ((1.0 + p.vit[0]) / (1.0 + before) - 1.0)).round();
                if add > 0.0 {
                    p.hp_max += add;
                    p.hp = (p.hp + add).min(p.hp_max);
                }
            }
            6 => {
                let ms = self.pp_moves();
                if !ms.is_empty() {
                    let k = ms[self.rng.below(ms.len())];
                    self.player.moves[k].pp += 1;
                    let name = self.move_name(k, false);
                    let name_en = self.move_name(k, true);
                    self.say(format!("Más PP: +1 de cantidad a {name}"), format!("PP Up: +1 amount to {name_en}"));
                }
            }
            _ => {}
        }
        g
    }
    pub fn vit_text(&self, i: usize, r: u8, en: bool) -> (String, String) {
        let name = if en { VIT_NAME[i].1 } else { VIT_NAME[i].0 };
        let g = (self.vit_gain(i, r) * 100.0).round();
        let d = match (i, en) {
            (6, false) => "+1 proyectil a uno de tus ataques que lanzan varios, al azar".to_string(),
            (6, true) => "+1 projectile to one of your multi-shot moves, at random".to_string(),
            _ if g <= 0.0 => (if en { "Already maxed" } else { "Ya la tienes al tope" }).to_string(),
            (0, false) => format!("+{g} % de vida máxima"),
            (0, true) => format!("+{g}% max HP"),
            (1, false) => format!("+{g} % de daño de tus ataques físicos"),
            (1, true) => format!("+{g}% physical move damage"),
            (2, false) => format!("+{g} % de daño de tus ataques especiales"),
            (2, true) => format!("+{g}% special move damage"),
            (3, false) => format!("−{g} % de daño de los golpes físicos"),
            (3, true) => format!("−{g}% damage from physical hits"),
            (4, false) => format!("−{g} % de daño de los golpes especiales"),
            (4, true) => format!("−{g}% damage from special hits"),
            (_, false) => format!("+{g} % de velocidad"),
            (_, true) => format!("+{g}% speed"),
        };
        let prog = if i == 6 {
            format!("{} / {}", self.player.vit[6] as u32, VIT_CAP[6] as u32)
        } else {
            format!("{} / {} %", (self.player.vit[i] * 100.0).round(), (VIT_CAP[i] * 100.0).round())
        };
        (format!("{name} ({prog})"), d)
    }

    // ---------------- maldición ----------------
    /// Un nivel más de maldición, con sus premios.
    pub fn curse_up(&mut self) -> bool {
        let s = &mut self.enc;
        if s.curse >= CURSE_MAX {
            return false;
        }
        s.curse += 1;
        let n = s.curse as f32;
        let p = &mut self.player;
        p.xp_k *= (1.0 + CURSE_XP * n) / (1.0 + CURSE_XP * (n - 1.0));
        p.coin_k *= (1.0 + CURSE_COIN * n) / (1.0 + CURSE_COIN * (n - 1.0));
        p.add_fortune(CURSE_LUCK);
        let lv = self.enc.curse;
        self.say(format!("Maldición Nv. {lv}: enemigos más duros · +6 % de suerte"), format!("Curse Lv. {lv}: tougher enemies · +6% luck"));
        true
    }
    /// Maldición × dificultad (como en spawner.js, las dos van aparte del director).
    pub fn curse_hp(&self) -> f32 {
        (1.0 + CURSE_HP * self.enc.curse as f32) * self.diff.hp
    }
    pub fn curse_dmg(&self) -> f32 {
        (1.0 + CURSE_DMG * self.enc.curse as f32) * self.diff.dmg
    }
    pub fn curse_rate(&self) -> f32 {
        (1.0 + CURSE_RATE * self.enc.curse as f32) * self.diff.rate
    }

    pub(super) fn say(&mut self, es: String, en: String) {
        self.banner = Some((Banner::Text(es, en), 3.0));
    }

    /// Para probar (`--encuentro templo|reto|maldito|tienda|smeargle|porygon`): te pone al lado del más cercano de ese
    /// tipo, con 3000 monedas para gastar.
    pub fn goto_encounter(&mut self, kind: &str) {
        self.lay_encounters();
        let t = match kind {
            "templo" | "temple" => EncT::Temple,
            "reto" | "challenge" => EncT::Challenge,
            "maldito" | "curse" => EncT::Curse,
            "smeargle" => EncT::Smeargle,
            "porygon" | "machine" => EncT::Machine,
            "chansey" | "huevo" | "egg" => EncT::Egg,
            _ => EncT::Shop,
        };
        let pp = self.player.pos;
        let best = self.enc.list.iter().filter(|e| e.t == t).min_by(|a, b| a.pos.sub(pp).len2().total_cmp(&b.pos.sub(pp).len2()));
        if let Some(e) = best {
            let at = e.pos.add_scaled(V2::new(0.0, 1.0), if e.zone > 0.0 { e.zone + 60.0 } else { 90.0 });
            let at = if self.map.blocked(at.x, at.y, PLAYER_R) { e.pos } else { at };
            self.player.pos = at;
            self.pl_prev = at;
        }
        self.run_coins += 3000;
    }

    fn lay_encounters(&mut self) {
        if self.enc.laid {
            return;
        }
        self.enc.laid = true;
        let seed = self.seed as i32;
        for (t, x, y, k) in layout_of(&self.map, seed) {
            self.enc.list.push(Enc { t, pos: V2::new(x, y), zone: t.zone(), used: false, done: false, charge: 0.0, wt: 0.0, nth: 0, offers: None, egg: None, k });
        }
    }

    // ---------------- cada paso ----------------
    pub(super) fn tick_encounters(&mut self, open_edge: bool) {
        self.lay_encounters();
        if self.in_arena() {
            self.enc.near = None;
            return;
        }
        if self.enc.trap.is_some() {
            self.trap_tick();
        }
        if self.offer.is_none() && self.player.hp > 0.0 {
            if let Some((e, items)) = self.enc.pend.take() {
                self.enc_open(e, EncScr::Reward, items.into_iter().map(|(k, r)| EncCard::Reward(k, r)).collect());
                return;
            }
        }
        let pp = self.player.pos;
        let alive = self.player.hp > 0.0;
        for i in 0..self.enc.list.len() {
            if self.enc.list[i].t == EncT::Temple && self.enc.list[i].live() {
                self.temple_tick(i);
            }
        }
        // El botón: el más cercano a tu alcance (reto y maldito, en toda su zona).
        let mut near: Option<(usize, f32)> = None;
        for (i, e) in self.enc.list.iter().enumerate() {
            if !e.live() || e.t == EncT::Temple || (e.t == EncT::Challenge && self.enc.chal.is_some()) {
                continue;
            }
            let d2 = e.pos.sub(pp).len2();
            let reach = if e.zone > 0.0 { e.zone } else { 70.0 };
            if alive && d2 < reach * reach && near.is_none_or(|n| d2 < n.1) {
                near = Some((i, d2));
            }
        }
        self.enc.near = if self.near_chest.is_none() { near.map(|n| n.0) } else { None };
        if open_edge && self.offer.is_none() {
            if let Some(i) = self.enc.near {
                self.enc_press(i);
            }
        }
        if self.enc.chal.is_some() {
            self.chal_tick();
        }
    }

    fn enc_open(&mut self, e: usize, scr: EncScr, mut cards: Vec<EncCard>) {
        cards.push(EncCard::Leave);
        self.enc.cur = Some((e, scr));
        self.offer = Some(Offer { cards: cards.into_iter().map(Card::Enc).collect(), sel: 0, lvl: false });
    }

    fn enc_press(&mut self, i: usize) {
        let t = self.enc.list[i].t;
        match t {
            EncT::Shop => {
                if self.enc.list[i].offers.is_none() {
                    let o = self.shop_offers();
                    self.enc.list[i].offers = Some(o);
                }
                self.enc.gifts.clear();
                self.enc.bond = false;
                let c = self.shop_cards(i);
                self.enc_open(i, EncScr::Shop, c);
            }
            EncT::Smeargle => {
                let c = if self.player.moves.len() >= 2 { (0..self.player.moves.len()).map(EncCard::Forget).collect() } else { vec![] };
                self.enc_open(i, EncScr::Forget, c);
            }
            EncT::Machine => {
                let c = self.machine_cards();
                self.enc_open(i, EncScr::Machine, c);
            }
            EncT::Curse => {
                if self.enc.curse >= CURSE_MAX {
                    self.enc_open(i, EncScr::Trap, vec![EncCard::Trap]);
                } else {
                    self.enc_open(i, EncScr::Curse, vec![EncCard::Curse]);
                }
            }
            EncT::Challenge => self.chal_start(i),
            EncT::Egg => {
                let egg = match self.enc.list[i].egg {
                    Some(e) => e,
                    None => {
                        let e = self.roll_egg();
                        self.enc.list[i].egg = Some(e);
                        e
                    }
                };
                self.enc_open(i, EncScr::Egg, vec![EncCard::Egg(egg.0, egg.1)]);
            }
            _ => {}
        }
    }

    /// Te vas (o ya has elegido): el encuentro queda usado y te da lo comprado.
    fn enc_close(&mut self) {
        let Some((e, scr)) = self.enc.cur.take() else { return };
        self.offer = None;
        if scr != EncScr::Reward {
            let en = &mut self.enc.list[e];
            if en.t != EncT::Temple {
                en.used = true;
            }
            if matches!(en.t, EncT::Shop | EncT::Smeargle | EncT::Machine | EncT::Egg) {
                en.done = true;
            }
        }
        for (k, r) in std::mem::take(&mut self.enc.gifts) {
            self.later_items.push((k, r));
        }
        if std::mem::take(&mut self.enc.bond) {
            self.offer_bond();
        }
    }

    /// Lo que se ha elegido en la pantalla de un encuentro.
    pub(super) fn enc_choose(&mut self, c: EncCard) {
        let Some((e, scr)) = self.enc.cur else { return };
        match c {
            EncCard::Leave => {}
            EncCard::Vit(i, r) => {
                self.vit_apply(i, r);
            }
            EncCard::Buy(j) => {
                self.shop_buy(e, j);
                // Sigues en la tienda hasta que te vayas.
                let cards = self.shop_cards(e);
                if !cards.is_empty() {
                    self.enc_open(e, scr, cards);
                    return;
                }
            }
            EncCard::Forget(i) => self.forget(i),
            EncCard::Upgrade(i) => self.upgrade_item(i),
            EncCard::Curse => {
                self.curse_up();
            }
            EncCard::Trap => self.trap_start(e),
            EncCard::Reward(k, r) => self.enc.gifts.push((k, r)),
            EncCard::Egg(d, r) => self.give_egg(d, r),
        }
        self.enc_close();
    }

    // ---------------- Kecleon ----------------
    fn shop_offers(&mut self) -> Vec<ShopOff> {
        let mut out: Vec<ShopOff> = vec![];
        let off = |kind, id, r| ShopOff { kind, id, r, sold: false, left: 1 };
        for _ in 0..2 {
            let all: Vec<usize> = (0..ITEMS.len()).filter(|k| !self.player.items.iter().any(|i| i.k == *k) && !out.iter().any(|o| o.kind == ShopK::Item && o.id == *k)).collect();
            let k = if all.is_empty() { self.rng.below(ITEMS.len()) } else { all[self.rng.below(all.len())] };
            let r = self.roll_rar();
            out.push(off(ShopK::Item, k, r));
        }
        if self.player.hp < self.player.hp_max * 0.5 {
            out.push(off(ShopK::Heal, 0, 0));
        }
        for (i, r) in self.vit_offer(2) {
            out.push(off(ShopK::Vit, i, r));
        }
        out.push(ShopOff { kind: ShopK::Luck, id: 0, r: 0, sold: false, left: 2 });
        out.push(off(ShopK::Curse, 0, 0));
        let p = 0.04 + 0.26 * self.player.fortune;
        if self.rng.next_f32() < p {
            out.push(off(ShopK::Bond, 0, 0));
        }
        out
    }
    pub fn can_buy(&self, o: &ShopOff) -> bool {
        if o.sold || self.purse() < self.shop_price(o.kind, o.r) {
            return false;
        }
        let p = &self.player;
        match o.kind {
            ShopK::Heal => p.hp < p.hp_max,
            ShopK::Luck => p.fortune < 1.0,
            ShopK::Vit => self.vit_gain(o.id, o.r) > 0.0,
            ShopK::Curse => self.enc.curse < CURSE_MAX,
            ShopK::Bond => p.over + p.bonds < OVER_MAX,
            ShopK::Item => true,
        }
    }
    fn shop_cards(&self, e: usize) -> Vec<EncCard> {
        let Some(offs) = &self.enc.list[e].offers else { return vec![] };
        (0..offs.len()).filter(|&j| self.can_buy(&offs[j])).map(EncCard::Buy).collect()
    }
    fn shop_buy(&mut self, e: usize, j: usize) {
        let Some(o) = self.enc.list[e].offers.as_ref().and_then(|v| v.get(j)).cloned() else { return };
        if !self.can_buy(&o) {
            return;
        }
        let price = self.shop_price(o.kind, o.r);
        self.player.spent += price;
        self.player.enc_buy[o.kind as usize] += 1;
        let mut sold = true;
        match o.kind {
            ShopK::Item => self.enc.gifts.push((o.id, o.r)),
            ShopK::Heal => self.heal_player(self.player.hp_max * 0.5),
            ShopK::Vit => {
                self.vit_apply(o.id, o.r);
            }
            ShopK::Luck => {
                self.player.add_fortune(LUCK_SHOP);
                sold = o.left <= 1;
            }
            ShopK::Curse => {
                self.curse_up();
            }
            ShopK::Bond => {
                self.player.bonds += 1;
                self.enc.bond = true;
            }
        }
        if let Some(x) = self.enc.list[e].offers.as_mut().and_then(|v| v.get_mut(j)) {
            x.left = x.left.saturating_sub(1);
            x.sold = sold;
        }
    }

    // ---------------- Smeargle ----------------
    /// Olvidas el ataque i (sale de su grupo; si rompe el de 4, el 2.º hueco de objeto se queda).
    fn forget(&mut self, i: usize) {
        if self.player.moves.len() < 2 || i >= self.player.moves.len() {
            return;
        }
        self.sync_slots();
        let (en_name, es_name) = (self.move_name(i, true), self.move_name(i, false));
        let p = &mut self.player;
        let Some(s) = p.slots.iter().position(|g| g.contains(&i)) else { return };
        if p.slots[s].len() >= BOND_MAX {
            p.slot2 = true;
        }
        let mut active = p.active;
        p.slots[s].retain(|&k| k != i);
        if p.slots[s].is_empty() {
            p.slots.remove(s);
            if active == s {
                active = 0;
            } else if active > s {
                active -= 1;
            }
        }
        for g in &mut p.slots {
            for k in g.iter_mut() {
                if *k > i {
                    *k -= 1;
                }
            }
        }
        p.moves.remove(i);
        p.active = active.min(p.slots.len().saturating_sub(1));
        self.shots.retain(|s| s.orb.is_none());
        self.say(format!("Has olvidado {es_name}"), format!("You forgot {en_name}"));
    }

    // ---------------- Porygon ----------------
    fn machine_cards(&self) -> Vec<EncCard> {
        let purse = self.purse();
        (0..self.player.items.len()).filter(|&i| self.player.items[i].r < 3 && purse >= self.machine_price(self.player.items[i].r)).map(EncCard::Upgrade).collect()
    }
    fn upgrade_item(&mut self, i: usize) {
        let Some(it) = self.player.items.get(i) else { return };
        if it.r >= 3 {
            return;
        }
        let p = self.machine_price(it.r);
        if self.purse() < p {
            return;
        }
        self.player.spent += p;
        self.player.items[i].r += 1;
        self.items_refresh();
    }

    // ---------------- templo ----------------
    fn temple_tick(&mut self, i: usize) {
        let p = &self.player;
        let e = &self.enc.list[i];
        let inside = p.hp > 0.0 && self.ps.stun <= 0.0 && e.pos.sub(p.pos).len2() < ZONE_R * ZONE_R;
        if !inside {
            if e.charge > 0.12 {
                self.say("Has salido del templo: vuelve a empezar".into(), "You left the temple: start over".into());
            }
            let e = &mut self.enc.list[i];
            e.charge = 0.0;
            e.wt = 0.0;
            return;
        }
        let e = &mut self.enc.list[i];
        e.charge = (e.charge + DT / TEMPLE_T).min(1.0);
        e.wt -= DT;
        let (pos, charge) = (e.pos, e.charge);
        if e.wt <= 0.0 && charge < 1.0 {
            e.wt = TEMPLE_WAVE;
            let n = 3 + (self.minute() / 5.0).floor() as u32;
            self.zone_spawn(pos, n, (ZONE_R + 30.0, ZONE_R + 110.0), true, 1.6, false, false);
        }
        if charge < 1.0 {
            return;
        }
        self.enc.list[i].used = true;
        self.fx(FxKind::Ring { r0: 10.0, r: ZONE_R }, V2::new(pos.x, pos.y - 20.0), 0.6, "electric");
        self.player.add_fortune(LUCK_TEMPLE);
        let opts = self.vit_offer(3);
        if opts.is_empty() {
            self.say("Ya tienes todas las vitaminas al tope · +5 % de suerte".into(), "All vitamins maxed · +5% luck".into());
            return;
        }
        if self.offer.is_none() {
            self.enc_open(i, EncScr::Temple, opts.into_iter().map(|(v, r)| EncCard::Vit(v, r)).collect());
        }
    }

    /// Una oleada alrededor de c (Spawner.challenge): plain = normales (templo); si no, de élite con vida ×hp_k.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn zone_spawn(&mut self, c: V2, n: u32, d: (f32, f32), plain: bool, hp_k: f32, reserve: bool, champ: bool) {
        let cv = self.datos.curve_at(self.time);
        let cap = cv.cap + 20.0 + if reserve { n as f32 } else { 0.0 };
        for i in 0..n {
            if self.enemies.len() as f32 >= cap {
                break;
            }
            let bag = self.datos.bag_at(cv.eff);
            let total: u32 = bag.iter().map(|(_, w)| w).sum();
            if total == 0 {
                return;
            }
            let mut pick = (self.rng.next_f32() * total as f32) as u32;
            let mut f = bag[0].0.clone();
            for (foe, w) in &bag {
                if pick < *w {
                    f = (*foe).clone();
                    break;
                }
                pick -= w;
            }
            let a = i as f32 / n as f32 * TAU + (self.rng.next_f32() - 0.5) * 0.6;
            let dist = d.0 + self.rng.next_f32() * (d.1 - d.0);
            let pos = V2::new(c.x + a.cos() * dist, c.y + a.sin() * dist * 0.8);
            if self.map.blocked(pos.x, pos.y, 14.0) {
                continue;
            }
            let xp = cv.xp.round().max(1.0);
            let mut e = self.make_enemy(&f, pos, cv.hp, cv.dmg, cv.spd, xp);
            if !plain {
                e.elite = true;
                e.hp_max = (e.hp_max * hp_k).round();
                e.dmg *= 1.25;
                e.xp = (e.xp * 1.6).round();
                e.hp = e.hp_max;
                if champ && i == n - 1 {
                    make_champ(&mut e);
                }
            }
            self.fx(FxKind::Ring { r0: 4.0, r: 36.0 }, pos, 0.4, if plain { "electric" } else { "fire" });
            self.enemies.push(e);
        }
    }

    // ---------------- reto ----------------
    fn chal_start(&mut self, i: usize) {
        if self.enc.chal.is_some() || self.enc.list[i].used {
            return;
        }
        self.enc.list[i].used = true;
        self.enc.chal_n += 1;
        if self.enc.list[i].nth == 0 {
            self.enc.list[i].nth = self.enc.chal_n;
        }
        self.enc.chal = Some(Chal { e: i, t: 0.0, away: 0.0, wave: 0, in_t: 0.0 });
        self.say("¡Reto! Aguanta 30 s en el círculo".into(), "Challenge! Hold the circle for 30 s".into());
    }
    fn chal_tick(&mut self) {
        let pp = self.player.pos;
        let alive = self.player.hp > 0.0;
        let Some(ch) = self.enc.chal.as_mut() else { return };
        ch.t += DT;
        let pos = self.enc.list[ch.e].pos;
        let d2 = pos.sub(pp).len2();
        if alive && d2 < (ZONE_R + 40.0).powi(2) {
            ch.in_t += DT;
        }
        ch.away = if alive && d2 < ZONE_R * ZONE_R { 0.0 } else { ch.away + DT };
        let mut wave = None;
        if (ch.wave as f32) * 6.0 <= ch.t && (ch.wave as f32) < CHALLENGE_T / 6.0 {
            ch.wave += 1;
            wave = Some(ch.wave);
        }
        let (away, t) = (ch.away, ch.t);
        if let Some(w) = wave {
            let m = self.minute();
            self.zone_spawn(pos, 5 + (m / 3.0).floor() as u32, (220.0, 320.0), false, 1.6 + 0.05 * m, true, m >= 15.0 && w as f32 >= CHALLENGE_T / 6.0);
        }
        if away > AWAY_T || !alive {
            self.chal_end(false);
        } else if t >= CHALLENGE_T {
            self.chal_end(true);
        }
    }
    fn chal_end(&mut self, ok: bool) {
        let Some(ch) = self.enc.chal.take() else { return };
        let e = ch.e;
        self.enc.list[e].done = true;
        let share = if ch.t > 0.0 { ch.in_t / ch.t } else { 0.0 };
        let inside = self.player.hp > 0.0 && share >= 0.5;
        if !ok || !inside {
            if ok {
                self.say("Reto superado, pero estabas fuera del círculo".into(), "Challenge cleared, but you were outside the circle".into());
            } else {
                self.say("Reto fallido".into(), "Challenge failed".into());
            }
            return;
        }
        let pos = self.enc.list[e].pos;
        self.fx(FxKind::Ring { r0: 10.0, r: ZONE_R }, V2::new(pos.x, pos.y - 20.0), 0.6, "electric");
        self.player.add_fortune(LUCK_CHALLENGE);
        self.say("¡Reto superado! +15 % de suerte".into(), "Challenge cleared! +15% luck".into());
        let n = self.enc.list[e].nth.clamp(1, 3) as usize;
        let items = self.reward_items(n);
        self.enc.pend = Some((e, items));
    }
    /// n objetos distintos, épicos (75 %) o legendarios, que no lleves (rewardItems).
    fn reward_items(&mut self, n: usize) -> Vec<(usize, u8)> {
        let mut out: Vec<(usize, u8)> = vec![];
        for _ in 0..n {
            let r = if self.rng.next_f32() < 0.75 { 2 } else { 3 };
            let ok = |k: usize, out: &Vec<(usize, u8)>| !out.iter().any(|o| o.0 == k);
            let free: Vec<usize> = (0..ITEMS.len()).filter(|&k| ok(k, &out) && !self.player.items.iter().any(|i| i.k == k)).collect();
            let up: Vec<usize> = (0..ITEMS.len()).filter(|&k| ok(k, &out) && self.player.items.iter().any(|i| i.k == k && i.r < r)).collect();
            let pool = if !free.is_empty() { free } else if !up.is_empty() { up } else { (0..ITEMS.len()).filter(|&k| ok(k, &out)).collect() };
            if pool.is_empty() {
                break;
            }
            out.push((pool[self.rng.below(pool.len())], r));
        }
        out
    }

    // ---------------- Ofrenda ----------------
    fn trap_coins(&self) -> u32 {
        (100.0 + 10.0 * self.minute()).round() as u32
    }
    fn trap_start(&mut self, e: usize) {
        if self.enc.trap.is_some() {
            return;
        }
        self.enc.list[e].used = true;
        let coins = self.trap_coins();
        self.enc.trap = Some(Trap { e, t: 0.0, wt: 0.0, coins });
        self.say("¡Ofrenda! Aguanta 10 s encerrado".into(), "Offering! Survive 10 s locked in".into());
    }
    fn trap_tick(&mut self) {
        if self.player.hp <= 0.0 {
            self.enc.trap = None;
            self.say("Ofrenda fallida".into(), "Offering failed".into());
            return;
        }
        let Some(tr) = self.enc.trap.as_mut() else { return };
        tr.t += DT;
        let (e, t) = (tr.e, tr.t);
        let c = self.enc.list[e].pos;
        let r = ZONE_R - 18.0;
        let d = self.player.pos.sub(c);
        if d.len() > r {
            self.player.pos = c.add_scaled(d.norm(), r);
        }
        let tr = self.enc.trap.as_mut().unwrap();
        tr.wt -= DT;
        if tr.wt <= 0.0 && t < TRAP_T {
            tr.wt = TRAP_WAVE;
            let n = 4 + (self.minute() / 4.0).floor() as u32;
            self.zone_spawn(c, n, (ZONE_R * 0.55, ZONE_R - 30.0), false, 1.6, true, false);
        }
        if t < TRAP_T {
            return;
        }
        let coins = self.enc.trap.take().unwrap().coins;
        self.player.bonus_coins += coins;
        let shown = (coins as f32 * self.player.coin_k).round();
        self.say(format!("¡Ofrenda superada! +{shown} monedas"), format!("Offering cleared! +{shown} coins"));
    }

    // ---------------- textos ----------------
    /// Título de la pantalla de encuentro abierta.
    pub fn enc_head(&self, en: bool) -> Option<String> {
        let (e, scr) = self.enc.cur?;
        let purse = self.purse();
        let t = self.enc.list[e].t.name(en);
        Some(match (scr, en) {
            (EncScr::Shop, false) | (EncScr::Machine, false) => format!("{t} · {purse} monedas"),
            (EncScr::Shop, true) | (EncScr::Machine, true) => format!("{t} · {purse} coins"),
            (EncScr::Temple, false) => "¡Templo cargado! Elige una vitamina".into(),
            (EncScr::Temple, true) => "Temple charged! Choose a vitamin".into(),
            (EncScr::Forget, false) => "Smeargle: ¿qué ataque olvidas?".into(),
            (EncScr::Forget, true) => "Smeargle: which move do you forget?".into(),
            (EncScr::Reward, false) => "¡Reto superado! Elige tu premio".into(),
            (EncScr::Reward, true) => "Challenge cleared! Pick your reward".into(),
            (EncScr::Egg, false) => "Chansey te ofrece un huevo".into(),
            (EncScr::Egg, true) => "Chansey offers you an egg".into(),
            (_, _) => t.to_string(),
        })
    }

    pub fn enc_card_text(&self, c: &EncCard, en: bool) -> (String, String) {
        let leave = |es: &str, e: &str| (if en { e } else { es }).to_string();
        match c {
            EncCard::Vit(i, r) => self.vit_text(*i, *r, en),
            EncCard::Buy(j) => {
                let Some((e, _)) = self.enc.cur else { return Default::default() };
                let Some(o) = self.enc.list[e].offers.as_ref().and_then(|v| v.get(*j)) else { return Default::default() };
                let price = self.shop_price(o.kind, o.r);
                let (t, d) = match o.kind {
                    ShopK::Item => self.item_text(o.id, o.r, en),
                    ShopK::Vit => self.vit_text(o.id, o.r, en),
                    ShopK::Heal => (leave("Curarte", "Heal"), leave("Recupera la mitad de tu vida", "Restore half your HP")),
                    ShopK::Luck => (leave("Suerte", "Luck"), if en { format!("+10% luck (now {}%)", (self.player.fortune * 100.0).round()) } else { format!("+10 % de suerte (ahora {} %)", (self.player.fortune * 100.0).round()) }),
                    ShopK::Curse => self.curse_text(en),
                    ShopK::Bond => (leave("Vínculo de fusión", "Fusion bond"), leave("Une dos ataques o añade uno a un grupo", "Fuse two moves or add one to a group")),
                };
                (format!("{t} · {price}"), d)
            }
            EncCard::Forget(i) => {
                let n = self.move_name(*i, en);
                (if en { format!("Forget {n}") } else { format!("Olvidar {n}") }, leave("Puede volver a salir en las cartas", "It can show up again in the cards"))
            }
            EncCard::Upgrade(i) => {
                let it = &self.player.items[*i];
                let p = self.machine_price(it.r);
                let rn = [("Raro", "Rare"), ("Épico", "Epic"), ("Legendario", "Legendary")][(it.r as usize).min(2)];
                (format!("{} → {} · {p}", it.name(), if en { rn.1 } else { rn.0 }), self.item_text(it.k, it.r + 1, en).1)
            }
            EncCard::Curse => self.curse_text(en),
            EncCard::Trap => {
                let c = self.trap_coins();
                (leave("Ofrenda", "Offering"), if en { format!("10 s locked in its circle with waves: +{c} coins") } else { format!("10 s encerrado en su círculo con oleadas: +{c} monedas") })
            }
            EncCard::Reward(k, r) => self.item_text(*k, *r, en),
            EncCard::Egg(d, _) => {
                let n = self.datos.poke(*d).map(|m| self.datos.tr(&m.name, en).to_string()).unwrap_or_default();
                let mv = self.comp_move(*d);
                let mn = self.datos.mv(&mv).map(|m| self.datos.tr(&m.name, en).to_string()).unwrap_or(mv);
                if en {
                    (format!("Egg: {n}"), format!("Hatches by walking (about 3 min) and fights with {mn} all run"))
                } else {
                    (format!("Huevo: {n}"), format!("Eclosiona andando (unos 3 min) y te acompaña toda la partida con {mn}"))
                }
            }
            EncCard::Leave => {
                let scr = self.enc.cur.map(|c| c.1);
                match scr {
                    Some(EncScr::Forget) => (leave("No olvidar nada", "Forget nothing"), String::new()),
                    Some(EncScr::Curse) | Some(EncScr::Trap) => (leave("No, gracias", "No, thanks"), leave("El santuario se apaga", "The shrine goes dark")),
                    Some(EncScr::Reward) => (leave("Nada", "Nothing"), String::new()),
                    Some(EncScr::Egg) if self.comp.is_some() => (leave("Quedarme con el mío", "Keep mine"), String::new()),
                    _ => (leave("Irse", "Leave"), String::new()),
                }
            }
        }
    }

    fn curse_text(&self, en: bool) -> (String, String) {
        let n = (self.enc.curse + 1).min(CURSE_MAX) as f32;
        let pc = |v: f32| (v * 100.0).round();
        let t = if en { format!("Curse Lv. {n}") } else { format!("Maldición Nv. {n}") };
        let d = if en {
            format!("Enemies +{}% HP, +{}% damage, +{}% more · +6% luck, +{}% XP, +{}% coins", pc(CURSE_HP * n), pc(CURSE_DMG * n), pc(CURSE_RATE * n), pc(CURSE_XP * n), pc(CURSE_COIN * n))
        } else {
            format!("Enemigos +{} % vida, +{} % daño, +{} % más · +6 % suerte, +{} % exp., +{} % monedas", pc(CURSE_HP * n), pc(CURSE_DMG * n), pc(CURSE_RATE * n), pc(CURSE_XP * n), pc(CURSE_COIN * n))
        };
        (t, d)
    }

    /// Rareza para la franja de una carta de encuentro.
    pub fn enc_card_rar(&self, c: &EncCard) -> u8 {
        match c {
            EncCard::Vit(_, r) | EncCard::Reward(_, r) | EncCard::Egg(_, r) => *r,
            EncCard::Buy(j) => self.enc.cur.and_then(|(e, _)| self.enc.list[e].offers.as_ref()?.get(*j).map(|o| o.r)).unwrap_or(0),
            _ => 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mundo() -> World {
        World::new(7, Rc::new(crate::datos::real()), 25)
    }

    #[test]
    fn mulberry_igual_que_la_web() {
        // seeded(1) de la web: 0.6270739405881613, 0.002735721180215478
        let mut r = Mulberry(1);
        assert!((r.next() - 0.6270739405881613).abs() < 1e-12);
        assert!((r.next() - 0.002735721180215478).abs() < 1e-12);
        assert_eq!(to_i32(7.0 * 2654435761.0 + 24301.0), ((7i64 * 2654435761 + 24301) as u64 as u32) as i32);
    }

    #[test]
    fn salen_repartidos_y_lejos_del_inicio() {
        let mut w = mundo();
        w.spawn_off = true;
        w.step(Input::default());
        let l = &w.enc.list;
        assert!(l.len() >= 25, "{} encuentros", l.len());
        for e in l {
            assert!(e.pos.len() >= 1400.0);
            assert!(!w.map.blocked(e.pos.x, e.pos.y, 20.0));
        }
        for a in 0..l.len() {
            for b in a + 1..l.len() {
                assert!(l[a].pos.sub(l[b].pos).len() >= 899.0);
            }
        }
        let n = |t| l.iter().filter(|e| e.t == t).count();
        assert_eq!(n(EncT::Temple), 5);
        assert_eq!(n(EncT::Shop), 5);
    }

    #[test]
    fn templo_carga_y_da_vitamina() {
        let mut w = mundo();
        w.spawn_off = true;
        w.god = true;
        w.step(Input::default());
        let i = w.enc.list.iter().position(|e| e.t == EncT::Temple).unwrap();
        w.player.pos = w.enc.list[i].pos;
        for _ in 0..(13.0 / DT) as usize {
            w.player.pos = w.enc.list[i].pos;
            // (Las cartas de nivel de lo que derrotas mientras cargas: la primera.)
            let lvl = w.offer.is_some() && w.enc.cur.is_none();
            w.step(Input { confirm: lvl, ..Default::default() });
            if w.enc.cur.is_some() {
                break;
            }
        }
        assert!(w.enc.list[i].used);
        assert!(w.player.fortune > 0.04);
        assert!(w.offer.is_some());
        let before = w.player.vit;
        w.step(Input { confirm: true, ..Default::default() });
        assert!(w.player.vit.iter().sum::<f32>() > before.iter().sum::<f32>());
    }

    #[test]
    fn maldicion_y_kecleon() {
        let mut w = mundo();
        w.spawn_off = true;
        w.step(Input::default());
        let i = w.enc.list.iter().position(|e| e.t == EncT::Curse).unwrap();
        w.player.pos = w.enc.list[i].pos;
        w.step(Input { open: true, ..Default::default() });
        assert!(w.offer.is_some());
        w.step(Input { confirm: true, ..Default::default() });
        assert_eq!(w.enc.curse, 1);
        assert!(w.enc.list[i].used);
        assert!(w.player.xp_k > 1.0);
        // Kecleon con monedas: compras lo primero y te vas.
        w.run_coins = 5000;
        let k = w.enc.list.iter().position(|e| e.t == EncT::Shop).unwrap();
        w.player.pos = w.enc.list[k].pos;
        w.step(Input::default());
        w.step(Input { open: true, ..Default::default() });
        assert!(w.offer.is_some());
        let p0 = w.purse();
        w.step(Input { confirm: true, ..Default::default() });
        assert!(w.purse() < p0);
        while w.offer.is_some() && w.enc.cur.is_some() {
            let n = w.offer.as_ref().unwrap().cards.len();
            w.offer.as_mut().unwrap().sel = n - 1;
            w.step(Input { confirm: true, ..Default::default() });
        }
        assert!(w.enc.list[k].done);
    }

    #[test]
    fn smeargle_olvida_y_huecos_cuadran() {
        let mut w = mundo();
        w.spawn_off = true;
        w.set_moves(vec!["thunderbolt".into(), "spikes".into(), "tackle".into()]);
        w.step(Input::default());
        w.player.slots = vec![vec![0, 2], vec![1]];
        w.player.active = 1;
        w.forget(0);
        assert_eq!(w.player.moves.len(), 2);
        assert_eq!(w.player.slots, vec![vec![1], vec![0]]);
        assert_eq!(w.player.active, 1);
    }

    #[test]
    fn suerte_mueve_la_rareza() {
        let a = rar_table(0.0);
        let b = rar_table(1.0);
        assert_eq!(a, RAR_W);
        assert_eq!(b, RAR_W_LUCK);
        assert_eq!(rar_pick(&a, 0.56), 1);
        assert_eq!(rar_pick(&b, 0.56), 1);
        assert_eq!(rar_pick(&b, 0.71), 2);
    }
}
