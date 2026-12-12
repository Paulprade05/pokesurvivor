//! Guardado en disco (fase 5): la misma partida que la web (`db.js` newSave, versión 3) en un JSON,
//! y los ajustes aparte (como `ps.settings`). En Windows, en `%APPDATA%\PokeSurvivor`.
//! Se guarda el objeto entero: lo que el nativo aún no usa (gacha, aldea, misiones...) se conserva tal cual.

use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const VERSION: u32 = 3;
pub const START_COINS: u32 = 500;

fn now_ms() -> u64 {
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
    pub fn end_run(&mut self, r: &RunEnd) -> bool {
        let record = r.secs > self.best_time();
        let s = &mut self.0;
        let add = |v: &mut Value, n: f64| *v = json!((v.as_f64().unwrap_or(0.0) + n).round() as i64);
        add(&mut s["coins"], r.coins as f64);
        let st = &mut s["stats"];
        add(&mut st["runs"], 1.0);
        add(&mut st["totalKills"], r.kills as f64);
        add(&mut st["coinsEarned"], r.coins as f64);
        add(&mut st["bossesTotal"], r.bosses as f64);
        let max = |v: &mut Value, n: u32| *v = json!((v.as_f64().unwrap_or(0.0) as u32).max(n));
        max(&mut st["bestTime"], r.secs);
        max(&mut st["bestLevel"], r.level);
        let key = r.dex.to_string();
        if !s["pused"].is_object() {
            s["pused"] = json!({});
        }
        add(&mut s["pused"][&key], 1.0);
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
        let owned = self.0["owned"].as_object_mut().unwrap();
        owned.entry(key).or_insert_with(|| json!({ "at": now_ms(), "from": "starter" }));
        self.0["partner"] = json!(r.dex);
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
        record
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
        let rec = s.end_run(&RunEnd { dex: 4, secs: 300, level: 20, kills: 400, bosses: 1, coins: 250, judge: None });
        assert!(rec);
        assert!(!s.end_run(&RunEnd { dex: 4, secs: 120, level: 25, kills: 100, bosses: 0, coins: 50, judge: Some((40.0, 3)) }));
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
    fn ajustes_ida_y_vuelta() {
        let d = tmp("set");
        let f = d.join("ajustes.json");
        let s = crate::menu::Settings { music: 3, sfx: 9, muted: true, en: true, diff: 2 };
        store_settings(&f, &s).unwrap();
        assert_eq!(load_settings(&f), Some(s));
        let _ = std::fs::remove_dir_all(&d);
    }
}
