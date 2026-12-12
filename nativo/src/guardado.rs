//! Guardado en disco (fase 5): la misma partida que la web (`db.js` newSave, versión 3) en un JSON,
//! y los ajustes aparte (como `ps.settings`). En Windows, en `%APPDATA%\PokeSurvivor`.
//! Se guarda el objeto entero: lo que el nativo aún no usa (gacha, aldea, misiones...) se conserva tal cual.

use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::modos::{Mode, PRIZE, PRIZE_AT};

pub const VERSION: u32 = 3;
pub const START_COINS: u32 = 500;

pub(crate) fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// Carpeta del guardado: `%APPDATA%\PokeSurvivor` en Windows; si no, `guardado/` junto al programa.
pub fn dir() -> PathBuf {
    match std::env::var_os("APPDATA") {
        Some(a) => PathBuf::from(a).join("PokeSurvivor"),
        None => PathBuf::from("guardado"),
    }
}

/// Lo que deja una partida al acabar (game.js endRun).
#[derive(Clone, Debug, Default)]
pub struct RunEnd {
    pub dex: u32,
    pub secs: u32,
    pub level: u32,
    pub kills: u32,
    pub bosses: u32,
    /// Monedas ya calculadas como la web (tiempo/5 + derrotados/4 + jefes×80 + recogidas, ×fortuna, − gastado).
    pub coins: u32,
    /// Llegó a la Sentencia: (segundos ante Arceus, legendarios vencidos).
    pub judge: Option<(f32, u32)>,
    /// Modo de la partida y, en el desafío, su fecha.
    pub mode: Mode,
    pub date: String,
}

/// Lo que dice el resumen de lo guardado: récord (del modo, o el de siempre en normal), premio del desafío y la mejor marca del modo.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ended {
    pub record: bool,
    pub bonus: u32,
    pub best: u32,
    /// Tickets del gacha de esta partida (tickets.js forRun).
    pub tickets: u32,
}

/// Reloj de tickets (tickets.js): 1 cada 100 s hasta el minuto 30, +1 por jefe del calendario, +1 al llegar a la
/// Sentencia; como mucho floor(1,6·min) + 1 y nunca más de 30.
pub fn tickets_for_run(t: f32, cboss: u32, judged: bool) -> u32 {
    let t = t.max(0.0);
    let cap = ((1.6 * t / 60.0).floor() as u32 + 1).min(30);
    cap.min((t.min(1800.0) / 100.0).floor() as u32 + cboss + judged as u32)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Save(pub Value);

impl Save {
    /// Partida nueva (newSave de db.js).
    pub fn new(name: &str) -> Save {
        let t = now_ms();
        let mut v = json!({
            "v": VERSION, "name": name, "created": t, "updated": t, "coins": START_COINS,
            "partner": null, "partnerShiny": false, "starter": null, "personality": null, "pzDone": true,
            "tickets": { "t1": 0, "t10": 0 }, "profile": { "favs": [], "title": "" },
            "stats": { "runs": 0, "bestTime": 0, "bestLevel": 0, "totalKills": 0, "pulls": 0, "coinsEarned": 0, "shinies": 0,
                       "bossesTotal": 0, "riftWins": 0, "evolutions": 0, "missionsDone": 0, "groupRuns": 0, "bestGroupTime": 0 }
        });
        // Los diccionarios vacíos (por Pokémon, tienda, aldea, logros...).
        const EMPTY: [&str; 32] = [
            "owned", "shiny", "upgrades", "pupg", "dfav", "pused", "pstart", "pstart2", "pbuild", "bag", "tms", "ptm", "pnat", "pabil", "zc", "pz",
            "mst", "mop", "pityM", "pmg", "pzt", "hown", "hset", "prec", "modes", "pity", "legends", "lseen", "arenas", "itemsFound", "evoMoves", "ach",
        ];
        for k in EMPTY.iter().chain(&["missions"]) {
            v[*k] = json!({});
        }
        Save(v)
    }

    /// Rellena lo que falte (migrate de db.js, la parte de campos).
    pub fn migrate(mut v: Value) -> Save {
        let base = Save::new(v.get("name").and_then(Value::as_str).unwrap_or(""));
        if !v.is_object() {
            return base;
        }
        let o = v.as_object_mut().unwrap();
        for (k, bv) in base.0.as_object().unwrap() {
            if o.get(k).is_none_or(Value::is_null) && !bv.is_null() {
                o.insert(k.clone(), bv.clone());
            }
        }
        if let (Some(st), Some(bs)) = (o.get_mut("stats").and_then(Value::as_object_mut), base.0.get("stats").and_then(Value::as_object)) {
            for (k, bv) in bs {
                st.entry(k.clone()).or_insert_with(|| bv.clone());
            }
        }
        Save(v)
    }

    pub fn load(file: &Path) -> Option<Save> {
        let txt = std::fs::read_to_string(file).ok()?;
        serde_json::from_str::<Value>(&txt).ok().map(Save::migrate)
    }

    /// Escribe en un archivo aparte y lo cambia por el bueno (si se corta a medias, el de antes sigue sano).
    pub fn store(&mut self, file: &Path) -> std::io::Result<()> {
        self.0["updated"] = json!(now_ms());
        write_safe(file, &serde_json::to_string(&self.0).unwrap_or_default())
    }

    fn num(&self, path: &[&str]) -> f64 {
        let mut v = &self.0;
        for k in path {
            v = &v[*k];
        }
        v.as_f64().unwrap_or(0.0)
    }

    pub fn coins(&self) -> u32 {
        self.num(&["coins"]) as u32
    }

    pub fn best_time(&self) -> u32 {
        self.num(&["stats", "bestTime"]) as u32
    }

    /// Récord con ese Pokémon: [tiempo, nivel, derrotados, jefes].
    pub fn prec(&self, dex: u32) -> [u32; 4] {
        let r = &self.0["prec"][dex.to_string()];
        std::array::from_fn(|i| r[i].as_f64().unwrap_or(0.0) as u32)
    }

    /// Apunta la partida (endRun + Fam.noteRun). Devuelve si es récord de tiempo.
    pub fn end_run(&mut self, r: &RunEnd) -> Ended {
        // Sin fin y el desafío: su récord aparte (modes.js finish) y, en el desafío, el premio del día.
        let md = self.finish_mode(r);
        let bonus = md.map(|m| m.bonus).unwrap_or(0);
        let normal = md.is_none();
        let out = md.unwrap_or(Ended { record: r.secs > self.best_time(), bonus: 0, best: r.secs.max(self.best_time()), tickets: 0 });
        let s = &mut self.0;
        let add = |v: &mut Value, n: f64| *v = json!((v.as_f64().unwrap_or(0.0) + n).round() as i64);
        add(&mut s["coins"], (r.coins + bonus) as f64);
        let st = &mut s["stats"];
        add(&mut st["runs"], 1.0);
        add(&mut st["totalKills"], r.kills as f64);
        add(&mut st["coinsEarned"], (r.coins + bonus) as f64);
        let max = |v: &mut Value, n: u32| *v = json!((v.as_f64().unwrap_or(0.0) as u32).max(n));
        // (El mejor tiempo de siempre, sólo de las normales: el sin fin no tiene techo.)
        if normal {
            max(&mut st["bestTime"], r.secs);
        }
        max(&mut st["bestLevel"], r.level);
        let key = r.dex.to_string();
        if !s["pused"].is_object() {
            s["pused"] = json!({});
        }
        if r.mode != Mode::Daily {
            add(&mut s["pused"][&key], 1.0);
        }
        if !s["prec"].is_object() {
            s["prec"] = json!({});
        }
        let old = self.prec(r.dex);
        let now = [r.secs, r.level, r.kills, r.bosses];
        self.0["prec"][&key] = json!(std::array::from_fn::<u32, 4, _>(|i| old[i].max(now[i])));
        // El elegido pasa a ser tuyo (en la web lo es por el test o el gacha; aquí se eligen todos los iniciales).
        if !self.0["owned"].is_object() {
            self.0["owned"] = json!({});
        }
        // (El del desafío no es tuyo: es el del día.)
        if r.mode != Mode::Daily {
            let owned = self.0["owned"].as_object_mut().unwrap();
            owned.entry(key).or_insert_with(|| json!({ "at": now_ms(), "from": "starter" }));
            self.0["partner"] = json!(r.dex);
        }
        // La Sentencia (progress.js 'judge' y 'judgeEnd'): cuántas veces, con qué Pokémon y lo mejor ante Arceus.
        if let Some((t, b)) = r.judge {
            let st = &mut self.0["stats"];
            add(&mut st["judged"], 1.0);
            max(&mut st["judgeTime"], t as u32);
            max(&mut st["judgeBosses"], b);
            if !self.0["pjudg"].is_object() {
                self.0["pjudg"] = json!({});
            }
            self.0["pjudg"].as_object_mut().unwrap().entry(r.dex.to_string()).or_insert_with(|| json!(now_ms()));
        }
        let mut out = out;
        out.tickets = tickets_for_run(r.secs as f32, r.bosses, r.judge.is_some());
        self.add_tickets(out.tickets as i64, 0);
        out
    }

    /// Tickets (t1 normales, t10 de ×10).
    pub fn tickets(&self) -> (u32, u32) {
        let t = &self.0["tickets"];
        (t["t1"].as_u64().unwrap_or(0) as u32, t["t10"].as_u64().unwrap_or(0) as u32)
    }
    pub fn add_tickets(&mut self, t1: i64, t10: i64) {
        let (a, b) = self.tickets();
        self.0["tickets"] = json!({ "t1": (a as i64 + t1).max(0), "t10": (b as i64 + t10).max(0) });
    }
    /// ¿Tienes su versión shiny? (G.DB.ownsShiny)
    pub fn owns_shiny(&self, dex: u32) -> bool {
        self.0["shiny"][dex.to_string()].is_object()
    }
    /// ¿Juegas con su shiny? (save.partner + partnerShiny, como el compañero de la web.)
    pub fn wants_shiny(&self, dex: u32) -> bool {
        self.owns_shiny(dex) && self.0["partner"].as_u64() == Some(dex as u64) && self.0["partnerShiny"].as_bool() == Some(true)
    }
    /// Cambia entre normal y shiny (si lo tienes). → si ahora va shiny.
    pub fn toggle_shiny(&mut self, dex: u32) -> bool {
        let on = self.owns_shiny(dex) && !self.wants_shiny(dex);
        self.0["partner"] = json!(dex);
        self.0["partnerShiny"] = json!(on);
        on
    }
    pub fn owned_list(&self) -> Vec<u32> {
        let mut l: Vec<u32> = self.0["owned"].as_object().map(|o| o.keys().filter_map(|k| k.parse().ok()).collect()).unwrap_or_default();
        l.sort();
        l
    }

    /// Récord del modo (save.modes) y premio del desafío; None en normal.
    fn finish_mode(&mut self, r: &RunEnd) -> Option<Ended> {
        if r.mode == Mode::Normal {
            return None;
        }
        let s = &mut self.0;
        if !s["modes"].is_object() {
            s["modes"] = json!({});
        }
        let m = &mut s["modes"];
        for k in ["endless", "daily"] {
            if !m[k].is_object() {
                m[k] = json!({});
            }
        }
        let t = r.secs;
        let num = |v: &Value| v.as_f64().unwrap_or(0.0) as u32;
        if r.mode == Mode::Endless {
            let e = &mut m["endless"];
            let record = t > num(&e["t"]);
            if record {
                e["t"] = json!(t);
                e["lv"] = json!(r.level);
                e["at"] = json!(now_ms());
            }
            return Some(Ended { record, bonus: 0, best: num(&e["t"]), tickets: 0 });
        }
        let d = &mut m["daily"];
        if d["d"].as_str() != Some(r.date.as_str()) {
            *d = json!({ "d": r.date, "t": 0, "lv": 0, "n": 0, "paid": false });
        }
        let record = t > num(&d["t"]);
        let mut bonus = 0;
        if !d["paid"].as_bool().unwrap_or(false) && t >= PRIZE_AT {
            d["paid"] = json!(true);
            bonus = PRIZE;
        }
        d["n"] = json!(num(&d["n"]) + 1);
        if record {
            d["t"] = json!(t);
            d["lv"] = json!(r.level);
        }
        d["at"] = json!(now_ms());
        Some(Ended { record, bonus, best: num(&d["t"]), tickets: 0 })
    }

    /// Lo tuyo del desafío de esa fecha: (mejor tiempo, veces, premio cobrado).
    pub fn daily_rec(&self, date: &str) -> (u32, u32, bool) {
        let d = &self.0["modes"]["daily"];
        if d["d"].as_str() != Some(date) {
            return (0, 0, false);
        }
        (d["t"].as_f64().unwrap_or(0.0) as u32, d["n"].as_f64().unwrap_or(0.0) as u32, d["paid"].as_bool().unwrap_or(false))
    }

    /// Naturaleza de ese Pokémon: la de la Menta (save.pnat) o la que le tocó con la fecha de creación (mons.js natureOf).
    pub fn nature_of(&self, dex: u32) -> &'static crate::mons::Nature {
        let p = self.0["pnat"][dex.to_string()][0].as_str().and_then(crate::mons::nature_by);
        p.unwrap_or_else(|| crate::mons::rolled_nature(dex, self.0["created"].as_f64().unwrap_or(0.0)))
    }

    /// Habilidad de ese Pokémon (mons.js abilityOf): la de la Cápsula (save.pabil) o el hueco que le tocó.
    pub fn ability_of(&self, d: &crate::datos::Datos, dex: u32, daily: bool) -> String {
        let Some(l) = d.dex_abil.get(&dex) else { return String::new() };
        if daily {
            return l[0].clone();
        }
        let p = self.0["pabil"][dex.to_string()][0].as_u64().map(|x| x as usize).filter(|&i| i < 3 && !l[i].is_empty());
        let mut slot = p.unwrap_or_else(|| crate::mons::rolled_slot(l, dex, self.0["created"].as_f64().unwrap_or(0.0)));
        if l[slot].is_empty() {
            slot = 0;
        }
        l[slot].clone()
    }

    /// Nivel comprado de la mejora `id` de ese Pokémon (save.pupg[dex][id]).
    pub fn up_lvl(&self, dex: u32, id: &str) -> u32 {
        self.0["pupg"][dex.to_string()][id].as_f64().unwrap_or(0.0).max(0.0) as u32
    }

    /// Niveles comprados de ese Pokémon en total (para el recargo).
    pub fn up_bought(&self, dex: u32) -> u32 {
        crate::mejoras::LIST.iter().map(|u| self.up_lvl(dex, u.0).min(u.4)).sum::<u32>() 
    }

    /// Precio del siguiente nivel (None si está al máximo).
    pub fn up_cost(&self, dex: u32, id: &str) -> Option<u32> {
        let u = crate::mejoras::by(id)?;
        let l = self.up_lvl(dex, id);
        let locked = crate::mejoras::needs(id).is_some_and(|n| self.up_lvl(dex, n) == 0);
        (l < u.4 && !locked).then(|| crate::mejoras::cost(id, l, self.up_bought(dex)))
    }

    /// Ataques para empezar (G.startChoices): los suyos que atacan y siempre el de serie.
    pub fn start_choices(d: &crate::datos::Datos, dex: u32) -> Vec<String> {
        let types = d.poke(dex).map(|p| p.types.clone()).unwrap_or_default();
        let mut ids: Vec<String> = d.pool_for(&types).into_iter().filter(|id| d.mv(id).is_some_and(|m| !m.lvls.is_empty() && !crate::sim::non_attacking(&m.kind))).collect();
        if let Some(b) = d.base_start(dex) {
            if !ids.contains(&b) {
                ids.push(b);
            }
        }
        ids
    }
    /// Con qué empieza (G.startMoveOf): el elegido si tiene la mejora y sigue siendo de los suyos; si no, el de serie.
    pub fn start_move_of(&self, d: &crate::datos::Datos, dex: u32) -> Option<String> {
        let pick = self.0["pstart"][dex.to_string()].as_str().map(String::from);
        match pick {
            Some(p) if self.up_lvl(dex, "start") > 0 && Self::start_choices(d, dex).contains(&p) => Some(p),
            _ => d.base_start(dex),
        }
    }
    /// El segundo (G.startMove2Of), o None: al azar.
    pub fn start2_of(&self, d: &crate::datos::Datos, dex: u32) -> Option<String> {
        let p = self.0["pstart2"][dex.to_string()].as_str()?.to_string();
        if self.up_lvl(dex, "start2") == 0 || self.up_lvl(dex, "moves") == 0 || Some(&p) == self.start_move_of(d, dex).as_ref() || !Self::start_choices(d, dex).contains(&p) {
            return None;
        }
        Some(p)
    }
    /// Vetados de ese Pokémon (save.pban[dex]).
    pub fn bans(&self, dex: u32) -> Vec<String> {
        self.0["pban"][dex.to_string()].as_array().map(|l| l.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default()
    }
    fn obj(&mut self, k: &str) -> &mut serde_json::Value {
        if !self.0[k].is_object() {
            self.0[k] = json!({});
        }
        &mut self.0[k]
    }
    /// Elige el inicial (el de serie borra la elección); deja de estar vetado y de ser el segundo.
    pub fn set_start(&mut self, d: &crate::datos::Datos, dex: u32, id: &str) {
        let k = dex.to_string();
        if d.base_start(dex).as_deref() == Some(id) {
            self.obj("pstart").as_object_mut().map(|o| o.remove(&k));
        } else {
            self.obj("pstart")[&k] = json!(id);
        }
        if self.0["pstart2"][&k].as_str() == Some(id) {
            self.obj("pstart2").as_object_mut().map(|o| o.remove(&k));
        }
        self.unban(dex, id);
    }
    /// Elige el segundo (None: al azar).
    pub fn set_start2(&mut self, dex: u32, id: Option<&str>) {
        let k = dex.to_string();
        match id {
            Some(id) => {
                self.obj("pstart2")[&k] = json!(id);
                self.unban(dex, id);
            }
            None => {
                self.obj("pstart2").as_object_mut().map(|o| o.remove(&k));
            }
        }
    }
    fn unban(&mut self, dex: u32, id: &str) {
        let mut l = self.bans(dex);
        if let Some(i) = l.iter().position(|x| x == id) {
            l.remove(i);
            self.obj("pban")[dex.to_string()] = json!(l);
        }
    }
    /// Veta o quita el veto (con `max` como mucho) → false si ya hay `max`.
    pub fn toggle_ban(&mut self, dex: u32, id: &str, max: u32) -> bool {
        let mut l = self.bans(dex);
        if let Some(i) = l.iter().position(|x| x == id) {
            l.remove(i);
        } else if l.len() as u32 >= max {
            return false;
        } else {
            l.push(id.to_string());
        }
        self.obj("pban")[dex.to_string()] = json!(l);
        true
    }

    /// Compra un nivel si te llega: → true si se ha comprado.
    pub fn buy_up(&mut self, dex: u32, id: &str) -> bool {
        let Some(c) = self.up_cost(dex, id) else { return false };
        if self.coins() < c {
            return false;
        }
        let l = self.up_lvl(dex, id);
        self.0["coins"] = json!(self.coins() - c);
        if !self.0["pupg"].is_object() {
            self.0["pupg"] = json!({});
        }
        let k = dex.to_string();
        if !self.0["pupg"][&k].is_object() {
            self.0["pupg"][&k] = json!({});
        }
        self.0["pupg"][&k][id] = json!(l + 1);
        true
    }

    /// Lo que dan sus Mejoras.
    pub fn perks_of(&self, dex: u32) -> crate::mejoras::Perks {
        crate::mejoras::perks(|id| self.up_lvl(dex, id))
    }

    /// Mejor marca del sin fin (segundos).
    pub fn endless_best(&self) -> u32 {
        self.0["modes"]["endless"]["t"].as_f64().unwrap_or(0.0) as u32
    }

    /// ¿Ya has visto la Sentencia alguna vez? (entonces se puede saltar la animación)
    pub fn judged(&self) -> bool {
        self.num(&["stats", "judged"]) > 0.0
    }
}

fn write_safe(file: &Path, txt: &str) -> std::io::Result<()> {
    if let Some(d) = file.parent() {
        std::fs::create_dir_all(d)?;
    }
    let tmp = file.with_extension("tmp");
    std::fs::write(&tmp, txt)?;
    std::fs::rename(&tmp, file)
}

/// Ajustes guardados (los de ps.settings que usa el nativo).
pub fn load_settings(file: &Path) -> Option<crate::menu::Settings> {
    let v: Value = serde_json::from_str(&std::fs::read_to_string(file).ok()?).ok()?;
    let d = crate::menu::Settings::default();
    let n = |k: &str, def: u8| v.get(k).and_then(Value::as_f64).map(|x| (x * 10.0).round().clamp(0.0, 10.0) as u8).unwrap_or(def);
    Some(crate::menu::Settings {
        music: n("music", d.music),
        sfx: n("sfx", d.sfx),
        muted: v.get("muted").and_then(Value::as_bool).unwrap_or(false),
        en: v.get("lang").and_then(Value::as_str).map(|l| l == "en").unwrap_or(d.en),
        diff: match v.get("diff").and_then(Value::as_str) {
            Some("easy") => 0,
            Some("hard") => 2,
            _ => 1,
        },
    })
}

pub fn store_settings(file: &Path, s: &crate::menu::Settings) -> std::io::Result<()> {
    let mut m = Map::new();
    m.insert("music".into(), json!(s.music as f64 / 10.0));
    m.insert("sfx".into(), json!(s.sfx as f64 / 10.0));
    m.insert("muted".into(), json!(s.muted));
    m.insert("lang".into(), json!(if s.en { "en" } else { "es" }));
    m.insert("diff".into(), json!(["easy", "normal", "hard"][s.diff.min(2) as usize]));
    write_safe(file, &Value::Object(m).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("ps-nativo-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn partida_nueva_guardar_y_leer() {
        let d = tmp("save");
        let f = d.join("partida.json");
        let mut s = Save::new("");
        assert_eq!(s.coins(), START_COINS);
        let rec = s.end_run(&RunEnd { dex: 4, secs: 300, level: 20, kills: 400, bosses: 1, coins: 250, ..Default::default() });
        assert!(rec.record);
        assert!(!s.end_run(&RunEnd { dex: 4, secs: 120, level: 25, kills: 100, bosses: 0, coins: 50, judge: Some((40.0, 3)), ..Default::default() }).record);
        assert_eq!(s.coins(), 800);
        assert_eq!(s.prec(4), [300, 25, 400, 1]);
        assert_eq!(s.0["stats"]["runs"], json!(2));
        assert_eq!(s.0["pused"]["4"], json!(2));
        assert!(s.0["owned"]["4"].is_object());
        assert!(s.judged());
        assert_eq!(s.0["stats"]["judgeBosses"], json!(3));
        s.store(&f).unwrap();
        let back = Save::load(&f).unwrap();
        assert_eq!(back.coins(), 800);
        assert_eq!(back.best_time(), 300);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn records_de_los_modos_y_premio_del_dia() {
        let mut s = Save::new("");
        let day = |secs| RunEnd { dex: 7, secs, level: 9, coins: 10, mode: Mode::Daily, date: "2026-12-12".into(), ..Default::default() };
        let a = s.end_run(&day(700));
        assert_eq!(a, Ended { record: true, bonus: PRIZE, best: 700, tickets: 7 });
        // Premio una vez al día; el récord del día no toca el de siempre ni hace tuyo al del día.
        let b = s.end_run(&day(650));
        assert_eq!(b, Ended { record: false, bonus: 0, best: 700, tickets: 6 });
        assert_eq!(s.coins(), START_COINS + 10 + PRIZE + 10);
        assert_eq!(s.best_time(), 0);
        assert!(s.0["owned"]["7"].is_null());
        assert_eq!(s.daily_rec("2026-12-12"), (700, 2, true));
        // Otro día empieza de cero.
        let c = s.end_run(&RunEnd { date: "2026-12-13".into(), ..day(100) });
        assert_eq!(c.bonus, 0);
        assert_eq!(s.daily_rec("2026-12-13"), (100, 1, false));
        let e = s.end_run(&RunEnd { dex: 4, secs: 2500, level: 60, mode: Mode::Endless, ..Default::default() });
        assert!(e.record);
        assert_eq!(s.endless_best(), 2500);
        assert_eq!(s.best_time(), 0);
    }

    #[test]
    fn una_partida_de_la_web_se_rellena_y_conserva_lo_suyo() {
        // Le faltan campos (de una versión vieja) y trae cosas que el nativo no usa.
        let old = json!({ "v": 3, "name": "x", "coins": 1234, "hown": { "roof:red": 1 }, "stats": { "runs": 7 } });
        let s = Save::migrate(old);
        assert_eq!(s.coins(), 1234);
        assert_eq!(s.0["hown"]["roof:red"], json!(1));
        assert_eq!(s.0["stats"]["runs"], json!(7));
        assert_eq!(s.0["stats"]["bestTime"], json!(0));
        assert!(s.0["tickets"].is_object() && s.0["prec"].is_object());
    }

    #[test]
    fn comprar_mejoras() {
        let mut s = Save::new("");
        assert_eq!(s.up_cost(25, "hp"), Some(60));
        assert!(s.buy_up(25, "hp"));
        assert_eq!(s.up_lvl(25, "hp"), 1);
        assert_eq!(s.coins(), START_COINS - 60);
        assert!(!s.buy_up(25, "amt"), "no te llega");
        assert_eq!(s.perks_of(25).hp, 8.0);
        assert_eq!(s.perks_of(4).hp, 0.0);
    }

    #[test]
    fn naturaleza_que_toco_o_la_de_la_menta() {
        let mut s = Save::new("");
        s.0["created"] = json!(1_765_500_000_000u64);
        assert_eq!(s.nature_of(25).0, "quiet");
        s.0["pnat"] = json!({ "25": ["jolly", 1] });
        assert_eq!(s.nature_of(25).0, "jolly");
    }

    #[test]
    fn ajustes_ida_y_vuelta() {
        let d = tmp("set");
        let f = d.join("ajustes.json");
        let s = crate::menu::Settings { music: 3, sfx: 9, muted: true, en: true, diff: 2 };
        store_settings(&f, &s).unwrap();
        assert_eq!(load_settings(&f), Some(s));
        let _ = std::fs::remove_dir_all(&d);
    }
}
