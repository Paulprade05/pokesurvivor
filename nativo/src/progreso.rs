//! Misiones y logros (systems/progress.js, data/missions.js, data/achievements.js).
//! Lo de la partida se apunta en `RunLog` (sin tocar el guardado mientras se juega) y se cobra al acabar,
//! como si llegaran los avisos de la web uno a uno: kill, chest, item, evolve, rift, judge y runEnd.
//! Misiones: 3 diarias + 2 semanales, sorteadas con la fecha de España y `save.created` (mismos números que la web).
//! Los premios de las misiones se recogen a mano; los logros se dan solos.

use serde_json::{json, Value};
use std::collections::HashMap;

use crate::datos::Datos;
use crate::guardado::{now_ms, Save};

/// Lo que ha pasado en una partida (para misiones, logros y estadísticas).
#[derive(Clone, Debug, Default)]
pub struct RunLog {
    pub kills: u32,
    pub kills_t: HashMap<String, u32>,
    pub bosses: u32,
    /// Jefes del calendario a partir del minuto 12 (BIG_MIN).
    pub big: u32,
    pub legends: Vec<u32>,
    pub chests: u32,
    pub items: Vec<String>,
    pub evolves: Vec<String>,
    pub rifts: Vec<String>,
    pub judge: bool,
    /// Megaevoluciones (stats.megas).
    pub megas: u32,
}

pub const BIG_MIN: f32 = 12.0;
pub const TYPES: [&str; 18] = ["normal", "fire", "water", "grass", "electric", "ice", "fighting", "poison", "ground", "flying", "psychic", "bug", "rock", "ghost", "dragon", "dark", "steel", "fairy"];

/// Premio: (tickets, tickets ×10, monedas).
pub type Reward = (u32, u32, u32);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ev {
    Kill,
    KillType,
    Boss,
    Big,
    Chest,
    Item,
    Evolve,
    Rift,
    Judge,
    Survive,
    Level,
    Coins,
    PlayType,
    DailyDone,
}

/// (id, qué la hace avanzar, metas, premio).
pub type MDef = (&'static str, Ev, &'static [u32], Reward);

pub const DAILY: [MDef; 11] = [
    ("kill", Ev::Kill, &[300, 500, 800], (2, 0, 150)),
    ("killType", Ev::KillType, &[30, 50, 80], (2, 0, 200)),
    ("survive", Ev::Survive, &[5, 7, 9], (3, 0, 200)),
    ("level", Ev::Level, &[8, 12, 15], (2, 0, 200)),
    ("boss", Ev::Boss, &[1, 2], (3, 0, 250)),
    ("bossBig", Ev::Big, &[1], (4, 0, 300)),
    ("chest", Ev::Chest, &[1, 2], (2, 0, 200)),
    ("coins", Ev::Coins, &[100, 200, 300], (2, 0, 150)),
    ("playType", Ev::PlayType, &[3], (3, 0, 200)),
    ("item", Ev::Item, &[1], (2, 0, 150)),
    ("evolve", Ev::Evolve, &[1], (3, 0, 250)),
];
pub const WEEKLY: [MDef; 7] = [
    ("wkill", Ev::Kill, &[4000, 6000], (0, 1, 800)),
    ("wrift", Ev::Rift, &[1, 2], (0, 1, 1000)),
    ("wboss", Ev::Boss, &[4, 6], (0, 1, 900)),
    ("wsurvive", Ev::Survive, &[12, 15], (0, 1, 1000)),
    ("wevolve", Ev::Evolve, &[3, 5], (0, 1, 900)),
    ("wjudge", Ev::Judge, &[1], (0, 1, 1200)),
    ("wdaily", Ev::DailyDone, &[8, 12], (0, 1, 800)),
];

pub fn def(id: &str) -> Option<&'static MDef> {
    DAILY.iter().chain(WEEKLY.iter()).find(|d| d.0 == id)
}
fn has_param(ev: Ev) -> bool {
    matches!(ev, Ev::KillType | Ev::PlayType)
}

/// Texto de una misión (es, en).
pub fn text(id: &str, n: u32, t: &str, d: &Datos) -> (String, String) {
    let te = crate::sim::type_label(t, false);
    let tn = crate::sim::type_label(t, true);
    let pl = |one: &str, many: String| if n == 1 { one.to_string() } else { many };
    match id {
        "kill" | "wkill" => (format!("Derrota a {n} Pokémon"), format!("Defeat {n} Pokémon")),
        "killType" => (format!("Derrota a {n} Pokémon de tipo {te}"), format!("Defeat {n} {tn}-type Pokémon")),
        "survive" | "wsurvive" => (format!("Aguanta {n} minutos en una run"), format!("Survive {n} minutes in a run")),
        "level" => (format!("Llega al nivel {n} en una run"), format!("Reach level {n} in a run")),
        "boss" | "wboss" => (pl("Derrota a un jefe", format!("Derrota a {n} jefes")), pl("Defeat a boss", format!("Defeat {n} bosses"))),
        "bossBig" => (format!("Derrota a un jefe a partir del minuto {}", BIG_MIN), format!("Defeat a boss from minute {} on", BIG_MIN)),
        "chest" => (pl("Abre un cofre con candado", format!("Abre {n} cofres con candado")), pl("Open a locked chest", format!("Open {n} locked chests"))),
        "coins" => (format!("Recoge {n} monedas en tus runs"), format!("Collect {n} coins in your runs")),
        "playType" => (format!("Aguanta {n} minutos con un Pokémon de tipo {te}"), format!("Survive {n} minutes with a {tn}-type Pokémon")),
        "item" => ("Encuentra un objeto equipable".into(), "Find a held item".into()),
        "evolve" => ("Evoluciona un movimiento".into(), "Evolve a move".into()),
        "wevolve" => (format!("Evoluciona {n} movimientos"), format!("Evolve {n} moves")),
        "wrift" => (pl("Gana una pelea en una grieta", format!("Gana {n} peleas en grietas")), pl("Win a rift fight", format!("Win {n} rift fights"))),
        "wjudge" => ("Llega a la Sentencia de Arceus".into(), "Reach Arceus's Judgment".into()),
        "wdaily" => (format!("Completa {n} misiones diarias"), format!("Complete {n} daily missions")),
        _ => {
            let _ = d;
            (id.to_string(), id.to_string())
        }
    }
}

// ---------------- fechas de España (ranking.js periodIds) ----------------

fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + if m <= 2 { 1 } else { 0 }, m, d)
}
fn days_from(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = if m > 2 { m - 3 } else { m + 9 } as i64;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}
/// Último domingo del mes, a la 01:00 UTC (cambio de hora europeo), en segundos.
fn last_sunday_1utc(y: i64, m: u32) -> i64 {
    let next = if m == 12 { days_from(y + 1, 1, 1) } else { days_from(y, m + 1, 1) };
    let mut d = next - 1;
    while (d + 4).rem_euclid(7) != 0 {
        d -= 1;
    }
    d * 86400 + 3600
}
/// Fecha de Madrid (y, m, d) de un instante en segundos UTC.
pub fn madrid(secs: i64) -> (i64, u32, u32) {
    let (y, _, _) = civil(secs.div_euclid(86400));
    let summer = secs >= last_sunday_1utc(y, 3) && secs < last_sunday_1utc(y, 10);
    civil((secs + if summer { 7200 } else { 3600 }).div_euclid(86400))
}
/// ("dAAAAMMDD", "wAAAA-SS") de ese instante.
pub fn period_ids(secs: i64) -> (String, String) {
    let (y, m, d) = madrid(secs);
    let days = days_from(y, m, d);
    let wd = (days + 3).rem_euclid(7) + 1; // lunes 1 … domingo 7
    let th = days + 4 - wd;
    let (ty, _, _) = civil(th);
    let week = (th - days_from(ty, 1, 1)) / 7 + 1;
    (format!("d{y}{m:02}{d:02}"), format!("w{ty}-{week:02}"))
}

// ---------------- sorteo ----------------

fn rng(seed: &str) -> crate::sim::encuentros::Mulberry {
    let mut h: u32 = 2166136261;
    for c in seed.encode_utf16() {
        h ^= c as u32;
        h = h.wrapping_mul(16777619);
    }
    crate::sim::encuentros::Mulberry(h)
}

fn pick_set(defs: &[MDef], n: usize, r: &mut crate::sim::encuentros::Mulberry, avoid: &[String]) -> Vec<Value> {
    let mut pool: Vec<&MDef> = defs.iter().filter(|d| !avoid.iter().any(|a| a == d.0)).collect();
    let mut out = vec![];
    while out.len() < n && !pool.is_empty() {
        let d = pool.remove((r.next() * pool.len() as f64) as usize);
        let goal = d.2[(r.next() * d.2.len() as f64) as usize];
        let param = if has_param(d.1) { json!(TYPES[(r.next() * 18.0) as usize]) } else { Value::Null };
        out.push(json!({ "id": d.0, "goal": goal, "param": param, "prog": 0, "claimed": false, "told": false }));
    }
    out
}

fn now_secs() -> i64 {
    (now_ms() / 1000) as i64
}

/// Crea las misiones del día y de la semana si han cambiado (ensure).
pub fn ensure(s: &mut Save, secs: i64) {
    let (d, w) = period_ids(secs);
    let key = crate::mons::js_num(s.0["created"].as_f64().unwrap_or(0.0));
    if !s.0["missions"].is_object() {
        s.0["missions"] = json!({});
    }
    if s.0["missions"]["day"].as_str() != Some(&d) {
        let list = pick_set(&DAILY, 3, &mut rng(&format!("{d}{key}")), &[]);
        let m = &mut s.0["missions"];
        m["day"] = json!(d);
        m["rerolled"] = json!(false);
        m["daily"] = json!(list);
    }
    if s.0["missions"]["week"].as_str() != Some(&w) {
        let list = pick_set(&WEEKLY, 2, &mut rng(&format!("{w}{key}")), &[]);
        let m = &mut s.0["missions"];
        m["week"] = json!(w);
        m["weekly"] = json!(list);
    }
}

/// Una misión: (id, meta, tipo, progreso, recogida).
#[derive(Clone, Debug, PartialEq)]
pub struct Mis {
    pub id: String,
    pub goal: u32,
    pub param: String,
    pub prog: u32,
    pub claimed: bool,
}
impl Mis {
    pub fn done(&self) -> bool {
        self.prog >= self.goal
    }
}
pub fn list(s: &Save, weekly: bool) -> Vec<Mis> {
    let k = if weekly { "weekly" } else { "daily" };
    s.0["missions"][k]
        .as_array()
        .map(|l| {
            l.iter()
                .map(|m| Mis {
                    id: m["id"].as_str().unwrap_or("").into(),
                    goal: m["goal"].as_u64().unwrap_or(1) as u32,
                    param: m["param"].as_str().unwrap_or("").into(),
                    prog: m["prog"].as_f64().unwrap_or(0.0) as u32,
                    claimed: m["claimed"].as_bool().unwrap_or(false),
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Avanza las misiones de un tipo de aviso: `val(misión) → Some(valor)` si cuenta. Devuelve las que se acaban de completar.
fn advance(s: &mut Save, ev: Ev, val: &dyn Fn(&Mis) -> Option<u32>, max: bool) -> Vec<Mis> {
    let mut done = vec![];
    for k in ["daily", "weekly"] {
        let Some(l) = s.0["missions"][k].as_array_mut() else { continue };
        for m in l.iter_mut() {
            let mm = Mis {
                id: m["id"].as_str().unwrap_or("").into(),
                goal: m["goal"].as_u64().unwrap_or(1) as u32,
                param: m["param"].as_str().unwrap_or("").into(),
                prog: m["prog"].as_f64().unwrap_or(0.0) as u32,
                claimed: m["claimed"].as_bool().unwrap_or(false),
            };
            if mm.claimed || mm.done() || def(&mm.id).is_none_or(|d| d.1 != ev) {
                continue;
            }
            let Some(v) = val(&mm) else { continue };
            if v == 0 {
                continue;
            }
            let p = if max { mm.prog.max(v) } else { mm.prog + v };
            m["prog"] = json!(p);
            if p >= mm.goal && !m["told"].as_bool().unwrap_or(false) {
                m["told"] = json!(true);
                done.push(Mis { prog: p, ..mm });
            }
        }
    }
    done
}

fn bump(s: &mut Save, k: &str, n: u32) {
    if !s.0["stats"].is_object() {
        s.0["stats"] = json!({});
    }
    let v = s.0["stats"][k].as_f64().unwrap_or(0.0) + n as f64;
    s.0["stats"][k] = json!(v as u64);
}
fn mark(s: &mut Save, k: &str, id: &str) {
    if !s.0[k].is_object() {
        s.0[k] = json!({});
    }
    if s.0[k][id].is_null() {
        s.0[k][id] = json!(now_ms());
    }
}

/// Lo de la partida, al acabar (los avisos de la web en su orden): misiones completadas y logros nuevos.
pub fn apply_run(s: &mut Save, d: &Datos, log: &RunLog, secs: u32, level: u32, coins: u32, types: &[String]) -> (Vec<Mis>, Vec<&'static str>) {
    ensure(s, now_secs());
    let mut done = vec![];
    // kill (con tipo, jefe y legendario), chest, item, evolve, rift, judge.
    bump(s, "bossesTotal", log.bosses);
    for &l in &log.legends {
        mark(s, "legends", &l.to_string());
    }
    done.extend(advance(s, Ev::Kill, &|_| Some(log.kills), false));
    done.extend(advance(s, Ev::KillType, &|m| Some(*log.kills_t.get(&m.param).unwrap_or(&0)), false));
    done.extend(advance(s, Ev::Boss, &|_| Some(log.bosses), false));
    done.extend(advance(s, Ev::Big, &|_| Some(log.big), false));
    done.extend(advance(s, Ev::Chest, &|_| Some(log.chests), false));
    for it in &log.items {
        mark(s, "itemsFound", it);
    }
    done.extend(advance(s, Ev::Item, &|_| Some(log.items.len() as u32), false));
    bump(s, "evolutions", log.evolves.len() as u32);
    if log.megas > 0 {
        bump(s, "megas", log.megas);
    }
    for m in &log.evolves {
        mark(s, "evoMoves", m);
    }
    done.extend(advance(s, Ev::Evolve, &|_| Some(log.evolves.len() as u32), false));
    bump(s, "riftWins", log.rifts.len() as u32);
    for t in &log.rifts {
        mark(s, "arenas", t);
    }
    done.extend(advance(s, Ev::Rift, &|_| Some(log.rifts.len() as u32), false));
    done.extend(advance(s, Ev::Judge, &|_| Some(log.judge as u32), false));
    // runEnd.
    let mins = secs / 60;
    done.extend(advance(s, Ev::Survive, &|_| Some(mins), true));
    done.extend(advance(s, Ev::Level, &|_| Some(level), true));
    done.extend(advance(s, Ev::Coins, &|_| Some(coins), false));
    done.extend(advance(s, Ev::PlayType, &|m| types.contains(&m.param).then_some(mins), true));
    let ach = check_ach(s, d);
    (done, ach)
}

fn grant(s: &mut Save, r: Reward) {
    s.add_tickets(r.0 as i64, r.1 as i64);
    s.0["coins"] = json!(s.coins() as u64 + r.2 as u64);
}

/// Recoge el premio de la misión i (claim) → false si no se puede.
pub fn claim(s: &mut Save, d: &Datos, i: usize, weekly: bool) -> bool {
    let l = list(s, weekly);
    let Some(m) = l.get(i) else { return false };
    if m.claimed || !m.done() {
        return false;
    }
    let k = if weekly { "weekly" } else { "daily" };
    s.0["missions"][k][i]["claimed"] = json!(true);
    if let Some(df) = def(&m.id) {
        grant(s, df.3);
    }
    bump(s, "missionsDone", 1);
    if !weekly {
        advance(s, Ev::DailyDone, &|_| Some(1), false);
    }
    check_ach(s, d);
    true
}

/// Cambia una diaria sin recoger por otra (una vez al día).
pub fn reroll(s: &mut Save, i: usize) -> bool {
    ensure(s, now_secs());
    let l = list(s, false);
    if s.0["missions"]["rerolled"].as_bool().unwrap_or(false) || l.get(i).is_none_or(|m| m.claimed) {
        return false;
    }
    let day = s.0["missions"]["day"].as_str().unwrap_or("").to_string();
    let avoid: Vec<String> = l.iter().map(|m| m.id.clone()).collect();
    let n = pick_set(&DAILY, 1, &mut rng(&format!("{day}cambio{}", now_ms())), &avoid);
    let Some(n) = n.into_iter().next() else { return false };
    s.0["missions"]["daily"][i] = n;
    s.0["missions"]["rerolled"] = json!(true);
    true
}

/// Misiones terminadas sin recoger (aviso del menú).
pub fn pending(s: &Save) -> usize {
    list(s, false).iter().chain(list(s, true).iter()).filter(|m| m.done() && !m.claimed).count()
}

// ---------------- logros ----------------

/// (id, medalla 1-3, nombre (es, en), descripción (es, en), premio). El valor y la meta, en `ach_value`.
pub struct Ach {
    pub id: String,
    pub tier: u32,
    pub name: (String, String),
    pub desc: (String, String),
    pub goal: u32,
    pub reward: Reward,
    pub title: Option<(&'static str, &'static str)>,
    pub dex: u32,
}

type A = (&'static str, u32, &'static str, &'static str, &'static str, &'static str, u32, Reward, Option<(&'static str, &'static str)>);
const ACH: [A; 46] = [
    ("own1", 1, "Primer compañero", "First partner", "Ten 1 Pokémon.", "Have 1 Pokémon.", 1, (0, 0, 100), None),
    ("own10", 1, "Pequeño equipo", "Small team", "Ten 10 Pokémon.", "Have 10 Pokémon.", 10, (2, 0, 0), None),
    ("own50", 2, "Coleccionista", "Collector", "Ten 50 Pokémon.", "Have 50 Pokémon.", 50, (5, 0, 0), Some(("Coleccionista", "Collector"))),
    ("own100", 2, "Cien amigos", "A hundred friends", "Ten 100 Pokémon.", "Have 100 Pokémon.", 100, (0, 1, 0), None),
    ("own250", 3, "Maestro Pokémon", "Pokémon Master", "Ten 150 Pokémon.", "Have 150 Pokémon.", 150, (0, 2, 0), Some(("Maestro Pokémon", "Pokémon Master"))),
    ("own500", 3, "Enciclopedia", "Encyclopedia", "Ten 300 Pokémon.", "Have 300 Pokémon.", 300, (0, 3, 0), None),
    ("ownAll", 3, "Profesor Pokémon", "Pokémon Professor", "Ten todos los Pokémon del juego.", "Have every Pokémon in the game.", 0, (0, 10, 0), Some(("Profesor Pokémon", "Pokémon Professor"))),
    ("shiny1", 1, "Algo brilla", "Something shines", "Consigue 1 shiny.", "Get 1 shiny.", 1, (3, 0, 0), Some(("Brillante", "Shiny"))),
    ("shiny5", 2, "Ojo para el brillo", "An eye for shine", "Consigue 5 shinies.", "Get 5 shinies.", 5, (0, 1, 0), None),
    ("shiny20", 3, "Cazashinies", "Shiny hunter", "Consigue 20 shinies.", "Get 20 shinies.", 20, (0, 2, 0), Some(("Cazashinies", "Shiny hunter"))),
    ("pulls100", 2, "Tragaperras", "Slot machine", "Haz 100 tiradas en el gacha.", "Make 100 gacha pulls.", 100, (0, 1, 0), Some(("Afortunado", "Lucky"))),
    ("time5", 1, "Calentando", "Warming up", "Aguanta 5 minutos.", "Survive 5 minutes.", 5, (0, 0, 200), None),
    ("time10", 2, "Duro de pelar", "Tough nut", "Aguanta 10 minutos.", "Survive 10 minutes.", 10, (4, 0, 0), None),
    ("time15", 2, "Resistente", "Resilient", "Aguanta 15 minutos.", "Survive 15 minutes.", 15, (0, 1, 0), None),
    ("time20", 3, "Superviviente", "Survivor", "Aguanta 20 minutos.", "Survive 20 minutes.", 20, (0, 2, 0), Some(("Superviviente", "Survivor"))),
    ("lvl20", 1, "Creciendo", "Growing up", "Llega al nivel 15 en una run.", "Reach level 15 in a run.", 15, (2, 0, 0), None),
    ("lvl40", 3, "Imparable", "Unstoppable", "Llega al nivel 30 en una run.", "Reach level 30 in a run.", 30, (0, 1, 0), Some(("Imparable", "Unstoppable"))),
    ("judge", 2, "La Sentencia", "The Judgment", "Llega a la Sentencia de Arceus (minuto 30).", "Reach Arceus's Judgment (minute 30).", 1, (0, 1, 0), Some(("Juzgado", "Judged"))),
    ("judge60", 3, "Ante el Creador", "Before the Creator", "Aguanta 1 minuto ante Arceus.", "Survive 1 minute against Arceus.", 60, (0, 2, 0), Some(("Elegido de Arceus", "Arceus's Chosen"))),
    ("judgeBoss", 3, "Desafío divino", "Divine challenge", "Derrota a 3 legendarios ante Arceus en una partida.", "Defeat 3 legendaries before Arceus in one run.", 3, (0, 2, 0), None),
    ("runs50", 2, "Explorador", "Explorer", "Juega 50 runs.", "Play 50 runs.", 50, (0, 1, 0), Some(("Explorador", "Explorer"))),
    ("kills1k", 1, "Primeros combates", "First battles", "Derrota a 1.000 Pokémon.", "Defeat 1,000 Pokémon.", 1000, (2, 0, 0), None),
    ("kills10k", 2, "Veterano", "Veteran", "Derrota a 10.000 Pokémon.", "Defeat 10,000 Pokémon.", 10000, (0, 1, 0), Some(("Veterano", "Veteran"))),
    ("kills100k", 3, "Leyenda viva", "Living legend", "Derrota a 100.000 Pokémon.", "Defeat 100,000 Pokémon.", 100000, (0, 3, 0), Some(("Leyenda viva", "Living legend"))),
    ("boss1", 1, "Matagigantes", "Giant slayer", "Derrota a un jefe.", "Defeat a boss.", 1, (2, 0, 0), None),
    ("boss25", 2, "Cazajefes", "Boss hunter", "Derrota a 25 jefes.", "Defeat 25 bosses.", 25, (0, 1, 0), Some(("Cazajefes", "Boss hunter"))),
    ("boss100", 3, "Terror de los jefes", "Bane of bosses", "Derrota a 100 jefes.", "Defeat 100 bosses.", 100, (0, 2, 0), None),
    ("evo1", 1, "Evolución", "Evolution", "Evoluciona un movimiento.", "Evolve a move.", 1, (3, 0, 0), None),
    ("evo25", 2, "Evolucionista", "Evolutionist", "Evoluciona 25 movimientos.", "Evolve 25 moves.", 25, (0, 1, 0), Some(("Evolucionista", "Evolutionist"))),
    ("evoAll", 3, "Maestro de movimientos", "Move master", "Evoluciona todos los movimientos distintos.", "Evolve every different move.", 0, (0, 3, 0), Some(("Maestro de movimientos", "Move master"))),
    ("items5", 1, "Bolsa llena", "Full bag", "Encuentra 5 objetos distintos.", "Find 5 different items.", 5, (3, 0, 0), None),
    ("itemsAll", 2, "Coleccionista de objetos", "Item collector", "Encuentra los 26 objetos.", "Find all 26 items.", 26, (0, 1, 0), Some(("Anticuario", "Antiquarian"))),
    ("rift1", 1, "Al otro lado", "To the other side", "Gana tu primera pelea en una grieta y consigue el Mega-Aro.", "Win your first rift fight and get the Mega Ring.", 1, (3, 0, 0), Some(("Valiente", "Brave"))),
    ("mega1", 1, "¡Megaevolución!", "Mega Evolution!", "Megaevoluciona por primera vez.", "Mega Evolve for the first time.", 1, (3, 0, 0), None),
    ("mega5", 2, "Megacoleccionista", "Mega collector", "Consigue 5 megapiedras.", "Get 5 Mega Stones.", 5, (0, 1, 0), None),
    ("rift10", 2, "Saltagrietas", "Rift jumper", "Gana 10 peleas en grietas.", "Win 10 rift fights.", 10, (0, 1, 0), None),
    ("arenas", 3, "Viajero de grietas", "Rift traveller", "Gana en las 18 arenas (una por tipo).", "Win in all 18 arenas (one per type).", 18, (0, 2, 0), Some(("Viajero de grietas", "Rift traveller"))),
    ("leg10", 2, "Cazalegendarios", "Legend hunter", "Vence a 10 legendarios distintos.", "Defeat 10 different legendaries.", 10, (0, 1, 0), Some(("Cazalegendarios", "Legend hunter"))),
    ("leg30", 3, "Domador de mitos", "Myth tamer", "Vence a 30 legendarios distintos.", "Defeat 30 different legendaries.", 30, (0, 2, 0), None),
    ("legAll", 3, "Leyenda", "Legend", "Vence a todos los legendarios.", "Defeat every legendary.", 0, (0, 5, 0), Some(("Leyenda", "Legend"))),
    ("mis10", 1, "Cumplidor", "Reliable", "Completa 10 misiones.", "Complete 10 missions.", 10, (3, 0, 0), None),
    ("mis50", 2, "Constante", "Steady", "Completa 50 misiones.", "Complete 50 missions.", 50, (0, 1, 0), Some(("Constante", "Steady"))),
    ("mis200", 3, "Incansable", "Tireless", "Completa 200 misiones.", "Complete 200 missions.", 200, (0, 3, 0), None),
    ("group1", 1, "En compañía", "In company", "Juega una partida en grupo.", "Play a group run.", 1, (2, 0, 0), None),
    ("group10", 2, "Compañero fiel", "Loyal companion", "Juega 10 partidas en grupo.", "Play 10 group runs.", 10, (0, 1, 0), Some(("Compañero fiel", "Loyal companion"))),
    ("_", 0, "", "", "", "", 0, (0, 0, 0), None),
];

/// Legendarios de forma final con sprite (un logro cada uno).
fn legend_dex(d: &Datos) -> Vec<u32> {
    d.dex.iter().filter(|p| p.leg && d.sprites.contains_key(&p.dex) && d.finals.contains(&p.dex)).map(|p| p.dex).collect()
}

/// La lista entera (con las metas que salen de los datos y un logro por legendario).
pub fn achievements(d: &Datos) -> Vec<Ach> {
    let legs = legend_dex(d);
    let all = d.dex.iter().filter(|p| d.finals.contains(&p.dex)).count() as u32;
    let evo_total = d.moves.iter().filter(|m| m.evo.is_some()).count() as u32;
    let mut out: Vec<Ach> = ACH
        .iter()
        .filter(|a| a.0 != "_")
        .map(|a| {
            let goal = match a.0 {
                "ownAll" => all,
                "legAll" => legs.len() as u32,
                "evoAll" => evo_total,
                _ => a.6,
            };
            Ach { id: a.0.into(), tier: a.1, name: (a.2.into(), a.3.into()), desc: (a.4.into(), a.5.into()), goal, reward: a.7, title: a.8, dex: 0 }
        })
        .collect();
    for dex in legs {
        let n = d.poke(dex).map(|p| p.name.clone()).unwrap_or_default();
        let ne = d.tr(&n, true).to_string();
        out.push(Ach { id: format!("leg_{dex}"), tier: 2, name: (format!("Vence a {n}"), format!("Defeat {ne}")), desc: (format!("Derrota a {n} en una grieta."), format!("Defeat {ne} in a rift.")), goal: 1, reward: (1, 0, 0), title: None, dex });
    }
    out
}

/// Progreso de un logro con el guardado de ahora.
pub fn ach_value(s: &Save, d: &Datos, a: &Ach) -> u32 {
    let st = |k: &str| s.0["stats"][k].as_f64().unwrap_or(0.0) as u32;
    let count = |k: &str| s.0[k].as_object().map(|o| o.len() as u32).unwrap_or(0);
    let fam = |k: &str| d.finals.iter().filter(|f| s.0[k][f.to_string()].is_object()).count() as u32;
    let beat = |dex: u32| s.0["legends"].as_object().is_some_and(|o| d.evo_path(dex).iter().any(|x| o.contains_key(&x.to_string())));
    if a.dex > 0 {
        return beat(a.dex) as u32;
    }
    match a.id.as_str() {
        "own1" | "own10" | "own50" | "own100" | "own250" | "own500" | "ownAll" => fam("owned"),
        "shiny1" | "shiny5" | "shiny20" => fam("shiny"),
        "pulls100" => st("pulls"),
        "time5" | "time10" | "time15" | "time20" => st("bestTime") / 60,
        "lvl20" | "lvl40" => st("bestLevel"),
        "judge" => st("judged"),
        "judge60" => st("judgeTime"),
        "judgeBoss" => st("judgeBosses"),
        "runs50" => st("runs"),
        "kills1k" | "kills10k" | "kills100k" => st("totalKills"),
        "boss1" | "boss25" | "boss100" => st("bossesTotal"),
        "evo1" | "evo25" => st("evolutions"),
        "evoAll" => count("evoMoves"),
        "items5" | "itemsAll" => count("itemsFound"),
        "rift1" | "rift10" => st("riftWins"),
        "mega1" => st("megas"),
        "mega5" => count("mst"),
        "arenas" => count("arenas"),
        "leg10" | "leg30" | "legAll" => legend_dex(d).into_iter().filter(|&x| beat(x)).count() as u32,
        "mis10" | "mis50" | "mis200" => st("missionsDone"),
        "group1" | "group10" => st("groupRuns"),
        _ => 0,
    }
}

/// Da los logros conseguidos (checkAch) → ids de los nuevos.
pub fn check_ach(s: &mut Save, d: &Datos) -> Vec<&'static str> {
    if !s.0["ach"].is_object() {
        s.0["ach"] = json!({});
    }
    let mut new = vec![];
    for a in achievements(d) {
        if !s.0["ach"][&a.id].is_null() || ach_value(s, d, &a) < a.goal {
            continue;
        }
        s.0["ach"][&a.id] = json!(now_ms());
        grant(s, a.reward);
        // (Para el aviso: el id como &'static, de la tabla o filtrado de los legendarios.)
        new.push(ACH.iter().find(|x| x.0 == a.id).map(|x| x.0).unwrap_or("leg"));
    }
    new
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::datos;

    #[test]
    fn fechas_de_espana() {
        // 2026-12-12 12:00 UTC: invierno, +1.
        let t = days_from(2026, 12, 12) * 86400 + 12 * 3600;
        assert_eq!(period_ids(t), ("d20261212".into(), "w2026-50".into()));
        // 23:30 UTC del 31-12-2026: ya es 1-1-2027 en Madrid (semana ISO 53 de 2026).
        let t = days_from(2026, 12, 31) * 86400 + 23 * 3600 + 1800;
        assert_eq!(period_ids(t), ("d20270101".into(), "w2026-53".into()));
        // Verano (+2): 22:30 UTC del 1-7-2026 → 2-7.
        let t = days_from(2026, 7, 1) * 86400 + 22 * 3600 + 1800;
        assert_eq!(period_ids(t).0, "d20260702");
    }

    #[test]
    fn sorteo_como_la_web() {
        // node: rng('d20261212' + '1765500000000') → pickSet(daily, 3)
        let mut s = Save::new("");
        s.0["created"] = json!(1765500000000u64);
        let t = days_from(2026, 12, 12) * 86400 + 12 * 3600;
        ensure(&mut s, t);
        let l = list(&s, false);
        assert_eq!(l.len(), 3);
        assert_eq!(list(&s, true).len(), 2);
        let got: Vec<String> = l.iter().map(|m| format!("{}:{}:{}", m.id, m.goal, m.param)).collect();
        assert_eq!(got.join(","), "kill:300:,item:1:,bossBig:1:");
    }

    #[test]
    fn partida_misiones_y_logros() {
        let d = datos::real();
        let mut s = Save::new("");
        ensure(&mut s, now_secs());
        // Forzamos misiones conocidas.
        s.0["missions"]["daily"] = json!([
            { "id": "kill", "goal": 300, "param": null, "prog": 0, "claimed": false, "told": false },
            { "id": "killType", "goal": 30, "param": "fire", "prog": 0, "claimed": false, "told": false },
            { "id": "survive", "goal": 5, "param": null, "prog": 0, "claimed": false, "told": false }
        ]);
        let mut log = RunLog { kills: 320, bosses: 1, ..Default::default() };
        log.kills_t.insert("fire".into(), 12);
        s.0["stats"]["totalKills"] = json!(1200);
        let (done, ach) = apply_run(&mut s, &d, &log, 400, 10, 50, &["grass".into()]);
        assert_eq!(done.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), vec!["kill", "survive"]);
        assert!(ach.contains(&"boss1") && ach.contains(&"kills1k") && ach.contains(&"time5") == false);
        let l = list(&s, false);
        assert_eq!(l[1].prog, 12);
        // Recoger: premio y cuenta para la semanal de diarias.
        let t0 = s.tickets().0;
        assert!(claim(&mut s, &d, 0, false));
        assert_eq!(s.tickets().0, t0 + 2);
        assert!(!claim(&mut s, &d, 0, false), "una vez");
        assert!(!claim(&mut s, &d, 1, false), "sin terminar");
        assert_eq!(s.0["stats"]["missionsDone"], json!(1));
        // Cambiar una diaria: una vez al día.
        assert!(reroll(&mut s, 1));
        assert!(!reroll(&mut s, 2));
        // Logros: todos con nombre y meta.
        let all = achievements(&d);
        assert!(all.len() > 80, "{}", all.len());
        assert!(all.iter().all(|a| a.goal > 0));
    }
}
