//! Simulación de la partida nativa: no sabe nada de Windows ni de cómo se dibuja.
//! Paso fijo de 1/60 s, como la web. Se prueba en Linux con `cargo test`.
//!
//! Fase 2a (ruta A): el combate usa los datos de la web (`datos.rs`):
//! - Ataques de verdad con sus números por nivel (`G.Moves.instance`) y la tabla de tipos.
//!   Cada familia (`kind`) se agrupa en tres formas: disparos, golpe en arco y golpe en círculo
//!   (los efectos propios de cada ataque, como quemar o empujar, llegan en la fase 2b).
//! - Experiencia con la curva de la web (`Player.xpFor`) y cartas de nivel: ataque nuevo
//!   (hasta 4) o subir uno que ya tienes, con el texto de su mejora.
//! - Horda de la web por tiempo; los enemigos «ranged» se quedan a distancia y disparan.
//!
//! Fase 2b: la horda sale con la curva de la web (`CURVE`: ritmo, tope de vivos, vida, daño,
//! velocidad y experiencia por reloj; bolsa por tramos con el tiempo efectivo), élites cuando hay
//! muchos y jefes a su hora (`G.Enemies.BOSSES`), uno a la vez, con la horda al 25 % mientras.
//!
//! Fase 2c: el director de la web (`director.rs`: vida, «defensa» y daño según lo rápido que
//! matas, cómo vas de vida y tu nivel) y los estados de los ataques (quemar, veneno, ralentizar,
//! aturdir) con los números de `enemy.js`.
//!
//! Fase 2d: las pasivas de las cartas de nivel (`levelup.js` STATS y PASSIVES, sin rareza):
//! hasta 4 distintas, cada una con su tope; críticos, imán de experiencia y defensa del enemigo.
//!
//! Fase 2e: cada familia de ataques con su forma propia (`ataques.rs`: las 35 de combat.js) y los
//! pasivos de área, duración, cantidad y velocidad (`PASSIVE_RULES`); potenciadores y escudos.
//! El bioma empieza en el Bosque Umbrío y cambia cada 240 s, como la web.

mod ataques;
mod evo;
mod firmas;
mod firmas_leg;
mod horda;
mod estados;
mod jefes;
mod mech;
mod mech_psiquico;
mod mech_veneno;
mod mech_tierra;
mod mech_volador;
mod mech_bicho;
mod mech_lucha;
mod mech_roca;
mod mech_fantasma;
mod mech_dragon;
mod mech_hada;
mod mech_acero;
mod mech_siniestro;
mod mech_normal;
mod mech_zona;
mod mech_fuego;
mod mech_agua;
mod mech_planta;
mod mech_electrico;
mod mech_hielo;
mod objetos;
mod liquidos;
mod clima;
mod equipo;
mod huecos;
pub(crate) use huecos::non_attacking;
mod grieta;
pub(crate) mod encuentros;
mod companero;
mod eventos;
mod oleadas;
mod sentencia;
pub(crate) mod habilidad;
pub(crate) mod mega;
pub(crate) mod zmov;
mod hab_fx;
mod hab_fx2;
mod hab_fx3;
mod hab_fx4;
mod hab_fx5;
pub use sentencia::{JPhase, ARCEUS, T_END, T_FLASH, T_LAND, T_PORT, T_TITLE};
/// Cuándo aterriza Arceus en la animación (para la música).
pub fn sentencia_t_land() -> f32 {
    sentencia::T_LAND
}
pub use grieta::{Arena, Rift};
pub use encuentros::{EncT, CURSE_MAX};
pub use eventos::type_label;
/// Lo que hay que andar para que eclosione el huevo.
pub fn companero_hatch() -> f32 {
    companero::HATCH_D
}
pub use equipo::{Item, ITEMS};
/// Segundos llevando un objeto hasta que evoluciona.
pub fn equipo_evo_t() -> f32 {
    equipo::EVO_T
}
pub use clima::Weather;
pub use objetos::Pick;
pub use ataques::{Buff, Field, Fx, Look, Shot};
pub use firmas::{sig_name_en, PStatus, SField, SKind};
pub use estados::Sts;
pub use horda::FoeAi;
pub use jefes::{BossAi, Hazard};

use crate::datos::{self, Datos, MoveStats};
use crate::director::Director;
use crate::map::Map;
use std::f32::consts::{PI, TAU};
use std::rc::Rc;

pub const DT: f32 = 1.0 / 60.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V2 {
    pub x: f32,
    pub y: f32,
}

impl V2 {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
    pub fn len2(self) -> f32 {
        self.x * self.x + self.y * self.y
    }
    pub fn len(self) -> f32 {
        (self.x * self.x + self.y * self.y).sqrt()
    }
    pub fn norm(self) -> Self {
        let l = self.len();
        if l > 1e-6 { Self::new(self.x / l, self.y / l) } else { Self::default() }
    }
    pub fn sub(self, o: Self) -> Self {
        Self::new(self.x - o.x, self.y - o.y)
    }
    pub fn add_scaled(self, o: Self, k: f32) -> Self {
        Self::new(self.x + o.x * k, self.y + o.y * k)
    }
    pub fn scale(self, k: f32) -> Self {
        Self::new(self.x * k, self.y * k)
    }
    pub fn angle(self) -> f32 {
        self.y.atan2(self.x)
    }
    pub fn from_angle(a: f32) -> Self {
        Self::new(a.cos(), a.sin())
    }
}

/// Lo que llega del teclado o del mando, ya mezclado. Los botones son «recién pulsados».
#[derive(Clone, Copy, Debug, Default)]
pub struct Input {
    /// Dirección de movimiento, de -1 a 1 en cada eje.
    pub mv: V2,
    pub up: bool,
    pub down: bool,
    pub confirm: bool,
    /// Botón «abrir» MANTENIDO (cofres).
    pub open: bool,
    /// Hueco de ataque pulsado (1-4; 0 ninguno) y anterior / siguiente (-1 / +1).
    pub slot: u8,
    pub cycle: i8,
    /// Para los menús: izquierda / derecha, atrás (Esc, B) y pausa (P, Start).
    pub left: bool,
    pub right: bool,
    pub back: bool,
    pub pause: bool,
    /// Cartas de nivel: cambiarlas (R, Y) y descartar una (X).
    pub reroll: bool,
    pub discard: bool,
    /// Megaevolucionar (Z, X del mando).
    pub mega: bool,
    /// Elegir: normal o shiny (C).
    pub shiny: bool,
}

/// Generador xorshift32: partidas reproducibles con la misma semilla.
#[derive(Clone, Debug)]
pub struct Rng(u32);
impl Rng {
    pub fn new(seed: u32) -> Self {
        Self(seed.max(1))
    }
    pub fn next_f32(&mut self) -> f32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        (x >> 8) as f32 / (1u32 << 24) as f32
    }
    pub fn below(&mut self, n: usize) -> usize {
        ((self.next_f32() * n as f32) as usize).min(n.saturating_sub(1))
    }
}

#[derive(Clone, Debug)]
pub struct OwnedMove {
    pub id: String,
    pub lvl: u32,
    pub cd: f32,
    /// Escudos guardados (familia ward).
    pub charges: u32,
    /// Evolucionado (carta de evolución: al máximo y con su pasiva a la mitad de su tope).
    pub evolved: bool,
    /// Rareza de la carta de cada nivel (`rr[i]`: la que lo subió del nivel i+1 al i+2; 0 común … 3 legendaria).
    pub rr: Vec<u8>,
    /// Más PP (vitamina): +1 de cantidad por toma, sin el tope de Réplica.
    pub pp: u32,
}

#[derive(Clone, Debug)]
pub struct Player {
    pub pos: V2,
    pub face: V2,
    pub moving: bool,
    pub hp: f32,
    pub hp_max: f32,
    pub speed: f32,
    pub level: u32,
    pub xp: f32,
    pub xp_next: f32,
    pub hurt: f32,
    /// Invulnerable tras un golpe (s).
    pub iframe: f32,
    pub dex: u32,
    pub types: Vec<String>,
    pub atk: f32,
    pub pa: f32,
    pub sa: f32,
    /// Cuánto le entra de un golpe físico y de uno especial (`G.Stats.taken`).
    pub taken_ph: f32,
    pub taken_sp: f32,
    pub moves: Vec<OwnedMove>,
    /// Cartas de pasiva cogidas (id → cuántas).
    pub pass: Vec<(&'static str, u32)>,
    /// Sin fin: ningún tope de pasivas ni de objetos (G.LevelUp.noCap).
    pub nocap: bool,
    /// Giro del desafío del día: × daño y × velocidad (modes.js TWISTS; la vida, la experiencia y las monedas van a lo suyo).
    pub tw_atk: f32,
    pub tw_spd: f32,
    /// Naturaleza (mons.js formFor): ×1,1 / ×0,9 a pa, sa, df, sd o spd de cada fase.
    pub nat: &'static crate::mons::Nature,
    /// Lo que dan las Mejoras (perks): × recarga, defensa, vida/s, críticos y los pasivos de los ataques de base.
    pub cd_k: f32,
    pub red0: f32,
    pub regen0: f32,
    pub crit0: f32,
    /// Daño de crítico de más (critDmg: Dicha, Afortunado...).
    pub crit_d0: f32,
    pub dur0: f32,
    pub pspd0: f32,
    pub amt0: f32,
    /// Cambios de cartas comprados (Mejoras → Cambio de cartas).
    pub rerolls0: u32,
    /// Valor de cada pasiva con la rareza de sus cartas (`statsVal`); si falta, vale lo que sus cartas.
    pub pval: Vec<(&'static str, f32)>,
    /// Objetos equipados (equipo.rs), lo que suman (con tope, en el orden de equipo::STATS) y la vida que dan.
    pub items: Vec<Item>,
    pub it_s: [f32; 13],
    pub it_hp: f32,
    /// Huecos de ataque (índices en `moves`; un grupo fusionado se lanza a la vez), el activo, la espera que arrastra
    /// el cambio de hueco, vínculos sin gastar y sobrefusiones (huecos.rs).
    pub slots: Vec<Vec<usize>>,
    pub active: usize,
    pub swap_lock: f32,
    pub bonds: u32,
    pub over: u32,
    /// Radio del imán de experiencia (78 en la web).
    pub magnet: f32,
    /// Poder de una torre (Furia, Rayo, Imán, Prisa) y los s que le quedan.
    pub power: (u8, f32),
    /// Hacia dónde apunta (rad): al enemigo más cercano o hacia donde mira.
    pub aim: f32,
    /// Potenciadores activos (Danza Espada, Agilidad...).
    pub buffs: Vec<Buff>,
    /// Cuándo fue la última embestida (para su invulnerabilidad).
    pub dash_at: Option<f32>,
    /// Suerte (0-1: mueve todas las rarezas), vitaminas tomadas (encuentros::VIT_IDS), extra de experiencia y de monedas
    /// de la maldición, monedas gastadas y ganadas en la Ofrenda, compras en Kecleon por tipo y 2.º hueco de objeto
    /// que se queda (Smeargle rompió el grupo de 4).
    pub fortune: f32,
    pub vit: [f32; 7],
    pub xp_k: f32,
    pub coin_k: f32,
    pub spent: u32,
    pub bonus_coins: u32,
    pub enc_buy: [u32; 6],
    pub slot2: bool,
}

pub const MAX_MOVES: usize = 4;
/// Pasivas distintas como mucho (huecos, levelup.js).
pub const MAX_PASSIVES: usize = 4;
/// Daño de un crítico (combat.js CRIT_MUL) sin las cartas de Puntería.
pub(crate) const CRIT_MUL: f32 = 1.5;
/// Lo que agranda cada rareza (G.CardRarity.MULT, NONNUM); la tabla de rareza va con la suerte (encuentros.rs).
pub const CARD_MULT: [f32; 4] = [1.0, 1.2, 1.5, 2.0];
pub const CARD_NONNUM: [f32; 4] = [0.0, 0.03, 0.06, 0.10];
/// Descartes por partida (levelup.js DISCARDS).
pub const DISCARDS: u32 = 2;
/// Tope de valor de una pasiva: VAL_K veces su tope de cartas (levelup.js).
const VAL_K: f32 = 2.0;

/// La mejora `m` agrandada k veces (G.Moves.scaleUp) y si había algo que agrandar.
pub fn scale_up(d: &crate::datos::Datos, m: &[(String, f32)], k: f32) -> (Vec<(String, f32)>, bool) {
    if k <= 1.0 {
        return (m.to_vec(), true);
    }
    let r4 = |v: f32| (v * 10000.0).round() / 10000.0;
    let mut num = false;
    let out = m
        .iter()
        .map(|(key, v)| {
            let key_s = key.as_str();
            if key_s == "spread" || key_s == "arc" {
                return (key.clone(), *v);
            }
            let lower = matches!(key_s, "cd" | "rate" | "charge");
            if d.mv_mult.iter().any(|x| x == key) && (if lower { *v < 1.0 } else { *v > 1.0 }) {
                num = true;
                (key.clone(), r4(1.0 + (v - 1.0) * k))
            } else if d.mv_add.iter().any(|x| x == key) && *v > 0.0 {
                num = true;
                (key.clone(), r4(v * k))
            } else {
                (key.clone(), *v)
            }
        })
        .collect();
    (out, num)
}

/// Lo que sube la carta de la mejora `m` con rareza r (G.Moves.upMods).
pub fn up_mods(d: &crate::datos::Datos, m: &[(String, f32)], r: u8) -> Vec<(String, f32)> {
    if r == 0 {
        return m.to_vec();
    }
    let (sc, num) = scale_up(d, m, CARD_MULT[r as usize]);
    if num {
        return sc;
    }
    let dmg = m.iter().find(|(k, _)| k == "dmg").map(|(_, v)| *v).unwrap_or(1.0);
    let mut out: Vec<_> = m.iter().filter(|(k, _)| k != "dmg").cloned().collect();
    out.push(("dmg".into(), ((dmg * (1.0 + CARD_NONNUM[r as usize])) * 10000.0).round() / 10000.0));
    out
}

/// «Mejora ×1,5» o, sin números, «+6 % de daño».
fn rarity_text(r: u8, num: bool, x: f32, en: bool) -> String {
    if num {
        let v = format!("{}", (x * 100.0).round() / 100.0);
        if en { format!("Upgrade ×{v}") } else { format!("Mejora ×{}", v.replace('.', ",")) }
    } else {
        let p = (CARD_NONNUM[r as usize] * 100.0).round();
        if en { format!("+{p}% damage") } else { format!("+{p} % de daño") }
    }
}
/// Velocidad a la que vuelan las gemas hacia el jugador dentro del imán.
const GEM_FLY: f32 = 420.0;

/// Pasiva de las cartas de nivel: id, título en español, texto y tope de cartas (levelup.js).
pub struct PassiveDef {
    pub id: &'static str,
    pub title: &'static str,
    pub desc: &'static str,
    pub max: u32,
}

/// Las de levelup.js (STATS y PASSIVES), con sus textos tal cual para que salgan traducidos.
/// Fuera de momento: la rareza de las cartas.
pub const PASSIVES: [PassiveDef; 13] = [
    PassiveDef { id: "hp", title: "Vigor", desc: "+20 de vida máxima (y la recupera).", max: 10 },
    PassiveDef { id: "atk", title: "Potencia", desc: "+10% de daño con todos los movimientos.", max: 10 },
    PassiveDef { id: "spd", title: "Carrera", desc: "+7% de velocidad de movimiento.", max: 10 },
    PassiveDef { id: "cd", title: "Reflejos", desc: "-8% de recarga en todos los movimientos.", max: 10 },
    PassiveDef { id: "def", title: "Coraza", desc: "+6% de reducción de daño recibido.", max: 10 },
    PassiveDef { id: "rgn", title: "Síntesis", desc: "+0.9 de vida regenerada por segundo.", max: 10 },
    PassiveDef { id: "mag", title: "Imán", desc: "+30% de radio de recogida de experiencia.", max: 10 },
    PassiveDef { id: "xp", title: "Aprendizaje", desc: "+12% de experiencia ganada.", max: 10 },
    PassiveDef { id: "dur", title: "Persistencia", desc: "+12% de duración: charcos, aliados, aves, rayos que giran, minas, torretas, potenciadores y aturdir.", max: 10 },
    PassiveDef { id: "area", title: "Amplitud", desc: "+10% de área en todos los ataques: radio, grosor y tamaño.", max: 10 },
    PassiveDef { id: "amt", title: "Réplica", desc: "+1 a la cantidad de todos los ataques: proyectiles, orbes, minas, aliados... Hasta +4 por ataque, contando la evolución (+6 en Sin fin).", max: 4 },
    PassiveDef { id: "pspd", title: "Propulsión", desc: "+10% de velocidad de los proyectiles y de todo lo que gira.", max: 10 },
    PassiveDef { id: "luck", title: "Puntería", desc: "+5% de probabilidad de golpe crítico y +10% de daño de los críticos.", max: 10 },
];

fn passive(id: &str) -> Option<&'static PassiveDef> {
    PASSIVES.iter().find(|p| p.id == id)
}

impl Player {
    /// Valor de la pasiva `id` (cartas de valor: la rareza de cada carta la multiplica; sin rareza, las cartas).
    pub fn n(&self, id: &str) -> f32 {
        // (Réplica de Mejoras va con la de las cartas: pl.pass.amt.)
        let base = if id == "amt" { self.amt0 } else { 0.0 };
        base + match self.pval.iter().find(|(k, _)| *k == id) {
            Some((_, v)) => *v,
            None => self.taken(id) as f32,
        }
    }
    /// Cartas cogidas de la pasiva `id` (su nivel y lo que piden las evoluciones).
    pub fn taken(&self, id: &str) -> u32 {
        self.pass.iter().find(|(k, _)| *k == id).map(|(_, n)| *n).unwrap_or(0)
    }
    /// ¿Lleva el poder `k` de una torre? (0 Furia, 1 Rayo, 2 Imán, 3 Prisa)
    pub fn has_power(&self, k: u8) -> bool {
        self.power.1 > 0.0 && self.power.0 == k
    }
    pub fn atk_mul(&self) -> f32 {
        self.tw_atk * (1.0 + 0.10 * self.n("atk")) * (1.0 + self.it("atk")) * (1.0 + self.buff_k("atk")) * if self.has_power(0) { 2.0 } else { 1.0 }
    }
    pub fn spd_mul(&self) -> f32 {
        self.tw_spd * (1.0 + 0.07 * self.n("spd")) * (1.0 + self.it("spd")) * (1.0 + self.vit[5]) * (1.0 + self.buff_k("spd")) * if self.has_power(1) { 1.45 } else { 1.0 }
    }
    pub fn cd_mul(&self) -> f32 {
        self.cd_k * 0.92f32.powf(self.n("cd")) * (1.0 - self.it("cd")) * if self.has_power(3) { 0.6 } else { 1.0 }
    }
    /// Reducción de daño (Coraza; techo 0,75).
    pub fn dmg_reduce(&self) -> f32 {
        if self.nocap {
            return self.red0 + 0.06 * self.n("def") + self.it("red") + self.buff_k("def");
        }
        ((self.red0 + 0.06 * self.n("def")).min(0.75) + self.it("red") + self.buff_k("def")).min(0.85)
    }
    pub fn regen(&self) -> f32 {
        self.regen0 + 0.9 * self.n("rgn") + self.hp_max * self.it("regen") + self.buff_k("regen")
    }
    /// Persistencia y Propulsión (multiplicadores de duración y de velocidad).
    pub fn dur_k(&self) -> f32 {
        1.0 + self.dur0 + 0.12 * self.n("dur")
    }
    pub fn pspd_k(&self) -> f32 {
        1.0 + self.pspd0 + 0.10 * self.n("pspd")
    }
    pub fn xp_mul(&self) -> f32 {
        (1.0 + 0.12 * self.n("xp")) * (1.0 + self.it("xp")) * self.xp_k
    }
    pub fn area(&self) -> f32 {
        1.0 + 0.10 * self.n("area")
    }
    pub fn crit(&self) -> f32 {
        self.crit0 + 0.05 * self.n("luck") + self.it("crit")
    }
    pub fn crit_mul(&self) -> f32 {
        CRIT_MUL + self.crit_d0 + 0.10 * self.n("luck") + self.it("critD")
    }
}

#[derive(Clone, Debug)]
pub struct Enemy {
    pub id: u32,
    pub pos: V2,
    pub face: V2,
    pub hp: f32,
    pub hp_max: f32,
    pub speed: f32,
    pub dex: u32,
    pub dmg: f32,
    pub xp: f32,
    pub flash: f32,
    pub types: Vec<String>,
    pub ranged: bool,
    pub shot_dmg: f32,
    pub shot_cd: f32,
    pub range: f32,
    pub cd: f32,
    /// Su golpe es físico (si no, especial).
    pub physical: bool,
    /// Espera entre toques (en la web, 0,55 s).
    pub touch_cd: f32,
    pub boss: bool,
    /// Legendario de la grieta (grieta.rs): el tipo le cuenta la mitad (legK) y su firma pega ×2,4.
    pub legend: bool,
    /// Legendario de la Sentencia de Arceus.
    pub judge: bool,
    pub elite: bool,
    /// Campeón: más grande, ×3,5 de vida, ×1,35 de daño y ×4 de experiencia (desde el minuto 8).
    pub champ: bool,
    /// Radio del cuerpo.
    pub r: f32,
    /// Lo que le entra de cada golpe (director: la parte de su vida que va como «defensa»).
    pub def_k: f32,
    /// Para el director: cuándo le dieron por primera vez y cuánto daño lleva.
    pub hit_t0: Option<f32>,
    pub dmg_in: f32,
    pub st: Status,
    /// Cuánto le entra de un ataque físico y de uno especial (su defensa, `G.Stats.taken`).
    pub taken_ph: f32,
    pub taken_sp: f32,
    /// Empujón que le queda (se frena ×0,0015 por segundo, como enemy.js).
    pub kv: V2,
    /// Sólo los jefes: fases, tope de daño por segundo y desgaste (enemy.js armBoss).
    pub bs: Option<BossState>,
    /// Sólo los jefes: su cabeza (ataques de cerca y de lejos, salto...).
    pub ai: Option<BossAi>,
    /// Su personalidad (horda.rs): escudo, embestida, mecha, ayudantes...
    pub fa: FoeAi,
    /// Estados de los ataques únicos (estados.rs): congelado, confuso, en el aire...
    pub sts: Option<Box<Sts>>,
}

/// Lo de un jefe (2.0, bloque 3 de la web): fases con un momento intocable entre una y otra (la última, furia),
/// tope blando de daño por segundo (lo que pasa del depósito cuenta ×0,15) y desgaste si la pelea se alarga.
#[derive(Clone, Debug, Default)]
pub struct BossState {
    pub phases: Vec<f32>,
    pub phase_i: usize,
    /// Intocable mientras cambia de fase (2,1 s).
    pub phase_t: f32,
    pub cap_rate: f32,
    pub cap_max: f32,
    pub cap_pool: f32,
    pub ttk: f32,
    pub fight_t: Option<f32>,
    pub wear_k: f32,
    pub wear_acc: f32,
    pub fury: bool,
    /// Ha cruzado un umbral en este golpe: toca cambiar de fase.
    pub shift: bool,
}

/// Lo que pasa del depósito del tope de daño cuenta así (enemy.js CAP_OVER).
const CAP_OVER: f32 = 0.15;
/// Segundos objetivo de la pelea con un jefe por reloj (enemies.js BOSS_TTK).
const BOSS_TTK: [(f32, f32); 5] = [(180.0, 15.0), (540.0, 22.0), (900.0, 32.0), (1260.0, 42.0), (1620.0, 45.0)];

fn tab(t_: &[(f32, f32)], t: f32) -> f32 {
    if t <= t_[0].0 {
        return t_[0].1;
    }
    for w in t_.windows(2) {
        let ((t0, v0), (t1, v1)) = (w[0], w[1]);
        if t <= t1 {
            return v0 + (v1 - v0) * (t - t0) / (t1 - t0);
        }
    }
    t_[t_.len() - 1].1
}

/// Fases por reloj (spawner.js bossPhases): hasta el minuto 5, una al 50 %; hasta el 12, al 66 y 33 %; luego 75, 50 y 25 %.
pub fn boss_phases(t: f32) -> Vec<f32> {
    if t < 300.0 {
        vec![0.5]
    } else if t < 720.0 {
        vec![0.66, 0.33]
    } else {
        vec![0.75, 0.5, 0.25]
    }
}

impl Enemy {
    pub fn taken(&self, cat: &str) -> f32 {
        match cat {
            "physical" => self.taken_ph,
            "special" => self.taken_sp,
            _ => 1.0,
        }
    }
}

/// Estados de un enemigo (enemy.js: applyBurn, applyPoison, applySlow, applyStun).
#[derive(Clone, Debug, Default)]
pub struct Status {
    pub burn: f32,
    pub burn_t: f32,
    pub burn_tick: f32,
    pub poison: f32,
    pub poison_t: f32,
    pub poison_tick: f32,
    pub slow: f32,
    pub slow_t: f32,
    pub stun_t: f32,
    /// Reloj del daño de la lava (veneno, descarga) del mapa.
    pub lava_t: f32,
}

/// Vida de referencia del veneno (enemy.js `pctHp`: por encima de 60 000, crece con la raíz).
fn pct_hp(max_hp: f32) -> f32 {
    const REF: f32 = 60000.0;
    if max_hp <= REF { max_hp } else { REF * (max_hp / REF).sqrt() }
}

/// Un golpe del jugador a un enemigo: con su «defensa» del director, el destello y los estados del ataque.
fn hit_enemy(e: &mut Enemy, raw: f32, now: f32, st: &MoveStats) {
    let mut d = raw * e.def_k;
    // Firmas: escondido no se le da; con barrera recibe menos; expuesto, más.
    if let Some(a) = e.ai.as_ref() {
        if a.sg.hidden {
            return;
        }
        d *= a.sg.k.max(0.0);
        if a.sg.vuln.1 > now {
            d *= a.sg.vuln.0;
        }
    }
    if let Some(b) = e.bs.as_mut() {
        // Entre fase y fase no se le puede dar; desgaste y tope de daño; un golpe que cruza el umbral se queda en él.
        if b.phase_t > 0.0 {
            return;
        }
        b.fight_t.get_or_insert(0.0);
        d *= b.wear_k;
        let take = b.cap_pool.max(0.0).min(d);
        b.cap_pool -= take;
        d = take + (d - take) * CAP_OVER;
        if let Some(&th) = b.phases.get(b.phase_i) {
            let th = (e.hp_max * th).ceil();
            if e.hp - d <= th {
                d = (e.hp - th).max(0.0);
                b.shift = true;
            }
        }
    }
    // Vulnerable y Espada Santa (estados.rs).
    d *= e.st_hurt_k();
    // Escudo (escudero): absorbe primero.
    if e.fa.shield > 0.0 {
        let a = e.fa.shield.min(d);
        e.fa.shield -= a;
        d -= a;
        if d <= 0.0 {
            e.flash = 0.05;
            return;
        }
    }
    e.hp -= d;
    e.flash = 0.1;
    if e.hit_t0.is_none() {
        e.hit_t0 = Some(now);
    }
    e.dmg_in += d;
    if st.burn > 0.0 {
        e.st.burn = (e.st.burn + st.burn).min(8.0);
        e.st.burn_t = 3.0;
    }
    if st.poison > 0.0 {
        e.st.poison = (e.st.poison + st.poison).min(8.0);
        e.st.poison_t = 4.0;
    }
    if st.slow > 0.0 {
        e.st.slow = e.st.slow.max(st.slow.min(0.8));
        e.st.slow_t = e.st.slow_t.max(1.2);
    }
    if st.stun > 0.0 {
        // Los grandes (jefes), menos.
        e.st.stun_t = e.st.stun_t.max(st.stun * if e.boss { 0.35 } else { 1.0 });
    }
}

#[derive(Clone, Debug)]
pub struct FoeShot {
    pub pos: V2,
    pub vel: V2,
    pub life: f32,
    /// Daño antes de tu defensa y tus tipos (se calcula al golpear, como Player.hurt).
    pub dmg: f32,
    pub r: f32,
    pub typ: String,
    pub physical: bool,
    /// Marcas de los ataques únicos (mech.rs F_*).
    pub flags: u8,
}

#[derive(Clone, Debug)]
pub struct Gem {
    pub pos: V2,
    pub xp: f32,
    /// Te la trae Viento Feérico (vuela a ti aunque esté fuera del imán).
    pub pulled: bool,
    /// Experiencia, baya, imán, bomba o monedas.
    pub kind: Pick,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Card {
    New(String),
    /// Subir el ataque i con una carta de rareza r (0-3).
    Up(usize, u8),
    /// Evoluciona el ataque i.
    Evo(usize),
    /// Pasiva con rareza r y lo que suma de verdad (x, recortado a su tope de valor).
    Stat(&'static str, u8, f32),
    Heal,
    /// Ponerse el objeto (índice en ITEMS, rareza) en el hueco dado.
    Item(usize, usize, u8),
    /// Quedarte con el objeto que llevas.
    Keep,
    /// Vínculo: une el ataque a con b (b = usize::MAX: lo añade al grupo a medias).
    Fuse(usize, usize),
    /// Vínculo: sobrefusión (+8 % de daño al grupo de 4).
    Over,
    /// Lo que se elige en un encuentro (encuentros.rs).
    Enc(encuentros::EncCard),
    /// Elegir qué mega (X o Y).
    Mega(u32),
    /// Elegir el tipo del movimiento Z.
    ZType(String),
}

#[derive(Clone, Debug)]
pub struct Offer {
    pub cards: Vec<Card>,
    pub sel: usize,
    /// Cartas de subir de nivel (se pueden cambiar y descartar).
    pub lvl: bool,
}

pub struct World {
    pub time: f32,
    pub player: Player,
    pub enemies: Vec<Enemy>,
    pub shots: Vec<Shot>,
    pub foe_shots: Vec<FoeShot>,
    /// Lo que se queda en el mapa un rato (minas, charcos, remolinos...) y destellos que sólo se ven.
    pub fields: Vec<Field>,
    pub fx: Vec<Fx>,
    /// Avisos en el suelo de los enemigos (hazards.js) y cuándo golpeó cada grupo.
    pub hazards: Vec<Hazard>,
    grp_hit: Vec<(u32, f32)>,
    hz_clock: f32,
    grp_seq: u32,
    /// Firmas de los jefes: lo programado, lo que dejan en el suelo y lo que te han hecho.
    sig_jobs: Vec<firmas::SigJob>,
    pub sfields: Vec<SField>,
    /// Jefes que atacan con otro tipo un rato (id, tipo).
    pub sig_atk: Vec<(u32, String)>,
    pub ps: PStatus,
    /// El Pokémon que elegiste (empiezas en la primera fase de su línea) y su evolución en la partida.
    pub chosen: u32,
    pub evo: evo::EvoState,
    /// Ataques con los que empezaste (no cuentan para evolucionar por movimiento).
    start_moves_set: Vec<String>,
    /// Jefes derrotados y daño recibido (para las evoluciones que van por eso).
    pub bosses_down: u32,
    pub dmg_taken: f32,
    /// Aguja: cuándo se puede volver a aturdir a cada enemigo (id, reloj).
    sweep_stun: Vec<(u32, f32)>,
    /// Medidor de daño a un solo enemigo (judgment.js): lo de este segundo por enemigo y lo mejor de cada segundo (120 s).
    dps_hits: Vec<(u32, f32)>,
    dps_t: f32,
    dps_long: Vec<f32>,
    pub gems: Vec<Gem>,
    pub kills: u32,
    pub over: bool,
    /// Cartas de nivel en pantalla: la partida espera.
    pub offer: Option<Offer>,
    /// La habilidad del Pokémon y su estado (habilidad.rs).
    pub ab: habilidad::AbState,
    /// Megaevolución (mega.rs): None si no lleva megapiedra.
    pub mega: Option<mega::MegaSt>,
    /// Movimiento Z (zmov.rs): None sin Pulsera Z.
    pub z: Option<zmov::ZSt>,
    /// Tu Pokémon en su versión shiny (sólo se ve).
    pub shiny: bool,
    /// Cambios de cartas gastados, descartes y lo descartado (levelup.js: no vuelve a salir), y si se está descartando.
    pub rerolls: u32,
    pub discards: u32,
    pub banned: Vec<String>,
    /// Lo que cuenta para misiones y logros (progreso.rs), se cobra al acabar.
    pub log: crate::progreso::RunLog,
    /// Ataques aprendidos con MT (save.ptm del elegido).
    pub taught: Vec<String>,
    pub banned_st: Vec<&'static str>,
    pub discarding: bool,
    pending_levels: u32,
    /// Objetos cogidos mientras eliges carta: se ofrecen después.
    later_items: Vec<(usize, u8)>,
    /// Cascabel Concha: curación pendiente y su tope por segundo.
    bell_heal: f32,
    bell_cap: f32,
    /// Enemigos por salir (acumulado del ritmo, como spawner.js).
    spawn_acc: f32,
    boss_idx: usize,
    last_boss: f32,
    /// Aviso grande en pantalla (jefe o bioma nuevo) y cuánto le queda.
    pub banner: Option<(Banner, f32)>,
    /// Sin horda ni jefes (pruebas).
    pub spawn_off: bool,
    next_id: u32,
    rng: Rng,
    seed: u32,
    pub datos: Rc<Datos>,
    pub map: Map,
    pub dir: Director,
    /// Modo prueba (`--prueba`): no le entra daño al jugador.
    pub god: bool,
    /// Saca ya el primer jefe (`--jefe`, para probar).
    pub boss_now: bool,
    /// Ataques con los que empieza (`--ataques a,b`; vacío: el suyo).
    pub start_moves: Vec<String>,
    /// Ataques únicos: el siguiente golpe es crítico seguro (cruce de Veneno X...); golpe de un disparo; contador.
    pub force_crit: bool,
    pub in_shot: bool,
    pub mx_seq: u32,
    /// El último enemigo al que le diste (uqLast), pasadas de Ida y Vuelta y lo que ha curado Picadura este segundo.
    pub last_hit: Option<u32>,
    pub uq_pass: u32,
    pub bite: (f32, f32),
    /// Contadores de los ataques únicos (los m.uqX de la web: cadena de Golpe Kárate, espadas de Tajo Cruzado...).
    pub uq: std::collections::HashMap<&'static str, f32>,
    /// Piedras y rocas de tumba (walls3): paran los disparos enemigos.
    pub walls3: Vec<(V2, f32)>,
    /// KO que llevabas cada segundo de los últimos 20 (Homenaje Póstumo).
    pub kos: Vec<u32>,
    pub ko_t: f32,
    /// Escudo de Luz Lunar, Campo de Niebla (s que te quedan dentro), depósito de Beso Drenaje (lo que hay, cuándo) y el daño del último golpe.
    pub pl_shield: f32,
    pub mist_t: f32,
    pub dk: (f32, f32),
    pub last_dmg: f32,
    /// Lo que te has movido (Giro Bola): dónde estabas, velocidad y cuánto llevas quieto; monedas pisadas (s que les quedan).
    pub pl_prev: V2,
    pub pl_v: f32,
    pub pl_still: f32,
    pub coins: Vec<f32>,
    /// Tinieblas (s, radio), escondido (Tajo Umbrío) y Pesadilla por enemigo (cuándo, cuánto lleva).
    pub shade: (f32, f32),
    pub hide_t: f32,
    pub dream: std::collections::HashMap<u32, (f32, f32)>,
    /// Enemigos lanzados como bolos (Placaje) y cuántos anillos de Alboroto ha oído cada uno.
    pub tossed: Vec<mech_normal::Toss>,
    pub voice_cnt: std::collections::HashMap<u32, u32>,
    /// Llamas de Fuego Fatuo pegadas.
    pub stuck: Vec<mech_fuego::Stuck>,
    /// Ráfagas de Shuriken de Agua: (grupo, blanco, todos al mismo, golpes, cuántos).
    pub bursts: Vec<(u32, u32, bool, u32, u32)>,
    /// Cuándo puede volver a tropezar cada enemigo (Gigadrenado).
    pub trip: std::collections::HashMap<u32, f32>,
    /// Cuándo golpeó por última vez cada tipo (TYPE_AT).
    pub type_at: std::collections::HashMap<String, f32>,
    /// Monedas de la partida, cofres abiertos, el cofre a tu alcance y si el botón ya estaba pulsado.
    pub run_coins: u32,
    pub chests: u32,
    pub near_chest: Option<usize>,
    pub open_was: bool,
    /// Reloj de la lava del mapa contigo y tu velocidad en el hielo (resbalas).
    pub lava_t: f32,
    pub pl_sv: V2,
    /// El clima que hace y sus relojes (weather.js).
    pub weather: Option<Weather>,
    /// Grieta abierta en el mapa, la arena del legendario y el calendario de grietas (grieta.rs).
    pub rift: Option<Rift>,
    pub arena: Option<Arena>,
    rift_plan: Vec<(f32, f32)>,
    rift_planned: bool,
    rift_i: usize,
    rift_retry: f32,
    pub wx_check: f32,
    pub wx_chip: f32,
    /// Encuentros del mapa, maldición y lo que llevas abierto (encuentros.rs).
    pub enc: encuentros::EncState,
    /// Daño hecho en toda la partida (con el del compañero), el del compañero y tu huevo o compañero (companero.rs).
    pub dmg_dealt: f32,
    pub comp_dealt: f32,
    pub comp: Option<companero::Comp>,
    /// Horda de un tipo, hora dorada y el Pokémon perdido (eventos.rs).
    pub ev: eventos::EvState,
    /// Sonidos de este paso (win.rs los manda al mezclador y vacía la lista).
    pub sounds: Vec<crate::audio::Sfx>,
    /// Dificultad (normal salvo que se elija otra).
    pub diff: Diff,
    /// Oleadas, jefes que avisan y el volador del enjambre (oleadas.rs).
    pub waves: oleadas::WaveState,
    /// La Sentencia de Arceus (sentencia.rs); si ya la habías visto (se puede saltar), si has llegado en ésta, y Sin fin.
    pub judge: Option<sentencia::Judge>,
    pub judged_before: bool,
    pub judged_now: bool,
    pub endless: bool,
}

/// Dificultad elegida antes de la partida (difficulty.js LV).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Diff {
    pub id: &'static str,
    pub hp: f32,
    pub dmg: f32,
    pub rate: f32,
    pub boss_hp: f32,
    pub coin: f32,
    pub xp: f32,
}

pub const DIFFS: [Diff; 3] = [
    Diff { id: "easy", hp: 0.6, dmg: 0.5, rate: 0.85, boss_hp: 0.65, coin: 0.6, xp: 1.0 },
    Diff { id: "normal", hp: 1.0, dmg: 1.0, rate: 1.0, boss_hp: 1.0, coin: 1.0, xp: 1.0 },
    Diff { id: "hard", hp: 1.35, dmg: 1.3, rate: 1.15, boss_hp: 1.3, coin: 1.6, xp: 1.1 },
];

/// Lo que dice el aviso grande.
#[derive(Clone, Debug, PartialEq)]
pub enum Banner {
    /// Un aviso con su texto en español y en inglés.
    Text(String, String),
    /// «¡Jefe: X!»
    Boss(String),
    /// «— Bioma —» (índice en `Datos::biome_names`).
    Biome(usize),
    /// «¡X cambia de fase!» y «¡X se ha enfurecido!»
    Phase(String),
    Fury(String),
    /// «¡X usó Y!» (firma de un jefe).
    Sig(String, String),
    /// «¡Has evolucionado a X!»
    Evolved(String),
    /// «Magnitud N» (de 4 a 10).
    Magnitude(u32),
    /// Llega un clima (sun, rain, sand, snow, fog).
    Weather(String),
    /// Objeto: 0 «¡Llevas X!», 1 «¡X ha evolucionado!», 2 «Ya llevas X», 3 segundo hueco.
    Item(String, u8),
    /// «¡Se ha abierto una grieta!», «Has entrado en la grieta…», ganada, perdida y «¡X te esperaba en la grieta!».
    Rift,
    RiftIn,
    RiftWon,
    RiftLost,
    Legends(Vec<String>),
}

/// Cada 240 s el mapa cambia de bioma (game.js: `Math.floor(time / 240)`): el terreno es el mismo, cambia la hoja.
pub const BIOME_EVERY: f32 = 240.0;

pub const PLAYER_R: f32 = 12.0;
pub const ENEMY_R: f32 = 12.0;
const CHAMP_FROM: f32 = 480.0;

/// Campeón (makeChamp): más grande, ×3,5 de vida, ×1,35 de daño, ×4 de experiencia y algo más lento.
pub fn make_champ(e: &mut Enemy) {
    if e.champ || e.boss {
        return;
    }
    e.champ = true;
    e.r *= 1.5;
    e.hp_max = (e.hp_max * 3.5).round();
    e.hp = e.hp_max;
    e.dmg *= 1.35;
    e.xp = (e.xp * 4.0).round();
    e.speed *= 0.92;
}

/// Salen justo fuera de la vista (unas 15 casillas de alto a la vista).
const SPAWN_R: f32 = 560.0;
const BOSS_R: f32 = 22.0;
/// Jefes: uno a la vez salvo que el siguiente lleve 60 s de retraso; nunca dos con menos de 45 s.
const BOSS_GAP: f32 = 45.0;
const BOSS_LATE: f32 = 60.0;
/// Con jefe vivo, la horda sale al 25 % y da 2,5 veces su experiencia (FIGHT_XP).
const FIGHT_RATE: f32 = 0.25;
const FIGHT_XP: f32 = 2.5;

/// Experiencia para pasar del nivel `level` al siguiente (`Player.xpFor` de la web).
pub fn xp_for(level: u32) -> f32 {
    let l = level as f64;
    let base = ((8.0 + l * 6.0 + l.powf(1.75) * 1.6) * 4.0).floor();
    (base * (1.0 + 2.0 * ((l - 1.0) / 9.0).min(1.0) + 0.1 * (l - 10.0).max(0.0))).floor() as f32
}

impl World {
    /// Partida nueva con el Pokémon `dex`: vida, velocidad, ataque, tipos y ataque inicial de los datos de la web.
    pub fn new(seed: u32, datos: Rc<Datos>, chosen: u32) -> Self {
        // Empiezas en la primera fase de su línea (G.Evo.start), con el ataque del que elegiste.
        let plan = datos.evo_path(chosen);
        let dex = plan[0];
        let p = datos.poke(dex).cloned();
        let start = datos.base_start(chosen);
        let start_moves_set: Vec<String> = start.iter().cloned().collect();
        let (hp, spd) = p.as_ref().map(|p| (p.hp, p.spd)).unwrap_or((100.0, 95.0));
        Self {
            time: 0.0,
            player: Player {
                pos: V2::default(),
                face: V2::new(0.0, 1.0),
                moving: false,
                hp,
                hp_max: hp,
                nocap: false,
                tw_atk: 1.0,
                tw_spd: 1.0,
                nat: &crate::mons::NATURES[0],
                cd_k: 1.0,
                red0: 0.0,
                regen0: 0.0,
                crit0: 0.0,
                crit_d0: 0.0,
                dur0: 0.0,
                pspd0: 0.0,
                amt0: 0.0,
                rerolls0: 0,
                speed: spd,
                level: 1,
                xp: 0.0,
                xp_next: xp_for(1),
                hurt: 0.0,
                iframe: 0.0,
                dex,
                types: p.as_ref().map(|p| p.types.clone()).unwrap_or_default(),
                atk: p.as_ref().map(|p| p.atk).unwrap_or(1.0),
                pa: p.as_ref().map(|p| p.pa).unwrap_or(1.0),
                sa: p.as_ref().map(|p| p.sa).unwrap_or(1.0),
                taken_ph: p.as_ref().map(|p| datos::guard(p.df)).unwrap_or(1.0),
                taken_sp: p.as_ref().map(|p| datos::guard(p.sd)).unwrap_or(1.0),
                moves: start.into_iter().map(|id| OwnedMove { id, lvl: 1, cd: 0.0, charges: 0, evolved: false, rr: vec![], pp: 0 }).collect(),
                pass: vec![],
                pval: vec![],
                items: vec![],
                it_s: [0.0; 13],
                it_hp: 0.0,
                slots: vec![],
                active: 0,
                swap_lock: 0.0,
                bonds: 0,
                over: 0,
                magnet: 78.0,
                power: (0, 0.0),
                aim: PI / 2.0,
                buffs: vec![],
                dash_at: None,
                fortune: 0.0,
                vit: [0.0; 7],
                xp_k: 1.0,
                coin_k: 1.0,
                spent: 0,
                bonus_coins: 0,
                enc_buy: [0; 6],
                slot2: false,
            },
            enemies: Vec::new(),
            shots: Vec::new(),
            foe_shots: Vec::new(),
            fields: Vec::new(),
            hazards: Vec::new(),
            grp_hit: Vec::new(),
            hz_clock: 0.0,
            grp_seq: 0,
            sig_jobs: Vec::new(),
            sfields: Vec::new(),
            sig_atk: Vec::new(),
            sounds: Vec::new(),
            diff: DIFFS[1],
            waves: oleadas::WaveState::default(),
            judge: None,
            judged_before: false,
            judged_now: false,
            endless: false,
            ps: PStatus::default(),
            chosen,
            evo: evo::EvoState { plan, ..Default::default() },
            start_moves_set,
            bosses_down: 0,
            dmg_taken: 0.0,
            fx: Vec::new(),
            sweep_stun: Vec::new(),
            dps_hits: Vec::new(),
            dps_t: 0.0,
            dps_long: Vec::new(),
            gems: Vec::new(),
            kills: 0,
            over: false,
            offer: None,
            ab: Default::default(),
            mega: None,
            z: None,
            shiny: false,
            rerolls: 0,
            discards: 0,
            banned: vec![],
            log: Default::default(),
            taught: vec![],
            banned_st: vec![],
            discarding: false,
            pending_levels: 0,
            later_items: vec![],
            bell_heal: 0.0,
            bell_cap: 0.0,
            spawn_acc: 0.0,
            boss_idx: 0,
            last_boss: -1e9,
            banner: None,
            spawn_off: false,
            next_id: 1,
            dir: Director::default(),
            god: false,
            boss_now: false,
            force_crit: false,
            in_shot: false,
            mx_seq: 0,
            last_hit: None,
            uq_pass: 0,
            bite: (0.0, 0.0),
            uq: Default::default(),
            walls3: vec![],
            kos: vec![],
            ko_t: 0.0,
            pl_shield: 0.0,
            mist_t: 0.0,
            dk: (0.0, -1.0),
            last_dmg: 0.0,
            pl_prev: V2::default(),
            pl_v: 0.0,
            pl_still: 0.0,
            coins: vec![],
            shade: (0.0, 0.0),
            hide_t: 0.0,
            dream: Default::default(),
            tossed: vec![],
            voice_cnt: Default::default(),
            stuck: vec![],
            bursts: vec![],
            trip: Default::default(),
            type_at: Default::default(),
            run_coins: 0,
            chests: 0,
            near_chest: None,
            open_was: false,
            lava_t: 0.0,
            pl_sv: V2::default(),
            weather: None,
            rift: None,
            arena: None,
            rift_plan: vec![],
            rift_planned: false,
            rift_i: 0,
            rift_retry: 0.0,
            wx_check: 60.0,
            wx_chip: 0.0,
            enc: Default::default(),
            dmg_dealt: 0.0,
            comp_dealt: 0.0,
            comp: None,
            ev: Default::default(),
            start_moves: vec![],
            map: Map::new(seed as i32, 0),
            rng: Rng::new(seed),
            seed,
            datos,
        }
    }

    /// Un paso de 1/60 s.
    pub fn step(&mut self, input: Input) {
        // Sonidos que se sacan de lo que cambia en el paso (aviso nuevo, golpes, cartas, fin).
        let hp0: Vec<(u32, f32)> = self.enemies.iter().map(|e| (e.id, e.hp)).collect();
        let (b0, offer0, over0, php0) = (self.banner.clone(), self.offer.is_some(), self.over, self.player.hp);
        self.step_inner(input);
        let hit = self.enemies.iter().any(|e| hp0.iter().any(|&(id, h)| id == e.id && e.hp < h));
        let mut s: Vec<&'static str> = vec![];
        if hit {
            s.push("hit");
        }
        if self.player.hp < php0 - 0.01 && !self.over {
            s.push("hurt");
        }
        if !offer0 && self.offer.is_some() {
            s.push("levelup");
        } else if offer0 && self.offer.is_none() {
            s.push("confirm");
        }
        if !over0 && self.over {
            s.push("gameover");
        }
        if let Some((b, t)) = &self.banner {
            let new = match &b0 {
                Some((ob, ot)) => ob != b || t > ot,
                None => true,
            };
            if new {
                s.extend(match b {
                    Banner::Boss(_) | Banner::Fury(_) => Some("boss"),
                    Banner::Rift | Banner::RiftIn => Some("rift"),
                    Banner::RiftWon | Banner::Legends(_) | Banner::Evolved(_) | Banner::Item(..) => Some("legend"),
                    Banner::Biome(_) | Banner::Weather(_) => Some("biome"),
                    Banner::Magnitude(_) => Some("thud"),
                    _ => None,
                });
            }
        }
        self.sounds.extend(s.into_iter().map(crate::audio::Sfx::new));
        // Sin ventana (pruebas) nadie los vacía: no dejar que crezcan sin fin.
        if self.sounds.len() > 512 {
            self.sounds.drain(..256);
        }
    }

    /// Elige la dificultad al empezar (Difficulty.begin: premios al jugador).
    pub fn set_diff(&mut self, i: usize) {
        let d = DIFFS[i.min(2)];
        self.player.coin_k *= d.coin / self.diff.coin;
        self.player.xp_k *= d.xp / self.diff.xp;
        self.diff = d;
    }

    /// Las Mejoras de este Pokémon (G.Player con perks): al empezar, antes de la naturaleza.
    pub fn apply_perks(&mut self, k: &crate::mejoras::Perks, pick2: Option<String>) {
        let p = &mut self.player;
        p.hp_max += k.hp;
        p.hp = p.hp_max;
        p.tw_atk *= k.atk_mul;
        p.tw_spd *= k.spd_mul;
        p.cd_k *= k.cd_mul;
        p.red0 += k.dmg_reduce;
        p.regen0 += k.regen;
        p.magnet *= k.magnet_mul;
        p.xp_k *= k.xp_mul;
        p.coin_k *= k.coin_mul;
        p.crit0 += k.crit;
        p.dur0 += k.pass_dur - 1.0;
        p.pspd0 += k.pass_spd - 1.0;
        p.amt0 += k.pass_amt;
        p.rerolls0 += k.rerolls;
        p.add_fortune(k.fortune);
        for _ in 0..k.curse {
            self.curse_up();
        }
        // Repertorio: un segundo ataque al azar de los suyos (que haga daño).
        if k.start_moves >= 2 {
            let have: Vec<String> = self.player.moves.iter().map(|m| m.id.clone()).collect();
            let pool: Vec<String> = self
                .my_pool()
                .into_iter()
                .filter(|id| !have.contains(id) && !self.banned.contains(id) && self.datos.mv(id).is_some_and(|m| !m.lvls.is_empty() && !huecos::non_attacking(&m.kind)))
                .collect();
            // (El elegido con «Segundo movimiento inicial» o, si no, al azar.)
            let pick = pick2.filter(|p| !have.contains(p)).or_else(|| (!pool.is_empty()).then(|| pool[self.rng.below(pool.len())].clone()));
            if let Some(pick) = pick {
                self.set_moves(have.into_iter().chain(std::iter::once(pick)).collect());
            }
        }
    }

    /// Ataques que puede aprender: los de sus tipos y normal, y los de MT (Moves.poolFor).
    pub fn my_pool(&self) -> Vec<String> {
        let mut l = self.datos.pool_for(&self.player.types);
        for t in &self.taught {
            if !l.contains(t) {
                l.push(t.clone());
            }
        }
        l
    }

    /// Pone la naturaleza y rehace los stats de la fase de ahora.
    pub fn set_nature(&mut self, n: &'static crate::mons::Nature) {
        self.player.nat = n;
        if let Some(m) = self.datos.poke(self.player.dex).cloned() {
            self.form_stats(&m);
        }
    }

    /// Ataque, defensas y velocidad de la fase `m` con la naturaleza (formFor).
    pub(crate) fn form_stats(&mut self, m: &datos::Poke) {
        // Lo de la habilidad (Potencia...) sobre los stats de la fase.
        let mut st = [m.pa, m.sa, m.df, m.sd];
        self.ab_mon(&mut st);
        let p = &mut self.player;
        let k = |s: &str| crate::mons::nat_k(p.nat, s);
        p.pa = st[0] * k("pa");
        p.sa = st[1] * k("sa");
        p.atk = p.pa.max(p.sa);
        p.speed = m.spd * k("spd");
        p.taken_ph = datos::guard(st[2] * k("df"));
        p.taken_sp = datos::guard(st[3] * k("sd"));
    }

    /// Giro del desafío del día (modes.js: `day.twist.apply(pl)`).
    pub fn apply_twist(&mut self, t: &crate::modos::Twist) {
        let p = &mut self.player;
        p.tw_atk *= t.atk;
        p.tw_spd *= t.spd;
        p.xp_k *= t.xp;
        p.coin_k *= t.coin;
        p.hp_max = (p.hp_max * t.hp).round().max(1.0);
        p.hp = p.hp_max;
        self.banner = Some((Banner::Text(format!("Desafío del día: {} ({})", t.name.0, t.desc.0), format!("Daily challenge: {} ({})", t.name.1, t.desc.1)), 5.0));
    }

    fn step_inner(&mut self, input: Input) {
        if self.over {
            if input.confirm {
                let (god, moves) = (self.god, self.start_moves.clone());
                *self = World::new(self.seed.wrapping_add(1), self.datos.clone(), self.chosen);
                self.god = god;
                self.set_moves(moves);
            }
            return;
        }
        if self.offer.is_some() {
            self.choose(input);
            return;
        }
        // La animación de la Sentencia para todo lo demás.
        if self.judge_cine() {
            self.judge_cine_tick(input);
            return;
        }
        if input.slot > 0 {
            self.set_active(input.slot as usize - 1);
        }
        if input.mega {
            if self.z.is_some() {
                self.z_use();
            } else {
                self.mega_use(None);
            }
            if self.offer.is_some() {
                return;
            }
        }
        if input.cycle != 0 {
            self.cycle_slot(input.cycle as i32);
        }
        self.time += DT;
        // Bioma: empieza en el 0 (Bosque Umbrío) y cambia cada 240 s, dando la vuelta (world.js setBiome).
        let nb = self.datos.biome_names.len().max(1);
        let b = (self.time / BIOME_EVERY) as usize % nb;
        if b != self.map.biome && !self.in_arena() && !self.judging() {
            self.map.biome = b;
            self.banner = Some((Banner::Biome(b), 3.0));
        }
        if !self.judging() {
            self.tick_weather();
        }
        self.move_player(input);
        self.spawn();
        self.boss_ai();
        self.tick_sig_jobs();
        self.horde_ai();
        self.move_enemies();
        self.tick_hazards();
        self.tick_status();
        self.tick_sfields();
        self.use_moves();
        self.tick_bosses();
        self.judge_tick();
        self.sample_dps();
        self.reap();
        self.collect();
        let open_edge = input.open && !self.open_was;
        self.tick_props(input.open);
        self.tick_encounters(open_edge);
        self.tick_comp();
        if !self.judging() {
            self.tick_events();
        }
        self.tick_evo();
        self.tick_items();
        self.mega_tick(DT);
        self.z_tick();
        self.ab_tick();
        if !self.rift_planned {
            self.rift_planned = true;
            // (Con su propio generador: no cambia las demás tiradas de la partida.)
            self.rift_plan = grieta::plan(&mut Rng::new(self.seed.wrapping_mul(2654435761) ^ 0x5bd1e995));
        }
        if !self.judging() {
            self.tick_rift();
        }
        self.judge_check();
        let frac = self.player.hp / self.player.hp_max;
        self.dir.update(DT, self.time, frac, self.player.level);
        if self.player.hp <= 0.0 && !self.in_arena() {
            self.player.hp = 0.0;
            self.over = true;
            self.dir.note_fall(); // (para cuando haya revivir: el director baja la presión)
        }
        if self.pending_levels > 0 && self.offer.is_none() && !self.over {
            self.pending_levels -= 1;
            self.offer = Some(self.make_offer());
        } else if self.offer.is_none() && !self.over && !self.later_items.is_empty() {
            let (k, r) = self.later_items.remove(0);
            self.give_item(k, r);
        }
    }

    fn move_player(&mut self, input: Input) {
        let (lq, slide) = self.player_liquid();
        let lq = lq * self.wx_speed(&self.player.types);
        let ab_k = self.ab_speed();
        let steady = self.ab.fx.as_ref().is_some_and(|f| f.steady) || self.player.item("whiteherb").is_some();
        // (En la Sentencia, la velocidad con tope suave: no se puede huir sin fin.)
        let capj = |v: f32, on: bool| if on { sentencia::cap_spd(v) } else { v };
        let jon = self.judging();
        let p = &mut self.player;
        let mut mv = input.mv;
        if mv.len() > 1.0 {
            mv = mv.norm();
        }
        // Dormido o congelado por una firma: no se mueve; frenado, a la mitad.
        let ps = &mut self.ps;
        if ps.stun > 0.0 {
            ps.stun -= DT;
            if ps.stun <= 0.0 {
                ps.imm = 1.6;
            }
            mv = V2::default();
        }
        ps.imm = (ps.imm - DT).max(0.0);
        // Confuso: los controles al revés. Sobre hielo de una firma: resbalas.
        if ps.conf > 0.0 {
            ps.conf -= DT;
            mv = mv.scale(-1.0);
        }
        let slide = slide || ps.ice > 0.0;
        ps.ice = (ps.ice - DT).max(0.0);
        let mut slow = if ps.slow > 0.0 && !steady { 0.5 } else { 1.0 } * lq;
        ps.slow = (ps.slow - DT).max(0.0);
        // Ataques únicos: encerrado (Búnker) no se mueve; licuado (Armadura Ácida), al doble.
        if ps.lock > 0.0 {
            ps.lock -= DT;
            mv = V2::default();
        }
        if ps.fast > 0.0 {
            ps.fast -= DT;
            slow *= 2.0;
        }
        if ps.kick_t > 0.0 {
            ps.kick_t -= DT;
            let d = ps.kick.scale(DT);
            let (x, y) = self.map.slide(p.pos.x, p.pos.y, d.x, d.y, PLAYER_R);
            p.pos = V2::new(x, y);
        }
        p.moving = mv.len() > 0.15;
        if slide {
            // Hielo: resbalas (la velocidad cambia despacio).
            let want = if p.moving { mv.scale(capj(p.speed * p.spd_mul() * ab_k * slow, jon) * 1.15) } else { V2::default() };
            let k = (-1.6 * DT).exp();
            self.pl_sv = V2::new(want.x + (self.pl_sv.x - want.x) * k, want.y + (self.pl_sv.y - want.y) * k);
            if p.moving {
                p.face = mv.norm();
            }
            let d = self.pl_sv.scale(DT);
            let (x, y) = self.map.slide(p.pos.x, p.pos.y, d.x, d.y, PLAYER_R);
            p.pos = V2::new(x, y);
        } else if p.moving {
            self.pl_sv = V2::default();
            p.face = mv.norm();
            let d = mv.scale(capj(p.speed * p.spd_mul() * ab_k * slow, jon) * DT);
            let (x, y) = self.map.slide(p.pos.x, p.pos.y, d.x, d.y, PLAYER_R);
            p.pos = V2::new(x, y);
        }
        p.hurt = (p.hurt - DT).max(0.0);
        p.iframe = (p.iframe - DT).max(0.0);
        p.tick_buffs();
        // Quemado (cada 0,5 s) y Bostezo (a los 2 s, dormido).
        let ps = &mut self.ps;
        let mut burn = 0.0;
        if ps.burn > 0.0 {
            ps.burn -= DT;
            ps.bt -= DT;
            if ps.bt <= 0.0 {
                ps.bt = 0.5;
                burn = ps.bd;
            }
        } else {
            ps.bd = 0.0;
        }
        if ps.yawn > 0.0 {
            ps.yawn -= DT;
            if ps.yawn <= 0.0 && ps.imm <= 0.0 && ps.stun <= 0.0 {
                ps.stun = 1.3;
            }
        }
        if burn > 0.0 {
            self.player.iframe = 0.0;
            self.hurt_player(burn, "fire", false);
        }
        let p = &mut self.player;
        p.hp = (p.hp + p.regen() * DT).min(p.hp_max);
    }

    /// Empieza con estos ataques (los que existan, hasta 4); vacío: deja el suyo.
    pub fn set_moves(&mut self, ids: Vec<String>) {
        let ok: Vec<String> = ids.into_iter().filter(|id| self.datos.mv(id).is_some_and(|m| !m.lvls.is_empty())).take(MAX_MOVES).collect();
        if !ok.is_empty() {
            self.player.moves = ok.iter().map(|id| OwnedMove { id: id.clone(), lvl: 1, cd: 0.0, charges: 0, evolved: false, rr: vec![], pp: 0 }).collect();
        }
        self.start_moves_set = ok.clone();
        self.start_moves = ok;
    }

    /// Apunta daño hecho a un enemigo (para el medidor).
    pub fn note_dmg(&mut self, id: u32, d: f32) {
        self.dmg_dealt += d;
        match self.dps_hits.iter_mut().find(|x| x.0 == id) {
            Some(x) => x.1 += d,
            None => self.dps_hits.push((id, d)),
        }
    }

    fn sample_dps(&mut self) {
        self.dps_t += DT;
        if self.dps_t < 1.0 {
            return;
        }
        let best = self.dps_hits.iter().map(|x| x.1).fold(0.0f32, f32::max);
        self.dps_long.push(best / self.dps_t);
        if self.dps_long.len() > 120 {
            self.dps_long.remove(0);
        }
        self.dps_hits.clear();
        self.dps_t = 0.0;
    }

    /// Daño por segundo a un solo enemigo: la media de los 8 mejores segundos de los últimos 120 (judgment.js longDps).
    pub fn long_dps(&self) -> f32 {
        let mut v = self.dps_long.clone();
        v.sort_by(|a, b| b.total_cmp(a));
        v.truncate(8);
        if v.is_empty() { 0.0 } else { v.iter().sum::<f32>() / v.len() as f32 }
    }

    /// Fases, tope y desgaste de los jefes (enemy.js bossTick y phaseShift).
    fn tick_bosses(&mut self) {
        let mut say = None;
        let mut pushes = vec![];
        let mut calls: Vec<V2> = vec![];
        for e in &mut self.enemies {
            let Some(b) = e.bs.as_mut() else { continue };
            if b.phase_t > 0.0 {
                b.phase_t -= DT;
            }
            b.cap_pool = (b.cap_pool + b.cap_rate * DT).min(b.cap_max);
            if let Some(ft) = b.fight_t.as_mut() {
                *ft += DT;
                let ft = *ft;
                // Desde 3/4 de su tiempo objetivo, cada vez recibe más daño (hasta ×4) y se agota solo.
                b.wear_k = (1.0 + (ft - b.ttk * 0.75).max(0.0) / b.ttk * 2.5).min(4.0);
                if b.wear_k > 1.0 && b.phase_t <= 0.0 && e.hp > 0.0 {
                    if let Some(ai) = e.ai.as_mut() {
                        ai.wear();
                    }
                    b.wear_acc += e.hp_max * 0.008 * (b.wear_k - 1.0) * DT;
                    if b.wear_acc >= 1.0 {
                        let n = b.wear_acc.floor();
                        b.wear_acc -= n;
                        let mut loss = n.min(e.hp - 1.0).max(0.0);
                        if let Some(&th) = b.phases.get(b.phase_i) {
                            let th = (e.hp_max * th).ceil();
                            if e.hp - loss <= th {
                                loss = (e.hp - th).max(0.0);
                                b.shift = true;
                            }
                        }
                        e.hp -= loss;
                        if e.hp <= 1.0 && b.phase_i >= b.phases.len() {
                            e.hp = 0.0;
                        }
                    }
                }
            }
            if b.shift {
                b.shift = false;
                b.phase_i += 1;
                b.phase_t = 2.1;
                let name = self.datos.poke(e.dex).map(|p| p.name.clone()).unwrap_or_default();
                if b.phase_i >= b.phases.len() && !b.fury {
                    // Última fase: furia (más rápido y dispara más seguido).
                    b.fury = true;
                    e.speed *= 1.15;
                    if let Some(ai) = e.ai.as_mut() {
                        ai.enrage();
                    }
                    say = Some(Banner::Fury(name));
                    // Los legendarios llaman a 3-4 esbirros.
                    if e.legend {
                        calls.push(e.pos);
                    }
                } else {
                    say = Some(Banner::Phase(name));
                }
                if let Some(ai) = e.ai.as_mut() {
                    ai.phase();
                }
                pushes.push(e.pos);
            }
        }
        for p in pushes {
            self.sig_phase(p);
        }
        for p in calls {
            let n = 3 + self.rng.below(2);
            self.minions(p, n);
        }
        if let Some(b) = say {
            self.banner = Some((b, 2.2));
        }
    }

    pub fn boss_alive(&self) -> bool {
        self.enemies.iter().any(|e| e.boss)
    }

    fn spawn(&mut self) {
        if let Some((_, bt)) = self.banner.as_mut() {
            *bt -= DT;
            if *bt <= 0.0 {
                self.banner = None;
            }
        }
        // (En la arena de la grieta y en la Sentencia no sale nadie más.)
        if self.spawn_off || self.in_arena() || self.judging() {
            return;
        }
        let t = self.time;
        let c = self.datos.curve_at(t);
        if !self.waves.arriving.is_empty() {
            self.tick_arrive();
        }
        let fight = self.boss_alive();
        // --- jefes ---
        // Uno a la vez: si sigue el anterior, el siguiente espera (90 s hasta el minuto 20, luego 60); nunca dos con menos
        // de 45 s; con una grieta abierta, espera a que se cierre; los de un mismo momento (dúos) salen juntos, y como
        // mucho 2 jefes del mapa vivos (spawner.js update).
        if let Some(b) = self.datos.bosses.get(self.boss_idx).cloned() {
            let late = if t < 1200.0 { 90.0 } else { BOSS_LATE };
            let now = self.boss_now && t > 3.0;
            let due = now || (t >= b.at && self.rift.is_none() && t - self.last_boss >= BOSS_GAP && (t - b.at > late || !fight));
            if due {
                let mut group = vec![b.clone()];
                while let Some(nb) = self.datos.bosses.get(self.boss_idx + group.len()) {
                    if nb.at != b.at {
                        break;
                    }
                    group.push(nb.clone());
                }
                if now || self.map_bosses() + group.len() <= oleadas::MAP_BOSS_MAX {
                    // (`--jefe`: sale ya, pero con la fuerza de su hora.)
                    let tm = if self.boss_now { b.at.max(t) } else { t };
                    self.boss_now = false;
                    let spot = if group.len() == 1 { self.boss_spot(&group[0]) } else { None };
                    if let Some(sp) = spot.filter(|&p| self.seen(p)) {
                        let typ = self.datos.poke(b.foe.dex).and_then(|p| p.types.first().cloned()).unwrap_or_default();
                        self.waves.arriving.push(oleadas::Arrive { t: oleadas::ARRIVE, ring_t: 0.0, pos: sp, b: b.clone(), tm, typ });
                        self.say("Algo se acerca…".into(), "Something is coming…".into());
                    } else {
                        let a0 = self.rng.next_f32() * TAU;
                        let n = group.len();
                        for (k, g) in group.iter().enumerate() {
                            let pos = match spot {
                                Some(p) if k == 0 => p,
                                _ => self.free_point_at(a0 + k as f32 * TAU / n as f32, SPAWN_R * 0.8, BOSS_R, false),
                            };
                            self.spawn_boss(g, pos, tm);
                        }
                        let names: Vec<String> = group.iter().map(|g| g.foe.name.clone()).collect();
                        self.boss_banner(&names);
                    }
                    self.boss_idx += group.len();
                    self.last_boss = t;
                }
            }
        }
        let fight = self.boss_alive();
        // --- goteo normal (con jefe, 4 veces menos y cada uno con más experiencia) ---
        if (self.enemies.len() as f32) < c.cap {
            self.spawn_acc += c.rate * self.curse_rate() * if fight { FIGHT_RATE } else { 1.0 } * DT;
        }
        while self.spawn_acc >= 1.0 {
            self.spawn_acc -= 1.0;
            if self.enemies.len() as f32 >= c.cap {
                self.spawn_acc = 0.0;
                break;
            }
            let o = oleadas::Spawn { xp: if fight { FIGHT_XP } else { 1.0 }, ..Default::default() };
            self.spawn_one(t, None, o);
        }
        // --- oleadas ---
        self.tick_waves(fight);
    }

    /// Un jefe del calendario en `pos`, con la fuerza del segundo `tm` (spawnBoss).
    pub(super) fn spawn_boss(&mut self, b: &crate::datos::Boss, pos: V2, tm: f32) {
        let c = self.datos.curve_at(tm);
        let tb = tm;
        let mut e = self.make_enemy(&b.foe, pos, c.boss_hp, c.boss_dmg, 1.0, c.xp);
        e.boss = true;
        e.r = BOSS_R;
        // Los jefes: su vida va con tu nivel (lvHp), sin la parte del director ni «defensa».
        // Su vida es un techo (enemies.js bossCap): se baja a lo que tardarías ~BOSS_TTK s con tu daño a un
        // solo enemigo (lo mejor de los últimos 120 s) y tu nivel, como mucho al 30 %.
        let cur = b.foe.hp * c.boss_hp * self.dir.lv_hp();
        let dps = self.long_dps();
        let ttk = tab(&BOSS_TTK, tb);
        let hp = if dps > 0.0 { (cur * 0.3).max(cur.min(dps * 0.4 * ttk * self.dir.lv_hp())) } else { cur };
        e.hp_max = (hp * self.diff.boss_hp).round().max(1.0);
        e.hp = e.hp_max;
        let cap = e.hp_max / (0.6 * ttk * 0.25);
        e.bs = Some(BossState {
            phases: boss_phases(tb),
            ttk,
            cap_rate: cap,
            cap_max: e.hp_max * 0.1,
            cap_pool: e.hp_max * 0.1,
            wear_k: 1.0,
            ..Default::default()
        });
        e.def_k = 1.0;
        e.xp = b.foe.xp;
        // Todos los jefes disparan (su firma propia llega en otra fase).
        e.ranged = e.range > 0.0;
        e.shot_cd = (b.foe.shot_cd * 1.5).max(1.0);
        if b.duo {
            e.dmg *= oleadas::DUO_DMG;
            e.shot_dmg *= oleadas::DUO_DMG;
        }
        self.enemies.push(e);
    }

    /// Uno del elenco de ahora (spawnOne): con los topes de apoyos y tiradores, en un sitio libre del anillo.
    pub(super) fn spawn_one(&mut self, t: f32, angle: Option<f32>, o: oleadas::Spawn) -> Option<usize> {
        let c = self.datos.curve_at(t);
        // (Durante una horda de un tipo sólo salen los de ese tipo: eventos.rs.)
        let bag: Vec<(crate::datos::Foe, u32)> = match self.ev_horde() {
            Some(h) => h.into_iter().map(|f| (f, 1)).collect(),
            None => self.datos.bag_at(c.eff).into_iter().map(|(f, w)| (f.clone(), w)).collect(),
        };
        let total: u32 = bag.iter().map(|x| x.1).sum();
        if total == 0 {
            return None;
        }
        let mut pick = (self.rng.next_f32() * total as f32) as u32;
        let mut f = bag[0].0.clone();
        for (foe, w) in &bag {
            if pick < *w {
                f = foe.clone();
                break;
            }
            pick -= w;
        }
        let f = self.cap_pick(f, &bag, c.cap)?;
        let a = angle.unwrap_or_else(|| self.rng.next_f32() * TAU);
        let fly = self.flyer(f.dex);
        let pos = self.free_point_at(a, SPAWN_R, ENEMY_R, fly);
        Some(self.make_at(&f, pos, t, o))
    }

    /// Crea y añade uno con la fuerza del segundo `t` (make): élite si ya hay muchos, campeón a veces, hora dorada.
    pub(super) fn make_at(&mut self, f: &crate::datos::Foe, pos: V2, t: f32, o: oleadas::Spawn) -> usize {
        let c = self.datos.curve_at(t);
        let xp = (c.xp * if f.behavior == "tank" { 1.3 } else { 1.0 } * o.xp).round().max(1.0);
        let mut e = self.make_enemy(f, pos, c.hp * o.hp, c.dmg * o.dmg, c.spd, xp);
        // Élite: cuando ya hay muchos (85 % del tope), más vida, daño y experiencia.
        if !o.weak && self.enemies.len() as f32 >= c.cap.max(50.0) * 0.85 {
            e.elite = true;
            e.hp_max = (e.hp_max * 1.6).round();
            e.hp = e.hp_max;
            e.dmg *= 1.25;
            e.xp = (e.xp * 1.6).round();
        }
        // Campeón: del 1 % en el minuto 8 (efectivo) al 6,5 %; como mucho 2 vivos (3 desde el 12, 4 desde el 18).
        let support = matches!(f.behavior.as_str(), "healer" | "shielder" | "summoner" | "bomber" | "runner");
        let chance = if c.eff < CHAMP_FROM { 0.0 } else { (0.01 + (c.eff - CHAMP_FROM) / 24000.0).min(0.065) };
        let max = if c.eff < 720.0 {
            2
        } else if c.eff < 1080.0 {
            3
        } else {
            4
        };
        if !o.weak && !o.no_champ && !support && self.rng.next_f32() < chance && self.enemies.iter().filter(|e| e.champ).count() < max {
            make_champ(&mut e);
        }
        if self.ev_golden() {
            eventos::make_golden(&mut e);
        }
        self.enemies.push(e);
        self.enemies.len() - 1
    }

    /// Punto del anillo en esa dirección (±0,9 rad) sin pared; los que vuelan, donde caiga (freePoint).
    pub(super) fn free_point_at(&mut self, angle: f32, dist: f32, r: f32, flying: bool) -> V2 {
        let pp = self.player.pos;
        let mut p = pp;
        for i in 0..8 {
            let a = angle + if i == 0 { 0.0 } else { self.rand(-0.9, 0.9) };
            let d = dist + self.rand(10.0, 70.0);
            p = V2::new(pp.x + a.cos() * d, pp.y + a.sin() * d * 0.9);
            if flying || !self.map.blocked(p.x, p.y, r) {
                return p;
            }
        }
        p
    }

    fn make_enemy(&mut self, f: &crate::datos::Foe, pos: V2, hp_k: f32, dmg_k: f32, spd_k: f32, xp: f32) -> Enemy {
        let mon = self.datos.poke(f.dex);
        let types = mon.map(|p| p.types.clone()).unwrap_or_default();
        let physical = mon.is_none_or(|p| p.side() == "physical");
        let id = self.next_id;
        self.next_id += 1;
        let shot_cd = if f.shot_cd > 0.0 { f.shot_cd } else { 2.0 };
        let cd = 0.3 + self.rng.next_f32() * (shot_cd - 0.3).max(0.0);
        let skill_cd = 1.0 + self.rng.next_f32() * 3.0;
        let hp = (f.hp * hp_k * self.dir.hp_part() * self.curse_hp()).round().max(1.0);
        let dmg_k = dmg_k * self.dir.dmg() * self.curse_dmg();
        Enemy {
            id,
            pos,
            face: V2::new(0.0, 1.0),
            hp,
            hp_max: hp,
            speed: f.spd * spd_k,
            dex: f.dex,
            dmg: f.dmg * dmg_k,
            xp,
            flash: 0.0,
            types,
            ranged: f.behavior == "ranged",
            shot_dmg: f.shot_dmg * dmg_k,
            shot_cd,
            range: f.range,
            cd,
            physical,
            touch_cd: 0.0,
            boss: false,
            legend: false,
            judge: false,
            elite: false,
            champ: false,
            r: ENEMY_R,
            def_k: self.dir.def_k(),
            hit_t0: None,
            dmg_in: 0.0,
            st: Status::default(),
            taken_ph: mon.map(|p| datos::guard(p.df)).unwrap_or(1.0),
            taken_sp: mon.map(|p| datos::guard(p.sd)).unwrap_or(1.0),
            kv: V2::default(),
            bs: None,
            ai: None,
            fa: FoeAi {
                behavior: f.behavior.clone(),
                fan_n: f.fan_n,
                zones: f.zones,
                minion: f.minion,
                skill_cd,
                ..Default::default()
            },
            sts: None,
        }
    }

    fn move_enemies(&mut self) {
        let pp = self.player.pos;
        let can_hurt = self.player.iframe <= 0.0;
        // El golpe que más quitaría (toque o disparo): (lo que entra, daño, tipo, físico).
        let mut hit: Option<(f32, f32, String, bool, Option<u32>, bool)> = None;
        let mut foe_shots = std::mem::take(&mut self.foe_shots);
        let mut enemies = std::mem::take(&mut self.enemies);
        let mut touched: Vec<u32> = vec![];
        for e in &mut enemies {
            // Estados: quemadura y veneno quitan vida cada poco; ralentizar baja la velocidad; aturdido no se mueve.
            let lvl = self.player.level as f32;
            if e.st.slow_t > 0.0 {
                e.st.slow_t -= DT;
                if e.st.slow_t <= 0.0 {
                    e.st.slow = 0.0;
                }
            }
            if e.st.burn > 0.0 {
                e.st.burn_t -= DT;
                e.st.burn_tick -= DT;
                if e.st.burn_tick <= 0.0 {
                    e.st.burn_tick = 0.5;
                    let d = 1.6 * e.st.burn * (1.0 + lvl * 0.06);
                    e.hp -= d;
                    e.dmg_in += d;
                }
                if e.st.burn_t <= 0.0 {
                    e.st.burn = 0.0;
                }
            }
            if e.st.poison > 0.0 {
                e.st.poison_t -= DT;
                e.st.poison_tick -= DT;
                if e.st.poison_tick <= 0.0 {
                    e.st.poison_tick = 0.6;
                    let d = pct_hp(e.hp_max) * 0.012 * if e.boss { 0.25 } else { 1.0 } * e.st.poison + 1.0;
                    e.hp -= d;
                    e.dmg_in += d;
                }
                if e.st.poison_t <= 0.0 {
                    e.st.poison = 0.0;
                }
            }
            let stunned = e.st.stun_t > 0.0;
            if stunned {
                e.st.stun_t -= DT;
            }
            // Se mueven con su cabeza (jefes.rs y horda.rs); en el aire, ni empujón ni toque.
            let airborne = e.ai.as_ref().is_some_and(|a| a.away()) || e.st_carried();
            // Empujón de los golpes (enemy.js: kx, ky; se frena ×0,0015 por segundo).
            if e.kv.len() > 1.0 && !airborne {
                let st = e.kv.scale(DT);
                let (x, y) = self.map.slide(e.pos.x, e.pos.y, st.x, st.y, e.r * 0.8);
                e.pos = V2::new(x, y);
                e.kv = e.kv.scale(0.0015f32.powf(DT));
            }
            e.flash = (e.flash - DT).max(0.0);
            e.touch_cd = (e.touch_cd - DT).max(0.0);
            let typ = e.types.first().cloned().unwrap_or_default();
            // Toque: como combat.js, cada enemigo pega como mucho cada 0,55 s.
            // (Como la web: el toque cuenta aunque seas invulnerable; entonces no quita vida.)
            if !airborne && !e.no_touch() && e.touch_cd <= 0.0 && pp.sub(e.pos).len() < PLAYER_R + e.r {
                e.touch_cd = 0.55;
                touched.push(e.id);
                if can_hurt {
                    let eff = self.incoming(e.dmg, &typ, e.physical);
                    if hit.as_ref().is_none_or(|h| eff > h.0) {
                        hit = Some((eff, e.dmg, typ, e.physical, Some(e.id), true));
                    }
                }
            }
        }
        self.enemies = enemies;
        // Lo que pasa cuando te tocan (Cuerpo Pesado...).
        for id in touched {
            if let Some(i) = self.idx_of(id) {
                self.mech_touched(i);
                if can_hurt {
                    self.items_contact(i);
                    self.ab_contact(i);
                }
            }
        }
        for s in &mut foe_shots {
            s.pos = s.pos.add_scaled(s.vel, DT);
            s.life -= DT;
            if self.map.solid_at(s.pos.x, s.pos.y) || self.map.solid_prop_near(s.pos.x, s.pos.y, s.r).is_some() || self.walls3.iter().any(|w| s.pos.sub(w.0).len() < w.1 + s.r) {
                s.life = 0.0;
            }
            if can_hurt && s.life > 0.0 && pp.sub(s.pos).len() < PLAYER_R + s.r {
                let eff = self.incoming(s.dmg, &s.typ, s.physical);
                if hit.as_ref().is_none_or(|h| eff > h.0) {
                    hit = Some((eff, s.dmg, s.typ.clone(), s.physical, None, false));
                }
                s.life = 0.0;
            }
        }
        foe_shots.retain(|s| s.life > 0.0);
        foe_shots.extend(std::mem::take(&mut self.foe_shots));
        self.foe_shots = foe_shots;
        // El golpe más fuerte y luego invulnerable 0,45 s (Player.hurt de la web).
        if let Some((_, dmg, typ, ph, src, touch)) = hit {
            self.ab.src = src.and_then(|id| self.idx_of(id));
            self.ab.touch = touch;
            self.hurt_player(dmg, &typ, ph);
            self.ab.src = None;
            self.ab.touch = false;
        }
        // Separación sencilla para que no se amontonen en un punto.
        let n = self.enemies.len();
        for i in 0..n {
            for j in (i + 1)..n {
                let d = self.enemies[j].pos.sub(self.enemies[i].pos);
                let l = d.len();
                let min = (self.enemies[i].r + self.enemies[j].r) * 0.8;
                if l > 0.0 && l < min {
                    let push = d.norm();
                    let k = (min - l) * 0.5;
                    self.enemies[i].pos = self.enemies[i].pos.add_scaled(push, -k);
                    self.enemies[j].pos = self.enemies[j].pos.add_scaled(push, k);
                }
            }
        }
    }

    /// Los números del ataque `i` del jugador a su nivel.
    #[cfg(test)]
    pub fn move_stats(&self, i: usize) -> Option<MoveStats> {
        let om = self.player.moves.get(i)?;
        let m = self.datos.mv(&om.id)?;
        m.lvls.get(om.lvl as usize - 1).copied()
    }

    /// Lo que pega un ataque antes del tipo (atkFor de la web sin buffs ni vitaminas).
    pub fn atk_for(&self, cat: &str) -> f32 {
        let p = &self.player;
        // atk × G.Stats.fit (lo que rinde su lado respecto al bueno: pa / atk).
        let fit = |v: f32| if p.atk > 0.0 { v / p.atk } else { 1.0 };
        p.atk
            * match cat {
                "physical" => fit(p.pa) * (1.0 + p.buff_k("patk")),
                "special" => fit(p.sa) * (1.0 + p.buff_k("satk")),
                _ => 1.0,
            }
            * p.vit_atk(cat)
    }

    /// Los caídos: su gema y lo que cuenta el director.
    fn reap(&mut self) {
        // Los que se van sin caer (estampida que ya cruzó, el de las monedas que escapa): ni gema ni cuenta.
        self.enemies.retain(|e| e.fa.behavior != "gone");
        let now = self.time;
        let before = self.enemies.len();
        let mut drops = vec![];
        if self.ab.fx.is_some() {
            let dead: Vec<usize> = (0..self.enemies.len()).filter(|&i| self.enemies[i].hp <= 0.0).collect();
            for i in dead {
                self.ab_kill(i);
            }
        }
        // Misiones y logros (Progress.kill): en la Sentencia sus legendarios no son jefes.
        let (arena, judging, t) = (self.in_arena(), self.judging(), self.time);
        for e in self.enemies.iter().filter(|e| e.hp <= 0.0 && e.fa.behavior != "gone") {
            let lg = &mut self.log;
            lg.kills += 1;
            for ty in &e.types {
                *lg.kills_t.entry(ty.clone()).or_insert(0) += 1;
            }
            if e.boss && !judging {
                lg.bosses += 1;
                let legend = e.legend || arena;
                if legend {
                    if !lg.legends.contains(&e.dex) {
                        lg.legends.push(e.dex);
                    }
                } else if !e.judge && t >= crate::progreso::BIG_MIN * 60.0 {
                    lg.big += 1;
                }
            }
        }
        for e in self.enemies.iter().filter(|e| e.hp <= 0.0) {
            self.gems.push(Gem { pos: e.pos, xp: e.xp, pulled: false, kind: Pick::Xp });
            self.sounds.push(crate::audio::Sfx::new(if e.boss { "bossDown" } else { "faint" }));
            drops.push((e.pos, e.boss, e.legend, e.fa.golden, (e.fa.behavior == "thief").then_some(e.dex == 1000), e.champ));
            if e.boss && !e.legend {
                self.bosses_down += 1;
            }
            if let (false, Some(t0)) = (e.boss, e.hit_t0) {
                self.dir.kill(e.hp_max, e.dmg_in, now - t0);
            }
        }
        let judges = self.enemies.iter().filter(|e| e.hp <= 0.0 && e.judge).count();
        self.enemies.retain(|e| e.hp > 0.0);
        self.kills += (before - self.enemies.len()) as u32;
        for _ in 0..judges {
            self.judge_down();
        }
        // En la Sentencia sólo dan experiencia.
        if self.judging() {
            drops.clear();
        }
        for (at, boss, legend, golden, thief, champ) in drops {
            self.kill_drops(at, boss, legend);
            // Campeón: tres montones de monedas.
            if champ {
                for _ in 0..3 {
                    let p = V2::new(at.x + self.rand(-20.0, 20.0), at.y + self.rand(-14.0, 14.0));
                    self.gems.push(Gem { pos: p, xp: 0.0, pulled: false, kind: Pick::Coin(3) });
                }
            }
            self.ev_drops(at, golden, thief);
        }
    }

    fn collect(&mut self) {
        let pp = self.player.pos;
        let mag = self.player.magnet * (1.0 + 0.30 * self.player.n("mag")) * (1.0 + self.player.it("magnet")) * if self.player.has_power(2) { 4.0 } else { 1.0 };
        let mut got = 0.0;
        let mut picks = vec![];
        // Dentro del imán, las gemas vuelan hacia el jugador; al tocarle, se cogen.
        self.gems.retain_mut(|g| {
            let d = pp.sub(g.pos);
            let l = d.len();
            if l < PLAYER_R + 8.0 {
                if g.kind == Pick::Xp {
                    got += g.xp;
                } else {
                    picks.push(g.kind);
                }
                return false;
            }
            if l < mag || g.pulled {
                g.pos = g.pos.add_scaled(d.norm(), (GEM_FLY * DT).min(l));
            }
            true
        });
        for k in picks {
            self.pick_up(k);
        }
        let p = &mut self.player;
        p.xp += got * p.xp_mul();
        while p.xp >= p.xp_next {
            p.xp -= p.xp_next;
            p.level += 1;
            p.xp_next = xp_for(p.level);
            self.pending_levels += 1;
        }
    }

    /// Hasta tres cartas (levelup.js): ataques nuevos de su tipo (si le queda hueco, peso 10, como mucho 6 de ellos),
    /// mejoras de los que tiene (peso 8) y pasivas (peso 4, o 7 si ya no puede aprender), hasta 4 distintas y su tope.
    fn make_offer(&mut self) -> Offer {
        let mut all: Vec<(Card, f32)> = vec![];
        let can_learn = self.player.moves.len() < MAX_MOVES;
        if can_learn {
            let mut news: Vec<String> = self
                .my_pool()
                .into_iter()
                .filter(|id| self.datos.mv(id).is_some_and(|m| ataques::FAMILIES.contains(&m.kind.as_str()) && !m.lvls.is_empty()))
                .filter(|id| !self.player.moves.iter().any(|o| &o.id == id) && !self.banned.contains(id))
                .collect();
            for _ in 0..6 {
                if news.is_empty() {
                    break;
                }
                let id = news.swap_remove(self.rng.below(news.len()));
                all.push((Card::New(id), 10.0));
            }
        }
        for i in 0..self.player.moves.len() {
            let o = &self.player.moves[i];
            if self.datos.mv(&o.id).is_some_and(|m| o.lvl < m.max_lvl) {
                let r = self.roll_rarity();
                all.push((Card::Up(i, r), 8.0));
            }
        }
        // Evoluciones: al máximo y con la pasiva que pide a la mitad de su tope (levelup.js evoLvl), peso 40.
        for i in 0..self.player.moves.len() {
            if self.can_evolve(i) {
                all.push((Card::Evo(i), 40.0));
            }
        }
        let full = self.player.pass.len() >= MAX_PASSIVES;
        for p in &PASSIVES {
            let n = self.player.taken(p.id);
            let has = n > 0;
            let room = self.val_room(p.id);
            // (Réplica de Mejoras ya pone una de las 4: cardMax.)
            let max = if p.id == "amt" { p.max.saturating_sub(self.player.amt0 as u32) } else { p.max };
            if (self.player.nocap || n < max) && room > 1e-6 && (has || !full) && !self.banned_st.contains(&p.id) {
                let r = self.roll_rarity();
                let x = CARD_MULT[r as usize].min(room);
                all.push((Card::Stat(p.id, r, x), if can_learn { 4.0 } else { 7.0 }));
            }
        }
        let mut cards = vec![];
        while cards.len() < 3 && !all.is_empty() {
            let total: f32 = all.iter().map(|(_, w)| w).sum();
            let mut pick = self.rng.next_f32() * total;
            let mut k = all.len() - 1;
            for (j, (_, w)) in all.iter().enumerate() {
                if pick < *w {
                    k = j;
                    break;
                }
                pick -= w;
            }
            cards.push(all.swap_remove(k).0);
        }
        if cards.is_empty() {
            cards.push(Card::Heal);
        }
        Offer { cards, sel: 0, lvl: true }
    }

    /// Cambios que quedan: 1 gratis + los de Mejoras (run-ui.js rerollsLeft).
    pub fn rerolls_left(&self) -> u32 {
        (1 + self.player.rerolls0).saturating_sub(self.rerolls)
    }
    pub fn discards_left(&self) -> u32 {
        DISCARDS.saturating_sub(self.discards)
    }
    /// ¿Se puede descartar? Los ataques nuevos y las pasivas que aún no llevas (levelup.js canDiscard).
    pub fn can_discard(&self, c: &Card) -> bool {
        match c {
            Card::New(_) => true,
            Card::Stat(id, ..) => self.player.taken(id) == 0,
            _ => false,
        }
    }

    /// Cambiar las cartas y descartar (2.0, bloque 1): → true si se ha usado la pulsación.
    fn lvl_extras(&mut self, input: Input) -> bool {
        if input.reroll && self.rerolls_left() > 0 {
            self.rerolls += 1;
            self.discarding = false;
            self.offer = Some(self.make_offer());
            self.sounds.push(crate::audio::Sfx::new("select"));
            return true;
        }
        if input.discard && self.discards_left() > 0 {
            self.discarding = !self.discarding;
            self.sounds.push(crate::audio::Sfx::new("select"));
            return true;
        }
        if self.discarding && input.confirm {
            let o = self.offer.as_ref().unwrap();
            let c = o.cards[o.sel].clone();
            if !self.can_discard(&c) {
                self.sounds.push(crate::audio::Sfx::new("error"));
                return true;
            }
            match c {
                Card::New(id) => self.banned.push(id),
                Card::Stat(id, ..) => self.banned_st.push(id),
                _ => {}
            }
            self.discards += 1;
            self.discarding = false;
            self.offer = Some(self.make_offer());
            self.sounds.push(crate::audio::Sfx::new("click"));
            return true;
        }
        false
    }

    fn choose(&mut self, input: Input) {
        if self.offer.as_ref().is_some_and(|o| o.lvl) && self.lvl_extras(input) {
            return;
        }
        let Some(o) = self.offer.as_mut() else { return };
        let n = o.cards.len();
        if input.up {
            o.sel = (o.sel + n - 1) % n;
        }
        if input.down {
            o.sel = (o.sel + 1) % n;
        }
        if !input.confirm {
            return;
        }
        let card = o.cards[o.sel].clone();
        self.offer = None;
        match card {
            Card::New(id) => self.player.moves.push(OwnedMove { id, lvl: 1, cd: 0.0, charges: 0, evolved: false, rr: vec![], pp: 0 }),
            Card::Up(i, r) => {
                let o = &mut self.player.moves[i];
                if r > 0 || !o.rr.is_empty() {
                    o.rr.resize(o.lvl as usize - 1, 0);
                    o.rr.push(r);
                }
                o.lvl += 1;
            }
            Card::Evo(i) => {
                self.player.moves[i].evolved = true;
                let id = self.player.moves[i].id.clone();
                self.log.evolves.push(id);
            }
            Card::Stat(id, _, x) => {
                let p = &mut self.player;
                let v = p.n(id) - if id == "amt" { p.amt0 } else { 0.0 } + x;
                match p.pval.iter_mut().find(|(k, _)| *k == id) {
                    Some((_, n)) => *n = (v * 100.0).round() / 100.0,
                    None => p.pval.push((id, (v * 100.0).round() / 100.0)),
                }
                match p.pass.iter_mut().find(|(k, _)| *k == id) {
                    Some((_, n)) => *n += 1,
                    None => p.pass.push((id, 1)),
                }
                if id == "hp" {
                    let hp = (20.0 * x).round();
                    p.hp_max += hp;
                    p.hp = (p.hp + hp).min(p.hp_max);
                }
            }
            Card::Heal => self.heal_player(self.player.hp_max * 0.2),
            Card::Item(slot, k, r) => self.equip_at(slot, k, r),
            Card::Keep => {}
            Card::Fuse(a, b) => self.fuse(a, b),
            Card::Enc(c) => self.enc_choose(c),
            Card::Mega(id) => {
                self.mega_use(Some(id));
            }
            Card::ZType(t) => self.z_choose(&t),
            Card::Over => {
                if self.player.can_over_fuse() {
                    self.player.over += 1;
                    self.player.bonds -= 1;
                }
            }
        }
    }

    /// Título y texto de una carta (`en` = en inglés si hay traducción).
    /// ¿Puede evolucionar ya el ataque i? Al máximo, sin evolucionar y con su pasiva a la mitad de su tope.
    /// Rareza de una carta (G.Rarity.roll con suerte 0: 55/30/12/3).
    fn roll_rarity(&mut self) -> u8 {
        self.roll_rar()
    }

    /// Valor que le queda a la pasiva `id` hasta su tope (VAL_K veces su tope de cartas; Réplica: el tope de cantidad).
    fn val_room(&self, id: &str) -> f32 {
        if id == "amt" {
            return (self.datos.extra_max - self.player.n("amt")).max(0.0);
        }
        match passive(id) {
            Some(p) if p.max > 0 && !self.player.nocap => (p.max as f32 * VAL_K - self.player.n(id)).max(0.0),
            _ => f32::INFINITY,
        }
    }

    pub fn can_evolve(&self, i: usize) -> bool {
        let Some(o) = self.player.moves.get(i) else { return false };
        let Some(m) = self.datos.mv(&o.id) else { return false };
        let Some(e) = m.evo.as_ref() else { return false };
        let need = passive(&e.needs).map(|p| p.max.div_ceil(2)).unwrap_or(1);
        !o.evolved && o.lvl >= m.max_lvl && self.player.taken(&e.needs) >= need
    }

    /// Nombre del ataque i (el de su evolución si ya ha evolucionado).
    pub fn move_name(&self, i: usize, en: bool) -> String {
        let o = &self.player.moves[i];
        let Some(m) = self.datos.mv(&o.id) else { return o.id.clone() };
        let n = match (&m.evo, o.evolved) {
            (Some(e), true) => &e.name,
            _ => &m.name,
        };
        self.datos.tr(n, en).to_string()
    }

    pub fn card_text(&self, c: &Card, en: bool) -> (String, String) {
        let d = &self.datos;
        match c {
            Card::Enc(e) => self.enc_card_text(e, en),
            Card::Mega(id) => self.mega_card_text(*id, en),
            Card::ZType(t) => self.z_card_text(t, en),
            Card::New(id) => {
                let m = d.mv(id).unwrap();
                (format!("{} ({})", d.tr(&m.name, en), if en { "new" } else { "nuevo" }), d.tr(&m.desc, en).to_string())
            }
            Card::Up(i, r) => {
                let o = &self.player.moves[*i];
                let m = d.mv(&o.id).unwrap();
                let up = m.ups.get(o.lvl as usize - 1).map(String::as_str).unwrap_or("");
                let mut t = d.tr(up, en).to_string();
                if *r > 0 {
                    let num = m.up_m.get(o.lvl as usize - 1).is_some_and(|um| scale_up(d, um, CARD_MULT[*r as usize]).1);
                    t = format!("{t}  ({})", rarity_text(*r, num, CARD_MULT[*r as usize], en));
                }
                (format!("{}  Nv.{} > {}", d.tr(&m.name, en), o.lvl, o.lvl + 1), t)
            }
            Card::Stat(id, _, x) => {
                let p = passive(id).unwrap();
                let n = self.player.taken(id);
                let mut t = d.tr(p.desc, en).to_string();
                if *x > 1.0 + 1e-6 {
                    t = format!("{t}  ({})", rarity_text(1, true, *x, en));
                }
                (format!("{}  {}/{}", d.tr(p.title, en), n + 1, p.max), t)
            }
            Card::Evo(i) => {
                let o = &self.player.moves[*i];
                let m = d.mv(&o.id).unwrap();
                let e = m.evo.as_ref().unwrap();
                (format!("{} → {}", d.tr(&m.name, en), d.tr(&e.name, en)), d.tr(&e.text, en).to_string())
            }
            Card::Heal => (d.tr("Curarte un poco", en).to_string(), d.tr("Recupera el 20% de tu vida ahora mismo.", en).to_string()),
            Card::Item(slot, k, r) => {
                let (t, x) = self.item_text(*k, *r, en);
                let old = self.player.items.get(*slot).map(|i| d.tr(i.name(), en).to_string()).unwrap_or_default();
                (t, if en { format!("{x}  (instead of {old})") } else { format!("{x}  (en vez de {old})") })
            }
            Card::Fuse(a, b) => {
                let nm = |i: usize| if i < self.player.moves.len() { self.move_name(i, en) } else { String::new() };
                if *b == usize::MAX {
                    let g: Vec<String> = self.player.slots.iter().find(|s| s.len() > 1).map(|s| s.iter().map(|&i| nm(i)).collect()).unwrap_or_default();
                    let g = g.join(" + ");
                    if en { (format!("Bond: {} + {g}", nm(*a)), format!("It will be cast at the same time as {g}.")) } else { (format!("Vínculo: {} + {g}", nm(*a)), format!("Se lanzará a la vez que {g}.")) }
                } else if en {
                    (format!("Bond: {} + {}", nm(*a), nm(*b)), "Both in one slot: they are cast at the same time.".into())
                } else {
                    (format!("Vínculo: {} + {}", nm(*a), nm(*b)), "Los dos en un hueco: se lanzan a la vez.".into())
                }
            }
            Card::Over => {
                let n = self.player.over;
                if en { (format!("Overfusion {}/{}", n + 1, huecos::OVER_MAX), "+8% damage to your 4 fused moves.".into()) } else { (format!("Sobrefusión {}/{}", n + 1, huecos::OVER_MAX), "+8 % de daño a tus 4 ataques fusionados.".into()) }
            }
            Card::Keep => {
                let old = self.player.items.first().map(|i| d.tr(i.name(), en).to_string()).unwrap_or_default();
                if en { (format!("Keep {old}"), "Leave the new one on the ground.".into()) } else { (format!("Quedarte con {old}"), "Dejas el nuevo en el suelo.".into()) }
            }
        }
    }
}

#[cfg(test)]
pub(crate) use tests::foe as tests_foe;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::datos;

    fn nueva(seed: u32) -> World {
        World::new(seed, Rc::new(datos::real()), 25)
    }

    pub(crate) fn foe(x: f32, hp: f32, speed: f32) -> Enemy {
        Enemy {
            id: 9999,
            pos: V2::new(x, 0.0),
            face: V2::default(),
            hp,
            hp_max: hp,
            speed,
            dex: 19,
            dmg: 5.0,
            xp: 1.0,
            flash: 0.0,
            types: vec!["normal".into()],
            ranged: false,
            shot_dmg: 0.0,
            shot_cd: 1.0,
            range: 0.0,
            cd: 0.0,
            physical: true,
            touch_cd: 0.0,
            boss: false,
            legend: false,
            judge: false,
            elite: false,
            champ: false,
            r: ENEMY_R,
            def_k: 1.0,
            hit_t0: None,
            dmg_in: 0.0,
            st: Status::default(),
            taken_ph: 1.0,
            taken_sp: 1.0,
            kv: V2::default(),
            bs: None,
            ai: None,
            fa: FoeAi::default(),
            sts: None,
        }
    }

    fn quieto() -> Input {
        Input::default()
    }

    #[test]
    fn curva_de_experiencia_de_la_web() {
        // Player.xpFor(1) = floor((8 + 6 + 1.6) * 4) = 62.
        assert_eq!(xp_for(1), 62.0);
        let base = ((8.0 + 60.0 + 10f64.powf(1.75) * 1.6) * 4.0f64).floor();
        assert_eq!(xp_for(10), (base * 3.0).floor() as f32);
    }

    #[test]
    fn empieza_con_su_ataque() {
        let w = nueva(1);
        assert_eq!(w.player.moves.len(), 1);
        assert_eq!(w.player.moves[0].id, "thunder-shock");
        // (Empieza de Pichu, la primera fase de Pikachu.)
        assert_eq!(w.player.hp_max, w.datos.poke(172).unwrap().hp);
    }

    #[test]
    fn misma_semilla_misma_partida() {
        let mut a = nueva(7);
        let mut b = nueva(7);
        for i in 0..3600 {
            let mv = V2::new(((i / 120) % 3) as f32 - 1.0, 0.0);
            let inp = Input { mv, confirm: i % 30 == 0, ..quieto() };
            a.step(inp);
            b.step(inp);
        }
        assert_eq!(a.kills, b.kills);
        assert_eq!(a.player.pos, b.player.pos);
        assert_eq!(a.enemies.len(), b.enemies.len());
        assert_eq!(a.player.level, b.player.level);
    }

    #[test]
    fn los_enemigos_persiguen_y_hacen_dano() {
        let mut w = nueva(1);
        w.player.moves.clear(); // sin atacar
        for _ in 0..60 * 30 {
            w.step(quieto());
        }
        assert!(w.player.hp < w.player.hp_max, "nadie llegó a tocar al jugador");
    }

    #[test]
    fn el_ataque_mata_y_da_experiencia() {
        let mut w = nueva(3);
        w.spawn_off = true;
        w.enemies.push(foe(100.0, 10.0, 0.0));
        for _ in 0..60 {
            w.step(quieto());
        }
        assert_eq!(w.kills, 1);
        assert_eq!(w.gems.len(), 1);
        for _ in 0..90 {
            w.step(Input { mv: V2::new(1.0, 0.0), ..quieto() });
        }
        assert_eq!(w.player.xp, 1.0);
    }

    #[test]
    fn el_tipo_cuenta() {
        // Impactrueno contra Tierra (×0) no hace nada; contra Agua (×2) el doble.
        let mut w = nueva(4);
        w.spawn_off = true;
        let mut a = foe(100.0, 1000.0, 0.0);
        a.types = vec!["ground".into()];
        w.enemies.push(a);
        for _ in 0..120 {
            w.step(quieto());
        }
        assert_eq!(w.enemies[0].hp, 1000.0);
        w.enemies[0].types = vec!["water".into()];
        w.shots.clear();
        w.player.moves[0].cd = 0.0;
        let st = w.move_stats(0).unwrap();
        let one = st.dmg * w.atk_for("special") * 2.0;
        for _ in 0..20 {
            w.step(quieto());
        }
        let lost = 1000.0 - w.enemies[0].hp;
        // (El zigzag puede darle con su arco, a mitad de daño, en vez del disparo.)
        assert!((lost - one).abs() < 0.01 || (lost - one * 0.5).abs() < 0.01, "perdió {lost}, un golpe ×2 = {one}");
    }

    #[test]
    fn sube_de_nivel_y_elige_carta() {
        let mut w = nueva(5);
        w.spawn_off = true;
        w.gems.push(Gem { pos: V2::default(), xp: xp_for(1), pulled: false, kind: Pick::Xp });
        w.step(quieto());
        assert_eq!(w.player.level, 2);
        let o = w.offer.clone().expect("sin cartas");
        assert!(!o.cards.is_empty() && o.cards.len() <= 3);
        // La partida espera mientras hay cartas.
        let t = w.time;
        w.step(quieto());
        assert_eq!(w.time, t);
        let (title, text) = w.card_text(&o.cards[0], false);
        assert!(!title.is_empty() && !text.is_empty());
        w.step(Input { confirm: true, ..quieto() });
        assert!(w.offer.is_none());
        assert!(w.player.moves.len() == 2 || w.player.moves[0].lvl == 2 || !w.player.pass.is_empty(), "la carta no hizo nada");
    }

    #[test]
    fn los_de_distancia_disparan() {
        let mut w = nueva(6);
        w.spawn_off = true;
        w.player.moves.clear();
        let mut e = foe(150.0, 100.0, 40.0);
        e.ranged = true;
        e.fa.behavior = "ranged".into();
        e.range = 200.0;
        e.shot_dmg = 7.0;
        e.shot_cd = 1.0;
        w.enemies.push(e);
        for _ in 0..60 * 3 {
            w.step(quieto());
        }
        assert!(w.enemies[0].pos.len() > 100.0, "se acercó demasiado");
        assert!(w.player.hp < w.player.hp_max, "no le dio ningún disparo");
    }

    #[test]
    fn se_acaba_y_se_reinicia() {
        let mut w = nueva(9);
        w.player.hp = 0.0;
        w.step(quieto());
        assert!(w.over);
        w.step(Input { confirm: true, ..quieto() });
        assert!(!w.over);
        assert_eq!(w.player.hp, w.player.hp_max);
        assert_eq!(w.chosen, 25);
        assert_eq!(w.player.dex, 172);
    }

    #[test]
    fn enemigos_de_la_web() {
        let mut w = nueva(2);
        for _ in 0..60 * 5 {
            w.step(quieto());
        }
        assert!(!w.enemies.is_empty());
        let first: Vec<u32> = w.datos.cast_at(0.0).iter().map(|f| f.dex).collect();
        assert!(w.enemies.iter().all(|e| first.contains(&e.dex)), "salió alguno que no está en la lista del principio");
    }

    #[test]
    fn una_partida_de_5_minutos_avanza() {
        // Pikachu dando vueltas (huye en círculo, como el bot sencillo) y eligiendo siempre la primera carta.
        let mut w = nueva(12);
        for i in 0..60 * 300 {
            let a = i as f32 / 60.0 * 0.6;
            w.step(Input { confirm: i % 10 == 0, mv: V2::new(-a.sin(), a.cos()), ..quieto() });
            if w.over {
                break;
            }
        }
        eprintln!("t {:.0} s, nivel {}, KO {}, xp {:.0}/{:.0}, gemas {}, fin {}", w.time, w.player.level, w.kills, w.player.xp, w.player.xp_next, w.gems.len(), w.over);
        // Sin mejoras ni bot de verdad cae pronto (en la web, sin mejoras, la primera caída es ~2,5 min con el bot).
        assert!(w.time > 45.0, "cayó a los {:.0} s", w.time);
        assert!(w.player.level >= 2, "nivel {}", w.player.level);
        assert!(w.kills > 20, "{} KO", w.kills);
    }

    #[test]
    fn la_partida_suena() {
        // Disparos, golpes, caídas y el aviso del bioma salen como sonidos; el juego no los vacía (lo hace win.rs).
        let mut w = nueva(21);
        w.god = true;
        let mut got = std::collections::HashSet::new();
        for k in 0..60 * 30 {
            w.step(if k % 60 == 0 { Input { confirm: true, ..quieto() } } else { quieto() });
            for x in w.sounds.drain(..) {
                got.insert(x.name);
            }
        }
        for n in ["shot", "hit", "faint"] {
            assert!(got.contains(n), "no sonó {n}: {got:?}");
        }
    }

    #[test]
    fn ritmo_de_la_horda_como_la_web() {
        // En los primeros 40 s salen ∫ rate(t) dt enemigos (aún sin llegar al tope de vivos).
        let mut w = nueva(13);
        w.waves.surge_t = 1e9; // (sin la marea del segundo 32: aquí se mide el goteo)
        w.player.moves.clear();
        w.player.hp_max = 1e9;
        w.player.hp = 1e9;
        for _ in 0..60 * 40 {
            w.step(quieto());
        }
        let born = w.next_id - 1;
        let want: f32 = (0..40).map(|s| w.datos.curve_at(s as f32 + 0.5).rate).sum();
        assert!((born as f32 - want).abs() <= 2.0, "salieron {born}, la web: {want:.1}");
        // Y luego no pasa del tope.
        for _ in 0..60 * 60 {
            w.step(quieto());
        }
        assert!(w.enemies.len() as f32 <= w.datos.curve_at(w.time).cap + 1.0, "{} vivos", w.enemies.len());
    }

    #[test]
    fn el_primer_jefe_sale_a_su_hora() {
        let mut w = nueva(14);
        w.player.hp_max = 1e9;
        w.player.hp = 1e9;
        w.player.moves.clear();
        let b0 = w.datos.bosses[0].clone();
        while w.time < b0.at - 1.0 {
            w.step(quieto());
            assert!(!w.over, "cayó antes del jefe");
        }
        assert!(!w.boss_alive());
        for _ in 0..120 {
            w.step(quieto());
        }
        let b = w.enemies.iter().find(|e| e.boss).expect("no salió el jefe");
        assert_eq!(b.dex, b0.foe.dex);
        assert!(b.hp_max >= b0.foe.hp);
        assert_eq!(w.banner.as_ref().map(|b| b.0.clone()), Some(Banner::Boss(b0.foe.name.clone())));
    }

    #[test]
    fn rareza_agranda_la_mejora() {
        let d = Rc::new(datos::real());
        let mut w = World::new(15, d.clone(), 4);
        // Placaje: la mejora 1 es «+47 % daño» (dmg ×1,47): legendaria → ×1,94.
        w.player.moves = vec![OwnedMove { id: "tackle".into(), lvl: 2, cd: 0.0, charges: 0, evolved: false, rr: vec![], pp: 0 }];
        let a = w.baked(0).unwrap().dmg;
        w.player.moves[0].rr = vec![3];
        let b = w.baked(0).unwrap().dmg;
        assert!((b / a - 1.94 / 1.47).abs() < 1e-3, "{a} {b}");
        // «+1 proyectil» legendario suma 2; «−25 % recarga» épico da −37,5 %.
        let up = |m: &[(&str, f32)], r| up_mods(&d, &m.iter().map(|(k, v)| (k.to_string(), *v)).collect::<Vec<_>>(), r);
        assert_eq!(up(&[("count", 1.0)], 3), vec![("count".to_string(), 2.0)]);
        assert_eq!(up(&[("cd", 0.75)], 2), vec![("cd".to_string(), 0.625)]);
        // Sin números (sólo la forma): daño de más.
        assert_eq!(up(&[("spread", 1.2)], 1).iter().find(|(k, _)| k == "dmg").unwrap().1, 1.03);
    }

    #[test]
    fn pasiva_con_rareza_cuenta_valor() {
        let d = Rc::new(datos::real());
        let mut w = World::new(15, d, 4);
        w.offer = Some(Offer { cards: vec![Card::Stat("atk", 3, 2.0)], sel: 0, lvl: false });
        w.choose(Input { confirm: true, ..Default::default() });
        assert_eq!(w.player.taken("atk"), 1);
        assert!((w.player.atk_mul() - 1.2).abs() < 1e-4);
        // Tope de valor: 10 cartas × 2.
        w.player.pval = vec![("atk", 19.5)];
        assert!((w.val_room("atk") - 0.5).abs() < 1e-4);
    }

    #[test]
    fn ascuas_quema() {
        // Charmander (Ascuas: burn 1): el enemigo sigue perdiendo vida tras el golpe.
        let d = Rc::new(datos::real());
        let mut w = World::new(15, d.clone(), 4);
        assert_eq!(w.player.moves[0].id, "ember");
        w.spawn_off = true;
        w.enemies.push(foe(100.0, 5000.0, 0.0));
        for _ in 0..40 {
            w.step(quieto());
        }
        assert!(w.enemies[0].st.burn > 0.0, "no quemó");
        w.player.moves.clear();
        w.shots.clear();
        let hp = w.enemies[0].hp;
        for _ in 0..60 {
            w.step(quieto());
        }
        assert!(w.enemies[0].hp < hp, "la quemadura no hizo daño");
    }

    #[test]
    fn ralentizar_y_aturdir() {
        let mut e = foe(0.0, 100.0, 50.0);
        let st = MoveStats { slow: 0.5, stun: 1.0, ..Default::default() };
        hit_enemy(&mut e, 1.0, 0.0, &st);
        assert_eq!(e.st.slow, 0.5);
        assert_eq!(e.st.stun_t, 1.0);
        let mut b = foe(0.0, 100.0, 50.0);
        b.boss = true;
        hit_enemy(&mut b, 1.0, 0.0, &st);
        assert!((b.st.stun_t - 0.35).abs() < 1e-6);
        // Un aturdido no se mueve.
        let mut w = nueva(16);
        w.spawn_off = true;
        w.player.moves.clear();
        e.pos = V2::new(200.0, 0.0);
        w.enemies.push(e);
        w.step(quieto());
        assert_eq!(w.enemies[0].pos.x, 200.0);
    }

    #[test]
    fn pasivas() {
        let mut w = nueva(17);
        w.spawn_off = true;
        // Potencia ×3 = +30 % de daño; Coraza ×2 = 12 % menos; Imán: recoge desde más lejos.
        for id in ["atk", "atk", "atk", "def", "def", "hp"] {
            w.offer = Some(Offer { cards: vec![Card::Stat(id, 0, 1.0)], sel: 0, lvl: false });
            w.step(Input { confirm: true, ..quieto() });
        }
        assert!((w.player.atk_mul() - 1.3).abs() < 1e-5);
        assert!((w.player.dmg_reduce() - 0.12).abs() < 1e-5);
        assert_eq!(w.player.hp_max, w.datos.poke(172).unwrap().hp + 20.0);
        assert_eq!(w.player.pass.len(), 3);
        w.gems.push(Gem { pos: V2::new(70.0, 0.0), xp: 1.0, pulled: false, kind: Pick::Xp });
        for _ in 0..30 {
            w.step(quieto());
        }
        assert!(w.gems.is_empty(), "el imán no la trajo");
        // Con 4 pasivas distintas ya no salen nuevas.
        for id in ["mag"] {
            w.offer = Some(Offer { cards: vec![Card::Stat(id, 0, 1.0)], sel: 0, lvl: false });
            w.step(Input { confirm: true, ..quieto() });
        }
        for _ in 0..50 {
            let o = w.make_offer();
            for c in &o.cards {
                if let Card::Stat(id, ..) = c {
                    assert!(w.player.n(id) > 0.0, "salió una pasiva nueva ({id}) con los 4 huecos llenos");
                }
            }
        }
        let (t, _) = w.card_text(&Card::Stat("atk", 0, 1.0), true);
        assert!(t.starts_with("Power") || t.contains("4/10"), "{t}");
    }

    #[test]
    fn cambiar_y_descartar_cartas() {
        let mut w = World::new(5, Rc::new(datos::real()), 25);
        w.offer = Some(w.make_offer());
        assert_eq!((w.rerolls_left(), w.discards_left()), (1, DISCARDS));
        w.step(Input { reroll: true, ..quieto() });
        assert!(w.offer.as_ref().is_some_and(|o| o.lvl), "sigue con cartas nuevas");
        assert_eq!(w.rerolls_left(), 0);
        w.step(Input { reroll: true, ..quieto() });
        assert_eq!(w.rerolls, 1, "no quedan cambios");
        // Descartar un ataque nuevo: no vuelve a salir.
        let mut o = w.make_offer();
        o.cards[0] = Card::New("ember".into());
        o.sel = 0;
        w.offer = Some(o);
        w.step(Input { discard: true, ..quieto() });
        assert!(w.discarding);
        w.step(Input { confirm: true, ..quieto() });
        assert_eq!(w.banned, vec!["ember".to_string()]);
        assert!(w.offer.is_some(), "las cartas se cambian");
        for _ in 0..40 {
            assert!(!w.make_offer().cards.iter().any(|c| matches!(c, Card::New(id) if id == "ember")));
        }
        // Las Mejoras dan más cambios.
        w.player.rerolls0 = 2;
        assert_eq!(w.rerolls_left(), 2);
    }

    #[test]
    fn rinde_con_400_enemigos() {
        let mut w = nueva(11);
        for i in 0..400 {
            let a = i as f32 * 0.1;
            w.enemies.push(Enemy { id: i, pos: V2::new(a.cos() * 300.0, a.sin() * 300.0), ..foe(0.0, 1e9, 40.0) });
        }
        w.spawn_off = true;
        {
        }
        w.player.hp_max = 1e9;
        w.player.hp = 1e9;
        let t = std::time::Instant::now();
        for _ in 0..600 {
            w.step(Input { confirm: true, ..quieto() });
        }
        let ms = t.elapsed().as_secs_f64() * 1000.0 / 600.0;
        eprintln!("400 enemigos: {ms:.3} ms por paso");
        assert!(ms < 8.0, "{ms} ms por paso");
    }
}
