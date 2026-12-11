//! Datos del juego (fase 1 de la ruta A): los mismos que usa la web, exportados de `js/data`
//! a `nativo/datos/juego.json` por `tools/export_nativo.cjs` (lo llama `tools/build.js`).
//! Aquí sólo se leen y se dan con tipos de Rust; no se copia ningún número a mano.

use serde_json::Value;
use std::collections::HashMap;
use std::path::Path;

#[derive(Clone, Debug, PartialEq)]
pub struct Poke {
    pub dex: u32,
    pub name: String,
    pub types: Vec<String>,
    pub hp: f32,
    pub spd: f32,
}

/// Un enemigo de la lista de la horda (`G.Enemies.cast`).
#[derive(Clone, Debug, PartialEq)]
pub struct Foe {
    pub dex: u32,
    pub name: String,
    pub behavior: String,
    pub hp: f32,
    pub spd: f32,
    pub dmg: f32,
    pub xp: f32,
    pub shot_dmg: f32,
    pub shot_cd: f32,
    pub range: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CastTier {
    /// Segundo de partida desde el que sale esta lista.
    pub from: f32,
    pub list: Vec<Foe>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Boss {
    pub at: f32,
    pub foe: Foe,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Move {
    pub id: String,
    pub name: String,
    pub typ: String,
    pub kind: String,
    pub cd: f32,
    pub dmg: f32,
    pub radius: f32,
    pub max_lvl: u32,
}

#[derive(Clone, Debug, Default)]
pub struct Datos {
    pub dex: Vec<Poke>,
    pub moves: Vec<Move>,
    pub cast: Vec<CastTier>,
    pub bosses: Vec<Boss>,
    /// Ataque → defensa → multiplicador (sólo lo que no es ×1).
    pub chart: HashMap<String, HashMap<String, f32>>,
    /// Español → inglés.
    pub en: HashMap<String, String>,
}

fn f(v: &Value, k: &str) -> f32 {
    v.get(k).and_then(Value::as_f64).unwrap_or(0.0) as f32
}
fn s(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or("").to_string()
}
fn arr<'a>(v: &'a Value, path: &[&str]) -> &'a [Value] {
    let mut cur = v;
    for k in path {
        match cur.get(*k) {
            Some(x) => cur = x,
            None => return &[],
        }
    }
    cur.as_array().map(Vec::as_slice).unwrap_or(&[])
}

fn foe(v: &Value) -> Foe {
    Foe {
        dex: f(v, "dex") as u32,
        name: s(v, "name"),
        behavior: s(v, "behavior"),
        hp: f(v, "hp"),
        spd: f(v, "spd"),
        dmg: f(v, "dmg"),
        xp: f(v, "xp"),
        shot_dmg: f(v, "shotDmg"),
        shot_cd: f(v, "shotCd"),
        range: f(v, "range"),
    }
}

impl Datos {
    pub fn load(file: &Path) -> Result<Self, String> {
        let txt = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
        Self::parse(&txt)
    }

    pub fn parse(txt: &str) -> Result<Self, String> {
        let v: Value = serde_json::from_str(txt).map_err(|e| format!("juego.json: {e}"))?;
        let dex = arr(&v, &["DEX"])
            .iter()
            .map(|p| Poke {
                dex: f(p, "dex") as u32,
                name: s(p, "name"),
                types: arr(p, &["types"]).iter().filter_map(|t| t.as_str().map(String::from)).collect(),
                hp: f(p, "hp"),
                spd: f(p, "spd"),
            })
            .collect();
        let moves = arr(&v, &["Moves", "ALL"])
            .iter()
            .map(|m| Move {
                id: s(m, "id"),
                name: s(m, "name"),
                typ: s(m, "type"),
                kind: s(m, "kind"),
                cd: f(m, "cd"),
                dmg: f(m, "dmg"),
                radius: f(m, "radius"),
                max_lvl: (f(m, "maxLvl") as u32).max(1),
            })
            .collect();
        let cast = arr(&v, &["Enemies", "cast"])
            .iter()
            .map(|t| CastTier { from: f(t, "from"), list: arr(t, &["list"]).iter().map(foe).collect() })
            .collect();
        let bosses = arr(&v, &["Enemies", "BOSSES"]).iter().map(|b| Boss { at: f(b, "at"), foe: foe(b) }).collect();
        let chart = v
            .get("Types")
            .and_then(|t| t.get("CHART"))
            .and_then(Value::as_object)
            .map(|o| {
                o.iter()
                    .map(|(a, row)| {
                        let r = row.as_object().map(|r| r.iter().map(|(d, m)| (d.clone(), m.as_f64().unwrap_or(1.0) as f32)).collect()).unwrap_or_default();
                        (a.clone(), r)
                    })
                    .collect()
            })
            .unwrap_or_default();
        let en = v
            .get("EN")
            .and_then(Value::as_object)
            .map(|o| o.iter().filter_map(|(k, x)| x.as_str().map(|x| (k.clone(), x.to_string()))).collect())
            .unwrap_or_default();
        let d = Datos { dex, moves, cast, bosses, chart, en };
        if d.dex.is_empty() || d.cast.is_empty() {
            return Err("juego.json sin Pokédex o sin enemigos: ejecuta node tools/export_nativo.cjs".into());
        }
        Ok(d)
    }

    pub fn poke(&self, dex: u32) -> Option<&Poke> {
        self.dex.iter().find(|p| p.dex == dex)
    }

    pub fn mv(&self, id: &str) -> Option<&Move> {
        self.moves.iter().find(|m| m.id == id)
    }

    /// La lista de enemigos que toca en el segundo `t` (la última cuyo `from` ya pasó).
    pub fn cast_at(&self, t: f32) -> &[Foe] {
        self.cast.iter().rev().find(|c| c.from <= t).or(self.cast.first()).map(|c| c.list.as_slice()).unwrap_or(&[])
    }

    /// Multiplicador de tipos como `G.Types.mult` (producto sobre los tipos del defensor).
    pub fn type_mult(&self, atk: &str, def: &[String]) -> f32 {
        let row = self.chart.get(atk);
        def.iter().map(|d| row.and_then(|r| r.get(d)).copied().unwrap_or(1.0)).product()
    }

    /// Texto en inglés si lo hay (la clave es el texto en español).
    pub fn tr<'a>(&'a self, es: &'a str, english: bool) -> &'a str {
        if english { self.en.get(es).map(String::as_str).unwrap_or(es) } else { es }
    }
}

#[cfg(test)]
pub fn real() -> Datos {
    Datos::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("datos/juego.json")).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lee_los_datos_de_la_web() {
        let d = real();
        let pika = d.poke(25).unwrap();
        assert_eq!(pika.name, "Pikachu");
        assert_eq!(pika.types, vec!["electric".to_string()]);
        assert!(pika.hp > 0.0 && pika.spd > 0.0);
        assert!(d.dex.len() > 500, "{} Pokémon", d.dex.len());
        assert!(d.moves.len() > 100);
        let t = d.mv("tackle").unwrap();
        assert_eq!(t.kind, "melee");
        assert!(t.cd > 0.0 && t.dmg > 0.0);
        assert!(!d.bosses.is_empty());
    }

    #[test]
    fn enemigos_por_tiempo() {
        let d = real();
        let a = d.cast_at(0.0);
        assert!(!a.is_empty());
        assert!(a.iter().all(|e| e.hp > 0.0 && e.spd > 0.0 && e.dex > 0));
        // Más tarde salen enemigos más fuertes.
        let hp = |l: &[Foe]| l.iter().map(|e| e.hp).sum::<f32>() / l.len() as f32;
        assert!(hp(d.cast_at(600.0)) > hp(a));
    }

    #[test]
    fn tabla_de_tipos_como_la_web() {
        let d = real();
        assert_eq!(d.type_mult("fire", &["grass".into()]), 2.0);
        assert_eq!(d.type_mult("normal", &["ghost".into()]), 0.0);
        assert_eq!(d.type_mult("water", &["fire".into(), "ground".into()]), 4.0);
        assert_eq!(d.type_mult("electric", &["normal".into()]), 1.0);
    }

    #[test]
    fn traducciones() {
        let d = real();
        assert!(d.en.len() > 1000);
        assert_eq!(d.tr("texto que no existe", true), "texto que no existe");
    }
}
