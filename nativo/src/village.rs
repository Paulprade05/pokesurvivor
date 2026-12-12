//! La aldea del menú en 2D (world/village.js con data/village.js): andas con tu Pokémon por el mismo plano que la web
//! (bosque del borde, charca, caminos, plaza y hierba alta, ya construidos por tools/export_nativo.cjs), hablas con los
//! tenderos y los paseantes y entras en las chozas (cada una abre su pantalla). La web la dibuja en 3D (three.js);
//! aquí, vista desde arriba con las casillas PMD del bosque, como la partida. Sin ciclo de día: siempre de noche
//! (los Pokémon «de día» no salen) y sin charlas entre ellos.

use serde_json::Value;

use crate::datos::Datos;
use crate::sim::{Input, Rng, V2, DT};

pub const TS: f32 = 48.0;
const SPEED: f32 = 200.0;
pub const PL_R: f32 = 14.0;
const TALK_D: f32 = 60.0;

/// Un sitio (choza, tótem, altar...).
#[derive(Clone, Debug)]
pub struct Place {
    pub id: String,
    pub go: String,
    pub name: String,
    pub act: String,
    pub sub: String,
    /// Centro y planta (casillas), puerta (mundo).
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub door: V2,
    pub kind: String,
    /// Color de la choza y de su luz (r, g, b).
    pub col: (f32, f32, f32),
    pub glow: (f32, f32, f32),
}

/// Un decorado (setas, farol-flores, árboles enormes, casas de los vecinos...).
#[derive(Clone, Debug)]
pub struct Decor {
    pub k: String,
    pub pos: V2,
    pub r: f32,
    pub col: (f32, f32, f32),
    pub glow: (f32, f32, f32),
    /// Cables: de a a b.
    pub b: Option<V2>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    Idle,
    Walk,
    Home,
    Follow,
    Still,
}

/// Un Pokémon de la aldea.
#[derive(Clone, Debug)]
pub struct Npc {
    pub dex: u32,
    pub pos: V2,
    pub face: V2,
    pub moving: bool,
    pub home: V2,
    pub goal: V2,
    pub wander: f32,
    pub lines: Vec<String>,
    pub li: usize,
    pub mode: Mode,
    pub tt: f32,
    pub keeper: bool,
    pub follow: bool,
    pub emote_sym: String,
    pub fly: bool,
    /// Bocadillo (texto en español; la ventana lo traduce) y lo que le queda; símbolo encima.
    pub bubble: Option<(String, f32)>,
    pub emote: Option<(String, f32)>,
    pub seen: bool,
    pub foot: f32,
}

pub struct Village {
    pub w: i32,
    pub h: i32,
    pub biome: usize,
    terr: Vec<u8>,
    pub path: Vec<f32>,
    pub plaza: Vec<u8>,
    pub grass: Vec<u8>,
    pub places: Vec<Place>,
    pub decor: Vec<Decor>,
    pub npcs: Vec<Npc>,
    pub pos: V2,
    pub face: V2,
    pub moving: bool,
    pub t: f32,
    enter: f32,
    follow_l: Vec<String>,
    bye: Vec<String>,
    rng: Rng,
    /// Lo que hay cerca: una puerta (índice en places) o un Pokémon (índice en npcs).
    pub near: Option<Near>,
    /// Lo que el jugador abrió en el último paso (el `go` del sitio).
    trail: Vec<V2>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Near {
    Place(usize),
    Npc(usize),
}

fn hex(s: &str) -> (f32, f32, f32) {
    let s = s.trim_start_matches('#');
    let v = u32::from_str_radix(s, 16).unwrap_or(0xffffff);
    (((v >> 16) & 255) as f32 / 255.0, ((v >> 8) & 255) as f32 / 255.0, (v & 255) as f32 / 255.0)
}
fn num(v: &Value, k: &str) -> f32 {
    v.get(k).and_then(Value::as_f64).unwrap_or(0.0) as f32
}
fn st(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or("").to_string()
}
fn pt(v: &Value) -> V2 {
    V2::new(v.get(0).and_then(Value::as_f64).unwrap_or(0.0) as f32 * TS, v.get(1).and_then(Value::as_f64).unwrap_or(0.0) as f32 * TS)
}
fn strs(v: &Value) -> Vec<String> {
    v.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default()
}

impl Village {
    /// La aldea de los datos (G.VILLAGE). None si el juego.json no la trae.
    pub fn new(d: &Datos, seed: u32) -> Option<Village> {
        let v = d.village.as_ref()?;
        let (w, h) = (num(v, "W") as i32, num(v, "H") as i32);
        let arr_u8 = |k: &str| -> Vec<u8> { v.get(k).and_then(Value::as_array).map(|a| a.iter().map(|x| x.as_u64().unwrap_or(0) as u8).collect()).unwrap_or_default() };
        let terr = arr_u8("terr");
        if terr.len() != (w * h) as usize {
            return None;
        }
        let places: Vec<Place> = v["PLACES"]
            .as_array()?
            .iter()
            .map(|p| Place {
                id: st(p, "id"),
                go: st(p, "go"),
                name: st(p, "name"),
                act: st(p, "act"),
                sub: st(p, "sub"),
                x: num(p, "x"),
                y: num(p, "y"),
                w: num(p, "w"),
                h: num(p, "h"),
                door: pt(&p["door"]),
                kind: st(&p["look"], "kind"),
                col: p["look"].get("a").and_then(Value::as_str).map(hex).unwrap_or((0.45, 0.36, 0.26)),
                glow: p["look"].get("glow").and_then(Value::as_str).map(hex).unwrap_or((1.0, 0.75, 0.29)),
            })
            .collect();
        let mut npcs = vec![];
        let npc = |dex: u32, at: V2, wander: f32, lines: Vec<String>| Npc {
            dex,
            pos: at,
            face: V2::new(0.0, 1.0),
            moving: false,
            home: at,
            goal: at,
            wander,
            lines,
            li: 0,
            mode: Mode::Idle,
            tt: 1.0,
            keeper: false,
            follow: false,
            emote_sym: "!".into(),
            fly: false,
            bubble: None,
            emote: None,
            seen: false,
            foot: 0.0,
        };
        for p in v["PLACES"].as_array()? {
            let Some(n) = p.get("npc") else { continue };
            let mut k = npc(num(n, "dex") as u32, pt(&n["at"]), if n.get("counter").is_some() { 0.0 } else { 14.0 }, strs(&n["lines"]));
            k.keeper = true;
            npcs.push(k);
        }
        for c in v["CAST"].as_array()? {
            // (Siempre de noche: los de la bruma del amanecer no salen.)
            if st(c, "when") == "day" {
                continue;
            }
            let still = c.get("still").is_some();
            let mut k = npc(num(c, "dex") as u32, pt(&c["at"]), if still { 0.0 } else { num(c, "r").max(0.0) * TS }, strs(&c["lines"]));
            if c.get("r").is_none() && !still {
                k.wander = 2.0 * TS;
            }
            k.mode = if still { Mode::Still } else { Mode::Idle };
            k.follow = c.get("follow").and_then(Value::as_bool).unwrap_or(false);
            k.fly = c.get("fly").and_then(Value::as_bool).unwrap_or(false) || c.get("water").is_some();
            k.emote_sym = st(c, "emote");
            if still && c.get("water").is_none() {
                k.foot = 16.0;
            }
            if let Some(dir) = c.get("dir").and_then(Value::as_u64) {
                k.face = if dir == 3 { V2::new(-1.0, 0.0) } else { V2::new(0.0, 1.0) };
            }
            npcs.push(k);
        }
        let decor = v["DECOR"]
            .as_array()?
            .iter()
            .map(|o| {
                let k = st(o, "k");
                let (pos, b) = if k == "cable" || k == "fence" { (pt(&o["a"]), Some(pt(&o["b"]))) } else { (V2::new(num(o, "x") * TS, num(o, "y") * TS), None) };
                let r = match k.as_str() {
                    "house" => 1.3 * TS,
                    "gtree" => num(o, "s").max(0.6) * 0.9 * TS,
                    "spring" => num(o, "r") * TS,
                    _ => num(o, "r") * TS,
                };
                Decor {
                    k: k.clone(),
                    pos,
                    r,
                    col: o.get("a").and_then(Value::as_str).map(hex).unwrap_or((0.42, 0.32, 0.22)),
                    glow: o.get("c").and_then(Value::as_str).map(hex).unwrap_or(match k.as_str() {
                        "bulb" => (1.0, 0.75, 0.29),
                        "pylon" | "well" | "spring" => (0.37, 0.94, 1.0),
                        "flowers" => (1.0, 0.48, 0.85),
                        _ => (0.49, 1.0, 0.48),
                    }),
                    b,
                }
            })
            .collect();
        let spawn = pt(&v["SPAWN"]);
        Some(Village {
            w,
            h,
            biome: num(v, "BI") as usize,
            terr,
            path: v.get("pathT").and_then(Value::as_array).map(|a| a.iter().map(|x| x.as_f64().unwrap_or(0.0) as f32).collect()).unwrap_or_default(),
            plaza: arr_u8("plazaT"),
            grass: arr_u8("grassT"),
            places,
            decor,
            npcs,
            pos: spawn,
            face: V2::new(0.0, 1.0),
            moving: false,
            t: 0.0,
            enter: num(v, "ENTER").max(60.0),
            follow_l: strs(&v["FOLLOW"]),
            bye: strs(&v["BYE"]),
            rng: Rng::new(seed.max(1)),
            near: None,
            trail: vec![],
        })
    }

    /// Terreno de una casilla: 0 suelo, 1 bosque, 2 agua (fuera, bosque).
    pub fn at(&self, tx: i32, ty: i32) -> u8 {
        if tx < 0 || ty < 0 || tx >= self.w || ty >= self.h {
            return 1;
        }
        self.terr[(ty * self.w + tx) as usize]
    }
    pub fn cell(&self, v: &[u8], tx: i32, ty: i32) -> u8 {
        if tx < 0 || ty < 0 || tx >= self.w || ty >= self.h {
            return 0;
        }
        v.get((ty * self.w + tx) as usize).copied().unwrap_or(0)
    }
    pub fn path_at(&self, tx: i32, ty: i32) -> f32 {
        if tx < 0 || ty < 0 || tx >= self.w || ty >= self.h {
            return 0.0;
        }
        self.path.get((ty * self.w + tx) as usize).copied().unwrap_or(0.0)
    }

    /// ¿Choca un círculo en (x, y)? Bosque, charca (salvo los que vuelan o nadan), chozas (sin el pasillo de su
    /// puerta), decorados y, para ti, los Pokémon quietos y grandes. Si ya estaba metido, puede salir.
    fn blocked(&self, p: V2, r: f32, from: V2, fly: bool, me: bool) -> bool {
        let pen = |q: V2| -> f32 {
            let mut worst = 0.0f32;
            let (tx0, tx1, ty0, ty1) = (((q.x - r) / TS).floor() as i32, ((q.x + r) / TS).floor() as i32, ((q.y - r) / TS).floor() as i32, ((q.y + r) / TS).floor() as i32);
            for ty in ty0..=ty1 {
                for tx in tx0..=tx1 {
                    let t = self.at(tx, ty);
                    if t == 0 || (t == 2 && fly) {
                        continue;
                    }
                    let cx = q.x.clamp(tx as f32 * TS, tx as f32 * TS + TS);
                    let cy = q.y.clamp(ty as f32 * TS, ty as f32 * TS + TS);
                    let d = ((cx - q.x).powi(2) + (cy - q.y).powi(2)).sqrt();
                    if d < r {
                        worst = worst.max(r - d);
                    }
                }
            }
            if fly {
                return worst;
            }
            for pl in &self.places {
                // Las chozas abultan su planta (algo menos), menos lo que hay delante de la puerta.
                let (hx, hy) = (pl.w * TS * 0.42, pl.h * TS * 0.42);
                let c = V2::new(pl.x * TS, pl.y * TS);
                let dx = (q.x - c.x).abs() - hx;
                let dy = (q.y - c.y).abs() - hy;
                let out = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt();
                if out < r && q.y < pl.door.y - TS * 0.3 {
                    worst = worst.max(r - out);
                }
            }
            for o in &self.decor {
                if o.r <= 0.0 || o.b.is_some() || matches!(o.k.as_str(), "flowers" | "fern" | "reeds" | "shroom") {
                    continue;
                }
                let d = o.pos.sub(q).len();
                if d < o.r + r {
                    worst = worst.max(o.r + r - d);
                }
            }
            if me {
                for n in self.npcs.iter().filter(|n| n.foot > 0.0) {
                    let d = n.pos.sub(q).len();
                    if d < n.foot + r {
                        worst = worst.max(n.foot + r - d);
                    }
                }
            }
            worst
        };
        let now = pen(p);
        now > 0.0 && now >= pen(from) - 1e-3
    }

    fn mover(&self, p: V2, d: V2, r: f32, fly: bool, me: bool) -> V2 {
        let to = p.add_scaled(d, 1.0);
        if !self.blocked(to, r, p, fly, me) {
            return to;
        }
        let tx = V2::new(p.x + d.x, p.y);
        if !self.blocked(tx, r, p, fly, me) {
            return tx;
        }
        let ty = V2::new(p.x, p.y + d.y);
        if !self.blocked(ty, r, p, fly, me) {
            return ty;
        }
        p
    }

    /// Un paso: andar, los Pokémon de la aldea y hablar / entrar con Intro (o A / F). → el `go` del sitio abierto.
    pub fn step(&mut self, i: &Input) -> Option<String> {
        self.t += DT;
        let mv = i.mv;
        let l = mv.len();
        self.moving = false;
        if l > 0.05 {
            let k = l.min(1.0) * SPEED * DT;
            let dir = mv.scale(1.0 / l);
            let to = self.mover(self.pos, dir.scale(k), PL_R, false, true);
            self.moving = to.sub(self.pos).len() > 0.2;
            self.pos = to;
            self.face = dir;
            if self.trail.first().is_none_or(|t| t.sub(self.pos).len() > 10.0) {
                self.trail.insert(0, self.pos);
                self.trail.truncate(60);
            }
        }
        self.npc_tick();
        self.near = self.nearest();
        if i.confirm || i.open {
            match self.near {
                Some(Near::Place(k)) if i.confirm => return Some(self.places[k].go.clone()),
                Some(Near::Npc(k)) if i.confirm => self.talk(k),
                _ => {}
            }
        }
        None
    }

    fn nearest(&self) -> Option<Near> {
        let mut best = None;
        let mut bd = 1e9f32;
        for (k, p) in self.places.iter().enumerate() {
            let d = p.door.sub(self.pos).len();
            if d < self.enter && d < bd {
                best = Some(Near::Place(k));
                bd = d;
            }
        }
        for (k, n) in self.npcs.iter().enumerate() {
            let d = n.pos.sub(self.pos).len();
            if d < TALK_D && d + if best.is_some() { 44.0 } else { 14.0 } < bd {
                best = Some(Near::Npc(k));
                bd = d;
            }
        }
        best
    }

    fn pick<'a>(&mut self, l: &'a [String]) -> Option<&'a String> {
        if l.is_empty() {
            return None;
        }
        Some(&l[self.rng.below(l.len())])
    }

    fn talk(&mut self, k: usize) {
        let me = self.pos;
        let follow_n = self.npcs.iter().filter(|n| n.mode == Mode::Follow).count();
        let r = self.rng.next_f32();
        let fl = self.pick(&self.follow_l.clone()).cloned();
        let n = &mut self.npcs[k];
        n.face = me.sub(n.pos).norm();
        let line = n.lines.get(n.li % n.lines.len().max(1)).cloned().unwrap_or_default();
        n.li += 1;
        if n.mode == Mode::Still {
            n.bubble = Some((line, 3.6));
            if n.emote_sym == "z" {
                n.emote = Some(("z".into(), 1.6));
            }
            return;
        }
        n.emote = Some((if n.emote_sym.is_empty() { "!".into() } else { n.emote_sym.clone() }, 1.6));
        // Los que pueden te siguen un rato (la segunda vez, seguro).
        if n.follow && n.mode != Mode::Follow && follow_n < 3 && (n.li >= 2 || r < 0.4) {
            n.mode = Mode::Follow;
            n.tt = 25.0;
            n.bubble = fl.map(|t| (t, 2.6));
            return;
        }
        n.bubble = Some((line, 3.6));
        if n.mode != Mode::Follow {
            n.mode = Mode::Idle;
            n.tt = n.tt.max(3.0);
        }
    }

    fn npc_tick(&mut self) {
        let me = self.pos;
        let trail = self.trail.clone();
        let bye = self.bye.clone();
        let mut fi = 0;
        for k in 0..self.npcs.len() {
            let mut n = self.npcs[k].clone();
            n.tt -= DT;
            if let Some(b) = &mut n.bubble {
                b.1 -= DT;
                if b.1 <= 0.0 {
                    n.bubble = None;
                }
            }
            if let Some(e) = &mut n.emote {
                e.1 -= DT;
                if e.1 <= 0.0 {
                    n.emote = None;
                }
            }
            let dp = me.sub(n.pos).len();
            n.moving = false;
            match n.mode {
                Mode::Still => {}
                Mode::Follow => {
                    let p = trail.get((4 + fi * 5).min(trail.len().saturating_sub(1))).copied().unwrap_or(me);
                    fi += 1;
                    let d = p.sub(n.pos);
                    let dl = d.len();
                    if dl > 14.0 && dp > 40.0 {
                        let sp = (SPEED * 1.05).min(dl * 4.0) * DT;
                        let to = self.mover(n.pos, d.scale(sp / dl), PL_R, n.fly, false);
                        n.moving = to.sub(n.pos).len() > 0.2;
                        n.pos = to;
                        n.face = d.norm();
                        if dl > 360.0 {
                            n.pos = p;
                        }
                    }
                    if n.tt <= 0.0 {
                        n.mode = Mode::Home;
                        n.tt = 0.0;
                        let b = bye[self.rng.below(bye.len().max(1)).min(bye.len().saturating_sub(1))].clone();
                        n.bubble = Some((b, 2.4));
                    }
                }
                Mode::Home | Mode::Walk => {
                    let g = if n.mode == Mode::Home { n.home } else { n.goal };
                    let d = g.sub(n.pos);
                    let dl = d.len();
                    if dl < 6.0 || n.tt < -6.0 {
                        n.mode = Mode::Idle;
                        n.tt = 1.4 + self.rng.next_f32() * 2.6;
                    } else {
                        let sp = if n.keeper { 40.0 } else if n.mode == Mode::Home { 110.0 } else { 55.0 } * DT;
                        let to = self.mover(n.pos, d.scale(sp / dl), PL_R, n.fly, false);
                        n.moving = to.sub(n.pos).len() > 0.15;
                        if n.moving {
                            n.face = d.norm();
                        } else if n.mode == Mode::Walk {
                            n.mode = Mode::Idle;
                            n.tt = 0.8 + self.rng.next_f32() * 1.2;
                        } else if n.tt < -3.0 {
                            n.pos = n.home;
                        }
                        n.pos = to;
                    }
                }
                Mode::Idle => {
                    if dp < 96.0 {
                        n.face = me.sub(n.pos).norm();
                        if !n.seen && !n.keeper && self.rng.next_f32() < 0.35 {
                            n.emote = Some((if n.emote_sym.is_empty() { "!".into() } else { n.emote_sym.clone() }, 1.6));
                        }
                        n.seen = true;
                    } else {
                        n.seen = false;
                        if n.keeper && n.tt <= 0.0 {
                            n.face = V2::new(0.0, 1.0);
                        }
                    }
                    if n.tt <= 0.0 {
                        n.tt = 1.5 + self.rng.next_f32() * 3.0;
                        if n.wander > 0.0 && dp > 70.0 && self.rng.next_f32() < 0.7 {
                            for _ in 0..6 {
                                let a = self.rng.next_f32() * std::f32::consts::TAU;
                                let r = self.rng.next_f32() * n.wander;
                                let g = n.home.add_scaled(V2::from_angle(a).scale(r), 1.0);
                                if !self.blocked(g, PL_R, g, n.fly, false) && !self.door_lane(g) {
                                    n.goal = g;
                                    n.mode = Mode::Walk;
                                    n.tt = 0.0;
                                    break;
                                }
                            }
                        }
                        if n.mode == Mode::Idle && n.pos.sub(n.home).len() > n.wander + 30.0 {
                            n.mode = Mode::Home;
                            n.tt = 0.0;
                        }
                    }
                }
            }
            // Empujón suave: si pasas por encima, se aparta.
            if n.foot <= 0.0 && n.mode != Mode::Still && dp < PL_R * 2.0 && dp > 0.1 {
                let push = (PL_R * 2.0 - dp).min(150.0 * DT) + 0.5;
                let away = n.pos.sub(me).scale(push / dp);
                n.pos = self.mover(n.pos, away, PL_R, n.fly, false);
            }
            self.npcs[k] = n;
        }
    }

    /// ¿Está en el pasillo de delante de una puerta?
    fn door_lane(&self, p: V2) -> bool {
        self.places.iter().any(|pl| {
            let (dx, dy) = ((p.x - pl.door.x) / TS, (p.y - pl.door.y) / TS);
            dx.abs() < 0.62 + 0.3 && dy > -0.85 && dy < 1.8
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aldea_de_los_datos_y_entrar_en_el_gacha() {
        let d = crate::datos::real();
        let mut v = Village::new(&d, 7).expect("aldea en juego.json");
        assert_eq!((v.w, v.h), (46, 38));
        assert_eq!(v.places.len(), 15);
        assert!(v.npcs.len() > 20);
        assert_eq!(v.at(0, 0), 1, "bosque del borde");
        assert_eq!(v.at(23, 23), 0, "la entrada");
        // Andar hasta la puerta del gacha (31.2, 14.8) rodeando la tienda y entrar.
        let g = v.places.iter().find(|p| p.id == "gacha").unwrap().door;
        let mut way = vec![V2::new(28.0 * TS, 21.4 * TS), V2::new(28.0 * TS, 15.6 * TS), g];
        let mut opened = None;
        for _ in 0..60 * 30 {
            let d = way[0].sub(v.pos);
            if d.len() < 6.0 && way.len() > 1 {
                way.remove(0);
                continue;
            }
            let i = Input { mv: if d.len() > 4.0 { d.norm() } else { V2::default() }, confirm: way.len() == 1 && d.len() < 30.0, ..Default::default() };
            if let Some(go) = v.step(&i) {
                opened = Some(go);
                break;
            }
        }
        assert_eq!(opened.as_deref(), Some("gacha"), "llega a la puerta del gacha desde la entrada (en {:?})", v.pos);
    }

    #[test]
    fn no_atraviesa_el_bosque() {
        let d = crate::datos::real();
        let mut v = Village::new(&d, 7).unwrap();
        for _ in 0..60 * 20 {
            v.step(&Input { mv: V2::new(0.0, 1.0), ..Default::default() });
        }
        assert!(v.pos.y < (v.h as f32 - 2.0) * TS, "se para en el bosque del sur ({})", v.pos.y);
        assert!(v.at((v.pos.x / TS) as i32, (v.pos.y / TS) as i32) != 1);
    }

    #[test]
    fn hablar_con_un_paseante() {
        let d = crate::datos::real();
        let mut v = Village::new(&d, 7).unwrap();
        let k = v.npcs.iter().position(|n| n.dex == 143).unwrap(); // Snorlax dormido
        v.pos = v.npcs[k].pos.add_scaled(V2::new(30.0, 0.0), 1.0);
        v.step(&Input { confirm: true, ..Default::default() });
        assert!(v.npcs[k].bubble.is_some());
    }
}
