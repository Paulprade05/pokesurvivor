//! Las firmas de los jefes (`G.BossSig` de `entities/enemy.js`): cada jefe tiene un ataque propio que usa cada
//! 13-16 s (9,5-11,5 enfurecido), con aviso y su nombre en pantalla. Los del calendario sin firma propia la sacan
//! de su tipo (`BY_TYPE`, con un toque según sus estadísticas: rápido, duro, especial o físico). Al pasar la
//! primera fase ganan una segunda firma (de otro tipo suyo o de uno afín, `FIRMA2`) y alternan las dos.
//!
//! Piezas hechas: strikes (lo que cae del cielo en un patrón), wave (ondas con hueco), beam (rayos cargados),
//! lines (tajos), orbs (orbes que te persiguen), pools (charcos), quake (anillos de terremoto), skyfall (se eleva
//! y cae en picado), shadow (se esconde y te persigue bajo el suelo) y barrier (barrera y anillos de disparos).
//! Las piezas que sólo usan los legendarios y algunos jefes del calendario van en firmas_leg.rs.

use super::firmas_leg::spin_orbs;
use super::jefes::{BossAi, Hazard, HzKind};
use super::*;

/// Opciones de una firma (los `o` de la web). Lo que no lleva, a 0 / vacío.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SigO {
    pub n: u32,
    pub pat: &'static str,
    pub kind: &'static str,
    pub r: f32,
    pub delay: f32,
    pub gaps: u32,
    pub spd: f32,
    pub slow: f32,
    pub sleep: bool,
    pub back: bool,
    pub heal: f32,
    pub soft: bool,
    pub split: bool,
    pub big: bool,
    pub fast: bool,
    pub turn: f32,
    pub k: f32,
    pub armor: f32,
    pub dur: f32,
    pub burst: u32,
    pub dir: &'static str,
    /// Toque según sus estadísticas: "fast", "bulk", "spec" o "phys" (sólo las de BY_TYPE).
    pub fl: &'static str,
    /// Lo propio de cada uno (los `o` de un solo jefe), separado por comas: "burn,rebirth"...
    pub x: &'static str,
    /// Clima que trae (sun, rain, snow, sand, fog).
    pub w: &'static str,
}

impl SigO {
    pub fn has(&self, k: &str) -> bool {
        self.x.split(',').any(|s| s == k)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sig {
    pub p: &'static str,
    pub name: &'static str,
    pub o: SigO,
}

const fn o() -> SigO {
    SigO {
        n: 0,
        pat: "",
        kind: "",
        r: 0.0,
        delay: 0.0,
        gaps: 0,
        spd: 0.0,
        slow: 0.0,
        sleep: false,
        back: false,
        heal: 0.0,
        soft: false,
        split: false,
        big: false,
        fast: false,
        turn: 0.0,
        k: 0.0,
        armor: 0.0,
        dur: 0.0,
        burst: 0,
        dir: "",
        fl: "",
        x: "",
        w: "",
    }
}

/// Firmas propias (SIG de la web): legendarios de las grietas y jefes del calendario más vistos.
fn sig_of(dex: u32) -> Option<Sig> {
    let s = |p, name, o| Some(Sig { p, name, o });
    match dex {
        // ----- legendarios y singulares (grietas) -----
        144 => s("wave", "Ventisca", SigO { n: 3, slow: 1.2, w: "snow", x: "ice", ..o() }),
        145 => s("storm", "Trueno", SigO { n: 3, w: "rain", ..o() }),
        146 => s("skyfall", "Ataque Aéreo", SigO { n: 3, kind: "fire", x: "ring", ..o() }),
        150 => s("barrier", "Barrera", SigO { armor: 0.85, dur: 3.6, burst: 3, x: "blow", ..o() }),
        151 => s("metronome", "Metrónomo", o()),
        243 => s("wave", "Chispazo", SigO { n: 3, gaps: 2, spd: 215.0, back: true, ..o() }),
        244 => s("strikes", "Estallido", SigO { n: 9, pat: "ring", r: 50.0, w: "sun", x: "byHp", ..o() }),
        245 => s("surf", "Surf", SigO { n: 2, ..o() }),
        249 => s("gale", "Aerochorro", SigO { x: "beam", ..o() }),
        250 => s("strikes", "Fuego Sagrado", SigO { n: 13, pat: "spiral", w: "sun", x: "burn,rebirth", ..o() }),
        251 => s("echo", "Premonición", SigO { n: 8, ..o() }),
        377 => s("quake", "Roca Afilada", SigO { dir: "out", x: "rocks", ..o() }),
        378 => s("quake", "Rayo Hielo", SigO { dir: "in", x: "freeze", ..o() }),
        379 => s("quake", "Defensa Férrea", SigO { armor: 0.6, dir: "both", ..o() }),
        380 => s("dashes", "Bola Neblina", SigO { n: 3, kind: "mist", x: "ghost", ..o() }),
        381 => s("dashes", "Resplandor", SigO { n: 2, x: "beam", ..o() }),
        382 => s("flood", "Pulso Primigenio", SigO { r: 250.0, n: 3, w: "rain", ..o() }),
        383 => s("fissure", "Filo del Abismo", SigO { n: 6, w: "sun", ..o() }),
        384 => s("pass", "Ascenso Draco", SigO { n: 3, ..o() }),
        385 => s("strikes", "Deseo Oculto", SigO { pat: "star", delay: 2.0, r: 44.0, ..o() }),
        386 => s("forms", "Psicoataque", o()),
        480 => s("yawn", "Bostezo", SigO { n: 5, ..o() }),
        481 => s("orbs", "Paranormal", SigO { n: 5, x: "conf", ..o() }),
        482 => s("bomb", "Explosión", o()),
        483 => s("timewarp", "Distorsión", o()),
        484 => s("lines", "Corte Vacío", SigO { pat: "star", n: 4, x: "open", ..o() }),
        485 => s("cage", "Lluvia Ígnea", SigO { x: "lava", ..o() }),
        486 => s("quake", "Agarrón", SigO { big: true, x: "grip", ..o() }),
        487 => s("shadow", "Golpe Umbrío", SigO { x: "puddle", ..o() }),
        488 => s("spin", "Danza Lunar", SigO { n: 3, heal: 0.06, ..o() }),
        489 => s("bubbles", "Danza Lluvia", SigO { n: 7, dur: 6.0, w: "rain", ..o() }),
        490 => s("swap", "Cambiaalmas", SigO { n: 4, ..o() }),
        491 => s("dark", "Brecha Negra", SigO { n: 4, sleep: true, ..o() }),
        492 => s("bloom", "Fulgor Semilla", SigO { kind: "flare", ..o() }),
        493 => s("strikes", "Sentencia", SigO { n: 10, pat: "around", big: true, x: "plate", ..o() }),
        494 => s("lines", "V de Fuego", SigO { pat: "v", ..o() }),
        638 => s("lines", "Espada Santa", SigO { pat: "grid", ..o() }),
        639 => s("dashes", "Espada Santa", SigO { n: 3, x: "rocks", ..o() }),
        640 => s("lines", "Hoja Aguda", SigO { pat: "zigzag", n: 5, ..o() }),
        641 => s("gale", "Vendaval", SigO { n: 3, x: "shift", ..o() }),
        642 => s("strikes", "Electormenta", SigO { pat: "rows", w: "rain", ..o() }),
        643 => s("strikes", "Llama Azul", SigO { n: 12, pat: "spiral", x: "embers", ..o() }),
        644 => s("dashes", "Ataque Fulgor", SigO { n: 2, kind: "elec", big: true, ..o() }),
        645 => s("strikes", "Fuerza Telúrica", SigO { pat: "lanes", w: "sand", ..o() }),
        646 => s("wave", "Mundo Gélido", SigO { n: 2, w: "snow", x: "freeze", ..o() }),
        647 => s("whirl", "Sable Místico", o()),
        648 => s("wave", "Canto Arcaico", SigO { n: 3, slow: 1.0, x: "dance", ..o() }),
        649 => s("lines", "Tecno Shock", SigO { pat: "cross", ..o() }),
        716 => s("bloom", "Geocontrol", SigO { kind: "geo", ..o() }),
        717 => s("skyfall", "Ala Mortífera", SigO { n: 3, kind: "dark", x: "drain", ..o() }),
        718 => s("strikes", "Mil Flechas", SigO { pat: "grid", ..o() }),
        719 => s("strikes", "Tormenta de Diamantes", SigO { n: 6, pat: "around", x: "shards", ..o() }),
        720 => s("warp", "Paso Dimensional", SigO { kind: "portals", ..o() }),
        721 => s("strikes", "Chorro de Vapor", SigO { n: 8, pat: "around", w: "fog", x: "blow", ..o() }),
        772 => s("lines", "Garra Brutal", SigO { pat: "claw", ..o() }),
        773 => s("multitype", "Multiataque", o()),
        785 => s("terrain", "Campo Eléctrico", o()),
        786 => s("terrain", "Campo Psíquico", SigO { x: "orbs", ..o() }),
        787 => s("terrain", "Campo de Hierba", SigO { x: "heal", ..o() }),
        788 => s("terrain", "Campo de Niebla", SigO { x: "fog", ..o() }),
        789 => s("splash", "Salpicadura", o()),
        790 => s("barrier", "Masa Cósmica", SigO { armor: 0.9, dur: 4.5, x: "pull", ..o() }),
        791 => s("dashes", "Meteoimpacto", SigO { n: 1, big: true, w: "sun", x: "charge", ..o() }),
        792 => s("dark", "Rayo Umbrío", SigO { n: 2, x: "sweep", ..o() }),
        800 => s("beam", "Láser Prisma", SigO { kind: "prism", ..o() }),
        801 => s("beam", "Cañón Floral", SigO { kind: "decay", ..o() }),
        802 => s("shadow", "Robasombra", SigO { n: 3, x: "steal", ..o() }),
        807 => s("dashes", "Puños Plasma", SigO { n: 4, kind: "elec", x: "short,live", ..o() }),
        808 => s("spin", "Cañón Resplandor", SigO { n: 4, x: "around", ..o() }),
        809 => s("strikes", "Ferropuño Doble", SigO { kind: "giant", ..o() }),
        888 => s("lines", "Tajo Supremo", SigO { pat: "star", n: 5, ..o() }),
        889 => s("barrier", "Embate Supremo", SigO { armor: 0.7, dur: 2.4, x: "rush", ..o() }),
        890 => s("beam", "Rayo Infinito", SigO { kind: "single", x: "pools", ..o() }),
        891 => s("strikes", "Demolición", SigO { n: 5, ..o() }),
        892 => s("strikes", "Golpe Oscuro", SigO { kind: "combo", ..o() }),
        894 => s("box", "Electrojaula", o()),
        895 => s("beam", "Dracoenergía", SigO { kind: "cone", ..o() }),
        896 => s("strikes", "Lanza Glacial", SigO { n: 10, pat: "around", w: "snow", x: "spikes", ..o() }),
        897 => s("barrage", "Orbes Espectro", SigO { n: 10, ..o() }),
        898 => s("bloom", "Lluevehojas", SigO { kind: "leaf", ..o() }),
        905 => s("gale", "Ciclón Primavera", SigO { n: 3, x: "lure", ..o() }),
        1004 => s("strikes", "Sofoco", SigO { n: 12, pat: "spiral", x: "spent", ..o() }),
        1007 => s("drive", "Nitrochoque", SigO { w: "sun", ..o() }),
        1015 => s("pools", "Cadena Virulenta", SigO { n: 5, kind: "toxic", x: "chain", ..o() }),
        1016 => s("perfume", "Atracción", o()),
        1017 => s("strikes", "Garrote Liana", SigO { n: 6, ..o() }),
        1024 => s("barrier", "Teraclúster", SigO { armor: 0.8, dur: 3.0, burst: 4, x: "tera", ..o() }),
        1025 => s("pools", "Bomba Lodo", SigO { n: 7, kind: "toxic", x: "ring", ..o() }),
        // ----- jefes del calendario más vistos -----
        3 => s("beam", "Rayo Solar", SigO { kind: "single", w: "sun", x: "seeds", ..o() }),
        6 => s("strikes", "Anillo Ígneo", SigO { n: 10, pat: "ring", x: "burst", ..o() }),
        9 => s("lines", "Hidrocañón", SigO { pat: "parallel", x: "recoil", ..o() }),
        59 => s("dashes", "Velocidad Extrema", SigO { n: 4, x: "blink", ..o() }),
        65 => s("warp", "Teletransporte", o()),
        68 => s("strikes", "Puño Dinámico", SigO { kind: "four", x: "conf", ..o() }),
        94 => s("decoy", "Bola Sombra", SigO { n: 3, ..o() }),
        130 => s("beam", "Hiperrayo", SigO { kind: "sweep", x: "recharge", ..o() }),
        131 => s("wave", "Canto", SigO { n: 2, spd: 120.0, sleep: true, ..o() }),
        143 => s("slam", "Golpe Cuerpo", SigO { x: "rest", ..o() }),
        149 => s("outrage", "Enfado", o()),
        212 => s("dashes", "Puño Bala", SigO { n: 5, x: "short,quick", ..o() }),
        214 => s("dashes", "Megacuerno", SigO { n: 1, big: true, x: "toss", ..o() }),
        229 => s("strikes", "Infierno", SigO { n: 9, pat: "around", x: "burn", ..o() }),
        230 => s("whirlpool", "Hidrobomba", o()),
        248 => s("strikes", "Roca Afilada", SigO { n: 10, pat: "around", w: "sand", x: "rubble", ..o() }),
        282 => s("strikes", "Fuerza Lunar", SigO { pat: "rings", ..o() }),
        289 => s("truant", "Ausente", o()),
        350 => s("wave", "Hidropulso", SigO { n: 3, heal: 0.08, ..o() }),
        373 => s("strikes", "Cometa Draco", SigO { n: 5, pat: "around", r: 58.0, split: true, ..o() }),
        376 => s("strikes", "Puño Meteoro", SigO { kind: "square", ..o() }),
        392 => s("dashes", "Envite Ígneo", SigO { n: 3, kind: "fire", x: "recoil", ..o() }),
        445 => s("shadow", "Excavar", SigO { w: "sand", x: "quake", ..o() }),
        448 => s("orbs", "Esfera Aural", SigO { n: 1, big: true, ..o() }),
        475 => s("lines", "Psicocorte", SigO { pat: "x", ..o() }),
        635 => s("beam", "Pulso Dragón", SigO { kind: "triple", ..o() }),
        637 => s("strikes", "Danza Llama", SigO { n: 12, pat: "spiral", x: "quiver", ..o() }),
        658 => s("volley", "Shuriken de Agua", o()),
        681 => s("barrier", "Escudo Real", SigO { armor: 0.9, dur: 2.5, x: "blade", ..o() }),
        784 => s("wave", "Fragor Escamas", SigO { n: 3, gaps: 2, soft: true, ..o() }),
        887 => s("orbs", "Dracoflechas", SigO { n: 2, fast: true, back: true, turn: 1.9, k: 0.7, ..o() }),
        998 => s("dashes", "Asalto Espadón", SigO { n: 1, big: true, x: "exposed", ..o() }),
        _ => None,
    }
}

/// Mew (Metrónomo): las firmas de legendario que puede sacar.
const METRO: &[u32] = &[
    144, 145, 146, 150, 243, 244, 245, 249, 250, 251, 377, 378, 379, 380, 381, 382, 383, 384, 385, 480, 481, 482, 483, 484, 485, 486,
    487, 488, 489, 490, 491, 492, 493, 494, 638, 639, 640, 641, 642, 643, 644, 645, 646, 647, 648, 649, 716, 717, 718, 719, 720, 721,
    772, 785, 786, 787, 788, 790, 791, 792, 800, 801, 802, 807, 808, 809, 888, 889, 890, 894, 895, 896, 897, 898, 905, 1004, 1007, 1015, 1016, 1017, 1024, 1025,
];

/// El resto, según su tipo (BY_TYPE). Las piezas `fists` de la web caen en `strikes`.
fn by_type(t: &str) -> Option<Sig> {
    let s = |p, name, o| Some(Sig { p, name, o });
    match t {
        "normal" => s("beam", "Hiperrayo", SigO { kind: "single", ..o() }),
        "fire" => s("strikes", "Llamarada", SigO { n: 8, pat: "star", r: 40.0, ..o() }),
        "water" => s("wave", "Surf", SigO { n: 2, ..o() }),
        "grass" => s("lines", "Planta Feroz", SigO { pat: "radial", n: 6, ..o() }),
        "electric" => s("strikes", "Trueno", SigO { n: 9, pat: "around", ..o() }),
        "ice" => s("wave", "Ventisca", SigO { n: 2, slow: 1.2, ..o() }),
        "fighting" => s("strikes", "A Bocajarro", SigO { n: 6, ..o() }),
        "poison" => s("pools", "Onda Tóxica", SigO { n: 4, ..o() }),
        "ground" => s("quake", "Terremoto", SigO { dir: "out", ..o() }),
        "flying" => s("skyfall", "Pájaro Osado", SigO { n: 2, ..o() }),
        "psychic" => s("orbs", "Psicocarga", SigO { n: 4, ..o() }),
        "bug" => s("orbs", "Al Ataque", SigO { n: 6, ..o() }),
        "rock" => s("strikes", "Avalancha", SigO { n: 10, pat: "line", ..o() }),
        "ghost" => s("shadow", "Golpe Fantasma", o()),
        "dragon" => s("strikes", "Cometa Draco", SigO { n: 9, pat: "around", ..o() }),
        "dark" => s("lines", "Tajo Umbrío", SigO { pat: "star", n: 4, ..o() }),
        "steel" => s("barrier", "Defensa Férrea", SigO { armor: 0.75, dur: 3.0, burst: 2, ..o() }),
        "fairy" => s("wave", "Brillo Mágico", SigO { n: 2, gaps: 2, ..o() }),
        _ => None,
    }
}

/// Tipo afín para la segunda firma (FIRMA2).
fn firma2(t: &str) -> &'static str {
    match t {
        "normal" => "fighting",
        "fire" => "ground",
        "water" => "electric",
        "grass" => "poison",
        "electric" => "psychic",
        "ice" => "flying",
        "fighting" => "rock",
        "poison" => "dark",
        "ground" => "rock",
        "flying" => "normal",
        "psychic" => "fairy",
        "bug" => "grass",
        "rock" => "ground",
        "ghost" => "dark",
        "dragon" => "fire",
        "dark" => "ghost",
        "steel" => "electric",
        "fairy" => "psychic",
        _ => "",
    }
}

/// Nombre en inglés de las firmas que no están en lang-en.js.
pub fn sig_name_en(es: &str) -> Option<&'static str> {
    Some(match es {
        "Al Ataque" => "Attack Order",
        "Defensa Férrea" => "Iron Defense",
        "Canto" => "Sing",
        "Fragor Escamas" => "Clanging Scales",
        "Dracoflechas" => "Dragon Darts",
        _ => return None,
    })
}

/// Golpe mínimo de las firmas: este % de tu vida (del minuto 12 al 20).
const SIG_PCT: f32 = 0.12;
const SIG_PCT_LEG: f32 = 0.15;
const SIG_LEG: f32 = 2.4;

/// Lo que pasa al acabar la firma (c.onEnd).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OnEnd {
    /// Queda expuesto t s (recibe k veces el daño).
    Expose(f32, f32),
    /// Más rápido un rato.
    Haste(f32, f32),
    Land,
}

/// La firma que está lanzando.
#[derive(Clone, Debug)]
pub struct SigCast {
    pub t: f32,
    pub end: f32,
    pub on_end: Vec<OnEnd>,
    /// Sombra que te persigue bajo el suelo (shadow): dónde está y si sigue moviéndose.
    pub lurk: Option<(V2, bool)>,
    /// Cómo se mueve mientras (embestidas, Nitrochoque, Enfado, Explosión).
    pub mv: Option<super::firmas_leg::SigMv>,
}

/// Lo de las firmas en la cabeza del jefe.
#[derive(Clone, Debug, Default)]
pub struct SigState {
    pub sig: Option<Sig>,
    pub sig2: Option<Sig>,
    pub t: f32,
    pub flip: bool,
    pub new2: bool,
    pub said: [bool; 2],
    /// Recibe esto del daño (barrera, duro).
    pub k: f32,
    /// Expuesto: recibe esto (y hasta cuándo).
    pub vuln: (f32, f32),
    /// Más rápido (factor, hasta cuándo).
    pub haste: (f32, f32),
    /// Escondido (no se le puede dar ni toca).
    pub hidden: bool,
    pub cast: Option<SigCast>,
    /// Hasta cuándo recibe como mucho 0,4 (Defensa Férrea, forma Defensa) y ataca más a menudo (Geocontrol).
    pub armor_t: f32,
    pub rush_t: f32,
    /// Ho-Oh ya renació; forma de Deoxys; un sitio que guardan las piezas (Ascenso Draco).
    pub reborn: bool,
    pub form: u8,
    pub spot: V2,
}

/// Algo que pasa en un momento de una firma (los `at` y `job` de la web): (jefe, reloj, qué).
pub struct SigJob {
    pub boss: u32,
    pub at: f32,
    pub f: Box<dyn FnOnce(&mut World, usize)>,
}

/// Lo que dejan las firmas en el suelo (los «campos» de la web).
#[derive(Clone, Debug)]
pub enum SKind {
    /// Onda que crece desde el centro con huecos; la de ida y vuelta vuelve tras `back` s.
    Wave { r0: f32, spd: f32, th: f32, gaps: Vec<f32>, gw: f32, back: f32, hit: u8, sleep: bool },
    /// Charco: daño cada 0,5 s (dot), frena, resbala, duerme si te quedas, atrae (tornado) o sólo se ve (campo).
    Pool { r: f32, dot: f32, tick: f32, fx: PoolFx, inn: f32 },
    /// Anillo de r1 a r2 que golpea una vez al cumplirse `delay`.
    Ring { r1: f32, r2: f32, done: bool },
    /// Orbe que te persigue; el de ida y vuelta vuelve a su sitio a mitad de vida.
    Orb { vel: V2, spd: f32, turn: f32, r: f32, back: bool, home: V2, hit: bool },
    /// Franja en el suelo de pos a `to` (grietas, rastros, cortes abiertos): daño cada 0,5 s o frena.
    Band { to: V2, w: f32, dot: f32, tick: f32 },
    /// Ola (Surf): pared que avanza en `dir` con un hueco; te da una vez y te arrastra.
    Sweep { dir: V2, spd: f32, l: f32, th: f32, gap: f32, gw: f32, hit: bool },
    /// Nube de tormenta que te sigue (los rayos van aparte, con su número `tag`).
    Cloud { spd: f32, tag: u32 },
    /// Viento o atracción: te mueve `f` px/s hacia `dir` (o desde el centro si `rad`; negativo, hacia él).
    Push { r: f32, f: f32, dir: V2, rad: bool },
    /// Todo va lento para ti cerca (Distorsión).
    SlowAll { r: f32 },
    /// Lo que te deja un golpe (eff del campo) en un círculo o en una franja (len > 0) al cumplirse `delay`.
    Zap { r: f32, ang: f32, len: f32, w: f32, p: f32, done: bool },
    /// Jaula que se cierra (redonda o cuadrada): cruzarla quema un poco; dentro al cerrarse, mucho.
    Cage { r0: f32, r1: f32, cd: f32, done: bool, sq: bool },
    /// Brazos de orbes que giran alrededor del jefe (`boss`) o de ti (los que se cierran).
    Spin { arms: u32, per: u32, r0: f32, r1: f32, av: f32, a0: f32, cd: f32, boss: u32, track: bool },
    /// Oscuridad: sólo ves cerca de ti (la de niebla, menos).
    Dark { soft: bool },
    /// Copia falsa del jefe (Gengar) o portal: sólo se ven.
    Decoy { dex: u32 },
    Portal,
}

/// Lo especial de un charco.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PoolFx {
    Plain,
    /// Hielo: resbalas.
    Slide,
    /// Brecha Negra: si te quedas dentro, te duermes.
    Sleep,
    /// Tornado que atrae desde lejos.
    Pull,
    /// Campo grande: sólo se ve.
    Terr,
}

/// Lo que te deja una firma además del daño.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Eff {
    #[default]
    None,
    Sleep,
    Freeze,
    Conf,
    /// Quemado: daño de fuego cada 0,5 s durante 3 s.
    Burn(f32),
    /// Bostezo: a los 2 s, dormido.
    Yawn,
    /// Frenado tantos s.
    Slow(f32),
    /// Lanzado lejos (fuerza).
    Knock(f32),
}

#[derive(Clone, Debug)]
pub struct SField {
    pub kind: SKind,
    pub pos: V2,
    pub t: f32,
    pub delay: f32,
    pub dur: f32,
    pub dmg: f32,
    pub slow: f32,
    pub typ: String,
    pub physical: bool,
    pub owner: u32,
    pub eff: Eff,
    /// Se mueve solo (tornados).
    pub vel: V2,
}

/// Lo que las firmas le hacen a tu Pokémon (ps de la web).
#[derive(Clone, Debug, Default)]
pub struct PStatus {
    /// Dormido o congelado: no se mueve; luego un rato inmune.
    pub stun: f32,
    pub imm: f32,
    /// Frenado (×0,5).
    pub slow: f32,
    /// Empujón (velocidad y lo que le queda).
    pub kick: V2,
    pub kick_t: f32,
    /// Ataques únicos: quieto (Búnker) y al doble de rápido (Armadura Ácida).
    pub lock: f32,
    pub fast: f32,
    /// Confuso: los controles al revés.
    pub conf: f32,
    /// Quemado: lo que le queda, el daño y cuándo el siguiente.
    pub burn: f32,
    pub bd: f32,
    pub bt: f32,
    /// Bostezo: al llegar a 0, dormido.
    pub yawn: f32,
    /// Sobre hielo de una firma: resbalas.
    pub ice: f32,
}

impl World {
    /// Firma de un jefe (forDex): la suya o la de su tipo (con dos tipos, a veces la del segundo).
    pub(super) fn sig_for(&self, dex: u32, types: &[String]) -> Option<Sig> {
        if let Some(s) = sig_of(dex) {
            return Some(s);
        }
        let t0 = types.first().map(|s| s.as_str()).unwrap_or("normal");
        let h = super::jefes::hash(dex as i32, 13, 5);
        let a = by_type(t0).or_else(|| by_type("normal"))?;
        let b = types.get(1).and_then(|t| by_type(t));
        let mut pick = match b {
            Some(b) if b.p != a.p && h < 0.4 => b,
            _ => a,
        };
        if pick.o.n > 0 {
            pick.o.n = (pick.o.n as i32 + ((h * 1000.0).floor() as i32 % 3) - 1).max(2) as u32;
        }
        pick.o.fl = self.flavor_of(dex);
        Some(pick)
    }

    fn flavor_of(&self, dex: u32) -> &'static str {
        let Some(p) = self.datos.poke(dex) else { return "phys" };
        if p.spd >= 125.0 {
            "fast"
        } else if (p.df + p.sd) / 2.0 >= 95.0 {
            "bulk"
        } else if p.sa > p.pa {
            "spec"
        } else {
            "phys"
        }
    }

    /// La segunda firma: la de uno de sus tipos distinta de la suya o la de un tipo afín.
    fn second_sig(&self, dex: u32, types: &[String], p0: &str) -> Option<Sig> {
        let t: Vec<&str> = if types.is_empty() { vec!["normal"] } else { types.iter().map(|s| s.as_str()).collect() };
        let mut opts: Vec<&str> = t.clone();
        opts.extend(t.iter().map(|x| firma2(x)));
        let first = opts.into_iter().find(|x| by_type(x).is_some_and(|s| s.p != p0)).unwrap_or("normal");
        let mut pick = by_type(first)?;
        if pick.p == p0 {
            return None;
        }
        pick.o.fl = self.flavor_of(dex);
        Some(pick)
    }

    /// Al crear la cabeza de un jefe: su firma, la segunda y cuándo la usa la primera vez.
    pub(super) fn sig_init(&mut self, dex: u32, types: &[String]) -> SigState {
        let sig = self.sig_for(dex, types);
        let sig2 = sig.and_then(|s| self.second_sig(dex, types, s.p));
        SigState { sig, sig2, t: self.rand(4.5, 6.0), k: 1.0, vuln: (1.0, 0.0), haste: (1.0, 0.0), ..Default::default() }
    }

    fn sig_interval(&mut self, ai: &BossAi, phase_i: usize) -> f32 {
        let ph = if ai.sg.sig2.is_some() { phase_i.min(3) as f32 } else { 0.0 };
        let crowd = self.enemies.iter().filter(|e| e.boss && e.hp > 0.0).count().max(1) as f32;
        let base = if ai.fury { self.rand(9.5, 11.5) } else { self.rand(13.0, 16.0) };
        base * (1.0 - 0.12 * ph) * (1.0 + 0.45 * (crowd - 1.0))
    }

    /// ¿Le toca ya la firma? (due)
    pub(super) fn sig_due(ai: &mut BossAi, k: f32, dist: f32) -> bool {
        if ai.sg.sig.is_none() {
            return false;
        }
        ai.sg.t -= DT * k;
        ai.sg.t <= 0.0 && dist < 560.0 && ai.cd < 1.5
    }

    pub(super) fn job(&mut self, boss: u32, t: f32, f: impl FnOnce(&mut World, usize) + 'static) {
        self.sig_jobs.push(SigJob { boss, at: self.time + t, f: Box::new(f) });
    }

    pub(super) fn sig_hz(&mut self, i: usize, kind: HzKind, pos: V2, delay: f32, dmg: f32, grp: u32) {
        let e = &self.enemies[i];
        // (Legendario de grieta: su firma pega SIG_LEG veces más y con golpe mínimo SIG_PCT_LEG.)
        let (dmg, pct) = if e.legend { (dmg * SIG_LEG, SIG_PCT_LEG) } else { (dmg, SIG_PCT) };
        let h = Hazard {
            kind,
            pos,
            delay,
            t: 0.0,
            hit: false,
            dmg,
            pct: self.boss_pct(pct),
            typ: self.atk_type(i),
            physical: e.physical,
            grp,
            owner: e.id,
        };
        self.hazard(h);
    }

    pub(super) fn sfield(&mut self, i: usize, kind: SKind, pos: V2, delay: f32, dur: f32, dmg: f32, slow: f32) -> &mut SField {
        let e = &self.enemies[i];
        let dmg = if e.legend { dmg * SIG_LEG } else { dmg };
        if self.sfields.len() > 110 {
            self.sfields.remove(0);
        }
        let typ = self.atk_type(i);
        let e = &self.enemies[i];
        self.sfields.push(SField { kind, pos, t: 0.0, delay, dur, dmg, slow, typ, physical: e.physical, owner: e.id, eff: Eff::None, vel: V2::default() });
        self.sfields.last_mut().unwrap()
    }

    /// Tipo con el que ataca (Sentencia, Multiataque y Teraclúster lo cambian).
    pub(super) fn atk_type(&self, i: usize) -> String {
        let e = &self.enemies[i];
        self.sig_atk.iter().find(|(id, _)| *id == e.id).map(|(_, t)| t.clone()).unwrap_or_else(|| e.types.first().cloned().unwrap_or_default())
    }

    pub(super) fn set_atk_type(&mut self, i: usize, t: Option<String>) {
        let id = self.enemies[i].id;
        self.sig_atk.retain(|(k, _)| *k != id);
        if let Some(t) = t {
            self.sig_atk.push((id, t));
        }
    }

    /// Empieza la firma (start): elige cuál, la anuncia la primera vez y prepara su pieza.
    pub(super) fn sig_start(&mut self, i: usize, ai: &mut BossAi, phase_i: usize) {
        // Cuál: la suya hasta pasar la primera fase; después, la segunda al cambiar de fase y luego alternando.
        let use2 = match ai.sg.sig2 {
            Some(_) if phase_i > 0 => {
                if ai.sg.new2 {
                    ai.sg.new2 = false;
                    ai.sg.flip = true;
                    true
                } else {
                    ai.sg.flip = !ai.sg.flip;
                    ai.sg.flip
                }
            }
            _ => false,
        };
        let s = if use2 { ai.sg.sig2.unwrap() } else { ai.sg.sig.unwrap() };
        let w = if use2 { 1 } else { 0 };
        if !ai.sg.said[w] {
            ai.sg.said[w] = true;
            let name = self.datos.poke(self.enemies[i].dex).map(|p| p.name.clone()).unwrap_or_default();
            self.banner = Some((Banner::Sig(name, s.name.to_string()), 2.4));
        }
        let less = [1.0, 1.0, 0.85, 0.7][self.enemies.iter().filter(|e| e.boss && e.hp > 0.0).count().clamp(1, 3)];
        let mut c = SigCast { t: 0.0, end: 1.6, on_end: vec![], lurk: None, mv: None };
        ai.cast = None;
        ai.tell = 0.6;
        let f_ = ai.fury;
        if !s.o.w.is_empty() && self.wx() != Some(s.o.w) {
            self.wx_start(s.o.w, 22.0);
        }
        self.sig_piece(i, ai, &mut c, &s, f_, less);
        // Su toque (sólo los de BY_TYPE).
        let id = self.enemies[i].id;
        match s.o.fl {
            "bulk" => ai.sg.k = ai.sg.k.min(0.6),
            "fast" => c.on_end.push(OnEnd::Haste(1.25, 5.0)),
            "spec" => {
                let m = (12.0 * less).round() as usize;
                self.job(id, c.end.min(3.0) - 0.05, move |w, i| {
                    for k in 0..m {
                        w.boss_fire(i, k as f32 / m as f32 * TAU + 0.26, 150.0, 0.6, 8.0, 2.6);
                    }
                });
            }
            "phys" => {
                self.job(id, c.end.min(3.0) - 0.05, move |w, i| {
                    let (p, sd) = (w.enemies[i].pos, w.enemies[i].shot_dmg);
                    let g = w.new_grp();
                    w.sig_hz(i, HzKind::Zone { r: 92.0 }, p, 0.7, sd * 1.1, g);
                });
            }
            _ => {}
        }
        ai.sg.cast = Some(c);
    }

    /// Prepara la pieza de una firma (P[s.p]).
    fn sig_piece(&mut self, i: usize, ai: &mut BossAi, c: &mut SigCast, s: &Sig, f_: bool, less: f32) {
        let o = &s.o;
        match s.p {
            "strikes" => self.p_strikes(i, c, o, f_, less),
            "wave" => self.p_wave(i, c, o, f_),
            "beam" => self.p_beam(i, c, o),
            "lines" => self.p_lines(i, c, o, f_),
            "orbs" => self.p_orbs(i, c, o, f_, less),
            "pools" => self.p_pools(i, c, o),
            "quake" => self.p_quake(i, ai, c, o, f_),
            "skyfall" => self.p_skyfall(i, ai, c, o, f_),
            "shadow" => self.p_shadow(i, c, o, less),
            "barrier" => self.p_barrier(i, ai, c, o, f_, less),
            "metronome" => {
                // Otra firma de legendario al azar (sin las de un solo jefe raro).
                let k = (self.rng.next_f32() * METRO.len() as f32) as usize % METRO.len();
                if let Some(s2) = sig_of(METRO[k]) {
                    let name = s2.name.to_string();
                    let who = self.datos.poke(self.enemies[i].dex).map(|p| p.name.clone()).unwrap_or_default();
                    self.banner = Some((Banner::Sig(who, name), 2.0));
                    if !s2.o.w.is_empty() && self.wx() != Some(s2.o.w) {
                        self.wx_start(s2.o.w, 22.0);
                    }
                    self.sig_piece(i, ai, c, &s2, f_, less);
                    c.end += 0.6;
                }
            }
            _ => self.p_leg(i, ai, c, s.p, o, f_, less),
        }
    }

    /// Cada fotograma de la firma (cast): la sombra se mueve y, al acabar, lo de onEnd y la siguiente.
    /// Devuelve si sigue.
    pub(super) fn sig_tick(&mut self, i: usize, ai: &mut BossAi, phase_i: usize) -> bool {
        let pp = self.player.pos;
        let Some(c) = ai.sg.cast.as_mut() else { return false };
        c.t += DT;
        if let Some((p, true)) = c.lurk.as_mut() {
            let d = pp.sub(*p);
            if d.len() > 2.0 {
                *p = p.add_scaled(d.norm(), (175.0 * DT).min(d.len()));
            }
        }
        if c.mv.is_some() {
            let mut c = ai.sg.cast.take().unwrap();
            let mut mv = c.mv.take().unwrap();
            let keep = self.sig_move(i, ai, &mut c, &mut mv);
            if keep {
                c.mv = Some(mv);
            }
            ai.sg.cast = Some(c);
        }
        let c = ai.sg.cast.as_mut().unwrap();
        if c.t < c.end {
            return true;
        }
        let c = ai.sg.cast.take().unwrap();
        self.sig_finish(i, ai, &c.on_end, phase_i);
        false
    }

    fn sig_finish(&mut self, i: usize, ai: &mut BossAi, on_end: &[OnEnd], phase_i: usize) {
        ai.sg.k = 1.0;
        ai.sg.hidden = false;
        let now = self.time;
        for oe in on_end {
            match *oe {
                OnEnd::Expose(k, t) => ai.sg.vuln = (k, now + t),
                OnEnd::Haste(k, t) => {
                    if ai.sg.haste.1 <= now {
                        ai.sg.haste = (k, now + t);
                    }
                }
                OnEnd::Land => ai.land_t_set(1.5),
            }
        }
        ai.sg.t = self.sig_interval(ai, phase_i);
        let _ = i;
        ai.cd = self.rand(1.3, 2.0);
        if ai.fury && self.rng.next_f32() < 0.4 {
            ai.cd = 0.3;
        }
    }

    /// Aturdido a media firma: se corta (lo que aún no ha empezado se borra) y espera a la siguiente.
    pub(super) fn sig_abort(&mut self, i: usize, ai: &mut BossAi, phase_i: usize) {
        let Some(c) = ai.sg.cast.take() else { return };
        let id = self.enemies[i].id;
        self.sig_jobs.retain(|j| j.boss != id);
        self.sfields.retain(|f| f.owner != id || f.t >= f.delay);
        self.sig_finish(i, ai, &c.on_end, phase_i);
        ai.cd = ai.cd.max(1.2);
    }

    /// Lo programado de las firmas (y lo que queda de expuesto o rápido).
    pub(super) fn tick_sig_jobs(&mut self) {
        let now = self.time;
        let mut k = 0;
        while k < self.sig_jobs.len() {
            let j = &self.sig_jobs[k];
            match self.enemies.iter().position(|e| e.id == j.boss && e.hp > 0.0) {
                None => {
                    self.sig_jobs.remove(k);
                }
                Some(i) if j.at <= now => {
                    let j = self.sig_jobs.remove(k);
                    (j.f)(self, i);
                }
                _ => k += 1,
            }
        }
    }

    // ---------------- las piezas ----------------

    /// Puntos de un patrón alrededor de ti (pattern): [x, y, retraso].
    pub(super) fn pattern(&mut self, i: usize, o: &SigO, n: usize, d0: f32) -> Vec<(V2, f32)> {
        let p = self.player.pos;
        let e = self.enemies[i].pos;
        let a_e = p.sub(e).angle();
        let mut pts = vec![];
        match o.pat {
            "ring" => {
                let k = n.max(5);
                let a0 = self.rng.next_f32() * TAU;
                for j in 0..k {
                    let a = a0 + j as f32 / k as f32 * TAU;
                    pts.push((V2::new(p.x + a.cos() * 96.0, p.y + a.sin() * 96.0 * 0.8), d0 + j as f32 * 0.07));
                }
                pts.push((p, d0 + k as f32 * 0.07 + 0.3));
            }
            "spiral" => {
                let a0 = self.rng.next_f32() * TAU;
                let dir = if self.rng.next_f32() < 0.5 { -1.0 } else { 1.0 };
                for j in 0..n {
                    let k = j as f32 / n as f32;
                    let rr = 230.0 * (1.0 - k) + 14.0;
                    let a = a0 + j as f32 * 0.85 * dir;
                    pts.push((V2::new(p.x + a.cos() * rr, p.y + a.sin() * rr * 0.8), 0.6 + j as f32 * 0.11));
                }
            }
            "grid" => {
                for gx in -3..=3 {
                    for gy in -2..=2i32 {
                        pts.push((V2::new(p.x + gx as f32 * 62.0, p.y + gy as f32 * 62.0 * 0.85), d0 + if (gx + gy) & 1 == 1 { 0.8 } else { 0.0 }));
                    }
                }
            }
            "lanes" => {
                // Tres filas que avanzan desde el jefe hacia ti (Fuerza Telúrica).
                let dd = (p.sub(e).len() + 120.0).clamp(260.0, 540.0);
                for s in [-0.36f32, 0.0, 0.36] {
                    for j in 0..8 {
                        let d = 50.0 + j as f32 * (dd - 50.0) / 7.0;
                        pts.push((e.add_scaled(V2::from_angle(a_e + s), d), 0.55 + j as f32 * 0.13 + s.abs() * 0.4));
                    }
                }
            }
            "rows" => {
                // Filas de rayos que cruzan la vista de un lado a otro (Electormenta).
                let dir = self.rng.next_f32() < 0.5;
                for r in -1..=1 {
                    for j in 0..8 {
                        let k = if dir { 7 - j } else { j };
                        pts.push((V2::new(p.x + (k as f32 - 3.5) * 62.0, p.y + r as f32 * 64.0), 0.7 + j as f32 * 0.1 + (r + 1) as f32 * 0.35));
                    }
                }
            }
            "line" => {
                let dd = (p.sub(e).len() + 60.0).clamp(80.0, 520.0);
                for j in 0..n {
                    let d = 40.0 + j as f32 * (dd - 40.0) / (n.max(2) - 1) as f32;
                    pts.push((e.add_scaled(V2::from_angle(a_e), d), 0.5 + j as f32 * 0.12));
                }
            }
            "star" => {
                let a0 = -PI / 2.0 + self.rand(-0.4, 0.4);
                let v: Vec<V2> = (0..10)
                    .map(|j| {
                        let rr = if j % 2 == 1 { 58.0 } else { 150.0 };
                        let a = a0 + j as f32 * PI / 5.0;
                        V2::new(p.x + a.cos() * rr, p.y + a.sin() * rr * 0.85)
                    })
                    .collect();
                let m = n.max(10);
                for j in 0..m {
                    let u = j as f32 / m as f32 * 10.0;
                    let (jj, f) = (u.floor() as usize, u.fract());
                    let (a, b) = (v[jj % 10], v[(jj + 1) % 10]);
                    pts.push((a.add_scaled(b.sub(a), f), d0 + j as f32 * 0.05));
                }
                pts.push((p, d0 + m as f32 * 0.05 + 0.35));
            }
            "rings" => {
                for (j, (rr, k, d)) in [(170.0, 9, 0.9), (112.0, 7, 1.35), (56.0, 5, 1.8)].into_iter().enumerate() {
                    let a0 = j as f32 * 0.4;
                    for q in 0..k {
                        let a = a0 + q as f32 / k as f32 * TAU;
                        pts.push((V2::new(p.x + a.cos() * rr, p.y + a.sin() * rr * 0.85), d));
                    }
                }
                pts.push((p, 2.25));
            }
            _ => {
                let k = n.max(3);
                for j in 0..k {
                    let a = self.rng.next_f32() * TAU;
                    let d = if j > 0 { self.rand(30.0, 170.0) } else { 0.0 };
                    pts.push((V2::new(p.x + a.cos() * d, p.y + a.sin() * d * 0.8), d0 + j as f32 * 0.11));
                }
            }
        }
        pts
    }

    /// Cosas que caen del cielo en un patrón (meteoros, rayos, estrellas...).
    pub(super) fn p_strikes(&mut self, i: usize, c: &mut SigCast, o: &SigO, fury: bool, less: f32) {
        let r = if o.r > 0.0 { o.r } else { 44.0 };
        let d0 = if o.delay > 0.0 { o.delay } else { 1.0 };
        let g = self.new_grp();
        let mut n0 = if o.n > 0 { o.n } else { 8 } as f32;
        // Estallido: cuanta más vida le queda, más géiseres.
        if o.has("byHp") {
            let e = &self.enemies[i];
            n0 = (5.0 + 9.0 * (e.hp / e.hp_max).clamp(0.0, 1.0)).round();
        }
        // Sentencia: cambia de tabla (tipo) y caen pilares de ese tipo.
        if o.has("plate") {
            self.plate_swap(i);
        }
        let n = ((n0 * if fury { 1.3 } else { 1.0 } * less).round() as usize).max(3);
        let mut pts = self.pattern(i, o, n, d0);
        let mut rs: Vec<f32> = pts.iter().map(|_| r).collect();
        if o.big {
            let last = pts.iter().map(|q| q.1).fold(0.0, f32::max);
            pts.push((self.player.pos, last + 0.5));
            rs.push(r * 1.8);
        }
        let sd = self.enemies[i].shot_dmg;
        let k = if matches!(o.pat, "rows" | "lanes" | "rings") { 0.9 } else { 1.05 };
        for (j, &(p, d)) in pts.iter().enumerate() {
            self.sig_hz(i, HzKind::Zone { r: rs[j] }, p, d, sd * if rs[j] > r { 1.6 } else { k }, g);
        }
        // Lo que deja cada uno al caer.
        let id = self.enemies[i].id;
        for (j, &(p, d)) in pts.iter().enumerate() {
            if o.has("burn") {
                self.sfield(i, SKind::Zap { r: rs[j], ang: 0.0, len: 0.0, w: 0.0, p: 0.0, done: false }, p, d, d + 0.2, 0.0, 0.0).eff = Eff::Burn((sd * 0.12).round());
            }
            if o.has("blow") {
                self.sfield(i, SKind::Zap { r: rs[j] + 6.0, ang: 0.0, len: 0.0, w: 0.0, p: 360.0, done: false }, p, d, d + 0.2, 0.0, 0.0).eff = Eff::Knock(360.0);
            }
            if j % 2 == 0 && (o.has("embers") || o.has("spikes") || o.has("rubble")) {
                let (rr, dur, dot, slow) = if o.has("embers") {
                    (34.0, 4.0, (sd * 0.18).round(), 0.0)
                } else if o.has("spikes") {
                    (30.0, 5.0, 0.0, 1.0)
                } else {
                    (32.0, 6.0, 0.0, 1.0)
                };
                self.job(id, d, move |w, i| {
                    w.sfield(i, SKind::Pool { r: rr, dot, tick: 0.0, fx: PoolFx::Plain, inn: 0.0 }, p, 0.0, dur, 0.0, slow);
                });
            }
            if o.has("shards") {
                self.job(id, d + 0.05, move |w, i| {
                    for k in 0..6 {
                        w.boss_fire_at(i, p, k as f32 / 6.0 * TAU + j as f32, 150.0, 0.55, 7.0, 1.6);
                    }
                });
            }
        }
        // Cometa Draco (Salamence): cada uno se parte en cuatro al caer.
        if o.split {
            for &(p, d) in &pts {
                self.job(id, d, move |w, i| {
                    let g2 = w.new_grp();
                    let sd = w.enemies[i].shot_dmg;
                    for j in 0..4 {
                        let a = j as f32 / 4.0 * TAU + 0.6;
                        w.sig_hz(i, HzKind::Zone { r: 30.0 }, V2::new(p.x + a.cos() * 70.0, p.y + a.sin() * 56.0), 0.6, sd * 0.7, g2);
                    }
                });
            }
        }
        c.end = (0.9 + n as f32 * 0.06).min(2.4);
        // Anillo Ígneo (Charizard): al cerrarse, un estallido de fuego desde él.
        if o.has("burst") {
            self.job(id, 1.4, move |w, i| {
                let m = (14.0 * less).round() as usize;
                for k in 0..m {
                    w.boss_fire(i, k as f32 / m as f32 * TAU, 170.0, 0.7, 8.0, 2.6);
                }
            });
        }
        // Sofoco: después queda expuesta.  Danza Llama: después, más rápida.
        if o.has("spent") {
            c.on_end.push(OnEnd::Expose(1.35, 4.0));
        }
        if o.has("quiver") {
            c.on_end.push(OnEnd::Haste(1.3, 7.0));
        }
    }

    /// Ondas que salen de él con huecos por donde pasar (Surf, Canto, Ventisca...).
    pub(super) fn p_wave(&mut self, i: usize, c: &mut SigCast, o: &SigO, fury: bool) {
        let n = if o.n > 0 { o.n } else { 3 } + fury as u32;
        let gaps = o.gaps.max(1);
        let spd = if o.spd > 0.0 { o.spd } else { 165.0 };
        let (pos, er, sd) = (self.enemies[i].pos, self.enemies[i].r, self.enemies[i].shot_dmg);
        let mut g0 = self.rng.next_f32() * TAU;
        for k in 0..n {
            let gs: Vec<f32> = (0..gaps).map(|j| g0 + j as f32 * TAU / gaps as f32).collect();
            let life = if o.back { 2.8 } else { 560.0 / spd };
            let delay = 0.7 + k as f32 * 0.8;
            let kind = SKind::Wave { r0: er + 6.0, spd, th: 22.0, gaps: gs, gw: 0.36, back: if o.back { 1.4 } else { 0.0 }, hit: 0, sleep: o.sleep };
            let eff = if o.has("freeze") { Eff::Freeze } else { Eff::None };
            self.sfield(i, kind, pos, delay, delay + life, sd * 1.1, o.slow).eff = eff;
            g0 += self.rand(1.4, 2.4) * if self.rng.next_f32() < 0.5 { -1.0 } else { 1.0 };
        }
        let end = 0.7 + (n - 1) as f32 * 0.8 + 0.4;
        let id = self.enemies[i].id;
        // Ventisca (Articuno): placas de hielo a tu alrededor: resbalas.
        if o.has("ice") {
            self.job(id, 0.9, |w, i| {
                for k in 0..3 {
                    let p = w.player.pos;
                    let a = w.rng.next_f32() * TAU;
                    let d = if k > 0 { w.rand(70.0, 150.0) } else { w.rand(0.0, 30.0) };
                    let at = V2::new(p.x + a.cos() * d, p.y + a.sin() * d * 0.8);
                    w.sfield(i, SKind::Pool { r: 62.0, dot: 0.0, tick: 0.0, fx: PoolFx::Slide, inn: 0.0 }, at, 0.5, 7.0, 0.0, 0.0).typ = "ice".into();
                }
            });
        }
        // Canto Arcaico (Meloetta): cambia a forma Danza y embiste dos veces.
        if o.has("dance") {
            self.job(id, end, move |w, i| {
                let d = w.dash_new(i, SigO { n: 2, ..SigO::default() }, false, 1.0);
                if let Some(c) = w.enemies[i].ai.as_mut().and_then(|a| a.sg.cast.as_mut()) {
                    c.mv = Some(super::firmas_leg::SigMv::Dash(d));
                }
            });
            c.end = 99.0;
            return;
        }
        if o.heal > 0.0 {
            let h = o.heal;
            self.job(id, end - 0.1, move |w, i| {
                let e = &mut w.enemies[i];
                e.hp = (e.hp + e.hp_max * h).min(e.hp_max);
            });
        }
        if o.soft {
            c.on_end.push(OnEnd::Expose(1.3, 4.0));
        }
        c.end = end;
    }

    /// Rayo cargado (Hiperrayo, Pulso Dragón...): se marca a los 0,25 s y golpea 1,35 s después.
    pub(super) fn p_beam(&mut self, i: usize, c: &mut SigCast, o: &SigO) {
        let id = self.enemies[i].id;
        let kind = o.kind;
        let o = *o;
        self.job(id, 0.25, move |w, i| {
            let (e, sd) = (w.enemies[i].pos, w.enemies[i].shot_dmg);
            let a = w.player.pos.sub(e).angle();
            let g = w.new_grp();
            let dd = 1.35;
            match kind {
                "cone" => {
                    for k in -2..=2 {
                        w.sig_hz(i, HzKind::Beam { angle: a + k as f32 * 0.22, len: 520.0, w: 40.0 }, e, dd, sd * 1.4, g);
                    }
                }
                "triple" => {
                    for k in -1..=1 {
                        w.sig_hz(i, HzKind::Beam { angle: a + k as f32 * 0.38, len: 560.0, w: 32.0 }, e, dd, sd * 1.4, g);
                    }
                }
                "sweep" => {
                    let dir = if w.rng.next_f32() < 0.5 { -1.0 } else { 1.0 };
                    for k in 0..11 {
                        w.job(id, k as f32 * 0.08, move |w, i| {
                            let e = w.enemies[i].pos;
                            let sd = w.enemies[i].shot_dmg;
                            w.sig_hz(i, HzKind::Beam { angle: a - dir * 0.9 + dir * 1.8 * k as f32 / 10.0, len: 600.0, w: 46.0 }, e, 0.85, sd * 0.9, g);
                        });
                    }
                }
                "prism" => {
                    // Láser Prisma: se divide al final en cinco.
                    let l = 300.0;
                    let ex = e.add_scaled(V2::from_angle(a), l);
                    w.sig_hz(i, HzKind::Beam { angle: a, len: l, w: 48.0 }, e, dd, sd * 1.6, g);
                    for k in -2..=2 {
                        w.sig_hz(i, HzKind::Beam { angle: a + k as f32 * 0.42, len: 340.0, w: 22.0 }, ex, dd + 0.35, sd * 1.1, g);
                    }
                }
                "decay" => {
                    // Cañón Floral: tres rayos seguidos hacia ti, cada uno más flojo y más estrecho.
                    for (k, (m, bw)) in [(2.0, 72.0), (1.45, 56.0), (1.0, 40.0)].into_iter().enumerate() {
                        w.job(id, k as f32 * 0.75, move |w, i| {
                            let (e, sd) = (w.enemies[i].pos, w.enemies[i].shot_dmg);
                            let a = w.player.pos.sub(e).angle();
                            let g = w.new_grp();
                            w.sig_hz(i, HzKind::Beam { angle: a, len: 760.0, w: bw }, e, dd - k as f32 * 0.3, sd * m, g);
                        });
                    }
                }
                _ => w.sig_hz(i, HzKind::Beam { angle: a, len: 760.0, w: 72.0 }, e, dd, sd * 2.0, g),
            }
            // Rayo Infinito: charcos tóxicos a tu alrededor.
            if o.has("pools") {
                for _ in 0..3 {
                    let p = w.player.pos;
                    let aa = w.rng.next_f32() * TAU;
                    let d = w.rand(40.0, 150.0);
                    let at = V2::new(p.x + aa.cos() * d, p.y + aa.sin() * d);
                    w.sfield(i, SKind::Pool { r: 46.0, dot: (sd * 0.22).round(), tick: 0.0, fx: PoolFx::Plain, inn: 0.0 }, at, 0.6, 6.0, 0.0, 0.0).typ = "poison".into();
                }
            }
            // Rayo Solar (Venusaur): Drenadoras, semillas a tu alrededor que te quitan vida y le curan.
            if o.has("seeds") {
                for k in 0..3 {
                    let p = w.player.pos;
                    let aa = k as f32 / 3.0 * TAU + w.rng.next_f32();
                    let d = w.rand(60.0, 120.0);
                    let at = V2::new(p.x + aa.cos() * d, p.y + aa.sin() * d * 0.8);
                    w.sfield(i, SKind::Pool { r: 40.0, dot: (sd * 0.16).round(), tick: 0.0, fx: PoolFx::Plain, inn: 0.0 }, at, 0.4, 6.0, 0.0, 0.0).typ = "grass".into();
                }
                for k in 1..=4 {
                    w.job(id, k as f32 * 1.4, |w, i| w.sig_heal(i, 0.01));
                }
            }
        });
        c.end = match kind {
            "sweep" => 2.3,
            "decay" => 3.4,
            _ => 2.0,
        };
        // Hiperrayo (Gyarados): luego tiene que descansar (recibe más daño).
        if o.has("recharge") {
            c.on_end.push(OnEnd::Expose(1.5, 2.6));
        }
    }

    /// Tajos (Planta Feroz, Tajo Umbrío...): franjas que caen cruzándose.
    pub(super) fn p_lines(&mut self, i: usize, c: &mut SigCast, o: &SigO, fury: bool) {
        let n = if o.n > 0 { o.n } else { 3 } + fury as u32;
        let g = self.new_grp();
        let e = self.enemies[i].pos;
        let p = self.player.pos;
        let a = p.sub(e).angle();
        // (origen, ángulo, largo, retraso, ancho)
        let mut list: Vec<(V2, f32, f32, f32, f32)> = vec![];
        match o.pat {
            "radial" => {
                let a0 = self.rng.next_f32() * TAU;
                for k in 0..n + 2 {
                    list.push((e, a0 + k as f32 * TAU / (n + 2) as f32, 420.0, 0.9 + k as f32 * 0.04, 26.0));
                }
            }
            "cross" => {
                for s in 0..2 {
                    for k in 0..4 {
                        list.push((e, a + s as f32 * PI / 4.0 + k as f32 * PI / 2.0, 460.0, 1.0 + s as f32 * 0.7, 26.0));
                    }
                }
            }
            "parallel" => {
                for k in -1..=1 {
                    let f = k as f32 * 52.0;
                    list.push((V2::new(e.x - a.sin() * f, e.y + a.cos() * f), a, 560.0, 0.9 + (k as f32).abs() * 0.15, 26.0));
                }
            }
            "v" => {
                for (s, d) in [(0.22, 0.9), (-0.22, 0.9), (0.5, 1.4), (-0.5, 1.4)] {
                    list.push((e, a + s, 520.0, d, 26.0));
                }
            }
            "grid" => {
                // Cobalion: tres tajos de un lado y luego tres del otro, en cuadrícula sobre ti.
                let l = 520.0;
                for k in -1..=1 {
                    list.push((V2::new(p.x - l / 2.0, p.y + k as f32 * 70.0), 0.0, l, 0.8, 26.0));
                }
                for k in -1..=1 {
                    list.push((V2::new(p.x + k as f32 * 80.0, p.y - l / 2.0 * 0.8), PI / 2.0, l * 0.8, 1.45, 26.0));
                }
            }
            "zigzag" => {
                // Virizion: tajos uno tras otro, cada uno cruzado con el anterior.
                let mut b = a + PI / 2.0;
                for k in 0..n {
                    let l = 360.0;
                    list.push((V2::new(p.x - b.cos() * l / 2.0 + (k as f32 - n as f32 / 2.0) * 10.0, p.y - b.sin() * l / 2.0), b, l, 0.7 + k as f32 * 0.28, 26.0));
                    b += if k % 2 == 1 { -1.1 } else { 1.1 };
                }
            }
            "claw" => {
                // Código Cero: tres zarpazos anchos y cortos delante de él, tres veces.
                for k in 0..3 {
                    for s in [-0.45, 0.0, 0.45] {
                        list.push((e, a + s + (k as f32 - 1.0) * 0.12, 210.0, 0.7 + k as f32 * 0.45, 46.0));
                    }
                }
            }
            "x" => {
                for k in 0..2 {
                    for s in [PI / 4.0, -PI / 4.0] {
                        let b = s + k as f32 * PI / 4.0;
                        list.push((p.add_scaled(V2::from_angle(b), -240.0), b, 480.0, 0.8 + k as f32 * 0.6, 26.0));
                    }
                }
            }
            _ => {
                let a0 = self.rng.next_f32() * PI;
                for k in 0..n {
                    let b = a0 + k as f32 * PI / n as f32;
                    list.push((p.add_scaled(V2::from_angle(b), -280.0), b, 560.0, 0.75 + k as f32 * 0.2, 26.0));
                }
            }
        }
        let sd = self.enemies[i].shot_dmg;
        let id = self.enemies[i].id;
        let mut last: f32 = 0.0;
        for (x, an, l, d, bw) in list {
            self.sig_hz(i, HzKind::Beam { angle: an, len: l, w: bw }, x, d, sd * 1.2, g);
            last = last.max(d);
            // Corte Vacío: los cortes se quedan abiertos (queman) unos segundos.
            if o.has("open") {
                let dot = (sd * 0.2).round();
                self.job(id, d, move |w, i| {
                    w.sfield(i, SKind::Band { to: x.add_scaled(V2::from_angle(an), l), w: 22.0, dot, tick: 0.0 }, x, 0.0, 3.2, 0.0, 0.0);
                });
            }
        }
        c.end = (last + 0.3).min(2.2);
        // Hidrocañón: el retroceso le echa hacia atrás.
        if o.has("recoil") {
            self.job(id, 0.95, move |w, i| {
                let q = w.enemies[i].pos.add_scaled(V2::from_angle(a + PI), 70.0);
                let rr = w.enemies[i].r.min(22.0);
                w.enemies[i].pos = w.free_near(q, rr);
            });
        }
    }

    /// Orbes que te persiguen (Psicocarga, Dracoflechas...).
    pub(super) fn p_orbs(&mut self, i: usize, c: &mut SigCast, o: &SigO, fury: bool, less: f32) {
        let base = if o.n > 0 { o.n } else { 5 };
        let floor = if o.n > 0 && o.n < 3 { o.n } else { 3 } as f32;
        let n = if o.big { 1 } else { floor.max(((base + if fury { 2 } else { 0 }) as f32 * less).round()) as usize };
        let id = self.enemies[i].id;
        let o = *o;
        self.job(id, 0.6, move |w, i| {
            let (e, er, sd) = (w.enemies[i].pos, w.enemies[i].r, w.enemies[i].shot_dmg);
            let aim = w.player.pos.sub(e).angle();
            for k in 0..n {
                let a = k as f32 / n as f32 * TAU + if o.big { aim } else { 0.0 };
                let pos = V2::new(e.x + a.cos() * er * 1.6, e.y + a.sin() * er);
                let kind = SKind::Orb {
                    vel: V2::from_angle(a).scale(120.0),
                    spd: if o.big { 128.0 } else if o.fast { 150.0 } else { 100.0 },
                    turn: if o.turn > 0.0 { o.turn } else if o.big { 2.8 } else if o.fast { 3.0 } else { 2.2 },
                    r: if o.big { 16.0 } else { 9.0 },
                    back: o.back,
                    home: pos,
                    hit: false,
                };
                let dmg = sd * if o.big { 1.9 } else { 0.95 } * if o.k > 0.0 { o.k } else { 1.0 };
                w.sfield(i, kind, pos, 0.0, if o.big { 6.5 } else { 5.5 }, dmg, 0.0).eff = if o.has("conf") { Eff::Conf } else { Eff::None };
            }
        });
        c.end = 1.0;
    }

    /// Charcos a tu alrededor: los tóxicos hacen daño cada 0,5 s; los demás frenan.
    fn p_pools(&mut self, i: usize, c: &mut SigCast, o: &SigO) {
        let n = if o.n > 0 { o.n } else { 4 };
        let p = self.player.pos;
        let sd = self.enemies[i].shot_dmg;
        let tox = o.kind == "toxic" || self.enemies[i].types.first().is_some_and(|t| t == "poison");
        let ring = o.has("ring");
        for k in 0..n {
            let a = if ring { k as f32 / n as f32 * TAU } else { self.rng.next_f32() * TAU };
            let d = if ring {
                120.0
            } else if k > 0 {
                self.rand(40.0, 130.0)
            } else {
                0.0
            };
            let at = V2::new(p.x + a.cos() * d, p.y + a.sin() * d * 0.8);
            self.sfield(i, SKind::Pool { r: 52.0, dot: if tox { sd * 0.22 } else { 0.0 }, tick: 0.0, fx: PoolFx::Plain, inn: 0.0 }, at, 0.9, 6.0, 0.0, if tox { 0.0 } else { 1.2 });
        }
        // Cadena Virulenta: y tres cadenas hacia ti.
        if o.has("chain") {
            let id = self.enemies[i].id;
            self.job(id, 0.3, |w, i| {
                let (e, sd) = (w.enemies[i].pos, w.enemies[i].shot_dmg);
                let a = w.player.pos.sub(e).angle();
                let g = w.new_grp();
                for s in [-0.3, 0.0, 0.3] {
                    w.sig_hz(i, HzKind::Beam { angle: a + s, len: 480.0, w: 22.0 }, e, 1.0, sd * 1.1, g);
                }
            });
        }
        c.end = 1.3;
    }

    /// Anillos de terremoto que salen de él (o se cierran, o las dos cosas); los Regi, con su Braille.
    fn p_quake(&mut self, i: usize, ai: &mut BossAi, c: &mut SigCast, o: &SigO, fury: bool) {
        if o.armor > 0.0 {
            ai.sg.armor_t = self.time + 3.0;
        }
        let big = if o.big { 1.25 } else { 1.0 };
        let rs: Vec<f32> = [0.0, 95.0, 190.0, 285.0, 380.0].iter().map(|r| (r * big as f32).round()).collect();
        let n = if fury { 4 } else { 3 };
        let dir = if !o.dir.is_empty() { o.dir } else if self.rng.next_f32() < 0.5 { "out" } else { "in" };
        let (e, sd) = (self.enemies[i].pos, self.enemies[i].shot_dmg);
        let grip = o.has("grip");
        let t0 = if grip { 1.8 } else { 1.0 };
        // Agarrón (Regigigas): primero te arrastra hacia él.
        if grip {
            self.sfield(i, SKind::Push { r: 640.0, f: -95.0, dir: V2::default(), rad: true }, e, 0.2, 1.9, 0.0, 0.0);
        }
        let eff = if o.has("freeze") { Eff::Freeze } else { Eff::None };
        let ring = |w: &mut World, j: usize, k: usize| {
            let delay = t0 + k as f32 * 0.55;
            w.sfield(i, SKind::Ring { r1: rs[j], r2: rs[j + 1], done: false }, e, delay, delay + 0.4, sd * 1.25, o.slow).eff = eff;
        };
        for k in 0..n {
            match dir {
                "both" => {
                    ring(self, k, k);
                    if n - 1 - k != k {
                        ring(self, n - 1 - k, k);
                    }
                }
                "out" => ring(self, k, k),
                _ => ring(self, n - 1 - k, k),
            }
        }
        // Roca Afilada (Regirock): y caen rocas.
        if o.has("rocks") {
            let id = self.enemies[i].id;
            self.job(id, 0.4, |w, i| {
                let mut tmp = SigCast { t: 0.0, end: 0.0, on_end: vec![], lurk: None, mv: None };
                w.p_strikes(i, &mut tmp, &SigO { n: 4, pat: "around", r: 40.0, delay: 1.2, ..SigO::default() }, false, 1.0);
            });
        }
        c.end = t0 + (n - 1) as f32 * 0.55 + 0.4;
    }

    /// Se eleva (no se le puede dar) y cae en picado donde estás, varias veces.
    fn p_skyfall(&mut self, i: usize, _ai: &mut BossAi, c: &mut SigCast, o: &SigO, fury: bool) {
        let n = if o.n > 0 { o.n } else { 3 } + fury as u32;
        let r = if o.r > 0.0 { o.r } else { 78.0 };
        let id = self.enemies[i].id;
        let (trail, ring, drain) = (o.kind, o.has("ring"), o.has("drain"));
        self.job(id, 0.35, |w, i| w.set_hidden(i, true));
        for k in 0..n {
            let t0 = 0.8 + k as f32 * 1.05;
            self.job(id, t0, move |w, i| {
                let p = w.player.pos;
                let sd = w.enemies[i].shot_dmg;
                let g = w.new_grp();
                w.sig_hz(i, HzKind::Zone { r }, p, 0.85, sd * 1.35, g);
                w.job(id, 0.85, move |w, i| {
                    let rr = w.enemies[i].r.min(22.0);
                    w.enemies[i].pos = w.free_near(p, rr);
                    if k == n - 1 {
                        w.set_hidden(i, false);
                    }
                    let sd = w.enemies[i].shot_dmg;
                    if !trail.is_empty() {
                        let dot = if trail == "fire" { (sd * 0.2).round() } else { 0.0 };
                        let slow = if trail == "dark" { 1.0 } else { 0.0 };
                        w.sfield(i, SKind::Pool { r: (r * 0.85).round(), dot, tick: 0.0, fx: PoolFx::Plain, inn: 0.0 }, p, 0.0, 4.5, 0.0, slow);
                    }
                    // Moltres: de cada caída sale un anillo de fuego con un hueco.
                    if ring {
                        let gap = w.rng.next_f32() * TAU;
                        let kind = SKind::Wave { r0: (r * 0.6).round(), spd: 190.0, th: 18.0, gaps: vec![gap], gw: 0.5, back: 0.0, hit: 0, sleep: false };
                        w.sfield(i, kind, p, 0.1, 2.2, sd * 0.8, 0.0);
                    }
                    // Yveltal: se cura con cada caída.
                    if drain {
                        w.sig_heal(i, 0.025);
                    }
                });
            });
        }
        c.end = 0.8 + n as f32 * 1.05 + 0.25;
        c.on_end.push(OnEnd::Land);
    }

    /// Se esconde bajo el suelo y te persigue; al salir, golpe y anillo de disparos.
    fn p_shadow(&mut self, i: usize, c: &mut SigCast, o: &SigO, less: f32) {
        let reps = o.n.max(1);
        let chase = if reps > 1 { 0.9 } else { 1.5 };
        let id = self.enemies[i].id;
        let (steal, puddle, quake) = (o.has("steal"), o.has("puddle"), o.has("quake"));
        let mut t = 0.4;
        for _ in 0..reps {
            let t0 = t;
            self.job(id, t0, |w, i| {
                w.set_hidden(i, true);
                let p = w.enemies[i].pos;
                if let Some(c) = w.enemies[i].ai.as_mut().and_then(|a| a.sg.cast.as_mut()) {
                    c.lurk = Some((p, true));
                }
            });
            self.job(id, t0 + chase, move |w, i| {
                let Some((p, _)) = w.enemies[i].ai.as_mut().and_then(|a| a.sg.cast.as_mut()).and_then(|c| c.lurk.take()) else { return };
                if let Some(c) = w.enemies[i].ai.as_mut().and_then(|a| a.sg.cast.as_mut()) {
                    c.lurk = Some((p, false));
                }
                let sd = w.enemies[i].shot_dmg;
                let g = w.new_grp();
                w.sig_hz(i, HzKind::Zone { r: 84.0 }, p, 0.5, sd * 1.45, g);
                // Robasombra (Marshadow): te roba la velocidad un rato.
                if steal {
                    w.sfield(i, SKind::Zap { r: 90.0, ang: 0.0, len: 0.0, w: 0.0, p: 0.0, done: false }, p, 0.5, 0.7, 0.0, 0.0).eff = Eff::Slow(2.2);
                }
            });
            self.job(id, t0 + chase + 0.5, move |w, i| {
                let lurk = w.enemies[i].ai.as_mut().and_then(|a| a.sg.cast.as_mut()).and_then(|c| c.lurk.take());
                if let Some((p, _)) = lurk {
                    let rr = w.enemies[i].r.min(22.0);
                    w.enemies[i].pos = w.free_near(p, rr);
                }
                w.set_hidden(i, false);
                let m = (10.0 * less).round() as usize;
                for j in 0..m {
                    w.boss_fire(i, j as f32 / m as f32 * TAU, 150.0, 0.6, 8.0, 2.6);
                }
                // Giratina: deja su sombra (frena).  Garchomp: el suelo tiembla en anillos.
                let (e, sd) = (w.enemies[i].pos, w.enemies[i].shot_dmg);
                if puddle {
                    w.sfield(i, SKind::Pool { r: 96.0, dot: 0.0, tick: 0.0, fx: PoolFx::Plain, inn: 0.0 }, e, 0.0, 5.0, 0.0, 1.0);
                }
                if quake {
                    for k in 0..2 {
                        let d = 0.7 + k as f32 * 0.5;
                        w.sfield(i, SKind::Ring { r1: 90.0 + k as f32 * 90.0, r2: 180.0 + k as f32 * 90.0, done: false }, e, d, d + 0.7, sd * 1.1, 0.0);
                    }
                }
            });
            t = t0 + chase + 0.8;
        }
        c.end = t + if quake { 1.2 } else { 0.1 };
    }

    /// Barrera: recibe mucho menos un rato y luego suelta anillos de disparos.
    fn p_barrier(&mut self, i: usize, ai: &mut BossAi, c: &mut SigCast, o: &SigO, fury: bool, less: f32) {
        let d = (if o.dur > 0.0 { o.dur } else { 4.0 }) * if fury { 1.15 } else { 1.0 };
        ai.sg.k = 1.0 - if o.armor > 0.0 { o.armor } else { 0.85 };
        let mut end = d + 0.3;
        let id = self.enemies[i].id;
        let e = self.enemies[i].pos;
        // Masa Cósmica: mientras dura te atrae hacia él.
        if o.has("pull") {
            self.sfield(i, SKind::Push { r: 520.0, f: -62.0, dir: V2::default(), rad: true }, e, 0.4, d, 0.0, 0.0);
        }
        if o.burst > 0 {
            let rings = o.burst + fury as u32;
            let blow = o.has("blow");
            self.job(id, d, move |w, i| {
                if let Some(a) = w.enemies[i].ai.as_mut() {
                    a.sg.k = 1.0;
                }
                // Mewtwo: la onda te aparta de golpe.
                if blow {
                    let e = w.enemies[i].pos;
                    w.sfield(i, SKind::Push { r: 300.0, f: 420.0, dir: V2::default(), rad: true }, e, 0.0, 0.45, 0.0, 0.0);
                }
            });
            const TERA: [&str; 8] = ["fire", "water", "grass", "electric", "ice", "dragon", "fairy", "psychic"];
            let tera = o.has("tera");
            for r in 0..rings {
                self.job(id, d + 0.05 + r as f32 * 0.35, move |w, i| {
                    // Teraclúster: cada anillo de un tipo.
                    if tera {
                        let k = (r as usize + w.enemies[i].id as usize) % TERA.len();
                        w.set_atk_type(i, Some(TERA[k].to_string()));
                    }
                    let n = (18.0 * less).round() as usize;
                    let off = (r % 2) as f32 * PI / n as f32;
                    for k in 0..n {
                        w.boss_fire(i, off + k as f32 / n as f32 * TAU, 165.0, 0.75, 8.0, 2.6);
                    }
                    if tera {
                        w.set_atk_type(i, None);
                    }
                });
            }
            end = d + rings as f32 * 0.35 + 0.3;
        }
        // Embate Supremo: al bajar la barrera, embiste con el escudo.
        if o.has("rush") {
            self.job(id, d, move |w, i| {
                if let Some(a) = w.enemies[i].ai.as_mut() {
                    a.sg.k = 1.0;
                }
                let dash = w.dash_new(i, SigO { n: 1, big: true, ..SigO::default() }, false, less);
                if let Some(c) = w.enemies[i].ai.as_mut().and_then(|a| a.sg.cast.as_mut()) {
                    c.mv = Some(super::firmas_leg::SigMv::Dash(dash));
                    c.end = 99.0;
                }
            });
        }
        // Escudo Real: al bajar la barrera, forma filo y tajos en estrella.
        if o.has("blade") {
            self.job(id, d, move |w, i| {
                if let Some(a) = w.enemies[i].ai.as_mut() {
                    a.sg.k = 1.0;
                }
                let mut tmp = SigCast { t: 0.0, end: 0.0, on_end: vec![], lurk: None, mv: None };
                w.p_lines(i, &mut tmp, &SigO { pat: "star", n: 3, ..SigO::default() }, false);
            });
            end = d + 1.6;
        }
        c.end = end;
    }

    // ---------------- ayudas ----------------

    pub(super) fn set_hidden(&mut self, i: usize, on: bool) {
        if let Some(a) = self.enemies[i].ai.as_mut() {
            a.sg.hidden = on;
        }
    }

    /// Un sitio libre cerca de p (freeNear).
    pub(super) fn free_near(&self, p: V2, r: f32) -> V2 {
        if !self.map.blocked(p.x, p.y, r) {
            return p;
        }
        for k in 0..12 {
            let a = k as f32 / 12.0 * TAU;
            let d = 30.0 + k as f32 * 6.0;
            let q = p.add_scaled(V2::from_angle(a), d);
            if !self.map.blocked(q.x, q.y, r) {
                return q;
            }
        }
        p
    }

    /// Cambio de fase: te aparta de golpe (push de BossSig.phase) y estrena la segunda firma.
    pub(super) fn sig_phase(&mut self, pos: V2) {
        let d = self.player.pos.sub(pos);
        if d.len() < 300.0 {
            self.ps.kick = d.norm().scale(380.0);
            self.ps.kick_t = 0.45;
        }
    }

    /// Lo que las firmas dejan en el suelo, cada fotograma (tickField).
    pub(super) fn tick_sfields(&mut self) {
        let pp = self.player.pos;
        let mr = PLAYER_R * 0.6;
        let alive = self.player.hp > 0.0;
        // (daño, tipo, físico, frena, efecto)
        let mut strikes: Vec<(f32, String, bool, f32, Eff)> = vec![];
        let mut shove = V2::default();
        let mut knock: Option<(V2, f32)> = None;
        let mut slowall = false;
        // Centro de los brazos que siguen a su jefe.
        let bosses: Vec<(u32, V2)> = self.enemies.iter().filter(|e| e.boss && e.hp > 0.0).map(|e| (e.id, e.pos)).collect();
        for f in &mut self.sfields {
            f.t += DT;
            if let SKind::Orb { vel, spd, turn, r, back, home, hit } = &mut f.kind {
                let ret = *back && f.t > f.dur * 0.45;
                let tg = if ret { *home } else { pp };
                let want = tg.sub(f.pos).angle();
                let cur = vel.angle();
                let dd = ((want - cur + PI * 3.0).rem_euclid(TAU)) - PI;
                let lim = *turn * DT * if ret { 2.5 } else { 1.0 };
                let na = cur + dd.clamp(-lim, lim);
                *vel = V2::from_angle(na).scale(*spd * (0.4 + f.t).min(1.0));
                f.pos = f.pos.add_scaled(*vel, DT);
                if ret {
                    *hit = false;
                }
                if alive && !*hit && f.pos.sub(pp).len() < *r + PLAYER_R * 0.7 {
                    strikes.push((f.dmg, f.typ.clone(), f.physical, 0.0, f.eff));
                    if *back {
                        *hit = true;
                    } else {
                        f.t = f.dur;
                    }
                }
                continue;
            }
            if f.vel.len2() > 0.0 {
                f.pos = f.pos.add_scaled(f.vel, DT);
            }
            match &mut f.kind {
                SKind::Cloud { spd, .. } => {
                    let d = pp.sub(f.pos);
                    if d.len() > 2.0 {
                        f.pos = f.pos.add_scaled(d.norm(), (*spd * DT).min(d.len()));
                    }
                    continue;
                }
                SKind::Spin { boss, track, .. } => {
                    if *boss != 0 {
                        if let Some(&(_, p)) = bosses.iter().find(|b| b.0 == *boss) {
                            f.pos = p;
                        }
                    } else if *track && f.t < f.delay {
                        f.pos = pp;
                    }
                }
                _ => {}
            }
            if !alive || f.t < f.delay {
                continue;
            }
            let d = pp.sub(f.pos).len();
            match &mut f.kind {
                SKind::Pool { r, dot, tick, fx, inn } => {
                    let inside = d < *r + mr;
                    // Tornados que atraen (Ciclón Primavera): tiran de ti desde algo más lejos.
                    if *fx == PoolFx::Pull && !inside && d < *r * 3.2 {
                        shove = shove.add_scaled(f.pos.sub(pp).norm(), 70.0 * DT);
                    }
                    if *fx == PoolFx::Terr || (*dot <= 0.0 && f.slow <= 0.0 && *fx == PoolFx::Plain) {
                        continue;
                    }
                    if !inside {
                        *tick = tick.min(0.15);
                        *inn = 0.0;
                        continue;
                    }
                    if *fx == PoolFx::Slide {
                        self.ps.ice = 0.12;
                        continue;
                    }
                    if *fx == PoolFx::Sleep {
                        self.ps.slow = self.ps.slow.max(0.25);
                        *inn += DT;
                        if *inn > 0.7 {
                            *inn = -2.0;
                            strikes.push((0.0, String::new(), false, 0.0, Eff::Sleep));
                        }
                        continue;
                    }
                    if f.slow > 0.0 {
                        self.ps.slow = self.ps.slow.max(if f.slow > 1.0 { f.slow } else { 0.25 });
                    }
                    if *dot > 0.0 {
                        *tick -= DT;
                        if *tick <= 0.0 {
                            *tick = 0.5;
                            strikes.push((*dot, f.typ.clone(), f.physical, 0.0, Eff::None));
                        }
                    }
                }
                SKind::Band { to, w, dot, tick } => {
                    let ab = to.sub(f.pos);
                    let l2 = ab.len2().max(1.0);
                    let k = (((pp.x - f.pos.x) * ab.x + (pp.y - f.pos.y) * ab.y) / l2).clamp(0.0, 1.0);
                    let q = f.pos.add_scaled(ab, k);
                    if pp.sub(q).len() >= *w / 2.0 + mr {
                        *tick = tick.min(0.15);
                        continue;
                    }
                    if f.slow > 0.0 {
                        self.ps.slow = self.ps.slow.max(if f.slow > 1.0 { f.slow } else { 0.25 });
                    }
                    if *dot > 0.0 {
                        *tick -= DT;
                        if *tick <= 0.0 {
                            *tick = 0.5;
                            strikes.push((*dot, f.typ.clone(), f.physical, 0.0, Eff::None));
                        }
                    }
                }
                SKind::Wave { r0, spd, th, gaps, gw, back, hit, sleep } => {
                    let mut u = f.t - f.delay;
                    if *back > 0.0 && u > *back {
                        u = (2.0 * *back - u).max(0.0);
                    }
                    let rr = *r0 + u * *spd;
                    if *back > 0.0 && f.t - f.delay > *back && *hit == 1 {
                        *hit = 2;
                    }
                    if *hit == 1 || *hit == 3 || (*hit == 4) {
                        continue;
                    }
                    let a = pp.sub(f.pos).angle();
                    let in_gap = gaps.iter().any(|g| (((a - g + PI * 3.0).rem_euclid(TAU)) - PI).abs() < *gw);
                    if (d - rr).abs() < *th / 2.0 + mr && !in_gap {
                        *hit = if *back > 0.0 {
                            if *hit == 2 {
                                3
                            } else {
                                1
                            }
                        } else {
                            4
                        };
                        let eff = if *sleep { Eff::Sleep } else { f.eff };
                        strikes.push((f.dmg, f.typ.clone(), f.physical, f.slow, eff));
                    }
                }
                SKind::Ring { r1, r2, done } => {
                    if *done {
                        continue;
                    }
                    *done = true;
                    if d >= *r1 - mr && d <= *r2 + mr {
                        strikes.push((f.dmg, f.typ.clone(), f.physical, f.slow, f.eff));
                    }
                }
                SKind::Sweep { dir, spd, l, th, gap, gw, hit } => {
                    if *hit {
                        continue;
                    }
                    let c = f.pos.add_scaled(*dir, (f.t - f.delay).max(0.0) * *spd);
                    let q = pp.sub(c);
                    let along = q.x * dir.x + q.y * dir.y;
                    let lat = -q.x * dir.y + q.y * dir.x;
                    if along.abs() < *th / 2.0 + mr && lat.abs() < *l && (lat - *gap).abs() > *gw {
                        *hit = true;
                        strikes.push((f.dmg, f.typ.clone(), f.physical, if f.slow > 0.0 { 1.2 } else { 0.0 }, Eff::None));
                        // La ola te arrastra un poco.
                        knock = Some((V2::new(dir.x * 260.0, dir.y * 220.0), 0.3));
                    }
                }
                SKind::Push { r, f: force, dir, rad } => {
                    if d > *r {
                        continue;
                    }
                    let k = ((f.t - f.delay) * 2.0).min((f.dur - f.t) * 2.0).min(1.0);
                    let mut ax = *dir;
                    if *rad {
                        if *force < 0.0 && d < 30.0 {
                            continue;
                        }
                        ax = pp.sub(f.pos).norm();
                    }
                    shove = shove.add_scaled(ax, *force * k * DT);
                }
                SKind::SlowAll { r } => {
                    if d < *r {
                        slowall = true;
                    }
                }
                SKind::Zap { r, ang, len, w, p, done } => {
                    if *done {
                        continue;
                    }
                    *done = true;
                    let hit = if *len > 0.0 {
                        let (ca, sa) = (ang.cos(), ang.sin());
                        let q = pp.sub(f.pos);
                        let al = q.x * ca + q.y * sa;
                        al > -mr && al < *len + mr && (-q.x * sa + q.y * ca).abs() < *w / 2.0 + mr
                    } else {
                        d < *r + mr
                    };
                    if !hit {
                        continue;
                    }
                    if let Eff::Knock(_) = f.eff {
                        let away = if *len > 0.0 {
                            // De lado, fuera de la franja.
                            let (ca, sa) = (ang.cos(), ang.sin());
                            let q = pp.sub(f.pos);
                            let sd = if -q.x * sa + q.y * ca >= 0.0 { 1.0 } else { -1.0 };
                            V2::new(-sa * sd + ca * 0.75, ca * sd + sa * 0.75).norm()
                        } else {
                            pp.sub(f.pos).norm()
                        };
                        knock = Some((V2::new(away.x * *p, away.y * *p * 0.85), 0.32));
                    } else {
                        strikes.push((0.0, String::new(), false, 0.0, f.eff));
                    }
                }
                SKind::Cage { r0, r1, cd, done, sq } => {
                    let rr = *r0 + (*r1 - *r0) * (f.t / f.dur).clamp(0.0, 1.0);
                    let dd = if *sq { (pp.x - f.pos.x).abs().max((pp.y - f.pos.y).abs()) } else { d };
                    *cd -= DT;
                    if (dd - rr).abs() < 7.0 + mr && *cd <= 0.0 && f.t < f.dur - DT {
                        *cd = 0.8;
                        strikes.push((f.dmg * 0.5, f.typ.clone(), f.physical, 0.0, Eff::None));
                    }
                    if !*done && f.t >= f.dur - DT * 1.5 {
                        *done = true;
                        if dd < rr + mr {
                            strikes.push((f.dmg * 1.7, f.typ.clone(), f.physical, 0.0, Eff::None));
                        }
                    }
                }
                SKind::Spin { .. } => {
                    let hitr = 10.0 + PLAYER_R * 0.7;
                    let orbs = spin_orbs(f);
                    if let SKind::Spin { cd, .. } = &mut f.kind {
                        *cd -= DT;
                        if *cd <= 0.0 && orbs.iter().any(|o| o.sub(pp).len() < hitr) {
                            *cd = 0.7;
                            strikes.push((f.dmg, f.typ.clone(), f.physical, 0.0, Eff::None));
                        }
                    }
                }
                SKind::Orb { .. } | SKind::Cloud { .. } | SKind::Dark { .. } | SKind::Decoy { .. } | SKind::Portal => {}
            }
        }
        self.sfields.retain(|f| f.t < f.dur);
        if slowall {
            self.ps.slow = self.ps.slow.max(0.15);
        }
        if shove.len2() > 0.0 {
            let p = self.player.pos;
            let (x, y) = self.map.slide(p.x, p.y, shove.x, shove.y, PLAYER_R);
            self.player.pos = V2::new(x, y);
        }
        if let Some((v, t)) = knock {
            self.ps.kick = v;
            self.ps.kick_t = t;
        }
        for (dmg, typ, ph, slow, eff) in strikes {
            if dmg > 0.0 {
                self.hurt_player(dmg, &typ, ph);
            }
            if slow > 0.0 {
                self.ps.slow = self.ps.slow.max(slow);
            }
            self.inflict(eff);
        }
    }

    /// Lo que te deja un golpe de firma (inflict).
    pub(super) fn inflict(&mut self, eff: Eff) {
        let ps = &mut self.ps;
        match eff {
            Eff::None | Eff::Knock(_) => {}
            Eff::Sleep | Eff::Freeze => {
                if ps.imm <= 0.0 && ps.stun <= 0.0 {
                    ps.stun = if eff == Eff::Freeze { 0.9 } else { 1.2 };
                }
            }
            Eff::Conf => ps.conf = ps.conf.max(3.2),
            Eff::Burn(p) => {
                ps.burn = 3.0;
                ps.bd = ps.bd.max(if p > 0.0 { p } else { 5.0 });
                ps.bt = ps.bt.min(0.5);
            }
            Eff::Yawn => {
                if ps.yawn <= 0.0 && ps.stun <= 0.0 && ps.imm <= 0.0 {
                    ps.yawn = 2.0;
                }
            }
            Eff::Slow(t) => ps.slow = ps.slow.max(t),
        }
    }

    /// Lo que se ve de las firmas: ondas, charcos, anillos y orbes.
    pub fn sig_looks(&self) -> Vec<(Look, String, f32)> {
        let mut out = vec![];
        for f in &self.sfields {
            let t = f.typ.clone();
            match &f.kind {
                SKind::Pool { r, fx, .. } => {
                    let a = if *fx == PoolFx::Terr { 0.1 } else if f.t < f.delay { 0.12 } else { 0.28 };
                    out.push((Look::Disc { pos: f.pos, r: *r }, t, a));
                }
                SKind::Ring { r1, r2, done } => {
                    if !*done {
                        let k = (f.t / f.delay.max(0.01)).min(1.0);
                        out.push((Look::Ring { pos: f.pos, r: (r1 + r2) / 2.0, w: (r2 - r1) * k }, t.clone(), 0.18));
                        out.push((Look::Ring { pos: f.pos, r: *r2, w: 2.0 }, t, 0.32));
                    } else {
                        out.push((Look::Ring { pos: f.pos, r: (r1 + r2) / 2.0, w: r2 - r1 }, t, 0.33));
                    }
                }
                SKind::Wave { r0, spd, th, gaps, gw, back, .. } => {
                    if f.t < f.delay {
                        continue;
                    }
                    let mut u = f.t - f.delay;
                    if *back > 0.0 && u > *back {
                        u = (2.0 * *back - u).max(0.0);
                    }
                    let rr = r0 + u * spd;
                    // Una fila de bolitas alrededor, sin los huecos.
                    let n = ((rr * TAU / (th * 0.6)).ceil() as usize).clamp(12, 160);
                    for k in 0..n {
                        let a = k as f32 / n as f32 * TAU;
                        if gaps.iter().any(|g| (((a - g + PI * 3.0).rem_euclid(TAU)) - PI).abs() < *gw) {
                            continue;
                        }
                        out.push((Look::Disc { pos: f.pos.add_scaled(V2::from_angle(a), rr), r: th / 2.0 }, t.clone(), 0.6));
                    }
                }
                SKind::Orb { r, .. } => {
                    out.push((Look::Disc { pos: f.pos, r: r + 3.0 }, String::new(), 0.5));
                    out.push((Look::Disc { pos: f.pos, r: *r }, t, 0.95));
                }
                SKind::Band { to, w, .. } => {
                    let a = if f.t < f.delay { 0.12 } else { 0.3 };
                    out.push((Look::Line { a: f.pos, b: *to, w: *w }, t, a));
                }
                SKind::Sweep { dir, spd, l, th, gap, gw, .. } => {
                    if f.t < f.delay {
                        continue;
                    }
                    let c = f.pos.add_scaled(*dir, (f.t - f.delay) * spd);
                    let side = V2::new(-dir.y, dir.x);
                    // Dos trozos de pared, sin el hueco.
                    let (g0, g1) = (gap - gw, gap + gw);
                    out.push((Look::Line { a: c.add_scaled(side, -l), b: c.add_scaled(side, g0), w: *th }, t.clone(), 0.7));
                    out.push((Look::Line { a: c.add_scaled(side, g1), b: c.add_scaled(side, *l), w: *th }, t, 0.7));
                }
                SKind::Cloud { .. } => {
                    out.push((Look::Disc { pos: f.pos, r: 40.0 }, String::new(), 0.3));
                    out.push((Look::Disc { pos: f.pos, r: 26.0 }, t, 0.5));
                }
                SKind::Push { r, dir, rad, .. } => {
                    if f.t < f.delay {
                        continue;
                    }
                    // Unas rayas de viento a tu alrededor.
                    let pp = self.player.pos;
                    if pp.sub(f.pos).len() > *r {
                        continue;
                    }
                    let d = if *rad { f.pos.sub(pp).norm() } else { *dir };
                    for k in 0..5 {
                        let off = V2::new(-d.y, d.x).scale((k as f32 - 2.0) * 40.0);
                        let ph = ((f.t * 3.0 + k as f32 * 0.37) % 1.0) * 160.0 - 80.0;
                        let a = pp.add_scaled(off, 1.0).add_scaled(d, ph);
                        out.push((Look::Line { a, b: a.add_scaled(d, 30.0), w: 3.0 }, String::new(), 0.25));
                    }
                }
                SKind::SlowAll { .. } => {}
                SKind::Zap { r, ang, len, w, done, .. } => {
                    if *done {
                        continue;
                    }
                    if *len > 0.0 {
                        out.push((Look::Line { a: f.pos, b: f.pos.add_scaled(V2::from_angle(*ang), *len), w: *w }, t, 0.1));
                    } else {
                        out.push((Look::Ring { pos: f.pos, r: *r, w: 2.0 }, t, 0.2));
                    }
                }
                SKind::Cage { r0, r1, sq, .. } => {
                    let rr = r0 + (r1 - r0) * (f.t / f.dur).clamp(0.0, 1.0);
                    if *sq {
                        let p = f.pos;
                        let c = [V2::new(p.x - rr, p.y - rr), V2::new(p.x + rr, p.y - rr), V2::new(p.x + rr, p.y + rr), V2::new(p.x - rr, p.y + rr)];
                        for k in 0..4 {
                            out.push((Look::Line { a: c[k], b: c[(k + 1) % 4], w: 8.0 }, t.clone(), 0.75));
                        }
                    } else {
                        out.push((Look::Ring { pos: f.pos, r: rr, w: 8.0 }, t, 0.75));
                    }
                }
                SKind::Spin { .. } => {
                    for o in spin_orbs(f) {
                        out.push((Look::Disc { pos: o, r: 10.0 }, t.clone(), 0.9));
                    }
                }
                SKind::Dark { soft } => {
                    let pp = self.player.pos;
                    let a = (f.t * 2.0).min((f.dur - f.t) * 2.0).min(1.0) * if *soft { 0.5 } else { 0.85 };
                    out.push((Look::Ring { pos: pp, r: 170.0 + 600.0, w: 1200.0 }, String::new(), a));
                }
                SKind::Decoy { .. } => {}
                SKind::Portal => {
                    out.push((Look::Ring { pos: f.pos, r: 30.0, w: 6.0 }, "psychic".to_string(), 0.7));
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mundo() -> World {
        let mut w = World::new(5, Rc::new(crate::datos::real()), 25);
        w.spawn_off = true;
        w.god = true;
        w.enemies.clear();
        w.player.moves.clear();
        w
    }

    #[test]
    fn cada_jefe_del_calendario_tiene_firma() {
        let w = mundo();
        for b in &w.datos.bosses {
            let types = w.datos.poke(b.foe.dex).map(|p| p.types.clone()).unwrap_or_default();
            let s = w.sig_for(b.foe.dex, &types);
            assert!(s.is_some(), "{} sin firma", b.foe.name);
        }
        // Lapras: Canto (te duerme); Charizard no está, pero su tipo fuego da Llamarada.
        assert_eq!(w.sig_for(131, &["water".into(), "ice".into()]).unwrap().name, "Canto");
        assert_eq!(w.sig_for(4, &["fire".into()]).unwrap().p, "strikes");
        let s2 = w.second_sig(131, &["water".into(), "ice".into()], "wave").unwrap();
        assert_ne!(s2.p, "wave");
    }

    #[test]
    fn todas_las_piezas_hacen_algo() {
        for t in ["normal", "fire", "water", "grass", "electric", "ice", "fighting", "poison", "ground", "flying", "psychic", "bug", "rock", "ghost", "dragon", "dark", "steel", "fairy"] {
            let mut w = mundo();
            let f = w.datos.bosses[0].foe.clone();
            let mut e = w.make_enemy(&f, w.player.pos.add_scaled(V2::new(1.0, 0.0), 200.0), 1.0, 1.0, 1.0, 1.0);
            e.boss = true;
            e.types = vec![t.to_string()];
            e.dex = 1; // (sin firma propia: la de su tipo)
            e.hp_max = 1e7;
            e.hp = 1e7;
            e.bs = Some(BossState { phases: vec![0.5], wear_k: 1.0, ..Default::default() });
            e.shot_dmg = 10.0;
            w.enemies.push(e);
            let mut ai = World::boss_init(&w.enemies[0], &mut w.rng);
            ai.sg = w.sig_init(1, &[t.to_string()]);
            w.sig_start(0, &mut ai, 0);
            w.enemies[0].ai = Some(ai);
            let mut algo = false;
            for _ in 0..60 * 7 {
                w.step(Input::default());
                if !w.hazards.is_empty() || !w.sfields.is_empty() || !w.foe_shots.is_empty() {
                    algo = true;
                }
            }
            assert!(algo, "la firma de {t} no hace nada");
        }
    }

    #[test]
    fn firmas_de_los_legendarios_hacen_algo() {
        let d = Rc::new(crate::datos::real());
        let legs: Vec<(u32, Vec<String>)> = d.dex.iter().filter(|p| sig_of(p.dex).is_some()).map(|p| (p.dex, p.types.clone())).collect();
        assert!(legs.len() >= 120, "{}", legs.len());
        for (dex, types) in legs {
            let mut w = mundo();
            let f = w.datos.bosses[0].foe.clone();
            let mut e = w.make_enemy(&f, w.player.pos.add_scaled(V2::new(1.0, 0.0), 200.0), 1.0, 1.0, 1.0, 1.0);
            e.boss = true;
            e.legend = true;
            e.types = types.clone();
            e.dex = dex;
            e.hp_max = 1e7;
            e.hp = 1e7;
            e.bs = Some(BossState { phases: vec![0.5], wear_k: 1.0, ..Default::default() });
            e.shot_dmg = 10.0;
            w.enemies.push(e);
            let mut ai = World::boss_init(&w.enemies[0], &mut w.rng);
            ai.sg = w.sig_init(dex, &types);
            w.sig_start(0, &mut ai, 0);
            w.enemies[0].ai = Some(ai);
            let mut algo = false;
            for _ in 0..60 * 7 {
                w.step(Input::default());
                let rush = w.enemies[0].ai.as_ref().is_some_and(|a| a.sg.rush_t > 0.0);
                if !w.hazards.is_empty() || !w.sfields.is_empty() || !w.foe_shots.is_empty() || rush {
                    algo = true;
                }
            }
            assert!(algo, "la firma de {dex} no hace nada");
            assert!(w.enemies[0].hp > 0.0);
        }
    }

    #[test]
    fn la_onda_golpea_una_vez_y_el_hueco_salva() {
        let mut w = mundo();
        w.god = false;
        let f = w.datos.bosses[0].foe.clone();
        let e = w.make_enemy(&f, w.player.pos.add_scaled(V2::new(1.0, 0.0), 150.0), 1.0, 1.0, 1.0, 1.0);
        let pos = e.pos;
        w.enemies.push(e);
        w.enemies[0].speed = 0.0;
        w.enemies[0].dmg = 0.0;
        let hp0 = w.player.hp;
        let kind = SKind::Wave { r0: 10.0, spd: 165.0, th: 22.0, gaps: vec![0.0], gw: 0.36, back: 0.0, hit: 0, sleep: true };
        // El hueco apunta a la derecha; el jugador está a la izquierda del jefe: le da.
        w.sfield(0, kind.clone(), pos, 0.0, 3.0, 20.0, 0.0);
        for _ in 0..120 {
            w.step(Input::default());
        }
        assert!(w.player.hp < hp0);
        assert!(w.ps.stun > 0.0 || w.ps.imm > 0.0, "Canto duerme");
        // Ahora el hueco apunta al jugador: no le da.
        let hp1 = w.player.hp;
        w.sfields.clear();
        let kind = SKind::Wave { r0: 10.0, spd: 165.0, th: 22.0, gaps: vec![PI], gw: 0.36, back: 0.0, hit: 0, sleep: false };
        w.sfield(0, kind, pos, 0.0, 3.0, 20.0, 0.0);
        for _ in 0..120 {
            w.step(Input::default());
        }
        assert!((w.player.hp - hp1).abs() < 2.0, "{} {}", w.player.hp, hp1);
    }

    #[test]
    fn la_barrera_baja_el_dano() {
        let mut w = mundo();
        let f = w.datos.bosses[0].foe.clone();
        let mut e = w.make_enemy(&f, w.player.pos.add_scaled(V2::new(1.0, 0.0), 200.0), 1.0, 1.0, 1.0, 1.0);
        e.boss = true;
        e.def_k = 1.0;
        e.hp_max = 1e6;
        e.hp = 1e6;
        let mut ai = World::boss_init(&e, &mut w.rng);
        ai.sg.k = 0.25;
        e.ai = Some(ai);
        hit_enemy(&mut e, 100.0, 0.0, &MoveStats::default());
        assert!((e.hp_max - e.hp - 25.0).abs() < 0.01);
        e.ai.as_mut().unwrap().sg.hidden = true;
        hit_enemy(&mut e, 100.0, 0.0, &MoveStats::default());
        assert!((e.hp_max - e.hp - 25.0).abs() < 0.01, "escondido no se le da");
    }
    fn con_jefe() -> World {
        let mut w = mundo();
        w.god = false;
        let f = w.datos.bosses[0].foe.clone();
        let mut e = w.make_enemy(&f, w.player.pos.add_scaled(V2::new(1.0, 0.0), 300.0), 1.0, 1.0, 1.0, 1.0);
        e.boss = true;
        e.shot_dmg = 10.0;
        w.enemies.push(e);
        w
    }

    #[test]
    fn estados_de_las_firmas() {
        // Confuso: los controles al revés.
        let mut w = con_jefe();
        let p0 = w.player.pos;
        w.inflict(Eff::Conf);
        for _ in 0..30 {
            w.move_player(Input { mv: V2::new(1.0, 0.0), ..Default::default() });
        }
        assert!(w.player.pos.x < p0.x);
        // Quemado: pierde vida cada 0,5 s.
        let mut w = con_jefe();
        let hp = w.player.hp;
        w.inflict(Eff::Burn(5.0));
        for _ in 0..60 {
            w.move_player(Input::default());
        }
        assert!(w.player.hp < hp);
        // Bostezo: a los 2 s, dormido.
        let mut w = con_jefe();
        w.inflict(Eff::Yawn);
        for _ in 0..125 {
            w.move_player(Input::default());
        }
        assert!(w.ps.stun > 0.0);
    }

    #[test]
    fn jaula_atraccion_y_ola() {
        // Jaula: dentro al cerrarse, golpe fuerte.
        let mut w = con_jefe();
        let p = w.player.pos;
        w.sfield(0, SKind::Cage { r0: 165.0, r1: 30.0, cd: 0.0, done: false, sq: false }, p, 0.0, 1.0, 10.0, 0.0);
        let hp = w.player.hp;
        for _ in 0..70 {
            w.tick_sfields();
        }
        assert!(w.player.hp < hp);
        // Atracción: te mueve hacia el centro.
        let mut w = con_jefe();
        let c = w.player.pos.add_scaled(V2::new(1.0, 0.0), 200.0);
        w.sfield(0, SKind::Push { r: 500.0, f: -80.0, dir: V2::default(), rad: true }, c, 0.0, 3.0, 0.0, 0.0);
        let d0 = w.player.pos.sub(c).len();
        for _ in 0..60 {
            w.tick_sfields();
        }
        assert!(w.player.pos.sub(c).len() < d0 - 20.0);
        // Ola: te da una vez al pasar (fuera del hueco).
        let mut w = con_jefe();
        let s = w.player.pos.add_scaled(V2::new(-1.0, 0.0), 100.0);
        w.sfield(0, SKind::Sweep { dir: V2::new(1.0, 0.0), spd: 210.0, l: 560.0, th: 36.0, gap: 300.0, gw: 52.0, hit: false }, s, 0.0, 3.0, 10.0, 1.0);
        let hp = w.player.hp;
        for _ in 0..120 {
            w.tick_sfields();
            w.player.iframe = 0.0;
        }
        assert!(w.player.hp < hp && w.player.hp > hp - 25.0);
    }
}
