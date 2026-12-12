//! Menús de la partida (fase 4): elegir Pokémon, pausa, ajustes y resumen al caer.
//! Sin Windows: la ventana (win.rs) sólo los dibuja y les pasa el mando; aquí se deciden y se prueban.

use crate::audio::{Cmd, Sfx};
use crate::datos::Datos;
use crate::guardado::{self, RunEnd, Save};
use crate::modos::{self, Mode};
use std::path::PathBuf;
use crate::sim::{Input, World};
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scene {
    /// Elegir Pokémon (rejilla de STARTERS).
    Pick,
    /// Ventana «Jugar»: dificultad (y modo, más adelante) antes de empezar.
    Ready,
    Play,
    Pause,
    Settings,
    /// Resumen de la partida al caer o abandonar.
    Summary,
    /// Mejoras del Pokémon elegido (data/upgrades.js), desde la ventana Jugar.
    Upgrades,
    /// Lista de ataques de Veto / Movimiento inicial / Segundo (`Game.mp`).
    MovePick,
    /// Gacha: un banner por generación (gacha.rs), desde elegir.
    Gacha,
    /// Misiones (3 diarias, 2 semanales) y logros (`Game.tab`: 0 misiones, 1 logros).
    Goals,
    /// Tienda Kecleon (`tab` 0) y Mochila (`tab` 1) para el Pokémon marcado.
    Shop,
    /// Elegir naturaleza (Menta) o habilidad (Cápsula): `mp` = "nat", "cap" o "caph".
    Choose,
    /// La aldea (village.rs): andar con tu Pokémon y entrar en las chozas.
    Village,
    /// Cuenta de la nube (cuenta.rs): entrar con correo y contraseña, sincronizar, salir.
    Account,
}

/// Opciones de Ajustes (volúmenes de 0 a 10, como los deslizadores de la web en pasos de 10 %).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub music: u8,
    pub sfx: u8,
    pub muted: bool,
    pub en: bool,
    /// Dificultad guardada (0 fácil, 1 normal, 2 difícil: difficulty.js, «la última elegida»).
    pub diff: u8,
}

impl Default for Settings {
    fn default() -> Self {
        // Los de audio.js (música 0,55 y efectos 0,7), redondeados.
        Settings { music: 6, sfx: 7, muted: false, en: false, diff: 1 }
    }
}

/// Lo que se aplica a cada partida nueva (banderas de prueba de la línea de órdenes).
#[derive(Clone, Debug, Default)]
pub struct Flags {
    pub god: bool,
    pub boss_now: bool,
    pub rift: bool,
    pub enc: Option<String>,
    pub moves: Vec<String>,
    /// `--sentencia`: empieza a 3 s de la Sentencia.
    pub judge: bool,
    /// `--habilidad id`: empieza con esa habilidad.
    pub ability: Option<String>,
    /// `--mega`: empieza ya en su forma final, con sus megas y la energía llena.
    pub mega: bool,
    /// Empezar en la aldea (la ventana; las pruebas, en elegir).
    pub village: bool,
}

/// Resumen de la partida (game.js summary + lo del medidor).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Summary {
    pub dex: u32,
    pub secs: u32,
    pub kills: u32,
    pub level: u32,
    pub bosses: u32,
    pub coins: u32,
    pub dmg: f32,
    /// Abandonada desde la pausa (no «has caído»).
    pub quit: bool,
    /// Nuevo récord de tiempo y monedas que tienes ya con las de esta partida.
    pub record: bool,
    pub total: u32,
    /// Ante Arceus: segundos y legendarios vencidos.
    pub judge: Option<(f32, u32)>,
    /// Modo, premio del desafío y mejor marca del modo.
    pub mode: Mode,
    pub bonus: u32,
    pub best: u32,
    /// Tickets del gacha ganados en la partida.
    pub tickets: u32,
    /// Misiones completadas y logros conseguidos al acabar.
    pub missions: Vec<String>,
    pub ach: Vec<String>,
}

/// Rejilla de la pantalla de elegir.
pub const COLS: usize = 8;
pub const PAUSE_N: usize = 4;
pub const SET_N: usize = 6;
pub const SUM_N: usize = 2;
pub const READY_N: usize = 4;
pub const GACHA_N: usize = 4;
pub const UP_N: usize = crate::mejoras::LIST.len() + 1;

pub struct Game {
    pub scene: Scene,
    pub world: World,
    pub datos: Rc<Datos>,
    /// Elegido en la rejilla (índice de `roster()`).
    pub pick: usize,
    /// Fila marcada en pausa, ajustes o resumen.
    pub sel: usize,
    pub set: Settings,
    /// Dónde vuelve Ajustes (pausa o elegir).
    pub set_from: Scene,
    pub flags: Flags,
    /// Aviso de la tienda (por qué no se pudo comprar), en español e inglés.
    pub note: Option<(String, String)>,
    pub sum: Summary,
    /// Órdenes para el sonido (win.rs las vacía).
    pub cmds: Vec<Cmd>,
    /// Pasos dados (para animar los menús).
    pub tick: u32,
    /// La partida guardada (monedas, récords...) y su carpeta (sin carpeta, en las pruebas, no se escribe nada).
    pub save: Save,
    pub dir: Option<PathBuf>,
    /// Modo elegido en la ventana Jugar (no se guarda: la web vuelve a normal al recargar).
    pub mode: Mode,
    /// Qué se elige en MovePick: "ban", "start" o "start2", y la fila de Mejoras a la que se vuelve.
    pub mp: &'static str,
    up_sel: usize,
    /// Gacha: banners, el elegido (índice de BANNERS), lo último que salió y su azar.
    pub gacha: crate::gacha::Gacha,
    pub banner: usize,
    pub tab: usize,
    pub got: Vec<crate::gacha::Got>,
    grng: crate::sim::Rng,
    seed: u32,
    /// La aldea, el menú al que se vuelve (aldea o elegir) y de dónde se abrió la ventana Jugar.
    pub vil: Option<crate::village::Village>,
    pub hub: Scene,
    ready_from: Scene,
    /// Aviso de la aldea (es, en) y lo que le queda.
    pub vnote: Option<(String, String, f32)>,
    /// La nube (sin clave o en las pruebas, None), lo que se escribe en Cuenta, este aparato y cuándo toca subir.
    pub cloud: Option<crate::nube::Cloud>,
    pub acc_email: String,
    pub acc_pass: String,
    pub dev: String,
    pub cloud_due: u64,
}

impl Game {
    /// `start`: Pokémon con que empezar ya a jugar (sin pasar por elegir).
    pub fn new(datos: Rc<Datos>, seed: u32, flags: Flags, start: Option<u32>, dir: Option<PathBuf>) -> Self {
        let first = datos.starters.first().copied().unwrap_or(25);
        let dex = start.unwrap_or(first);
        let pick0 = datos.starters.iter().position(|&d| d == dex);
        let world = World::new(seed, datos.clone(), dex);
        let datos2 = datos.clone();
        let mut g = Game { scene: Scene::Pick, world, datos, pick: 0, sel: 0, set: Settings::default(), set_from: Scene::Pick, flags, note: None, sum: Summary::default(), cmds: vec![], tick: 0, save: Save::new(""), dir, mode: Mode::Normal, mp: "start", up_sel: 0, gacha: crate::gacha::Gacha::new(&datos2), banner: 0, tab: 0, got: vec![], grng: crate::sim::Rng::new(seed ^ 0x9e37_79b9), seed, vil: None, hub: Scene::Pick, ready_from: Scene::Pick, vnote: None, cloud: None, acc_email: String::new(), acc_pass: String::new(), dev: String::new(), cloud_due: 0 };
        if g.flags.village {
            g.vil = crate::village::Village::new(&datos2, seed);
            if g.vil.is_some() {
                g.hub = Scene::Village;
                g.scene = Scene::Village;
            }
        }
        if let Some(d) = &g.dir {
            if let Some(s) = Save::load(&d.join("partida.json")) {
                g.save = s;
            }
            if let Some(s) = guardado::load_settings(&d.join("ajustes.json")) {
                g.set = s;
            }
        }
        g.pick = pick0.or_else(|| g.roster().iter().position(|&d| d == dex)).unwrap_or(0);
        if let Some(d) = start {
            g.start(d);
        }
        g
    }

    /// Los que se pueden elegir: los iniciales y, detrás, los tuyos del gacha (con sprite), por número.
    pub fn roster(&self) -> Vec<u32> {
        let d = &self.datos;
        // (Como la web, cada familia por su forma final: Charizard, no Charmander; en las ramas, todas.)
        let mut l: Vec<u32> = vec![];
        for x in d.starters.iter().flat_map(|&s| d.finals_of(s)).chain(self.save.owned_list().into_iter().flat_map(|o| d.finals_of(o))) {
            if !l.contains(&x) && d.sprites.contains_key(&x) && d.poke(x).is_some() {
                l.push(x);
            }
        }
        l
    }
    /// El marcado en elegir.
    pub fn cur_dex(&self) -> u32 {
        self.roster().get(self.pick).copied().unwrap_or(25)
    }

    pub(crate) fn sfx(&mut self, n: &'static str) {
        self.cmds.push(Cmd::Sfx(Sfx::new(n)));
    }

    /// Partida nueva con ese Pokémon y las banderas.
    pub fn start(&mut self, dex: u32) {
        self.seed = self.seed.wrapping_add(1);
        // El desafío del día: su Pokémon, su mapa y su giro (los mismos para todos ese día).
        let day = (self.mode == Mode::Daily).then(|| modos::daily(&modos::today(), &self.datos.starters));
        let (dex, seed) = match &day {
            Some(d) => (d.dex, d.world.max(1)),
            None => (dex, self.seed),
        };
        let mut w = World::new(seed, self.datos.clone(), dex);
        w.god = self.flags.god;
        w.boss_now = self.flags.boss_now;
        if self.flags.rift {
            w.open_rift(300.0);
        }
        if let Some(e) = &self.flags.enc {
            w.goto_encounter(e);
        }
        if !self.flags.moves.is_empty() {
            w.set_moves(self.flags.moves.clone());
        }
        // Cada partida, su elenco y sus jefes (rollRun) y la dificultad elegida.
        w.reroll(self.mode == Mode::Endless);
        // (El desafío del día, igual para todos: siempre normal.)
        w.set_diff(if day.is_some() { 1 } else { self.set.diff as usize });
        // Naturaleza del elegido (en el desafío, todos «Fuerte»: neutra) y sus Mejoras (en el desafío, sin ellas).
        w.set_nature(if day.is_some() { &crate::mons::NATURES[0] } else { self.save.nature_of(dex) });
        // MT aprendidas (entran en sus cartas).
        if day.is_none() {
            w.taught = crate::tienda::taught(&self.save, &w.datos, dex);
        }
        // Habilidad (la de la Cápsula o la que le tocó; en el desafío, la primera).
        let ab = self.flags.ability.clone().unwrap_or_else(|| self.save.ability_of(&w.datos, dex, day.is_some()));
        if !ab.is_empty() {
            w.set_ability(&ab);
        }
        // Su versión shiny (si la tienes y la elegiste; en el desafío, no).
        w.shiny = day.is_none() && self.save.wants_shiny(dex);
        // Megapiedra (con el Mega-Aro) o Pulsera Z: una cosa u otra.
        match crate::tienda::wears(&self.save, &w.datos, dex) {
            Some("mega") => w.set_megas(crate::tienda::mega_worn(&self.save, &w.datos, dex)),
            Some("z") => w.set_z(crate::tienda::z_owned(&self.save), crate::tienda::z_pref(&self.save, dex)),
            _ => {}
        }
        if self.flags.mega {
            let path = w.datos.evo_path(dex);
            for &f in path.iter().skip(1) {
                w.evolve_to(f);
            }
            w.set_megas(w.datos.mega_ids(dex).to_vec());
            w.kills = crate::sim::mega::NEED as u32;
        }
        if day.is_none() {
            let perks = self.save.perks_of(dex);
            // Movimiento inicial elegido y Veto (los vetados, como los descartes: no salen en las cartas).
            if self.flags.moves.is_empty() {
                if let Some(m) = self.save.start_move_of(&w.datos, dex) {
                    if w.player.moves.first().is_none_or(|x| x.id != m) {
                        w.set_moves(vec![m]);
                    }
                }
            }
            let mut bans = self.save.bans(dex);
            bans.truncate(perks.bans as usize);
            w.banned.extend(bans);
            w.apply_perks(&perks, self.save.start2_of(&w.datos, dex));
        }
        if let Some(d) = &day {
            w.apply_twist(&d.twist);
        }
        w.judged_before = self.save.judged();
        if self.flags.judge {
            w.skip_to_judgment();
        }
        self.world = w;
        self.scene = Scene::Play;
        self.sel = 0;
    }

    fn vol(&mut self) {
        let s = self.set;
        self.cmds.push(Cmd::Vol { music: s.music as f32 / 10.0, sfx: s.sfx as f32 / 10.0, muted: s.muted });
    }

    /// Volúmenes de ahora (al arrancar el sonido).
    pub fn vol_cmd(&self) -> Cmd {
        Cmd::Vol { music: self.set.music as f32 / 10.0, sfx: self.set.sfx as f32 / 10.0, muted: self.set.muted }
    }

    fn end(&mut self, quit: bool) {
        let w = &self.world;
        // Las monedas como la web (endRun): lo de la partida menos lo gastado; se guardan al momento.
        let run = RunEnd { dex: w.chosen, secs: w.time as u32, level: w.player.level, kills: w.kills, bosses: w.bosses_down, coins: w.purse(), judge: w.judge_summary(), mode: self.mode, date: modos::today() };
        let out = self.save.end_run(&run);
        // Misiones y logros con lo que ha pasado en la partida (progress.js).
        let d = self.datos.clone();
        let (mis, ach) = crate::progreso::apply_run(&mut self.save, &d, &w.log, run.secs, run.level, run.coins, &w.player.types);
        if let Some(d) = &self.dir {
            let _ = self.save.store(&d.join("partida.json"));
        }
        self.cloud_soon();
        let w = &self.world;
        self.sum = Summary { dex: w.player.dex, secs: run.secs, kills: w.kills, level: w.player.level, bosses: w.bosses_down, coins: run.coins, dmg: w.dmg_dealt, quit, record: out.record, total: self.save.coins(), judge: run.judge, mode: self.mode, bonus: out.bonus, best: out.best, tickets: out.tickets, missions: mis.iter().map(|m| m.id.clone()).collect(), ach: ach.iter().map(|a| a.to_string()).collect() };
        self.scene = Scene::Summary;
        self.sel = 0;
    }

    /// La canción de ahora (game.js): aldea en los menús de fuera; grieta, jefe o la del bioma en partida; al caer, ninguna.
    pub fn music(&self) -> Option<String> {
        let w = &self.world;
        match self.scene {
            Scene::Pick | Scene::Ready | Scene::Upgrades | Scene::MovePick | Scene::Gacha | Scene::Goals | Scene::Shop | Scene::Choose | Scene::Village => return Some("village".into()),
            Scene::Summary => return None,
            Scene::Settings | Scene::Account if matches!(self.set_from, Scene::Pick | Scene::Village) => return Some("village".into()),
            _ => {}
        }
        // La Sentencia: nada en la animación hasta que aterriza; luego la suya.
        if let Some(j) = &w.judge {
            return (j.phase == crate::sim::JPhase::Fight || j.ct >= crate::sim::sentencia_t_land()).then(|| "judgment".into());
        }
        if w.in_arena() {
            return Some("rift".into());
        }
        if w.boss_alive() {
            return Some("boss".into());
        }
        let bm = &w.datos.biome_music;
        (!bm.is_empty()).then(|| bm[w.map.biome % bm.len()].clone())
    }

    /// Un paso (1/60 s) con lo pulsado.
    pub fn step(&mut self, i: Input) {
        self.tick = self.tick.wrapping_add(1);
        match self.scene {
            Scene::Pick => self.pick_step(i),
            Scene::Ready => self.ready_step(i),
            Scene::Play => {
                // Pausa con P, Esc o Start (no con las cartas abiertas: allí Esc no hace nada).
                if (i.pause || i.back) && self.world.offer.is_none() && !self.world.over {
                    self.scene = Scene::Pause;
                    self.sel = 0;
                    self.sfx("pause");
                    return;
                }
                self.world.step(Input { pause: false, back: false, ..i });
                if self.world.over {
                    self.end(false);
                }
            }
            Scene::Pause => self.pause_step(i),
            Scene::Settings => self.set_step(i),
            Scene::Summary => self.sum_step(i),
            Scene::Upgrades => self.up_step(i),
            Scene::MovePick => self.mp_step(i),
            Scene::Gacha => self.gacha_step(i),
            Scene::Goals => self.goals_step(i),
            Scene::Shop => self.shop_step(i),
            Scene::Choose => self.choose_step(i),
            Scene::Village => self.village_step(i),
            Scene::Account => self.acc_step(i),
        }
        if self.tick % 30 == 0 {
            self.cloud_tick();
        }
    }

    fn pick_step(&mut self, i: Input) {
        let n = self.roster().len().max(1);
        if i.cycle != 0 {
            // Q / E / LB / RB: tienda.
            self.scene = Scene::Shop;
            self.sel = 0;
            self.tab = 0;
            self.sfx("click");
            return;
        }
        if i.discard {
            // X: misiones y logros.
            crate::progreso::ensure(&mut self.save, (crate::guardado::now_ms() / 1000) as i64);
            self.scene = Scene::Goals;
            self.sel = 0;
            self.tab = 0;
            self.sfx("click");
            return;
        }
        if i.reroll {
            // R / Y: gacha.
            self.scene = Scene::Gacha;
            self.sel = 0;
            self.got.clear();
            self.sfx("click");
            return;
        }
        if i.shiny {
            let dex = self.cur_dex();
            if self.save.owns_shiny(dex) {
                self.save.toggle_shiny(dex);
                self.store();
                self.sfx("select");
            } else {
                self.sfx("error");
            }
            return;
        }
        let old = self.pick;
        if i.left {
            self.pick = (self.pick + n - 1) % n;
        }
        if i.right {
            self.pick = (self.pick + 1) % n;
        }
        if i.up && self.pick >= COLS {
            self.pick -= COLS;
        }
        if i.down && self.pick + COLS < n {
            self.pick += COLS;
        }
        if self.pick != old {
            self.sfx("hover");
        }
        if i.pause {
            // Start / P en elegir: Ajustes.
            self.set_from = Scene::Pick;
            self.scene = Scene::Settings;
            self.sel = 0;
            self.sfx("click");
            return;
        }
        if i.confirm {
            self.scene = Scene::Ready;
            self.ready_from = Scene::Pick;
            self.sel = 0;
            self.sfx("click");
        }
        if i.back && self.vil.is_some() {
            self.scene = Scene::Village;
            self.sfx("back");
        }
    }

    /// La aldea: andar, hablar y entrar. Esc / B: elegir Pokémon; P / Start: ajustes; R, X y Q como en elegir.
    fn village_step(&mut self, i: Input) {
        if let Some(n) = &mut self.vnote {
            n.2 -= crate::sim::DT;
            if n.2 <= 0.0 {
                self.vnote = None;
            }
        }
        if i.back {
            self.scene = Scene::Pick;
            self.sfx("click");
            return;
        }
        if i.pause {
            self.set_from = Scene::Village;
            self.scene = Scene::Settings;
            self.sel = 0;
            self.sfx("click");
            return;
        }
        if i.cycle != 0 || i.discard || i.reroll {
            self.pick_step(Input { left: false, right: false, up: false, down: false, confirm: false, ..i });
            return;
        }
        let Some(v) = self.vil.as_mut() else {
            self.scene = Scene::Pick;
            return;
        };
        let Some(go) = v.step(&i) else { return };
        self.open_place(&go);
    }

    /// Lo que abre cada sitio de la aldea (village.js go).
    pub fn open_place(&mut self, go: &str) {
        self.sel = 0;
        match go {
            "play" => {
                self.scene = Scene::Ready;
                self.ready_from = Scene::Village;
            }
            "dex" | "quick" => self.scene = Scene::Pick,
            "upgrades" => self.scene = Scene::Upgrades,
            "gacha" => {
                self.scene = Scene::Gacha;
                self.got.clear();
            }
            "shop" | "bag" => {
                self.scene = Scene::Shop;
                self.tab = (go == "bag") as usize;
            }
            "goals" | "ach" => {
                crate::progreso::ensure(&mut self.save, (crate::guardado::now_ms() / 1000) as i64);
                self.scene = Scene::Goals;
                self.tab = (go == "ach") as usize;
            }
            "settings" => {
                self.set_from = Scene::Village;
                self.scene = Scene::Settings;
            }
            _ => {
                self.vnote = Some(("Aún no está en la versión de Windows.".into(), "Not in the Windows version yet.".into(), 2.5));
                self.sfx("error");
                return;
            }
        }
        self.sfx("click");
    }

    /// Ventana «Jugar»: dificultad (izquierda/derecha) y empezar; atrás vuelve a elegir. La dificultad se recuerda.
    fn ready_step(&mut self, i: Input) {
        if i.back {
            self.scene = self.ready_from;
            self.sfx("back");
            return;
        }
        self.rows(i, READY_N);
        let d = i.right as i32 - i.left as i32;
        if self.sel == 1 && d != 0 {
            let n = Mode::ALL.len() as i32;
            let k = Mode::ALL.iter().position(|m| *m == self.mode).unwrap_or(0) as i32;
            self.mode = Mode::ALL[((k + d).rem_euclid(n)) as usize];
            self.sfx("select");
        }
        if self.sel == 0 && d != 0 && self.mode != Mode::Daily {
            let nd = (self.set.diff as i32 + d).clamp(0, 2) as u8;
            if nd != self.set.diff {
                self.set.diff = nd;
                self.sfx("select");
                if let Some(dir) = &self.dir {
                    let _ = guardado::store_settings(&dir.join("ajustes.json"), &self.set);
                }
            }
        }
        if i.confirm && self.sel == 3 {
            if self.mode == Mode::Daily {
                self.sfx("error");
                return;
            }
            self.scene = Scene::Upgrades;
            self.sel = 0;
            self.sfx("click");
            return;
        }
        if i.confirm {
            let dex = self.cur_dex();
            self.sfx("confirm");
            self.start(dex);
        }
    }

    /// Mejoras: arriba/abajo, Intro compra un nivel (si te llega), la última fila o Esc vuelve.
    fn up_step(&mut self, i: Input) {
        if i.back || (i.confirm && self.sel == UP_N - 1) {
            self.scene = Scene::Ready;
            self.sel = 3;
            self.sfx("back");
            return;
        }
        self.rows(i, UP_N);
        if i.confirm {
            let dex = self.cur_dex();
            let id = crate::mejoras::LIST[self.sel].0;
            // Veto e iniciales: comprados, se eligen gratis.
            let open = crate::mejoras::picks(id) && self.save.up_lvl(dex, id) > 0;
            if !open && self.save.buy_up(dex, id) {
                self.sfx("buy");
                self.store();
            } else if !open {
                self.sfx("error");
                return;
            }
            if crate::mejoras::picks(id) {
                self.mp = id;
                self.up_sel = self.sel;
                self.scene = Scene::MovePick;
                self.sel = 0;
            }
        }
    }

    fn store(&mut self) {
        if let Some(d) = &self.dir {
            let _ = self.save.store(&d.join("partida.json"));
        }
    }

    /// Gacha: izquierda/derecha cambia de banner; ×1, ×10, ×10 con ticket ×10, Volver.
    fn gacha_step(&mut self, i: Input) {
        let nb = crate::gacha::BANNERS.len();
        if i.back || (i.confirm && self.sel == GACHA_N - 1) {
            self.scene = self.hub;
            self.sfx("back");
            return;
        }
        if i.left || i.right {
            self.banner = (self.banner + if i.right { 1 } else { nb - 1 }) % nb;
            self.got.clear();
            self.sfx("hover");
        }
        self.rows(i, GACHA_N);
        if !i.confirm {
            return;
        }
        let (n, t10) = [(1, false), (10, false), (10, true)][self.sel.min(2)];
        let gn = crate::gacha::BANNERS[self.banner].0;
        let d = self.datos.clone();
        match self.gacha.pull(&mut self.save, &d, &mut self.grng, n, gn, t10) {
            Some(r) => {
                let top = r.iter().map(|x| x.rarity).max().unwrap_or(1);
                self.sfx(if r.iter().any(|x| x.shiny) { "shiny" } else if top >= 5 { "levelup" } else { "buy" });
                self.got = r;
                self.store();
            }
            None => self.sfx("error"),
        }
    }

    /// Misiones: 3 diarias, 2 semanales y Volver (Intro recoge, R / Y cambia una diaria); logros: lista (izquierda/derecha cambia).
    fn goals_step(&mut self, i: Input) {
        let n = if self.tab == 0 { 6 } else { crate::progreso::achievements(&self.datos).len() + 1 };
        if i.back || (i.confirm && self.sel == n - 1) {
            self.scene = self.hub;
            self.sfx("back");
            return;
        }
        if i.left || i.right {
            self.tab = 1 - self.tab;
            self.sel = 0;
            self.sfx("hover");
            return;
        }
        self.rows(i, n);
        if self.tab != 0 || self.sel >= 5 {
            return;
        }
        let (weekly, k) = if self.sel < 3 { (false, self.sel) } else { (true, self.sel - 3) };
        let d = self.datos.clone();
        if i.confirm {
            let ok = crate::progreso::claim(&mut self.save, &d, k, weekly);
            self.sfx(if ok { "buy" } else { "error" });
            if ok {
                self.store();
            }
        }
        if i.reroll && !weekly {
            let ok = crate::progreso::reroll(&mut self.save, k);
            self.sfx(if ok { "select" } else { "error" });
            if ok {
                self.store();
            }
        }
    }

    /// Filas de la tienda (lo que se compra: objetos y «tm:id») o de la Mochila (qué usar).
    pub fn shop_rows(&self) -> Vec<String> {
        use crate::tienda as t;
        let d = &self.datos;
        if self.tab == 0 {
            let mut l: Vec<String> = t::ITEMS.iter().map(|x| x.0.to_string()).collect();
            l.extend(t::daily_tms(&self.save, d, (crate::guardado::now_ms() / 1000) as i64).into_iter().map(|id| format!("tm:{id}")));
            // Megapiedras del Pokémon elegido (si tiene mega), su Pulsera Z y los Cristales Z.
            l.extend(d.mega_ids(self.cur_dex()).iter().map(|id| format!("mg:{id}")));
            l.push(format!("zr:{}", self.cur_dex()));
            // Con megapiedra y Pulsera Z: qué lleva (una cosa u otra).
            if t::ring_has(&self.save, self.cur_dex()) && !t::mega_worn(&self.save, d, self.cur_dex()).is_empty() {
                l.push("wear".into());
            }
            l.extend(t::Z_NAME.iter().map(|z| format!("z:{}", z.0)));
            l
        } else {
            let dex = self.cur_dex();
            let mut l: Vec<String> = t::ITEMS.iter().filter(|x| t::count(&self.save, x.0) > 0).map(|x| x.0.to_string()).collect();
            l.extend(t::learnable(&self.save, d, dex).into_iter().filter(|id| t::tm_count(&self.save, id) > 0).map(|id| format!("tm:{id}")));
            l
        }
    }

    fn shop_step(&mut self, i: Input) {
        let rows = self.shop_rows();
        let n = rows.len() + 1;
        if i.back || (i.confirm && self.sel == n - 1) {
            self.scene = self.hub;
            self.sfx("back");
            return;
        }
        if i.left || i.right {
            self.tab = 1 - self.tab;
            self.sel = 0;
            self.sfx("hover");
            return;
        }
        self.rows(i, n);
        if !i.confirm {
            return;
        }
        let d = self.datos.clone();
        let what = rows[self.sel].clone();
        let dex = self.cur_dex();
        self.note = None;
        if what == "wear" {
            let now = crate::tienda::wears(&self.save, &d, dex);
            let next = if now == Some("mega") { "z" } else { "mega" };
            if !self.save.0["pmg"].is_object() {
                self.save.0["pmg"] = serde_json::json!({});
            }
            self.save.0["pmg"][dex.to_string()] = serde_json::json!([next, crate::guardado::now_ms()]);
            self.store();
            self.sfx("select");
            return;
        }
        if what.starts_with("z:") || what.starts_with("zr:") {
            let r = crate::tienda::buy_z(&mut self.save, &what);
            self.sfx(if r.is_ok() { "buy" } else { "error" });
            match r {
                Ok(()) => self.store(),
                Err((es, en)) if !es.is_empty() => self.note = Some((es.into(), en.into())),
                Err(_) => self.note = Some(("Antes tienes que tener ese Pokémon.".into(), "You need to own that Pokémon first.".into())),
            }
            return;
        }
        if let Some(id) = what.strip_prefix("mg:").and_then(|x| x.parse().ok()) {
            let r = crate::tienda::buy_stone(&mut self.save, &d, id);
            self.sfx(if r.is_ok() { "buy" } else { "error" });
            match r {
                Ok(()) => self.store(),
                Err((es, en)) if !es.is_empty() => self.note = Some((es.into(), en.into())),
                Err(_) => {}
            }
            return;
        }
        if self.tab == 0 {
            let ok = crate::tienda::buy(&mut self.save, &d, &what);
            self.sfx(if ok { "buy" } else { "error" });
            if ok {
                self.store();
            }
            return;
        }
        match what.strip_prefix("tm:") {
            Some(id) => {
                let ok = crate::tienda::teach(&mut self.save, &d, dex, id);
                self.sfx(if ok { "levelup" } else { "error" });
                if ok {
                    self.store();
                    self.sel = 0;
                }
            }
            None => {
                self.mp = if what == "mint" { "nat" } else if what == "caph" { "caph" } else { "cap" };
                self.up_sel = self.sel;
                self.scene = Scene::Choose;
                self.sel = 0;
                self.sfx("click");
            }
        }
    }

    /// Filas de Choose: naturalezas (índices de NATURES) o huecos de habilidad.
    pub fn choose_rows(&self) -> Vec<usize> {
        if self.mp == "nat" {
            (0..crate::mons::NATURES.len()).collect()
        } else {
            crate::tienda::ability_choices(&self.save, &self.datos, self.cur_dex(), self.mp == "caph")
        }
    }

    fn choose_step(&mut self, i: Input) {
        let rows = self.choose_rows();
        let n = rows.len() + 1;
        if i.back || (i.confirm && self.sel == n - 1) {
            self.scene = Scene::Shop;
            self.sel = self.up_sel;
            self.sfx("back");
            return;
        }
        self.rows(i, n);
        if !i.confirm {
            return;
        }
        let dex = self.cur_dex();
        let d = self.datos.clone();
        let k = rows[self.sel];
        let ok = if self.mp == "nat" { crate::tienda::use_mint(&mut self.save, dex, crate::mons::NATURES[k].0) } else { crate::tienda::use_capsule(&mut self.save, &d, dex, k, self.mp == "caph") };
        self.sfx(if ok { "levelup" } else { "error" });
        if ok {
            self.store();
            self.scene = Scene::Shop;
            self.sel = 0;
        }
    }

    /// Filas de MovePick: (ataque o None para «Al azar»); la última, Volver.
    pub fn mp_rows(&self) -> Vec<Option<String>> {
        let dex = self.cur_dex();
        let d = &self.datos;
        let name = |id: &String| d.mv(id).map(|m| m.name.clone()).unwrap_or_default();
        let mut ids: Vec<String> = match self.mp {
            "ban" => {
                let (a, b) = (self.save.start_move_of(d, dex), self.save.start2_of(d, dex));
                let types = d.poke(dex).map(|p| p.types.clone()).unwrap_or_default();
                d.pool_for(&types).into_iter().filter(|id| Some(id) != a.as_ref() && Some(id) != b.as_ref() && d.mv(id).is_some_and(|m| !m.lvls.is_empty())).collect()
            }
            "start2" => {
                let a = self.save.start_move_of(d, dex);
                Save::start_choices(d, dex).into_iter().filter(|id| Some(id) != a.as_ref()).collect()
            }
            _ => Save::start_choices(d, dex),
        };
        ids.sort_by_key(|id| name(id));
        let mut out: Vec<Option<String>> = vec![];
        if self.mp == "start2" {
            out.push(None);
        }
        out.extend(ids.into_iter().map(Some));
        out
    }

    fn mp_step(&mut self, i: Input) {
        let rows = self.mp_rows();
        let n = rows.len() + 1;
        if i.back || (i.confirm && self.sel == n - 1) {
            self.scene = Scene::Upgrades;
            self.sel = self.up_sel;
            self.sfx("back");
            return;
        }
        self.rows(i, n);
        if !i.confirm {
            return;
        }
        let dex = self.cur_dex();
        let d = self.datos.clone();
        let row = rows[self.sel].clone();
        let ok = match (self.mp, row) {
            ("ban", Some(id)) => self.save.toggle_ban(dex, &id, self.save.up_lvl(dex, "ban").min(3)),
            ("start2", r) => {
                self.save.set_start2(dex, r.as_deref());
                true
            }
            (_, Some(id)) => {
                self.save.set_start(&d, dex, &id);
                true
            }
            _ => false,
        };
        self.sfx(if ok { "select" } else { "error" });
        if ok {
            self.store();
        }
    }

    fn rows(&mut self, i: Input, n: usize) {
        let old = self.sel;
        if i.up {
            self.sel = (self.sel + n - 1) % n;
        }
        if i.down {
            self.sel = (self.sel + 1) % n;
        }
        if self.sel != old {
            self.sfx("hover");
        }
    }

    /// Continuar, Ajustes, Reiniciar run, Abandonar run.
    fn pause_step(&mut self, i: Input) {
        if i.pause || i.back {
            self.scene = Scene::Play;
            self.sfx("back");
            return;
        }
        self.rows(i, PAUSE_N);
        if !i.confirm {
            return;
        }
        match self.sel {
            0 => {
                self.scene = Scene::Play;
                self.sfx("click");
            }
            1 => {
                self.set_from = Scene::Pause;
                self.scene = Scene::Settings;
                self.sel = 0;
                self.sfx("click");
            }
            2 => {
                let dex = self.cur_dex();
                self.sfx("confirm");
                self.start(dex);
            }
            _ => {
                self.sfx("back");
                self.end(true);
            }
        }
    }

    /// Música, Efectos, Silencio, Idioma, Volver.
    fn set_step(&mut self, i: Input) {
        if i.back || i.pause {
            self.leave_set();
            return;
        }
        self.rows(i, SET_N);
        let d = i.right as i32 - i.left as i32;
        let before = self.set;
        match self.sel {
            0 => self.set.music = (self.set.music as i32 + d).clamp(0, 10) as u8,
            1 => self.set.sfx = (self.set.sfx as i32 + d).clamp(0, 10) as u8,
            2 if d != 0 || i.confirm => self.set.muted = !self.set.muted,
            3 if d != 0 || i.confirm => self.set.en = !self.set.en,
            4 if i.confirm => {
                self.scene = Scene::Account;
                self.sel = 0;
                self.sfx("confirm");
                return;
            }
            5 if i.confirm => {
                self.leave_set();
                return;
            }
            _ => {}
        }
        if self.set != before {
            self.vol();
            self.sfx("select");
        }
    }

    fn leave_set(&mut self) {
        if let Some(d) = &self.dir {
            let _ = guardado::store_settings(&d.join("ajustes.json"), &self.set);
        }
        self.scene = self.set_from;
        self.sel = if self.set_from == Scene::Pause { 1 } else { 0 };
        self.sfx("back");
    }

    /// Otra vez (mismo Pokémon) o elegir otro.
    fn sum_step(&mut self, i: Input) {
        self.rows(i, SUM_N);
        if i.back {
            self.scene = self.hub;
            self.sfx("back");
            return;
        }
        if !i.confirm {
            return;
        }
        if self.sel == 0 {
            let dex = self.cur_dex();
            self.sfx("confirm");
            self.start(dex);
        } else {
            self.scene = Scene::Pick;
            self.sfx("click");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::datos;

    #[test]
    fn aldea_abre_las_chozas_y_vuelve() {
        let d = Rc::new(datos::real());
        let mut g = Game::new(d.clone(), 7, Flags { village: true, ..Default::default() }, None, None);
        assert_eq!(g.scene, Scene::Village);
        g.open_place("gacha");
        assert_eq!(g.scene, Scene::Gacha);
        g.step(press(|i| i.back = true));
        assert_eq!(g.scene, Scene::Village);
        g.open_place("play");
        assert_eq!(g.scene, Scene::Ready);
        g.step(press(|i| i.back = true));
        assert_eq!(g.scene, Scene::Village);
        g.step(press(|i| i.back = true));
        assert_eq!(g.scene, Scene::Pick, "Esc: elegir Pokémon");
        g.step(press(|i| i.back = true));
        assert_eq!(g.scene, Scene::Village);
        g.open_place("rank");
        assert_eq!(g.scene, Scene::Village);
        assert!(g.vnote.is_some());
    }

    fn press(f: impl Fn(&mut Input)) -> Input {
        let mut i = Input::default();
        f(&mut i);
        i
    }

    #[test]
    fn mejoras_se_compran_y_se_notan() {
        let d = Rc::new(datos::real());
        let mut g = Game::new(d.clone(), 7, Flags::default(), None, None);
        g.step(press(|i| i.confirm = true));
        for _ in 0..3 {
            g.step(press(|i| i.down = true));
        }
        g.step(press(|i| i.confirm = true));
        assert_eq!(g.scene, Scene::Upgrades);
        g.step(press(|i| i.confirm = true));
        let dex = g.cur_dex();
        assert_eq!(g.save.up_lvl(dex, "hp"), 1);
        g.step(press(|i| i.back = true));
        assert_eq!(g.scene, Scene::Ready);
        g.step(press(|i| i.down = true));
        g.step(press(|i| i.down = true));
        g.step(press(|i| i.down = true));
        g.step(press(|i| i.down = true));
        g.step(press(|i| i.down = true));
        g.step(press(|i| i.down = true));
        g.save.0["pupg"][dex.to_string()]["moves"] = serde_json::json!(1);
        g.start(dex);
        let base = d.poke(d.evo_path(dex)[0]).unwrap().hp;
        assert_eq!(g.world.player.hp_max, base + 8.0);
        assert_eq!(g.world.player.moves.len(), 2, "Repertorio: dos ataques");
    }

    #[test]
    fn veto_y_movimientos_iniciales() {
        let d = Rc::new(datos::real());
        let mut g = Game::new(d.clone(), 7, Flags::default(), None, None);
        let dex = g.cur_dex();
        g.save.0["coins"] = serde_json::json!(100000);
        // Desde Mejoras: la fila de Movimiento inicial compra y abre la lista.
        g.scene = Scene::Upgrades;
        g.sel = crate::mejoras::LIST.iter().position(|u| u.0 == "start").unwrap();
        g.step(press(|i| i.confirm = true));
        assert_eq!(g.save.up_lvl(dex, "start"), 1);
        assert_eq!((g.scene, g.mp), (Scene::MovePick, "start"));
        let rows = g.mp_rows();
        let base = d.base_start(dex).unwrap();
        let other = rows.iter().flatten().find(|id| **id != base).cloned().expect("otro ataque");
        g.sel = rows.iter().position(|r| r.as_ref() == Some(&other)).unwrap();
        g.step(press(|i| i.confirm = true));
        assert_eq!(g.save.start_move_of(&d, dex), Some(other.clone()));
        g.step(press(|i| i.back = true));
        assert_eq!(g.scene, Scene::Upgrades);
        // Veto: el de inicio no está en la lista; uno vetado no sale en las cartas.
        g.sel = crate::mejoras::LIST.iter().position(|u| u.0 == "ban").unwrap();
        g.step(press(|i| i.confirm = true));
        assert_eq!(g.mp, "ban");
        let rows = g.mp_rows();
        assert!(!rows.iter().flatten().any(|id| *id == other));
        let ban = rows[0].clone().unwrap();
        g.sel = 0;
        g.step(press(|i| i.confirm = true));
        assert_eq!(g.save.bans(dex), vec![ban.clone()]);
        g.sel = 1;
        g.step(press(|i| i.confirm = true));
        assert_eq!(g.save.bans(dex).len(), 1, "con 1 nivel, 1 vetado");
        // Segundo inicial: hace falta Repertorio.
        assert!(g.save.up_cost(dex, "start2").is_none());
        g.save.0["pupg"][dex.to_string()]["moves"] = serde_json::json!(1);
        g.save.0["pupg"][dex.to_string()]["start2"] = serde_json::json!(1);
        let two = Save::start_choices(&d, dex).into_iter().find(|id| *id != other && *id != ban).unwrap();
        g.save.set_start2(dex, Some(&two));
        g.start(dex);
        let have: Vec<&str> = g.world.player.moves.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(have, vec![other.as_str(), two.as_str()]);
        assert!(g.world.banned.contains(&ban));
    }

    #[test]
    fn gacha_desde_elegir_y_los_nuevos_se_eligen() {
        let d = Rc::new(datos::real());
        let mut g = Game::new(d.clone(), 7, Flags::default(), None, None);
        let n0 = g.roster().len();
        g.step(press(|i| i.reroll = true));
        assert_eq!(g.scene, Scene::Gacha);
        g.step(press(|i| i.confirm = true));
        assert!(g.got.is_empty(), "sin tickets no tira");
        g.save.add_tickets(10, 0);
        g.step(press(|i| i.down = true));
        g.step(press(|i| i.confirm = true));
        assert_eq!(g.got.len(), 10);
        assert_eq!(g.save.tickets().0, 0);
        let nuevos: Vec<u32> = g.got.iter().filter(|x| x.new).map(|x| x.dex).collect();
        assert!(!nuevos.is_empty());
        g.step(press(|i| i.back = true));
        assert_eq!(g.scene, Scene::Pick);
        let r = g.roster();
        assert!(r.len() > n0);
        // Se juega con él (empieza en su primera fase).
        g.pick = r.iter().position(|x| *x == nuevos[0]).unwrap();
        g.step(press(|i| i.confirm = true));
        g.step(press(|i| i.confirm = true));
        assert_eq!(g.scene, Scene::Play);
        assert_eq!(g.world.chosen, nuevos[0]);
    }

    #[test]
    fn tienda_menta_y_mt_desde_elegir() {
        let d = Rc::new(datos::real());
        let mut g = Game::new(d.clone(), 7, Flags::default(), None, None);
        let dex = g.cur_dex();
        g.save.0["coins"] = serde_json::json!(50000);
        g.step(press(|i| i.cycle = 1));
        assert_eq!(g.scene, Scene::Shop);
        g.step(press(|i| i.confirm = true)); // Menta
        assert_eq!(crate::tienda::count(&g.save, "mint"), 1);
        // Una MT que aprenda, comprada a mano, y a la Mochila.
        let mt = crate::tienda::learnable(&g.save, &d, dex)[0].clone();
        assert!(crate::tienda::buy(&mut g.save, &d, &format!("tm:{mt}")));
        g.step(press(|i| i.right = true));
        assert_eq!(g.tab, 1);
        let rows = g.shop_rows();
        assert_eq!(rows[0], "mint");
        g.step(press(|i| i.confirm = true));
        assert_eq!(g.scene, Scene::Choose);
        g.sel = 3;
        g.step(press(|i| i.confirm = true));
        assert_eq!(g.save.nature_of(dex).0, crate::mons::NATURES[3].0);
        assert_eq!(g.scene, Scene::Shop);
        let rows = g.shop_rows();
        g.sel = rows.iter().position(|r| *r == format!("tm:{mt}")).unwrap();
        g.step(press(|i| i.confirm = true));
        g.step(press(|i| i.back = true));
        g.step(press(|i| i.confirm = true));
        g.step(press(|i| i.confirm = true));
        assert_eq!(g.scene, Scene::Play);
        assert!(g.world.my_pool().contains(&mt), "la MT entra en sus cartas");
    }

    #[test]
    fn modos_sin_fin_y_desafio() {
        let d = Rc::new(datos::real());
        let mut g = Game::new(d.clone(), 7, Flags::default(), None, None);
        g.step(press(|i| i.confirm = true));
        assert_eq!(g.scene, Scene::Ready);
        // Fila del modo: Sin fin.
        g.step(press(|i| i.down = true));
        g.step(press(|i| i.right = true));
        assert_eq!(g.mode, Mode::Endless);
        g.step(press(|i| i.confirm = true));
        assert!(g.world.endless && g.world.player.nocap);
        assert_eq!(g.world.datos.extra_max, 6.0);
        assert!(g.world.datos.curve.len() > d.curve.len(), "la curva sigue pasado el 30");
        // Abandonar desde la pausa: récord del sin fin aparte, no el de siempre.
        for _ in 0..130 {
            g.step(Input::default());
        }
        g.step(press(|i| i.pause = true));
        for _ in 0..3 {
            g.step(press(|i| i.down = true));
        }
        g.step(press(|i| i.confirm = true));
        assert_eq!(g.scene, Scene::Summary);
        assert_eq!(g.sum.mode, Mode::Endless);
        assert_eq!(g.save.best_time(), 0);
        // Desafío del día: su Pokémon, siempre normal y con su giro.
        g.set.diff = 2;
        g.mode = Mode::Daily;
        g.start(25);
        let day = modos::daily(&modos::today(), &d.starters);
        assert_eq!(g.world.chosen, day.dex);
        assert_eq!(g.world.diff.id, "normal");
        assert!(!g.world.endless);
        let p = &g.world.player;
        assert_eq!((p.tw_atk, p.tw_spd), (day.twist.atk, day.twist.spd));
    }

    #[test]
    fn elegir_jugar_pausar_y_volver() {
        let d = Rc::new(datos::real());
        assert!(d.starters.len() >= 20, "STARTERS: {}", d.starters.len());
        let mut g = Game::new(d.clone(), 7, Flags::default(), None, None);
        assert_eq!(g.scene, Scene::Pick);
        assert_eq!(g.music().as_deref(), Some("village"));
        g.step(press(|i| i.right = true));
        g.step(press(|i| i.down = true));
        assert_eq!(g.pick, 1 + COLS);
        g.step(press(|i| i.confirm = true));
        assert_eq!(g.scene, Scene::Ready);
        g.step(press(|i| i.right = true));
        assert_eq!(g.set.diff, 2);
        g.step(press(|i| i.confirm = true));
        assert_eq!(g.scene, Scene::Play);
        assert_eq!(g.world.chosen, g.roster()[1 + COLS]);
        assert_eq!(g.world.diff.id, "hard");
        assert_eq!(g.world.datos.bosses.len(), 13);
        for _ in 0..60 {
            g.step(Input::default());
        }
        let t = g.world.time;
        g.step(press(|i| i.pause = true));
        assert_eq!(g.scene, Scene::Pause);
        for _ in 0..60 {
            g.step(Input::default());
        }
        assert_eq!(g.world.time, t, "en pausa no corre el reloj");
        // Ajustes: bajar la música manda el volumen.
        g.step(press(|i| i.down = true));
        g.step(press(|i| i.confirm = true));
        assert_eq!(g.scene, Scene::Settings);
        g.cmds.clear();
        g.step(press(|i| i.left = true));
        assert_eq!(g.set.music, 5);
        assert!(g.cmds.iter().any(|c| matches!(c, Cmd::Vol { .. })));
        g.step(press(|i| i.back = true));
        assert_eq!(g.scene, Scene::Pause);
        // Abandonar: resumen y luego elegir.
        for _ in 0..2 {
            g.step(press(|i| i.down = true));
        }
        g.step(press(|i| i.confirm = true));
        assert_eq!(g.scene, Scene::Summary);
        assert!(g.sum.quit);
        assert_eq!(g.music(), None);
        g.step(press(|i| i.down = true));
        g.step(press(|i| i.confirm = true));
        assert_eq!(g.scene, Scene::Pick);
    }

    #[test]
    fn al_caer_sale_el_resumen_y_otra_vez() {
        let d = Rc::new(datos::real());
        let mut g = Game::new(d, 9, Flags::default(), Some(4), None);
        assert_eq!(g.scene, Scene::Play);
        for _ in 0..130 {
            g.step(Input::default());
        }
        g.world.player.hp = 0.0;
        g.step(Input::default());
        assert_eq!(g.scene, Scene::Summary);
        assert!(!g.sum.quit);
        assert!(g.sum.record);
        assert_eq!(g.save.0["stats"]["runs"], serde_json::json!(1));
        assert_eq!(g.sum.dex, g.world.player.dex);
        g.step(press(|i| i.confirm = true));
        assert_eq!(g.scene, Scene::Play);
        assert!(!g.world.over && g.world.time < 0.1);
        assert_eq!(g.world.chosen, 6);
    }
}

#[cfg(test)]
mod bench {
    use super::*;
    #[test]
    #[ignore]
    fn menu_rapido() {
        let d = Rc::new(crate::datos::real());
        let mut g = Game::new(d.clone(), 7, Flags::default(), None, None);
        let t = std::time::Instant::now();
        for _ in 0..60 {
            g.step(Input::default());
            let _ = g.roster();
            let _ = g.save.ability_of(&d, g.cur_dex(), false);
            let _ = g.save.start_move_of(&d, g.cur_dex());
        }
        eprintln!("60 pasos de menú: {:?}", t.elapsed());
    }
}
