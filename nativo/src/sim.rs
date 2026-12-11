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

/// Cómo golpea un ataque (agrupa las ~35 familias de la web).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// Proyectiles hacia el más cercano.
    Shot,
    /// Golpe en arco delante (cuerpo a cuerpo).
    Arc,
    /// Golpe en círculo alrededor.
    Ring,
}

pub fn shape_of(kind: &str) -> Option<Shape> {
    Some(match kind {
        "buff" => return None,
        "projectile" | "homing" | "bounce" | "ricochet" | "knife" | "lob" | "chain" | "boomerang" | "beam" | "column" | "wings" => Shape::Shot,
        "melee" | "sweep" | "cone" | "cross" | "shove" | "dash" | "charge" | "spin" | "wipe" | "stun" => Shape::Arc,
        _ => Shape::Ring,
    })
}

#[derive(Clone, Debug)]
pub struct OwnedMove {
    pub id: String,
    pub lvl: u32,
    pub cd: f32,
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
    /// Radio del imán de experiencia (78 en la web).
    pub magnet: f32,
}

pub const MAX_MOVES: usize = 4;
/// Pasivas distintas como mucho (huecos, levelup.js).
pub const MAX_PASSIVES: usize = 4;
/// Daño de un crítico (combat.js CRIT_MUL) sin las cartas de Puntería.
const CRIT_MUL: f32 = 1.5;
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
/// Fuera de momento: Persistencia (aún no hay duraciones) y la rareza de las cartas.
pub const PASSIVES: [PassiveDef; 12] = [
    PassiveDef { id: "hp", title: "Vigor", desc: "+20 de vida máxima (y la recupera).", max: 10 },
    PassiveDef { id: "atk", title: "Potencia", desc: "+10% de daño con todos los movimientos.", max: 10 },
    PassiveDef { id: "spd", title: "Carrera", desc: "+7% de velocidad de movimiento.", max: 10 },
    PassiveDef { id: "cd", title: "Reflejos", desc: "-8% de recarga en todos los movimientos.", max: 10 },
    PassiveDef { id: "def", title: "Coraza", desc: "+6% de reducción de daño recibido.", max: 10 },
    PassiveDef { id: "rgn", title: "Síntesis", desc: "+0.9 de vida regenerada por segundo.", max: 10 },
    PassiveDef { id: "mag", title: "Imán", desc: "+30% de radio de recogida de experiencia.", max: 10 },
    PassiveDef { id: "xp", title: "Aprendizaje", desc: "+12% de experiencia ganada.", max: 10 },
    PassiveDef { id: "area", title: "Amplitud", desc: "+10% de área en todos los ataques: radio, grosor y tamaño.", max: 10 },
    PassiveDef { id: "amt", title: "Réplica", desc: "+1 a la cantidad de todos los ataques: proyectiles, orbes, minas, aliados... Hasta +4 por ataque, contando la evolución (+6 en Sin fin).", max: 4 },
    PassiveDef { id: "pspd", title: "Propulsión", desc: "+10% de velocidad de los proyectiles y de todo lo que gira.", max: 10 },
    PassiveDef { id: "luck", title: "Puntería", desc: "+5% de probabilidad de golpe crítico y +10% de daño de los críticos.", max: 10 },
];

fn passive(id: &str) -> Option<&'static PassiveDef> {
    PASSIVES.iter().find(|p| p.id == id)
}

impl Player {
    /// Cuántas cartas lleva de una pasiva.
    pub fn n(&self, id: &str) -> f32 {
        self.pass.iter().find(|(k, _)| *k == id).map(|(_, n)| *n as f32).unwrap_or(0.0)
    }
    pub fn atk_mul(&self) -> f32 {
        1.0 + 0.10 * self.n("atk")
    }
    pub fn spd_mul(&self) -> f32 {
        1.0 + 0.07 * self.n("spd")
    }
    pub fn cd_mul(&self) -> f32 {
        0.92f32.powf(self.n("cd"))
    }
    /// Reducción de daño (Coraza; techo 0,75).
    pub fn dmg_reduce(&self) -> f32 {
        (0.06 * self.n("def")).min(0.75)
    }
    pub fn regen(&self) -> f32 {
        0.9 * self.n("rgn")
    }
    pub fn xp_mul(&self) -> f32 {
        1.0 + 0.12 * self.n("xp")
    }
    pub fn area(&self) -> f32 {
        1.0 + 0.10 * self.n("area")
    }
    pub fn crit(&self) -> f32 {
        0.05 * self.n("luck")
    }
    pub fn crit_mul(&self) -> f32 {
        CRIT_MUL + 0.10 * self.n("luck")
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
    pub elite: bool,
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
}

/// Vida de referencia del veneno (enemy.js `pctHp`: por encima de 60 000, crece con la raíz).
fn pct_hp(max_hp: f32) -> f32 {
    const REF: f32 = 60000.0;
    if max_hp <= REF { max_hp } else { REF * (max_hp / REF).sqrt() }
}

/// Un golpe del jugador a un enemigo: con su «defensa» del director, el destello y los estados del ataque.
fn hit_enemy(e: &mut Enemy, raw: f32, now: f32, st: &MoveStats) {
    let d = raw * e.def_k;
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
pub struct Shot {
    pub pos: V2,
    pub vel: V2,
    pub life: f32,
    pub dmg: f32,
    pub r: f32,
    pub typ: String,
    pub pierce: i32,
    pub hit: Vec<u32>,
    pub cat: String,
    /// Los números del ataque (para sus estados).
    pub st: MoveStats,
}

#[derive(Clone, Debug)]
pub struct FoeShot {
    pub pos: V2,
    pub vel: V2,
    pub life: f32,
    pub dmg: f32,
}

/// Sólo para dibujar: un golpe en arco o en círculo que se ve un momento.
#[derive(Clone, Debug)]
pub struct Swing {
    pub pos: V2,
    pub r: f32,
    pub dir: f32,
    pub arc: f32,
    pub life: f32,
    pub typ: String,
}

#[derive(Clone, Debug)]
pub struct Gem {
    pub pos: V2,
    pub xp: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Card {
    New(String),
    Up(usize),
    Stat(&'static str),
    Heal,
}

#[derive(Clone, Debug)]
pub struct Offer {
    pub cards: Vec<Card>,
    pub sel: usize,
}

pub struct World {
    pub time: f32,
    pub player: Player,
    pub enemies: Vec<Enemy>,
    pub shots: Vec<Shot>,
    pub foe_shots: Vec<FoeShot>,
    pub swings: Vec<Swing>,
    pub gems: Vec<Gem>,
    pub kills: u32,
    pub over: bool,
    /// Cartas de nivel en pantalla: la partida espera.
    pub offer: Option<Offer>,
    pending_levels: u32,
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
}

/// Lo que dice el aviso grande.
#[derive(Clone, Debug, PartialEq)]
pub enum Banner {
    /// «¡Jefe: X!»
    Boss(String),
    /// «— Bioma —» (índice en `Datos::biome_names`).
    Biome(usize),
}

/// Cada 240 s el mapa cambia de bioma (game.js: `Math.floor(time / 240)`): el terreno es el mismo, cambia la hoja.
pub const BIOME_EVERY: f32 = 240.0;

pub const PLAYER_R: f32 = 12.0;
pub const ENEMY_R: f32 = 12.0;
/// Salen justo fuera de la vista (unas 15 casillas de alto a la vista).
const SPAWN_R: f32 = 560.0;
const BOSS_R: f32 = 22.0;
/// Jefes: uno a la vez salvo que el siguiente lleve 60 s de retraso; nunca dos con menos de 45 s.
const BOSS_GAP: f32 = 45.0;
const BOSS_LATE: f32 = 60.0;
/// Con jefe vivo, la horda sale al 25 % y da 2,5 veces su experiencia (FIGHT_XP).
const FIGHT_RATE: f32 = 0.25;
const FIGHT_XP: f32 = 2.5;
const FOE_SHOT_SPEED: f32 = 160.0;

/// Experiencia para pasar del nivel `level` al siguiente (`Player.xpFor` de la web).
pub fn xp_for(level: u32) -> f32 {
    let l = level as f64;
    let base = ((8.0 + l * 6.0 + l.powf(1.75) * 1.6) * 4.0).floor();
    (base * (1.0 + 2.0 * ((l - 1.0) / 9.0).min(1.0) + 0.1 * (l - 10.0).max(0.0))).floor() as f32
}

impl World {
    /// Partida nueva con el Pokémon `dex`: vida, velocidad, ataque, tipos y ataque inicial de los datos de la web.
    pub fn new(seed: u32, datos: Rc<Datos>, dex: u32) -> Self {
        let p = datos.poke(dex).cloned();
        let start = datos.start_move_for(dex);
        let (hp, spd) = p.as_ref().map(|p| (p.hp, p.spd)).unwrap_or((100.0, 95.0));
        Self {
            time: 0.0,
            player: Player {
                pos: V2::default(),
                face: V2::new(0.0, 1.0),
                moving: false,
                hp,
                hp_max: hp,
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
                moves: start.into_iter().map(|id| OwnedMove { id, lvl: 1, cd: 0.0 }).collect(),
                pass: vec![],
                magnet: 78.0,
            },
            enemies: Vec::new(),
            shots: Vec::new(),
            foe_shots: Vec::new(),
            swings: Vec::new(),
            gems: Vec::new(),
            kills: 0,
            over: false,
            offer: None,
            pending_levels: 0,
            spawn_acc: 0.0,
            boss_idx: 0,
            last_boss: -1e9,
            banner: None,
            spawn_off: false,
            next_id: 1,
            dir: Director::default(),
            map: Map::new(seed as i32, 0),
            rng: Rng::new(seed),
            seed,
            datos,
        }
    }

    /// Un paso de 1/60 s.
    pub fn step(&mut self, input: Input) {
        if self.over {
            if input.confirm {
                *self = World::new(self.seed.wrapping_add(1), self.datos.clone(), self.player.dex);
            }
            return;
        }
        if self.offer.is_some() {
            self.choose(input);
            return;
        }
        self.time += DT;
        // Bioma: empieza en el 0 (Bosque Umbrío) y cambia cada 240 s, dando la vuelta (world.js setBiome).
        let nb = self.datos.biome_names.len().max(1);
        let b = (self.time / BIOME_EVERY) as usize % nb;
        if b != self.map.biome {
            self.map.biome = b;
            self.banner = Some((Banner::Biome(b), 3.0));
        }
        self.move_player(input);
        self.spawn();
        self.move_enemies();
        self.use_moves();
        self.move_shots();
        self.collect();
        let frac = self.player.hp / self.player.hp_max;
        self.dir.update(DT, self.time, frac, self.player.level);
        if self.player.hp <= 0.0 {
            self.player.hp = 0.0;
            self.over = true;
            self.dir.note_fall(); // (para cuando haya revivir: el director baja la presión)
        }
        if self.pending_levels > 0 && self.offer.is_none() && !self.over {
            self.pending_levels -= 1;
            self.offer = Some(self.make_offer());
        }
    }

    fn move_player(&mut self, input: Input) {
        let p = &mut self.player;
        let mut mv = input.mv;
        if mv.len() > 1.0 {
            mv = mv.norm();
        }
        p.moving = mv.len() > 0.15;
        if p.moving {
            p.face = mv.norm();
            let d = mv.scale(p.speed * p.spd_mul() * DT);
            let (x, y) = self.map.slide(p.pos.x, p.pos.y, d.x, d.y, PLAYER_R);
            p.pos = V2::new(x, y);
        }
        p.hurt = (p.hurt - DT).max(0.0);
        p.iframe = (p.iframe - DT).max(0.0);
        p.hp = (p.hp + p.regen() * DT).min(p.hp_max);
    }

    pub fn boss_alive(&self) -> bool {
        self.enemies.iter().any(|e| e.boss)
    }

    fn spawn(&mut self) {
        if self.spawn_off {
            return;
        }
        let t = self.time;
        let c = self.datos.curve_at(t);
        let fight = self.boss_alive();
        // --- jefes ---
        if let Some(b) = self.datos.bosses.get(self.boss_idx).cloned() {
            if t >= b.at && t - self.last_boss >= BOSS_GAP && (!fight || t - b.at > BOSS_LATE) {
                self.boss_idx += 1;
                self.last_boss = t;
                let pos = self.free_point(SPAWN_R * 0.8, BOSS_R);
                // Vida y daño con bossScale; en la web la vida también se baja según tu daño (bossCap): llega con el director.
                let mut e = self.make_enemy(&b.foe, pos, c.boss_hp, c.boss_dmg, 1.0, c.xp);
                e.boss = true;
                e.r = BOSS_R;
                // Los jefes: su vida va con tu nivel (lvHp), sin la parte del director ni «defensa».
                e.hp_max = (b.foe.hp * c.boss_hp * self.dir.lv_hp()).round();
                e.hp = e.hp_max;
                e.def_k = 1.0;
                e.xp = b.foe.xp;
                // Todos los jefes disparan (su firma propia llega en otra fase).
                e.ranged = e.range > 0.0;
                e.shot_cd = (b.foe.shot_cd * 1.5).max(1.0);
                self.banner = Some((Banner::Boss(b.foe.name.clone()), 3.0));
                self.enemies.push(e);
            }
        }
        // --- goteo normal ---
        if (self.enemies.len() as f32) < c.cap {
            self.spawn_acc += c.rate * if fight { FIGHT_RATE } else { 1.0 } * DT;
        }
        while self.spawn_acc >= 1.0 {
            self.spawn_acc -= 1.0;
            if self.enemies.len() as f32 >= c.cap {
                self.spawn_acc = 0.0;
                break;
            }
            let bag = self.datos.bag_at(c.eff);
            let total: u32 = bag.iter().map(|(_, w)| w).sum();
            if total == 0 {
                break;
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
            let pos = self.free_point(SPAWN_R, ENEMY_R);
            let xp = (c.xp * if f.behavior == "tank" { 1.3 } else { 1.0 } * if fight { FIGHT_XP } else { 1.0 }).round().max(1.0);
            let mut e = self.make_enemy(&f, pos, c.hp, c.dmg, c.spd, xp);
            // Élite: cuando ya hay muchos (85 % del tope), más vida, daño y experiencia.
            if self.enemies.len() as f32 >= c.cap.max(50.0) * 0.85 {
                e.elite = true;
                e.hp_max = (e.hp_max * 1.6).round();
                e.hp = e.hp_max;
                e.dmg *= 1.25;
                e.xp = (e.xp * 1.6).round();
            }
            self.enemies.push(e);
        }
        if let Some((_, bt)) = self.banner.as_mut() {
            *bt -= DT;
            if *bt <= 0.0 {
                self.banner = None;
            }
        }
    }

    /// Un sitio a `dist` del jugador sin pared (spawner.js freePoint); si no lo hay en 10 intentos, el último.
    fn free_point(&mut self, dist: f32, r: f32) -> V2 {
        let mut p = self.player.pos;
        for _ in 0..10 {
            let a = self.rng.next_f32() * TAU;
            p = self.player.pos.add_scaled(V2::from_angle(a), dist);
            if !self.map.blocked(p.x, p.y, r) {
                break;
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
        let shot_cd = f.shot_cd.max(0.5);
        let hp = (f.hp * hp_k * self.dir.hp_part()).round().max(1.0);
        let dmg_k = dmg_k * self.dir.dmg();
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
            cd: shot_cd * 0.5,
            physical,
            touch_cd: 0.0,
            boss: false,
            elite: false,
            r: ENEMY_R,
            def_k: self.dir.def_k(),
            hit_t0: None,
            dmg_in: 0.0,
            st: Status::default(),
            taken_ph: mon.map(|p| datos::guard(p.df)).unwrap_or(1.0),
            taken_sp: mon.map(|p| datos::guard(p.sd)).unwrap_or(1.0),
        }
    }

    fn move_enemies(&mut self) {
        let pp = self.player.pos;
        let (tph, tsp) = (self.player.taken_ph, self.player.taken_sp);
        let can_hurt = self.player.iframe <= 0.0;
        let mut hit = 0.0f32;
        for e in &mut self.enemies {
            let d = pp.sub(e.pos);
            let dist = d.len();
            e.face = d.norm();
            // Los de distancia se paran a ~80 % de su alcance y disparan; el resto persigue.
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
            if !stunned && !(e.ranged && dist < e.range * 0.8) {
                let st = e.face.scale(e.speed * (1.0 - e.st.slow) * DT);
                let (x, y) = self.map.slide(e.pos.x, e.pos.y, st.x, st.y, e.r * 0.8);
                e.pos = V2::new(x, y);
            }
            e.flash = (e.flash - DT).max(0.0);
            e.touch_cd = (e.touch_cd - DT).max(0.0);
            let taken = if e.physical { tph } else { tsp };
            if e.ranged && !stunned {
                e.cd -= DT;
                if e.cd <= 0.0 && dist < e.range {
                    e.cd = e.shot_cd;
                    // Los jefes, un abanico de 3.
                    let n = if e.boss { 3 } else { 1 };
                    for k in 0..n {
                        let a = e.face.angle() + (k as f32 - (n - 1) as f32 / 2.0) * 0.25;
                        self.foe_shots.push(FoeShot { pos: e.pos, vel: V2::from_angle(a).scale(FOE_SHOT_SPEED), life: 2.5, dmg: e.shot_dmg * taken });
                    }
                }
            }
            // Toque: como combat.js, cada enemigo pega como mucho cada 0,55 s.
            if can_hurt && e.touch_cd <= 0.0 && pp.sub(e.pos).len() < PLAYER_R + e.r {
                e.touch_cd = 0.55;
                hit = hit.max(e.dmg * taken);
            }
        }
        for s in &mut self.foe_shots {
            s.pos = s.pos.add_scaled(s.vel, DT);
            s.life -= DT;
            if self.map.solid_at(s.pos.x, s.pos.y) {
                s.life = 0.0;
            }
            if can_hurt && s.life > 0.0 && pp.sub(s.pos).len() < PLAYER_R + 4.0 {
                hit = hit.max(s.dmg);
                s.life = 0.0;
            }
        }
        self.foe_shots.retain(|s| s.life > 0.0);
        // El golpe más fuerte y luego invulnerable 0,45 s (Player.hurt de la web).
        if hit > 0.0 {
            self.player.hp -= (hit * (1.0 - self.player.dmg_reduce())).max(1.0);
            self.player.hurt = 0.2;
            self.player.iframe = 0.45;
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
    pub fn move_stats(&self, i: usize) -> Option<MoveStats> {
        let om = self.player.moves.get(i)?;
        let m = self.datos.mv(&om.id)?;
        m.lvls.get(om.lvl as usize - 1).copied()
    }

    /// Lo que pega un ataque antes del tipo (atkFor de la web sin buffs ni vitaminas).
    pub fn atk_for(&self, cat: &str) -> f32 {
        let p = &self.player;
        p.atk
            * match cat {
                "physical" => p.pa,
                "special" => p.sa,
                _ => 1.0,
            }
    }

    fn use_moves(&mut self) {
        let pp = self.player.pos;
        let near = self.enemies.iter().map(|e| (e.pos.sub(pp).len(), e.pos)).min_by(|a, b| a.0.total_cmp(&b.0));
        let datos = self.datos.clone();
        let now = self.time;
        for i in 0..self.player.moves.len() {
            self.player.moves[i].cd -= DT;
            if self.player.moves[i].cd > 0.0 {
                continue;
            }
            let Some(st) = self.move_stats(i) else { continue };
            let Some(m) = datos.mv(&self.player.moves[i].id) else { continue };
            let Some(shape) = shape_of(&m.kind) else { continue };
            let p = &self.player;
            let speed = st.speed.max(200.0) * (1.0 + 0.10 * p.n("pspd"));
            let life = st.life.max(0.8);
            let area = p.area();
            let r = area
                * match shape {
                    Shape::Shot => 0.0,
                    Shape::Arc => st.radius.max(60.0),
                    Shape::Ring => st.radius.max(80.0),
                };
            let reach = if shape == Shape::Shot { (speed * life).min(420.0) } else { r + ENEMY_R };
            let Some((dist, target)) = near else { continue };
            if dist > reach {
                continue;
            }
            let cd = (st.cd * self.player.cd_mul()).max(0.05);
            let amt = self.player.n("amt").min(4.0);
            self.player.moves[i].cd = cd;
            let crit = self.rng.next_f32() < self.player.crit();
            let dmg = st.dmg * self.atk_for(&m.cat) * self.player.atk_mul() * if crit { self.player.crit_mul() } else { 1.0 };
            let cat = m.cat.clone();
            let dir = target.sub(pp).norm();
            if shape == Shape::Shot {
                let n = (st.count.max(1.0) + amt) as i32;
                let spread = if st.spread > 0.0 { st.spread } else { 0.12 };
                for k in 0..n {
                    let a = dir.angle() + (k as f32 - (n - 1) as f32 / 2.0) * spread;
                    self.shots.push(Shot {
                        pos: pp,
                        vel: V2::from_angle(a).scale(speed),
                        life,
                        dmg,
                        r: st.size.max(4.0) * area,
                        cat: cat.clone(),
                        typ: m.typ.clone(),
                        pierce: st.pierce as i32,
                        hit: vec![],
                        st,
                    });
                }
                continue;
            }
            let arc = if shape == Shape::Ring || st.arc >= 6.0 { TAU } else if st.arc > 0.0 { st.arc } else { 1.6 };
            let da = dir.angle();
            for e in &mut self.enemies {
                let d = e.pos.sub(pp);
                if d.len() > r + e.r {
                    continue;
                }
                let off = (d.angle() - da + PI).rem_euclid(TAU) - PI;
                if arc < TAU && off.abs() > arc / 2.0 {
                    continue;
                }
                hit_enemy(e, dmg * datos.type_mult(&m.typ, &e.types) * e.taken(&cat), now, &st);
                if st.knock > 0.0 && !e.boss {
                    e.pos = e.pos.add_scaled(d.norm(), st.knock * 0.15);
                }
            }
            self.swings.push(Swing { pos: pp, r, dir: da, arc, life: 0.18, typ: m.typ.clone() });
        }
        for s in &mut self.swings {
            s.life -= DT;
        }
        self.swings.retain(|s| s.life > 0.0);
    }

    fn move_shots(&mut self) {
        let datos = self.datos.clone();
        let now = self.time;
        for s in &mut self.shots {
            s.pos = s.pos.add_scaled(s.vel, DT);
            s.life -= DT;
            if self.map.solid_at(s.pos.x, s.pos.y) {
                s.life = 0.0;
            }
            for e in &mut self.enemies {
                if s.life <= 0.0 {
                    break;
                }
                if e.hp > 0.0 && !s.hit.contains(&e.id) && s.pos.sub(e.pos).len() < s.r + e.r {
                    hit_enemy(e, s.dmg * datos.type_mult(&s.typ, &e.types) * e.taken(&s.cat), now, &s.st);
                    s.hit.push(e.id);
                    s.pierce -= 1;
                    if s.pierce < 0 {
                        s.life = 0.0;
                    }
                }
            }
        }
        self.shots.retain(|s| s.life > 0.0);
        let before = self.enemies.len();
        for e in self.enemies.iter().filter(|e| e.hp <= 0.0) {
            self.gems.push(Gem { pos: e.pos, xp: e.xp });
            if let (false, Some(t0)) = (e.boss, e.hit_t0) {
                self.dir.kill(e.hp_max, e.dmg_in, now - t0);
            }
        }
        self.enemies.retain(|e| e.hp > 0.0);
        self.kills += (before - self.enemies.len()) as u32;
    }

    fn collect(&mut self) {
        let pp = self.player.pos;
        let mag = self.player.magnet * (1.0 + 0.30 * self.player.n("mag"));
        let mut got = 0.0;
        // Dentro del imán, las gemas vuelan hacia el jugador; al tocarle, se cogen.
        self.gems.retain_mut(|g| {
            let d = pp.sub(g.pos);
            let l = d.len();
            if l < PLAYER_R + 8.0 {
                got += g.xp;
                return false;
            }
            if l < mag {
                g.pos = g.pos.add_scaled(d.norm(), (GEM_FLY * DT).min(l));
            }
            true
        });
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
                .datos
                .pool_for(&self.player.types)
                .into_iter()
                .filter(|id| self.datos.mv(id).is_some_and(|m| shape_of(&m.kind).is_some() && !m.lvls.is_empty()))
                .filter(|id| !self.player.moves.iter().any(|o| &o.id == id))
                .collect();
            for _ in 0..6 {
                if news.is_empty() {
                    break;
                }
                let id = news.swap_remove(self.rng.below(news.len()));
                all.push((Card::New(id), 10.0));
            }
        }
        for (i, o) in self.player.moves.iter().enumerate() {
            if self.datos.mv(&o.id).is_some_and(|m| o.lvl < m.max_lvl) {
                all.push((Card::Up(i), 8.0));
            }
        }
        let full = self.player.pass.len() >= MAX_PASSIVES;
        for p in &PASSIVES {
            let n = self.player.n(p.id) as u32;
            let has = n > 0;
            if n < p.max && (has || !full) {
                all.push((Card::Stat(p.id), if can_learn { 4.0 } else { 7.0 }));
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
        Offer { cards, sel: 0 }
    }

    fn choose(&mut self, input: Input) {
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
            Card::New(id) => self.player.moves.push(OwnedMove { id, lvl: 1, cd: 0.0 }),
            Card::Up(i) => self.player.moves[i].lvl += 1,
            Card::Stat(id) => {
                let p = &mut self.player;
                match p.pass.iter_mut().find(|(k, _)| *k == id) {
                    Some((_, n)) => *n += 1,
                    None => p.pass.push((id, 1)),
                }
                if id == "hp" {
                    p.hp_max += 20.0;
                    p.hp = (p.hp + 20.0).min(p.hp_max);
                }
            }
            Card::Heal => self.player.hp = (self.player.hp + self.player.hp_max * 0.3).min(self.player.hp_max),
        }
    }

    /// Título y texto de una carta (`en` = en inglés si hay traducción).
    pub fn card_text(&self, c: &Card, en: bool) -> (String, String) {
        let d = &self.datos;
        match c {
            Card::New(id) => {
                let m = d.mv(id).unwrap();
                (format!("{} ({})", d.tr(&m.name, en), if en { "new" } else { "nuevo" }), d.tr(&m.desc, en).to_string())
            }
            Card::Up(i) => {
                let o = &self.player.moves[*i];
                let m = d.mv(&o.id).unwrap();
                let up = m.ups.get(o.lvl as usize - 1).map(String::as_str).unwrap_or("");
                (format!("{}  Nv.{} > {}", d.tr(&m.name, en), o.lvl, o.lvl + 1), d.tr(up, en).to_string())
            }
            Card::Stat(id) => {
                let p = passive(id).unwrap();
                let n = self.player.n(id) as u32;
                (format!("{}  {}/{}", d.tr(p.title, en), n + 1, p.max), d.tr(p.desc, en).to_string())
            }
            Card::Heal => (if en { "Heal" } else { "Curar" }.into(), if en { "Recover 30% HP" } else { "Recupera un 30 % de vida" }.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::datos;

    fn nueva(seed: u32) -> World {
        World::new(seed, Rc::new(datos::real()), 25)
    }

    fn foe(x: f32, hp: f32, speed: f32) -> Enemy {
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
            elite: false,
            r: ENEMY_R,
            def_k: 1.0,
            hit_t0: None,
            dmg_in: 0.0,
            st: Status::default(),
            taken_ph: 1.0,
            taken_sp: 1.0,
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
        assert_eq!(w.player.hp_max, w.datos.poke(25).unwrap().hp);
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
        assert!((lost - one).abs() < 0.01, "perdió {lost}, un golpe ×2 = {one}");
    }

    #[test]
    fn sube_de_nivel_y_elige_carta() {
        let mut w = nueva(5);
        w.spawn_off = true;
        w.gems.push(Gem { pos: V2::default(), xp: xp_for(1) });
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
        assert_eq!(w.player.dex, 25);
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
    fn ritmo_de_la_horda_como_la_web() {
        // En los primeros 40 s salen ∫ rate(t) dt enemigos (aún sin llegar al tope de vivos).
        let mut w = nueva(13);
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
            w.offer = Some(Offer { cards: vec![Card::Stat(id)], sel: 0 });
            w.step(Input { confirm: true, ..quieto() });
        }
        assert!((w.player.atk_mul() - 1.3).abs() < 1e-5);
        assert!((w.player.dmg_reduce() - 0.12).abs() < 1e-5);
        assert_eq!(w.player.hp_max, w.datos.poke(25).unwrap().hp + 20.0);
        assert_eq!(w.player.pass.len(), 3);
        w.gems.push(Gem { pos: V2::new(70.0, 0.0), xp: 1.0 });
        for _ in 0..30 {
            w.step(quieto());
        }
        assert!(w.gems.is_empty(), "el imán no la trajo");
        // Con 4 pasivas distintas ya no salen nuevas.
        for id in ["mag"] {
            w.offer = Some(Offer { cards: vec![Card::Stat(id)], sel: 0 });
            w.step(Input { confirm: true, ..quieto() });
        }
        for _ in 0..50 {
            let o = w.make_offer();
            for c in &o.cards {
                if let Card::Stat(id) = c {
                    assert!(w.player.n(id) > 0.0, "salió una pasiva nueva ({id}) con los 4 huecos llenos");
                }
            }
        }
        let (t, _) = w.card_text(&Card::Stat("atk"), true);
        assert!(t.starts_with("Power") || t.contains("4/10"), "{t}");
    }

    #[test]
    fn todas_las_familias_tienen_forma() {
        let d = datos::real();
        for m in &d.moves {
            if m.kind != "buff" {
                assert!(shape_of(&m.kind).is_some(), "{}", m.kind);
            }
        }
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
