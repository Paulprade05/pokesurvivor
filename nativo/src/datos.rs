//! Datos del juego (fase 1 de la ruta A): los mismos que usa la web, exportados de `js/data`
//! a `nativo/datos/juego.json` por `tools/export_nativo.cjs` (lo llama `tools/build.js`).
//! Aquí sólo se leen y se dan con tipos de Rust; no se copia ningún número a mano.

use serde_json::Value;
use std::rc::Rc;
use std::collections::HashMap;
use std::path::Path;

#[derive(Clone, Debug, PartialEq)]
pub struct Poke {
    pub dex: u32,
    pub name: String,
    pub types: Vec<String>,
    pub hp: f32,
    pub spd: f32,
    /// Ataque base y cuánto rinde con ataques físicos (pa) y especiales (sa).
    pub atk: f32,
    pub pa: f32,
    pub sa: f32,
    /// Defensa física y especial base.
    pub df: f32,
    pub sd: f32,
    /// Legendario o singular (sale en las grietas).
    pub leg: bool,
    /// Suma de estadísticas base (el huevo de Chansey reparte las líneas por la de su última fase).
    pub bst: f32,
    /// Rareza en la Pokédex (1 común… 5): el Pokémon perdido sale de las 3 primeras.
    pub rarity: u32,
    /// Generación (banner del gacha).
    pub region: u32,
}

impl Poke {
    /// Lado fuerte (`G.Stats.sideOf`): físico salvo que el especial rinda más.
    pub fn side(&self) -> &'static str {
        if self.sa > self.pa { "special" } else { "physical" }
    }
}

/// Multiplicador del daño que recibe quien tiene esa defensa base (`G.Stats.taken`).
pub fn guard(def: f32) -> f32 {
    (75.0 / def.max(5.0)).powf(0.35).clamp(0.78, 1.25)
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
    /// Disparos del abanico (fan), zonas como mucho (zoner) y a quién llama (summoner).
    pub fan_n: u32,
    pub zones: u32,
    pub minion: u32,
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
    /// De un dúo (salen dos a la vez; cada uno pega ×0,8).
    pub duo: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Move {
    pub id: String,
    pub name: String,
    pub typ: String,
    pub kind: String,
    pub desc: String,
    /// physical, special o vacío (potenciadores).
    pub cat: String,
    pub cd: f32,
    pub dmg: f32,
    pub radius: f32,
    pub max_lvl: u32,
    /// Texto de cada mejora (la del nivel n → n+1 es `ups[n-1]`).
    pub ups: Vec<String>,
    /// Lo que cambia cada mejora (`ups[n-1].m`), para agrandarlo con la rareza de su carta.
    pub up_m: Vec<Vec<(String, f32)>>,
    /// Los números del ataque en cada nivel, ya calculados por la web (`G.Moves.instance`).
    pub lvls: Vec<MoveStats>,
    /// Columna: sobre ti («self») o en el enemigo («target»).
    pub anchor: String,
    /// Barrido: «exec» (Canto Mortal) o «cut» (Brecha Negra).
    pub mode: String,
    /// Potenciador: qué sube (patk, satk, spd, def, regen, atk).
    pub stat: String,
    /// Su evolución (moves.js EVO + evolve), si la tiene.
    pub evo: Option<Evo>,
    /// Los números propios de su mecánica única (wave, conf, lift, crit2...) en cada nivel: los de moves.js
    /// (UQ_DEF) con los de ese nivel encima. Los sueltos van como lista de uno.
    pub xl: Vec<Rc<Xn>>,
}

/// Números extra de un ataque por nombre (los de su mecánica única).
pub type Xn = std::collections::HashMap<String, Vec<f32>>;

/// Los números (y listas de números) de un objeto JSON, encima de `base`.
fn xn_of(base: &Xn, v: Option<&Value>) -> Xn {
    let mut out = base.clone();
    if let Some(o) = v.and_then(Value::as_object) {
        for (k, x) in o {
            if let Some(n) = x.as_f64() {
                out.insert(k.clone(), vec![n as f32]);
            } else if let Some(a) = x.as_array() {
                let ns: Vec<f32> = a.iter().filter_map(Value::as_f64).map(|n| n as f32).collect();
                if ns.len() == a.len() && !ns.is_empty() {
                    out.insert(k.clone(), ns);
                }
            }
        }
    }
    out
}

/// Evolución de un ataque: nombre, la pasiva que pide (a la mitad de su tope), texto de la carta
/// y sus números al nivel máximo ya evolucionado (`EVO_LVL` de export_nativo.cjs).
#[derive(Clone, Debug, PartialEq)]
pub struct Evo {
    pub name: String,
    pub needs: String,
    pub text: String,
    pub st: MoveStats,
    pub x: Rc<Xn>,
}

/// Qué números de una familia cambian con los pasivos (`G.Moves.PASSIVE_RULES`): a ×Amplitud, ah ×(1+(A−1)/2),
/// d ×Persistencia, s ×Propulsión, s2 ×Propulsión², si ÷Propulsión; n: +cantidad por carta de Réplica.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PassRule {
    pub a: Vec<String>,
    pub ah: Vec<String>,
    pub d: Vec<String>,
    pub s: Vec<String>,
    pub s2: Vec<String>,
    pub si: Vec<String>,
    pub n: f32,
}

/// Números de un ataque a un nivel (`G.Moves.instance`). Lo que no tiene, a 0.
/// (Los estados: cargas de quemadura y veneno, fracción de ralentización, segundos de aturdir.)
macro_rules! move_stats {
    ($($f:ident = $k:literal),* $(,)?) => {
        #[derive(Clone, Copy, Debug, Default, PartialEq)]
        pub struct MoveStats { $(pub $f: f32,)* }
        impl MoveStats {
            fn from_json(l: &Value) -> Self {
                MoveStats { $($f: f(l, $k),)* }
            }
            /// El número de nombre `k` de la web (para las reglas de los pasivos, `PASSIVE_RULES`).
            pub fn key_mut(&mut self, k: &str) -> Option<&mut f32> {
                match k { $($k => Some(&mut self.$f),)* _ => None }
            }
        }
    };
}
move_stats! {
    cd = "cd",
    dmg = "dmg",
    speed = "speed",
    count = "count",
    spread = "spread",
    pierce = "pierce",
    life = "life",
    size = "size",
    radius = "radius",
    arc = "arc",
    knock = "knock",
    burn = "burn",
    poison = "poison",
    slow = "slow",
    stun = "stun",
    width = "width",
    amount = "amount",
    dur = "dur",
    stacks = "stacks",
    homing = "homing",
    bounce = "bounce",
    rate = "rate",
    range = "range",
    hex = "hex",
    charge = "charge",
    pull = "pull",
    grav = "grav",
    cd_min = "cdMin",
    curl = "curl",
    height = "height",
    turn = "turn",
    pct = "pct",
    delay = "delay",
    ring = "ring",
    knock_up = "knockUp",
    drain = "drain",
    blast = "blast",
    heal = "heal",
    zones = "zones",
    follow = "follow",
}

/// Un punto de la curva de la horda (`CURVE` de export_nativo.cjs): multiplicadores por reloj.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CurvePt {
    pub t: f32,
    /// Tiempo efectivo (`G.Enemies.eff`): los tramos de la horda van por él.
    pub eff: f32,
    pub hp: f32,
    pub dmg: f32,
    pub spd: f32,
    pub xp: f32,
    /// Enemigos por segundo y tope de vivos.
    pub rate: f32,
    pub cap: f32,
    pub boss_hp: f32,
    pub boss_dmg: f32,
}

/// Regla de evolución en partida (`G.EVO[dex]`): de `f`, por `k` (lv, move, trade, coins, steps, bosses, damage,
/// kills, item, friend), a nivel `lv` del juego (o `q`: bebé), con `n` (cuántos) y `mv`/`mt` (movimiento o tipo).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EvoRule {
    pub f: u32,
    pub k: String,
    pub lv: f32,
    pub q: bool,
    pub n: f32,
    pub mv: String,
    pub mt: String,
}

#[derive(Clone, Debug, Default)]
pub struct Datos {
    pub dex: Vec<Poke>,
    pub moves: Vec<Move>,
    pub cast: Vec<CastTier>,
    pub bosses: Vec<Boss>,
    pub curve: Vec<CurvePt>,
    /// Ataque → defensa → multiplicador (sólo lo que no es ×1).
    pub chart: HashMap<String, HashMap<String, f32>>,
    /// Ataques que pueden salir por tipo (`G.Moves.POOL`).
    pub pool: HashMap<String, Vec<String>>,
    /// Ataque inicial de los iniciales (`G.STARTER_BY`).
    pub start_move: HashMap<u32, String>,
    /// Carpeta de cada bioma en `assets/tiles-pmd/` (`G.TILESETS[bi].key`).
    pub tilesets: Vec<String>,
    /// Nombre de cada bioma (`G.Tiles.BIOMES`, sin «Grieta · »).
    pub biome_names: Vec<String>,
    /// Líquido de cada bioma (water, swamp, lava, poison, spark, ice).
    pub biome_liq: Vec<String>,
    /// Color de cada tipo (r, g, b de 0 a 1), de `G.U.TYPE_COLOR`.
    pub type_color: HashMap<String, (f32, f32, f32)>,
    /// Español → inglés.
    pub en: HashMap<String, String>,
    /// Cómo se llega a cada Pokémon en partida (`G.EVO`: de quién, por qué y a qué nivel).
    pub evo: HashMap<u32, EvoRule>,
    /// Canciones (audio.js MUSIC) y la de cada bioma (BIOME_MUSIC).
    pub music: Value,
    pub biome_music: Vec<String>,
    /// Pokémon para elegir al empezar (STARTERS, en su orden).
    pub starters: Vec<u32>,
    /// Pokémon con sprite y si flota (SPRITES).
    pub sprites: HashMap<u32, bool>,
    /// La curva de Sin fin pasado el minuto 30 (CURVE_END).
    pub curve_end: Vec<CurvePt>,
    /// Reglas de los pasivos por familia y tope de cantidad extra (`G.Moves.EXTRA_MAX`).
    pub pass_rules: HashMap<String, PassRule>,
    pub extra_max: f32,
    /// Lo que multiplica y lo que suma en las mejoras (`G.Moves.MULT` / `ADD`).
    pub mv_mult: Vec<String>,
    pub mv_add: Vec<String>,
    /// Arenas de la grieta: bioma de la primera y, por tipo, (tipo, charcos, columnas, clima, claro).
    pub arena_first: usize,
    pub arenas: Vec<ArenaTh>,
    /// Habilidades de cada Pokémon: [1, 2 o "", oculta o ""] (G.DEX_ABIL).
    pub dex_abil: HashMap<u32, [String; 3]>,
    /// Nombre (es, en) y texto (d, d2) de cada habilidad (G.ABIL, AbilityFX.FX).
    pub abil: HashMap<String, (String, String)>,
    pub abil_d: HashMap<String, (String, String)>,
    /// Formas finales (G.Fam.FINALS) y los que tienen sprite shiny (SPRITE_META sh).
    pub finals: std::collections::HashSet<u32>,
    pub shiny: std::collections::HashSet<u32>,
    /// Índices para no buscar en listas de mil (poke y mv se llaman miles de veces por fotograma).
    pub idx: HashMap<u32, usize>,
    pub mv_idx: HashMap<String, usize>,
    /// Hijos de cada Pokémon (G.Fam KIDS, sólo los que están en el juego).
    pub kids: HashMap<u32, Vec<u32>>,
    /// MT: quién puede aprender cada una (G.TM_MOVES) y su precio (G.TM_PRICE).
    pub tm_moves: Vec<(String, Vec<u32>)>,
    pub tm_price: HashMap<String, u32>,
    /// Megaevoluciones (G.MEGA): su Poke (dex = id de la mega, 10033...) va aparte de la Pokédex; `poke()` las encuentra.
    pub megas: Vec<Mega>,
    /// Las megas de cada Pokémon (G.MEGA_OF: Charizard y Mewtwo tienen dos, X e Y).
    pub mega_of: HashMap<u32, Vec<u32>>,
    /// La aldea (G.VILLAGE con el plano ya construido), tal cual: la lee village.rs.
    pub village: Option<Value>,
}

/// Una megaevolución (data/megas.js).
#[derive(Clone, Debug)]
pub struct Mega {
    pub id: u32,
    /// El Pokémon que megaevoluciona.
    pub dex: u32,
    pub name: (String, String),
    pub stone: (String, String),
    pub abil: String,
    pub mon: Poke,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ArenaTh {
    pub typ: String,
    pub pools: f64,
    pub pillars: f64,
    pub weather: String,
    pub clear: f64,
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

/// "#rrggbb" → (r, g, b) de 0 a 1.
pub fn hex(s: &str) -> Option<(f32, f32, f32)> {
    let h = s.strip_prefix('#')?;
    if h.len() != 6 {
        return None;
    }
    let c = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok().map(|x| x as f32 / 255.0);
    Some((c(0)?, c(2)?, c(4)?))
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
        fan_n: f(v, "fanN") as u32,
        zones: f(v, "zones") as u32,
        minion: f(v, "minion") as u32,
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
                atk: f(p, "atk"),
                pa: f(p, "pa"),
                sa: f(p, "sa"),
                df: f(p, "df"),
                sd: f(p, "sd"),
                leg: p.get("leg").and_then(Value::as_bool).unwrap_or(false),
                bst: p.get("bst").and_then(Value::as_f64).unwrap_or(0.0) as f32,
                rarity: p.get("rarity").and_then(Value::as_u64).unwrap_or(1) as u32,
                region: p.get("gen").and_then(Value::as_u64).unwrap_or(1) as u32,
            })
            .collect();
        let lvls = |id: &str| -> Vec<MoveStats> {
            v.get("MOVE_LVL")
                .and_then(|x| x.get(id))
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .map(MoveStats::from_json)
                        .collect()
                })
                .unwrap_or_default()
        };
        // (Los movimientos Z van detrás, con id «z-<tipo>» y un solo nivel: el de su definición.)
        let zs: Vec<&Value> = v.get("Moves").and_then(|m| m.get("Z")).and_then(Value::as_object).map(|o| o.values().collect()).unwrap_or_default();
        let moves = arr(&v, &["Moves", "ALL"])
            .iter()
            .chain(zs)
            .map(|m| {
                let id = s(m, "id");
                let z = m.get("z").and_then(Value::as_bool).unwrap_or(false);
                let def = xn_of(&Xn::new(), Some(m));
                let rows = v.get("MOVE_LVL").and_then(|x| x.get(id.as_str())).and_then(Value::as_array);
                let xl = if z { vec![Rc::new(def.clone())] } else { rows.map(|a| a.iter().map(|r| Rc::new(xn_of(&def, Some(r)))).collect()).unwrap_or_default() };
                Move {
                    name: s(m, "name"),
                    typ: s(m, "type"),
                    kind: s(m, "kind"),
                    desc: s(m, "desc"),
                    cat: s(m, "cat"),
                    ups: arr(m, &["ups"]).iter().map(|u| s(u, "t")).collect(),
                    up_m: arr(m, &["ups"])
                        .iter()
                        .map(|u| {
                            u.get("m")
                                .and_then(Value::as_object)
                                .map(|o| o.iter().filter_map(|(k, x)| x.as_f64().map(|x| (k.clone(), x as f32))).collect())
                                .unwrap_or_default()
                        })
                        .collect(),
                    lvls: if z { vec![MoveStats::from_json(m)] } else { lvls(&id) },
                    cd: f(m, "cd"),
                    dmg: f(m, "dmg"),
                    radius: f(m, "radius"),
                    max_lvl: (f(m, "maxLvl") as u32).max(1),
                    anchor: s(m, "anchor"),
                    mode: s(m, "mode"),
                    stat: s(m, "stat"),
                    evo: v.get("EVO_LVL").and_then(|e| e.get(id.as_str())).map(|e| Evo {
                        name: s(e, "name"),
                        needs: s(e, "needs"),
                        text: s(e, "text"),
                        st: e.get("s").map(MoveStats::from_json).unwrap_or_default(),
                        x: Rc::new(xn_of(&def, e.get("s"))),
                    }),
                    xl,
                    id,
                }
            })
            .collect();
        let cast = arr(&v, &["Enemies", "cast"])
            .iter()
            .map(|t| CastTier { from: f(t, "from"), list: arr(t, &["list"]).iter().map(foe).collect() })
            .collect();
        let bosses = arr(&v, &["Enemies", "BOSSES"]).iter().map(|b| Boss { at: f(b, "at"), foe: foe(b), duo: b.get("duo").and_then(Value::as_bool).unwrap_or(false) }).collect();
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
        let pool = v
            .get("Moves")
            .and_then(|m| m.get("POOL"))
            .and_then(Value::as_object)
            .map(|o| o.iter().map(|(k, l)| (k.clone(), l.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default())).collect())
            .unwrap_or_default();
        let start_move = v
            .get("STARTER_BY")
            .and_then(Value::as_object)
            .map(|o| o.iter().filter_map(|(k, x)| Some((k.parse().ok()?, x.get("start")?.as_str()?.to_string()))).collect())
            .unwrap_or_default();
        let type_color = v
            .get("TYPE_COLOR")
            .and_then(Value::as_object)
            .map(|o| o.iter().filter_map(|(k, x)| Some((k.clone(), hex(x.as_str()?)?))).collect())
            .unwrap_or_default();
        let rows = |k: &str| -> Vec<CurvePt> {
            arr(&v, &[k, "rows"])
                .iter()
                .filter_map(|r| {
                    let a: Vec<f32> = r.as_array()?.iter().map(|x| x.as_f64().unwrap_or(0.0) as f32).collect();
                    (a.len() >= 10).then(|| CurvePt { t: a[0], eff: a[1], hp: a[2], dmg: a[3], spd: a[4], xp: a[5], rate: a[6], cap: a[7], boss_hp: a[8], boss_dmg: a[9] })
                })
                .collect()
        };
        let curve = rows("CURVE");
        let curve_end = rows("CURVE_END");
        let mut ts: Vec<(usize, String)> = arr(&v, &["TILESETS"]).iter().map(|t| (f(t, "bi") as usize, s(t, "key"))).collect();
        ts.sort();
        let tilesets = ts.into_iter().map(|(_, k)| k).collect();
        let biome_names = arr(&v, &["BIOME_NAME"]).iter().filter_map(Value::as_str).map(|n| n.trim_start_matches("Grieta · ").to_string()).collect();
        let biome_liq = arr(&v, &["BIOME_LIQ"]).iter().filter_map(Value::as_str).map(String::from).collect();
        let strs = |r: &Value, k: &str| -> Vec<String> { arr(r, &[k]).iter().filter_map(Value::as_str).map(String::from).collect() };
        let pass_rules = v
            .get("Moves")
            .and_then(|m| m.get("PASSIVE_RULES"))
            .and_then(Value::as_object)
            .map(|o| {
                o.iter()
                    .map(|(k, r)| {
                        (k.clone(), PassRule { a: strs(r, "a"), ah: strs(r, "ah"), d: strs(r, "d"), s: strs(r, "s"), s2: strs(r, "s2"), si: strs(r, "si"), n: f(r, "n") })
                    })
                    .collect()
            })
            .unwrap_or_default();
        let extra_max = v.get("Moves").map(|m| f(m, "EXTRA_MAX")).filter(|x| *x > 0.0).unwrap_or(4.0);
        let evo = v
            .get("EVO")
            .and_then(Value::as_object)
            .map(|o| {
                o.iter()
                    .filter_map(|(k, r)| {
                        Some((
                            k.parse::<u32>().ok()?,
                            EvoRule { f: f(r, "f") as u32, k: s(r, "k"), lv: f(r, "lv"), q: f(r, "q") > 0.0, n: f(r, "n"), mv: s(r, "mv"), mt: s(r, "mt") },
                        ))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let strs = |k: &str| arr(&v, &["Moves", k]).iter().filter_map(|x| x.as_str().map(String::from)).collect::<Vec<_>>();
        let (mv_mult, mv_add) = (strs("MULT"), strs("ADD"));
        let arena_first = v.get("ARENA").map(|a| f(a, "first") as usize).unwrap_or(3);
        let arenas = arr(&v, &["ARENA", "list"])
            .iter()
            .map(|a| ArenaTh {
                typ: s(a, "type"),
                pools: a.get("pools").and_then(Value::as_f64).unwrap_or(0.0),
                pillars: a.get("pillars").and_then(Value::as_f64).unwrap_or(0.0),
                weather: s(a, "weather"),
                clear: a.get("clear").and_then(Value::as_f64).unwrap_or(0.0),
            })
            .collect();
        let sv = |x: Option<&Value>| x.and_then(Value::as_str).unwrap_or("").to_string();
        let mut dex_abil = HashMap::new();
        if let Some(o) = v.get("DEX_ABIL").and_then(Value::as_object) {
            for (k, l) in o {
                if let Ok(n) = k.parse::<u32>() {
                    dex_abil.insert(n, [sv(l.get(0)), sv(l.get(1)), sv(l.get(2))]);
                }
            }
        }
        let mut abil = HashMap::new();
        if let Some(o) = v.get("ABIL").and_then(Value::as_object) {
            for (k, l) in o {
                abil.insert(k.clone(), (sv(l.get(0)), sv(l.get(1))));
            }
        }
        let mut abil_d = HashMap::new();
        if let Some(o) = v.get("AbilityFX").and_then(|a| a.get("FX")).and_then(Value::as_object) {
            for (k, l) in o {
                abil_d.insert(k.clone(), (sv(l.get("d")), sv(l.get("d2"))));
            }
        }
        let mut tm_moves: Vec<(String, Vec<u32>)> = v.get("TM_MOVES").and_then(Value::as_object).map(|o| o.iter().map(|(k, l)| (k.clone(), l.as_array().map(|a| a.iter().filter_map(|x| x.as_u64().map(|n| n as u32)).collect()).unwrap_or_default())).collect()).unwrap_or_default();
        tm_moves.sort_by(|a, b| a.0.cmp(&b.0));
        let tm_price = v.get("TM_PRICE").and_then(Value::as_object).map(|o| o.iter().filter_map(|(k, x)| Some((k.clone(), x.as_u64()? as u32))).collect()).unwrap_or_default();
        let pair = |x: &Value| (x.get(0).and_then(Value::as_str).unwrap_or("").to_string(), x.get(1).and_then(Value::as_str).unwrap_or("").to_string());
        let mut megas: Vec<Mega> = v
            .get("MEGA")
            .and_then(Value::as_object)
            .map(|o| {
                o.values()
                    .map(|m| {
                        let name = pair(&m["name"]);
                        Mega {
                            id: f(m, "id") as u32,
                            dex: f(m, "dex") as u32,
                            stone: pair(&m["stone"]),
                            abil: s(m, "abil"),
                            mon: Poke {
                                dex: f(m, "id") as u32,
                                name: name.0.clone(),
                                types: arr(m, &["types"]).iter().filter_map(|t| t.as_str().map(String::from)).collect(),
                                hp: f(m, "hp"),
                                spd: f(m, "spd"),
                                atk: f(m, "atk"),
                                pa: f(m, "pa"),
                                sa: f(m, "sa"),
                                df: f(m, "df"),
                                sd: f(m, "sd"),
                                leg: false,
                                bst: 0.0,
                                rarity: 6,
                                region: 0,
                            },
                            name,
                        }
                    })
                    .collect()
            })
            .unwrap_or_default();
        megas.sort_by_key(|m| m.id);
        let mega_of = v
            .get("MEGA_OF")
            .and_then(Value::as_object)
            .map(|o| o.iter().filter_map(|(k, x)| Some((k.parse().ok()?, x.as_array()?.iter().filter_map(|i| i.as_u64().map(|n| n as u32)).collect()))).collect())
            .unwrap_or_default();
        let finals = arr(&v, &["Fam", "FINALS"]).iter().filter_map(|x| x.as_u64().map(|n| n as u32)).collect();
        let shiny = arr(&v, &["SPRITES"]).iter().filter(|x| x.get(2).and_then(Value::as_u64) == Some(1)).filter_map(|x| x.get(0)?.as_u64().map(|n| n as u32)).collect();
        let d = Datos { dex, moves, cast, bosses, curve, chart, pool, start_move, tilesets, biome_names, biome_liq, type_color, en, pass_rules, extra_max, mv_mult, mv_add, arena_first, arenas, evo, music: v.get("MUSIC").cloned().unwrap_or(Value::Null), biome_music: arr(&v, &["BIOME_MUSIC"]).iter().filter_map(|x| x.as_str().map(String::from)).collect(), starters: arr(&v, &["STARTERS"]).iter().map(|x| f(x, "dex") as u32).filter(|&d| d > 0).collect(), sprites: arr(&v, &["SPRITES"]).iter().filter_map(|x| Some((x.get(0)?.as_u64()? as u32, x.get(1)?.as_u64()? == 1))).collect(), curve_end, dex_abil, abil, abil_d, finals, shiny, idx: HashMap::new(), mv_idx: HashMap::new(), kids: HashMap::new(), tm_moves, tm_price, megas, mega_of, village: v.get("VILLAGE").cloned() };
        let mut d = d;
        d.idx = d.dex.iter().enumerate().map(|(i, p)| (p.dex, i)).collect();
        d.mv_idx = d.moves.iter().enumerate().map(|(i, m)| (m.id.clone(), i)).collect();
        let mut kids: HashMap<u32, Vec<u32>> = HashMap::new();
        for (&k, r) in &d.evo {
            if d.idx.contains_key(&k) && d.idx.contains_key(&r.f) && r.f != k {
                kids.entry(r.f).or_default().push(k);
            }
        }
        for l in kids.values_mut() {
            l.sort();
        }
        d.kids = kids;
        if d.dex.is_empty() || d.cast.is_empty() || d.curve.is_empty() {
            return Err("juego.json sin Pokédex o sin enemigos: ejecuta node tools/export_nativo.cjs".into());
        }
        Ok(d)
    }

    pub fn poke(&self, dex: u32) -> Option<&Poke> {
        match self.idx.get(&dex).and_then(|&i| self.dex.get(i)) {
            Some(p) if p.dex == dex => Some(p),
            _ if dex >= 10000 => self.mega(dex).map(|m| &m.mon),
            _ => self.dex.iter().find(|p| p.dex == dex),
        }
    }

    /// Una megaevolución por su id.
    pub fn mega(&self, id: u32) -> Option<&Mega> {
        self.megas.binary_search_by_key(&id, |m| m.id).ok().map(|i| &self.megas[i])
    }
    /// Las megas de un Pokémon (ids).
    pub fn mega_ids(&self, dex: u32) -> &[u32] {
        self.mega_of.get(&dex).map(|v| v.as_slice()).unwrap_or(&[])
    }

    pub fn mv(&self, id: &str) -> Option<&Move> {
        match self.mv_idx.get(id).and_then(|&i| self.moves.get(i)) {
            Some(m) if m.id == id => Some(m),
            _ => self.moves.iter().find(|m| m.id == id),
        }
    }

    /// Ataques que le pueden salir a un Pokémon: los normales y los de sus tipos (`G.Moves.poolFor`, sin los enseñados).
    pub fn pool_for(&self, types: &[String]) -> Vec<String> {
        let mut out: Vec<String> = vec![];
        for t in std::iter::once("normal").chain(types.iter().map(String::as_str)) {
            for id in self.pool.get(t).into_iter().flatten() {
                if !out.contains(id) {
                    out.push(id.clone());
                }
            }
        }
        out
    }

    /// Ataque con el que empieza: el suyo si es inicial; si no, el primero de su tipo que ataque.
    pub fn start_move_for(&self, dex: u32) -> Option<String> {
        if let Some(m) = self.start_move.get(&dex) {
            return Some(m.clone());
        }
        let p = self.poke(dex)?;
        p.types
            .iter()
            .chain(std::iter::once(&"normal".to_string()))
            .flat_map(|t| self.pool.get(t).into_iter().flatten())
            .find(|id| self.mv(id).is_some_and(|m| m.kind != "buff" && !m.lvls.is_empty()))
            .cloned()
    }

    /// La curva de la horda en el segundo `t` (interpolada; pasado el final, el último punto con `eff` al ritmo del reloj).
    pub fn curve_at(&self, t: f32) -> CurvePt {
        let c = &self.curve;
        if c.is_empty() {
            return CurvePt { hp: 1.0, dmg: 1.0, spd: 1.0, xp: 1.0, rate: 1.0, cap: 50.0, boss_hp: 1.0, boss_dmg: 1.0, ..Default::default() };
        }
        if t <= c[0].t {
            return c[0];
        }
        for w in c.windows(2) {
            let (a, b) = (w[0], w[1]);
            if t <= b.t {
                let k = (t - a.t) / (b.t - a.t);
                let l = |x: f32, y: f32| x + (y - x) * k;
                return CurvePt {
                    t,
                    eff: l(a.eff, b.eff),
                    hp: l(a.hp, b.hp),
                    dmg: l(a.dmg, b.dmg),
                    spd: l(a.spd, b.spd),
                    xp: l(a.xp, b.xp),
                    rate: l(a.rate, b.rate),
                    cap: l(a.cap, b.cap),
                    boss_hp: l(a.boss_hp, b.boss_hp),
                    boss_dmg: l(a.boss_dmg, b.boss_dmg),
                };
            }
        }
        let last = *c.last().unwrap();
        CurvePt { t, eff: last.eff + (t - last.t), ..last }
    }

    /// Bolsa de enemigos para el tiempo efectivo `eff` (`G.Enemies.bagAt`): todos los tramos ya
    /// abiertos; los viejos (más de 260 de diferencia) pesan 3 y los recientes 10.
    pub fn bag_at(&self, eff: f32) -> Vec<(&Foe, u32)> {
        let mut out = vec![];
        for tier in &self.cast {
            if eff < tier.from {
                continue;
            }
            let w = if eff - tier.from > 260.0 { 3 } else { 10 };
            out.extend(tier.list.iter().map(|f| (f, w)));
        }
        if out.is_empty() {
            if let Some(t) = self.cast.first() {
                out.extend(t.list.iter().map(|f| (f, 1)));
            }
        }
        out
    }

    /// La lista del tramo más nuevo ya abierto en el tiempo efectivo `eff`.
    pub fn cast_at(&self, eff: f32) -> &[Foe] {
        self.cast.iter().rev().find(|c| c.from <= eff).or(self.cast.first()).map(|c| c.list.as_slice()).unwrap_or(&[])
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
        // Los números de cada nivel vienen de la web: Impactrueno a nivel 2 lanza 2.
        let ts = d.mv("thunder-shock").unwrap();
        assert_eq!(ts.lvls.len(), ts.max_lvl as usize);
        assert_eq!(ts.lvls[0].count, 1.0);
        assert_eq!(ts.lvls[1].count, 2.0);
        assert_eq!(ts.ups.len(), ts.max_lvl as usize - 1);
        assert_eq!(d.start_move_for(25).as_deref(), Some("thunder-shock"));
        assert_eq!(d.start_move_for(1).as_deref(), Some("vine-whip"));
        let pool = d.pool_for(&pika.types);
        assert!(pool.contains(&"tackle".to_string()) && pool.contains(&"thunder-shock".to_string()));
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
    fn curva_de_la_horda() {
        let d = real();
        let c0 = d.curve_at(0.0);
        assert_eq!(c0.cap, 28.0);
        let c = d.curve_at(302.5);
        let (a, b) = (d.curve_at(300.0), d.curve_at(305.0));
        assert!((c.rate - (a.rate + b.rate) / 2.0).abs() < 1e-4);
        assert!(d.curve_at(1200.0).dmg > d.curve_at(60.0).dmg);
        assert!(d.curve_at(2000.0).eff > d.curve_at(1800.0).eff);
        // Al principio sólo el primer tramo; luego entran más y los viejos pesan menos.
        let first = d.bag_at(0.0);
        assert!(first.iter().all(|(_, w)| *w == 10) && first.len() == d.cast[0].list.len());
        let late = d.bag_at(1000.0);
        assert!(late.len() > first.len() && late.iter().any(|(_, w)| *w == 3));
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
    fn colores_de_tipo() {
        let d = real();
        assert_eq!(hex("#ff0080"), Some((1.0, 0.0, 128.0 / 255.0)));
        assert!(d.type_color.contains_key("electric") && d.type_color.len() >= 18);
        assert_eq!(d.tilesets[0], "forest");
        assert!(d.tilesets.len() >= 21);
        assert_eq!(d.biome_names.len(), d.tilesets.len());
        assert_eq!(d.biome_names[0], "Bosque Umbrío");
        assert_eq!(d.biome_names[3], "Pradera Eterna");
        // Reglas de los pasivos (moves.js PASSIVE_RULES).
        let b = &d.pass_rules["beam"];
        assert_eq!(b.a, vec!["width"]);
        assert_eq!(b.ah, vec!["radius"]);
        assert_eq!(d.pass_rules["lob"].s2, vec!["grav"]);
        assert_eq!(d.pass_rules["orbit"].n, 1.0);
        assert_eq!(d.extra_max, 4.0);
        let col = d.mv("waterfall").unwrap();
        assert_eq!(col.anchor, "self");
        assert!(col.lvls[0].height > 0.0 && col.lvls[0].width > 0.0);
        assert_eq!(d.mv("perish-song").unwrap().mode, "exec");
        assert_eq!(d.mv("agility").unwrap().stat, "spd");
        // Evolución: Pistola Agua → Escaldar con Propulsión, el doble de daño y quema.
        let e = d.mv("water-gun").unwrap().evo.as_ref().unwrap();
        assert_eq!(e.name, "Escaldar");
        assert_eq!(e.needs, "pspd");
        let top = d.mv("water-gun").unwrap().lvls.last().unwrap().dmg;
        assert!((e.st.dmg - top * 2.0).abs() < 0.01);
        assert!(e.st.burn > 0.0);
    }

    #[test]
    fn traducciones() {
        let d = real();
        assert!(d.en.len() > 1000);
        assert_eq!(d.tr("texto que no existe", true), "texto que no existe");
    }
}
