//! Objetos equipables (data/items.js de la web): 26 objetos con rareza (común, raro, épico, legendario) que se
//! llevan en un hueco, suman estadísticas con tope y, a los 600 s llevándolos, evolucionan y ganan una pasiva.
//! Salen de los cofres (8 %) y de los cofres grandes (50 %, con mejores rarezas).
//!
//! Lo que falta respecto a la web: la Cinta Elección no ata a un movimiento (aquí no se cambia de movimiento) y las
//! monedas de más (coin) se guardan para cuando se cobre al acabar la partida.

use super::ataques::FxKind;
use super::*;

/// Lo que agranda cada rareza (RAR.k), al evolucionar (EVO_K) y lo que dan sus extras (EX_K, desde épico).
const RAR_K: [f32; 4] = [0.8, 1.15, 1.55, 2.0];
pub const EVO_T: f32 = 600.0;
const EVO_K: f32 = 1.6;
const EX_K: [f32; 4] = [0.0, 0.0, 1.0, 1.5];
/// Estadísticas que suman los objetos (y su tope de la suma). spd baja hasta SPD_MIN (Brazal Firme).
pub const STATS: [(&str, f32); 13] = [
    ("atk", 0.9),
    ("cd", 0.4),
    ("spd", 0.6),
    ("red", 0.35),
    ("regen", 0.035),
    ("xp", 1.2),
    ("coin", 1.5),
    ("crit", 0.25),
    ("critD", 0.6),
    ("hp", 0.6),
    ("magnet", 1.0),
    ("heal", 1.0),
    ("dodge", 0.25),
];
const SPD_MIN: f32 = -0.3;
const DMG_CAP: f32 = 2.0;

type Kv = &'static [(&'static str, f32)];

pub struct ItemDef {
    pub id: &'static str,
    pub name: &'static str,
    pub evo: &'static str,
    st: Kv,
    neg: Kv,
    ex: Kv,
    pst: Kv,
    x: Kv,
    p: Kv,
}

macro_rules! it {
    ($id:literal, $n:literal, $e:literal $(, $k:ident: [$(($a:literal, $b:expr)),*])*) => {{
        #[allow(unused_mut)]
        let mut d = ItemDef { id: $id, name: $n, evo: $e, st: &[], neg: &[], ex: &[], pst: &[], x: &[], p: &[] };
        $( d.$k = &[$(($a, $b)),*]; )*
        d
    }};
}

pub const ITEMS: [ItemDef; 26] = [
    it!("leftovers", "Restos", "Restos Eternos", st: [("regen", 0.015)], ex: [("hp", 0.06)]),
    it!("choiceband", "Cinta Elección", "Cinta Campeona", st: [("atk", 0.4)], ex: [("crit", 0.04)], pst: [("critD", 0.25)]),
    it!("quickclaw", "Garra Rápida", "Garra Relámpago", st: [("cd", 0.2)], ex: [("spd", 0.06)], p: [("cdNow", 10.0)]),
    it!("focussash", "Banda Focus", "Banda Coraje", x: [("cdSash", 60.0)], ex: [("red", 0.05)], p: [("heal", 0.25), ("pow", 4.0)]),
    it!("shellbell", "Cascabel Concha", "Campana Marina", x: [("steal", 0.04)], ex: [("regen", 0.003)], p: [("pow", 2.0)]),
    it!("amuletcoin", "Moneda Amuleto", "Moneda Áurea", st: [("coin", 0.5)], ex: [("magnet", 0.15)], pst: [("xp", 0.2)]),
    it!("luckyegg", "Huevo Suerte", "Huevo Dorado", st: [("xp", 0.3)], ex: [("magnet", 0.2)], p: [("cdXp", 120.0)]),
    it!("lifeorb", "Vidasfera", "Vidasfera Pura", st: [("atk", 0.3)], ex: [("crit", 0.04)], p: [("boss", 0.15)]),
    it!("choicescarf", "Pañuelo Elección", "Pañuelo Ventisca", st: [("spd", 0.35)], ex: [("cd", 0.06)], p: [("slow", 0.4)]),
    it!("rockyhelmet", "Casco Dentado", "Casco Púas", x: [("thorn", 1.0)], ex: [("red", 0.05)], p: [("pow", 3.0)]),
    it!("assaultvest", "Chaleco Asalto", "Chaleco Titán", st: [("red", 0.2)], ex: [("hp", 0.08)]),
    it!("brightpowder", "Polvo Brillo", "Polvo Estelar", st: [("dodge", 0.08)], ex: [("spd", 0.06)], p: [("slow", 0.6)]),
    it!("liechiberry", "Baya Lichi", "Baya Lichi Madura", x: [("low", 0.35)], ex: [("red", 0.05)], p: [("heal", 0.2)]),
    it!("oranberry", "Baya Aranja", "Baya Aranja Gigante", x: [("heal", 0.25), ("cdBerry", 50.0)], ex: [("regen", 0.003)], p: [("shield", 0.2)]),
    it!("metalcoat", "Revestimiento Metálico", "Coraza de Acero", st: [("hp", 0.15)], ex: [("red", 0.05)], p: [("shield", 0.12)]),
    it!("eviolite", "Mineral Evolutivo", "Mineral Eterno", st: [("red", 0.15), ("atk", 0.1)], ex: [("hp", 0.08)]),
    it!("toxicorb", "Toxisfera", "Toxisfera Negra", x: [("psn", 0.15), ("vsP", 0.15)], ex: [("crit", 0.03)]),
    it!("soothebell", "Cascabel Alivio", "Campana Serena", st: [("heal", 0.35)], ex: [("regen", 0.003)], p: [("cap", 0.2)]),
    it!("whiteherb", "Hierba Blanca", "Hierba Pura", st: [("spd", 0.08)], ex: [("cd", 0.05)], p: [("spd", 0.3)]),
    it!("airballoon", "Globo Helio", "Globo Aerostático", st: [("spd", 0.1)], ex: [("dodge", 0.04)], p: [("pow", 3.0)]),
    it!("souldew", "Rocío Bondad", "Rocío Eterno", x: [("stab", 0.2)], ex: [("critD", 0.15)], p: [("crit", 0.1)]),
    it!("weaknesspolicy", "Seguro Debilidad", "Póliza Total", x: [("buff", 0.25)], ex: [("red", 0.05)]),
    it!("snowball", "Bola de Nieve", "Alud", x: [("slow", 0.5)], ex: [("red", 0.05)], p: [("slow", 0.8)]),
    it!("stickybarb", "Toxiestrella", "Púas Malditas", x: [("pow", 0.6)], ex: [("red", 0.05)]),
    it!("machobrace", "Brazal Firme", "Brazal Campeón", st: [("xp", 0.6)], neg: [("spd", -0.12)], ex: [("coin", 0.2)], pst: [("atk", 0.1)]),
    it!("expertbelt", "Cinta Experto", "Cinturón Maestro", x: [("sup", 0.25)], ex: [("critD", 0.15)]),
];

#[allow(dead_code)]
pub fn item_idx(id: &str) -> Option<usize> {
    ITEMS.iter().position(|d| d.id == id)
}

/// Un objeto que llevas.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub k: usize,
    pub r: u8,
    /// Segundos llevándolo (a los EVO_T evoluciona).
    pub t: f32,
    pub evo: bool,
    /// Reloj de su efecto periódico (every) y cuándo actuó por última vez.
    pub every: f32,
    pub at: f32,
}

impl Item {
    pub fn new(k: usize, r: u8) -> Item {
        Item { k, r: r.min(3), t: 0.0, evo: false, every: 0.0, at: -1e9 }
    }
    pub fn def(&self) -> &'static ItemDef {
        &ITEMS[self.k]
    }
    pub fn name(&self) -> &'static str {
        if self.evo { self.def().evo } else { self.def().name }
    }
    pub fn vals(&self) -> Vals {
        vals(self.k, self.r, self.evo)
    }
}

/// Los números de un objeto con su rareza (G.Items.vals).
#[derive(Clone, Debug, Default)]
pub struct Vals {
    pub st: Vec<(&'static str, f32)>,
    pub x: Vec<(&'static str, f32)>,
    pub p: Vec<(&'static str, f32)>,
}

fn get(v: &[(&'static str, f32)], k: &str) -> f32 {
    v.iter().find(|(a, _)| *a == k).map(|(_, b)| *b).unwrap_or(0.0)
}

impl Vals {
    pub fn x(&self, k: &str) -> f32 {
        get(&self.x, k)
    }
    pub fn p(&self, k: &str) -> f32 {
        get(&self.p, k)
    }
}

fn add(v: &mut Vec<(&'static str, f32)>, k: &'static str, x: f32) {
    match v.iter_mut().find(|(a, _)| *a == k) {
        Some((_, b)) => *b += x,
        None => v.push((k, x)),
    }
}

pub fn vals(k: usize, r: u8, evo: bool) -> Vals {
    let d = &ITEMS[k];
    let r = r.min(3) as usize;
    let rk = RAR_K[r];
    let e = if evo { EVO_K } else { 1.0 };
    let mut v = Vals::default();
    for &(s, x) in d.st {
        add(&mut v.st, s, x * rk * e);
    }
    // (Brazal Campeón ya no frena.)
    if !(evo && d.id == "machobrace") {
        for &(s, x) in d.neg {
            add(&mut v.st, s, x);
        }
    }
    if EX_K[r] > 0.0 {
        for &(s, x) in d.ex {
            add(&mut v.st, s, x * EX_K[r] * e);
        }
    }
    if evo {
        for &(s, x) in d.pst {
            add(&mut v.st, s, x * rk);
        }
    }
    for &(s, x) in d.x {
        let y = if s.starts_with("cd") { x / (rk * if evo { 1.25 } else { 1.0 }) } else { x * rk * e };
        let y = match s {
            "slow" => y.min(0.85),
            "psn" => y.min(0.6),
            _ => y,
        };
        v.x.push((s, y));
    }
    for &(s, x) in d.p {
        let y = if s.starts_with("cd") { x / rk } else { x * rk };
        v.p.push((s, if s == "slow" { y.min(0.85) } else { y }));
    }
    v
}

impl Player {
    /// Lo que suman los objetos de la estadística `k` (ya con su tope).
    pub fn it(&self, k: &str) -> f32 {
        STATS.iter().position(|(a, _)| *a == k).map(|i| self.it_s[i]).unwrap_or(0.0)
    }
    pub fn item(&self, id: &str) -> Option<&Item> {
        self.items.iter().find(|i| i.def().id == id)
    }
    fn half_hp(&self) -> bool {
        self.hp < self.hp_max / 2.0
    }
}

impl World {
    fn has_item(&self, id: &str) -> Option<Item> {
        self.player.item(id).cloned()
    }
    fn item_mut(&mut self, id: &str) -> Option<&mut Item> {
        self.player.items.iter_mut().find(|i| i.def().id == id)
    }

    /// Vuelve a sumar lo que dan los objetos (al ponerte, quitarte o evolucionar uno, o al evolucionar tu Pokémon).
    pub fn items_refresh(&mut self) {
        let can_evo = !self.datos.evo_kids(self.player.dex).is_empty();
        let mut s = [0.0f32; 13];
        for it in &self.player.items {
            let v = it.vals();
            let h = if it.def().id == "eviolite" && !it.evo && !can_evo { 0.5 } else { 1.0 };
            for (k, x) in &v.st {
                if let Some(i) = STATS.iter().position(|(a, _)| a == k) {
                    s[i] += x * if *x > 0.0 { h } else { 1.0 };
                }
            }
        }
        for (i, (k, cap)) in STATS.iter().enumerate() {
            if self.player.nocap {
                break;
            }
            s[i] = if *k == "spd" { s[i].clamp(SPD_MIN, *cap) } else { s[i].min(*cap) };
        }
        let p = &mut self.player;
        // La vida de más va con la vida máxima de ahora (sin la de antes).
        if p.it_hp > 0.0 {
            p.hp_max = (p.hp_max - p.it_hp).max(1.0);
            p.hp = p.hp.clamp(1.0_f32.min(p.hp), p.hp_max);
            p.it_hp = 0.0;
        }
        p.it_s = s;
        let hp = (p.hp_max * p.it("hp")).round();
        if hp > 0.0 {
            p.it_hp = hp;
            p.hp_max += hp;
            p.hp = (p.hp + hp).min(p.hp_max);
        }
    }

    /// Has cogido un objeto (game.js offerItem): con hueco libre te lo pones; si ya llevas ese con igual o más rareza,
    /// nada; si no, eliges (carta por hueco o quedarte con lo que llevas).
    pub fn give_item(&mut self, k: usize, r: u8) {
        if self.offer.is_some() || self.pending_levels > 0 {
            self.later_items.push((k, r));
            return;
        }
        let same = self.player.items.iter().position(|i| i.k == k);
        if let Some(s) = same {
            if self.player.items[s].r >= r {
                self.banner = Some((Banner::Item(self.player.items[s].name().into(), 2), 2.0));
                return;
            }
        }
        if same.is_none() && self.player.items.len() < self.player.item_slots() {
            self.equip_at(self.player.items.len(), k, r);
            return;
        }
        let mut cards: Vec<Card> = match same {
            Some(s) => vec![Card::Item(s, k, r)],
            None => (0..self.player.items.len()).map(|s| Card::Item(s, k, r)).collect(),
        };
        cards.push(Card::Keep);
        self.offer = Some(Offer { cards, sel: 0, lvl: false });
    }

    /// Se pone el objeto k en el hueco `slot` (el de antes se pierde con su progreso).
    pub(super) fn equip_at(&mut self, slot: usize, k: usize, r: u8) {
        let it = Item::new(k, r);
        self.log.items.push(it.def().id.to_string());
        self.banner = Some((Banner::Item(it.name().into(), 0), 2.6));
        if slot < self.player.items.len() {
            self.player.items[slot] = it;
        } else {
            self.player.items.push(it);
        }
        self.items_refresh();
    }

    /// Daño de un objeto: k «golpes» (G.Items.pow).
    fn item_pow(&self, k: f32) -> f32 {
        let p = &self.player;
        k * p.atk * p.atk_mul() * (10.0 + p.level as f32 * 0.9)
    }

    fn item_strike(&mut self, ei: usize, k: f32, knock: f32) -> f32 {
        let d = self.item_pow(k);
        let dir = self.enemies[ei].pos.sub(self.player.pos);
        let hp0 = self.enemies[ei].hp.max(0.0);
        self.hurt_raw(ei, d, dir, knock);
        hp0 - self.enemies[ei].hp.max(0.0)
    }

    /// Onda alrededor tuyo: k golpes y, a cada uno, `f` (0 nada, 1 frena v 2 s, 2 frena v 1,5 s, 3 envenena).
    fn item_nova(&mut self, r: f32, k: f32, typ: &str, knock: f32, f: u8, v: f32) -> f32 {
        let pp = self.player.pos;
        self.fx(FxKind::Ring { r0: 8.0, r }, pp, 0.45, typ);
        let mut tot = 0.0;
        for ei in self.foes_in(pp, r) {
            if k > 0.0 {
                tot += self.item_strike(ei, k, knock);
            }
            let e = &mut self.enemies[ei];
            if e.hp > 0.0 {
                match f {
                    1 => e.apply_slow(v, 2.0),
                    2 => e.apply_slow(v, 1.5),
                    3 => e.apply_poison(1.0),
                    _ => {}
                }
            }
        }
        tot
    }

    /// × al daño de un golpe tuyo (G.Items.out): hasta ×DMG_CAP con lo que suman.
    pub(super) fn items_out(&self, typ: &str, ei: usize) -> f32 {
        if self.player.items.is_empty() {
            return 1.0;
        }
        let p = &self.player;
        let e = &self.enemies[ei];
        let mut k = 1.0;
        for it in &p.items {
            let v = it.vals();
            k *= match it.def().id {
                "lifeorb" if it.evo && e.boss => 1.0 + v.p("boss"),
                "liechiberry" if p.half_hp() => 1.0 + v.x("low"),
                "toxicorb" if e.st.poison > 0.0 => 1.0 + v.x("vsP"),
                "souldew" if p.types.iter().any(|t| t == typ) => 1.0 + v.x("stab"),
                "expertbelt" if !typ.is_empty() => {
                    let tk = self.datos.type_mult(typ, &e.types);
                    if tk > 1.0 {
                        1.0 + v.x("sup")
                    } else if it.evo && tk > 0.0 && tk < 1.0 {
                        (1.0 / tk).min(2.0)
                    } else {
                        1.0
                    }
                }
                _ => 1.0,
            };
        }
        if k == 1.0 || p.nocap { k } else { k.min(DMG_CAP / (1.0 + p.it("atk"))) }
    }

    /// Ha golpeado a ei (Toxisfera: envenena a veces).
    pub(super) fn items_hit(&mut self, ei: usize) {
        if let Some(it) = self.has_item("toxicorb") {
            if self.enemies[ei].hp > 0.0 && self.rng.next_f32() < it.vals().x("psn") {
                self.enemies[ei].apply_poison(1.0);
            }
        }
    }

    /// Crítico de más con un ataque de tu tipo (Rocío Eterno).
    pub(super) fn items_crit(&self, typ: &str) -> f32 {
        match self.player.item("souldew") {
            Some(it) if it.evo && self.player.types.iter().any(|t| t == typ) => it.vals().p("crit"),
            _ => 0.0,
        }
    }

    /// ¿Esquiva este golpe? (Polvo Brillo, Globo Helio épico; Polvo Estelar deslumbra a los de cerca.)
    pub(super) fn items_dodge(&mut self) -> bool {
        let c = self.player.it("dodge");
        if c <= 0.0 || self.rng.next_f32() >= c {
            return false;
        }
        if let Some(it) = self.has_item("brightpowder").filter(|i| i.evo) {
            let pp = self.player.pos;
            self.fx(FxKind::Ring { r0: 6.0, r: 120.0 }, pp, 0.35, "electric");
            let s = it.vals().p("slow");
            for ei in self.foes_in(pp, 120.0) {
                self.enemies[ei].apply_slow(s, 2.0);
            }
        }
        self.player.iframe = self.player.iframe.max(0.3);
        true
    }

    /// Lo que queda de un golpe (Chaleco Titán: lo que pasa del 15 % de tu vida, a la mitad).
    pub(super) fn items_taken(&self, d: f32) -> f32 {
        if !self.player.item("assaultvest").is_some_and(|i| i.evo) {
            return d;
        }
        let lim = self.player.hp_max * 0.15;
        if d > lim { lim + (d - lim) * 0.5 } else { d }
    }

    /// Banda Focus: un golpe que te dejaría KO te deja con 1 de vida (cada cdSash s).
    pub(super) fn items_sash(&mut self) -> bool {
        let Some(it) = self.has_item("focussash") else { return false };
        let v = it.vals();
        if self.time - it.at < v.x("cdSash") {
            return false;
        }
        let now = self.time;
        if let Some(m) = self.item_mut("focussash") {
            m.at = now;
        }
        self.player.hp = 1.0;
        self.player.iframe = self.player.iframe.max(if it.r >= 2 { 2.5 } else { 1.2 });
        let pp = self.player.pos;
        self.fx(FxKind::Ring { r0: 6.0, r: 70.0 }, pp, 0.5, "fire");
        if it.evo {
            self.player.hp = (self.player.hp_max * v.p("heal")).max(1.0);
            self.item_nova(150.0, v.p("pow"), "fire", 260.0, 0, 0.0);
        }
        true
    }

    /// Te acaban de golpear (d de vida; sup: súper eficaz): Seguro Debilidad, Casco Púas, Hierba Pura.
    pub(super) fn items_hurt(&mut self, d: f32, sup: bool) {
        if self.player.items.is_empty() {
            return;
        }
        if let Some(wp) = self.has_item("weaknesspolicy") {
            if sup || (wp.evo && d >= self.player.hp_max * 0.1) {
                self.player.add_buff("atk", wp.vals().x("buff"), 10.0, 2, "item");
            }
        }
        if let Some(rh) = self.has_item("rockyhelmet").filter(|i| i.evo) {
            if self.time - rh.at >= 2.0 {
                let now = self.time;
                if let Some(m) = self.item_mut("rockyhelmet") {
                    m.at = now;
                }
                self.item_nova(110.0, rh.vals().p("pow"), "steel", 140.0, 0, 0.0);
            }
        }
        if let Some(wh) = self.has_item("whiteherb").filter(|i| i.evo) {
            self.player.add_buff("spd", wh.vals().p("spd"), 3.0, 1, "item");
        }
    }

    /// Un enemigo te ha tocado (Casco Dentado: le daña; Bola de Nieve: le frena).
    pub(super) fn items_contact(&mut self, ei: usize) {
        if self.player.items.is_empty() || self.enemies[ei].hp <= 0.0 {
            return;
        }
        if let Some(rh) = self.has_item("rockyhelmet") {
            let d = (15.0 + self.player.level as f32 * 4.0) * rh.vals().x("thorn");
            let dir = self.enemies[ei].pos.sub(self.player.pos);
            self.hurt_raw(ei, d, dir, 80.0);
        }
        if let Some(sb) = self.has_item("snowball") {
            if self.enemies[ei].hp > 0.0 {
                self.enemies[ei].apply_slow(sb.vals().x("slow"), 2.0);
            }
        }
    }

    /// Te curas (Player.heal): Cascabel Alivio cura más y, con Campana Serena, lo que sobra va a la barrera.
    pub fn heal_player(&mut self, amount: f32) {
        let amount = amount * (1.0 + self.player.it("heal")) * self.ab.fx.as_ref().map_or(1.0, |f| if f.heal_mul > 0.0 { f.heal_mul } else { 1.0 });
        if let Some(it) = self.has_item("soothebell").filter(|i| i.evo) {
            let extra = self.player.hp + amount - self.player.hp_max;
            if extra > 0.0 {
                self.pl_shield = (self.pl_shield + extra).min(self.player.hp_max * it.vals().p("cap"));
            }
        }
        self.player.hp = (self.player.hp + amount).min(self.player.hp_max);
    }

    /// Cascabel Concha: guarda lo que curará por el daño que haces (con tope por segundo).
    pub(super) fn items_bell(&mut self, dmg: f32) {
        let Some(it) = self.has_item("shellbell") else { return };
        let cap = (self.player.hp_max * 0.01).max(4.0) * RAR_K[it.r as usize] * if it.evo { EVO_K } else { 1.0 };
        self.bell_cap = cap;
        self.bell_heal = (self.bell_heal + dmg * it.vals().x("steal")).min(cap);
    }

    /// Vidasfera (sin evolucionar): cada ataque te quita el 1 % de la vida (nunca te deja KO).
    pub(super) fn orb_cost(&mut self, kind: &str) {
        if matches!(kind, "orbit" | "trail" | "ward") {
            return;
        }
        if self.player.item("lifeorb").is_some_and(|i| !i.evo) {
            let p = &mut self.player;
            p.hp = (p.hp - (p.hp_max * 0.01).max(1.0)).max(1.0_f32.min(p.hp));
        }
    }

    /// Cada fotograma: el reloj de evolución de cada objeto y sus pasivas.
    pub(super) fn tick_items(&mut self) {
        if self.bell_heal > 0.0 {
            let h = self.bell_heal.min(self.bell_cap.max(4.0) * DT);
            self.player.hp = (self.player.hp + h).min(self.player.hp_max);
            self.bell_heal -= h;
        }
        if self.player.items.is_empty() || self.player.hp <= 0.0 {
            return;
        }
        let mut evolved = false;
        for it in &mut self.player.items {
            it.t += DT;
            if !it.evo && it.t >= EVO_T {
                it.evo = true;
                evolved = true;
                self.banner = Some((Banner::Item(it.def().name.into(), 1), 3.2));
            }
        }
        if evolved {
            self.items_refresh();
            let pp = self.player.pos;
            self.fx(FxKind::Ring { r0: 8.0, r: 150.0 }, pp, 0.8, "dragon");
        }
        let now = self.time;
        for n in 0..self.player.items.len() {
            let it = self.player.items[n].clone();
            let v = it.vals();
            let every = |w: &mut World, s: f32| -> bool {
                let m = &mut w.player.items[n];
                m.every += DT;
                if m.every < s {
                    return false;
                }
                m.every = 0.0;
                true
            };
            match it.def().id {
                "oranberry" => {
                    if self.player.hp < self.player.hp_max * 0.35 && now - it.at >= v.x("cdBerry") {
                        self.player.items[n].at = now;
                        self.heal_player(self.player.hp_max * v.x("heal"));
                        if it.r >= 2 {
                            self.player.iframe = self.player.iframe.max(1.0);
                        }
                        if it.evo {
                            self.pl_shield = self.pl_shield.max(self.player.hp_max * v.p("shield"));
                        }
                        let pp = self.player.pos;
                        self.fx(FxKind::Ring { r0: 6.0, r: 60.0 }, pp, 0.4, "water");
                    }
                }
                "stickybarb" => {
                    if every(self, 1.0) {
                        let pp = self.player.pos;
                        for ei in self.foes_in(pp, if it.evo { 128.0 } else { 85.0 }) {
                            self.item_strike(ei, v.x("pow"), 0.0);
                            if it.evo && self.enemies[ei].hp > 0.0 {
                                self.enemies[ei].apply_poison(1.0);
                            }
                        }
                    }
                }
                _ => {}
            }
            if !it.evo {
                continue;
            }
            match it.def().id {
                "leftovers" if self.player.hp < self.player.hp_max * 0.3 => {
                    let p = &mut self.player;
                    let h = (p.hp_max - p.hp).min(p.hp_max * p.it("regen") * 2.0 * DT);
                    if h > 0.0 {
                        p.hp += h;
                    }
                }
                "quickclaw" => {
                    if every(self, v.p("cdNow")) {
                        let ids: Vec<usize> = (0..self.player.moves.len()).collect();
                        for i in ids {
                            let orbit = self.datos.mv(&self.player.moves[i].id).is_some_and(|m| m.kind == "orbit");
                            if !orbit {
                                self.player.moves[i].cd = 0.0;
                            }
                        }
                        let pp = self.player.pos;
                        self.fx(FxKind::Ring { r0: 6.0, r: 50.0 }, pp, 0.3, "electric");
                    }
                }
                "shellbell" => {
                    if every(self, 6.0) {
                        let d = self.item_nova(120.0, v.p("pow"), "water", 60.0, 0, 0.0);
                        if d > 0.0 {
                            self.items_bell(d);
                        }
                    }
                }
                "luckyegg" => {
                    if every(self, v.p("cdXp")) {
                        let xp = self.player.xp_next * 0.5;
                        self.player.xp += xp;
                        while self.player.xp >= self.player.xp_next {
                            self.player.xp -= self.player.xp_next;
                            self.player.level += 1;
                            self.player.xp_next = xp_for(self.player.level);
                            self.pending_levels += 1;
                        }
                        let pp = self.player.pos;
                        self.fx(FxKind::Ring { r0: 6.0, r: 80.0 }, pp, 0.5, "electric");
                    }
                }
                "choicescarf" => {
                    if self.player.moving && every(self, 0.4) {
                        let pp = self.player.pos;
                        for ei in self.foes_in(pp, 80.0) {
                            self.enemies[ei].apply_slow(v.p("slow"), 1.5);
                        }
                    }
                }
                "metalcoat" => {
                    if every(self, 12.0) {
                        self.pl_shield = self.pl_shield.max(self.player.hp_max * v.p("shield"));
                    }
                }
                "toxicorb" => {
                    if every(self, 4.0) {
                        self.item_nova(130.0, 0.0, "poison", 0.0, 3, 0.0);
                    }
                }
                "snowball" => {
                    if every(self, 8.0) {
                        self.item_nova(160.0, 0.0, "ice", 0.0, 1, v.p("slow"));
                    }
                }
                "airballoon" => {
                    if every(self, 10.0) {
                        self.item_nova(140.0, v.p("pow"), "flying", 200.0, 0, 0.0);
                    }
                }
                "liechiberry" => {
                    if self.player.half_hp() && now - it.at >= 60.0 {
                        self.player.items[n].at = now;
                        self.heal_player(self.player.hp_max * v.p("heal"));
                    }
                }
                _ => {}
            }
        }
    }

    /// Lo que suelta un cofre: un objeto al azar (luck: el de los cofres grandes, con mejores rarezas).
    pub(super) fn roll_item(&mut self, luck: bool) -> (usize, u8) {
        let k = self.rng.below(ITEMS.len());
        // (Con tu suerte: G.Rarity.lift sube lo del cofre a la tabla de tu suerte; los de jefe y cofre grande, ya al tope.)
        let w = if luck { super::encuentros::RAR_W_LUCK } else { super::encuentros::rar_table(self.player.fortune) };
        let u = self.rng.next_f32();
        (k, super::encuentros::rar_pick(&w, u))
    }

    /// Texto de la carta de un objeto: nombre con rareza y lo que suma.
    pub fn item_text(&self, k: usize, r: u8, en: bool) -> (String, String) {
        let d = &ITEMS[k];
        let v = vals(k, r, false);
        let mut parts = vec![];
        for (s, x) in &v.st {
            let n = (x.abs() * 1000.0).round() / 10.0;
            let t = match (*s, en) {
                ("atk", false) => format!("+{n} % de daño"),
                ("atk", true) => format!("+{n}% damage"),
                ("cd", false) => format!("-{n} % de recarga"),
                ("cd", true) => format!("-{n}% cooldown"),
                ("spd", _) if *x < 0.0 => if en { format!("-{n}% speed") } else { format!("-{n} % de velocidad") },
                ("spd", false) => format!("+{n} % de velocidad"),
                ("spd", true) => format!("+{n}% speed"),
                ("red", false) => format!("-{n} % de daño recibido"),
                ("red", true) => format!("-{n}% damage taken"),
                ("regen", false) => format!("{n} % de vida por segundo"),
                ("regen", true) => format!("{n}% HP per second"),
                ("xp", false) => format!("+{n} % de experiencia"),
                ("xp", true) => format!("+{n}% experience"),
                ("coin", false) => format!("+{n} % de Pokémonedas"),
                ("coin", true) => format!("+{n}% Poké Coins"),
                ("crit", false) => format!("+{n} % de crítico"),
                ("crit", true) => format!("+{n}% crit chance"),
                ("critD", false) => format!("+{n} % de daño crítico"),
                ("critD", true) => format!("+{n}% crit damage"),
                ("hp", false) => format!("+{n} % de vida máxima"),
                ("hp", true) => format!("+{n}% max HP"),
                ("magnet", false) => format!("+{n} % de imán"),
                ("magnet", true) => format!("+{n}% pickup radius"),
                ("heal", false) => format!("Curas +{n} %"),
                ("heal", true) => format!("Heals +{n}%"),
                ("dodge", false) => format!("Esquivas el {n} %"),
                ("dodge", true) => format!("{n}% dodge"),
                _ => continue,
            };
            parts.push(if en { t } else { t.replace('.', ",") });
        }
        let rn = if en { ["Common", "Rare", "Epic", "Legendary"] } else { ["Común", "Raro", "Épico", "Legendario"] }[r.min(3) as usize];
        let t = format!("{} ({rn})", self.datos.tr(d.name, en));
        let evo = if en { format!("Evolves after 10 min into {}", self.datos.tr(d.evo, true)) } else { format!("A los 10 min evoluciona a {}", d.evo) };
        parts.push(evo);
        (t, parts.join(" · "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::datos;

    fn mundo() -> World {
        let mut w = World::new(15, Rc::new(datos::real()), 4);
        w.spawn_off = true;
        w
    }

    #[test]
    fn rareza_y_evolucion_de_los_numeros() {
        let k = item_idx("choiceband").unwrap();
        assert!((vals(k, 0, false).st[0].1 - 0.32).abs() < 1e-5);
        let leg = vals(k, 3, false);
        assert!((get(&leg.st, "atk") - 0.8).abs() < 1e-5);
        assert!((get(&leg.st, "crit") - 0.06).abs() < 1e-5);
        let ev = vals(k, 3, true);
        assert!((get(&ev.st, "atk") - 1.28).abs() < 1e-4);
        assert!((get(&ev.st, "critD") - 0.5).abs() < 1e-4);
        // Recargas: más cortas cuanto más raro.
        let fs = item_idx("focussash").unwrap();
        assert!((vals(fs, 3, false).x("cdSash") - 30.0).abs() < 1e-4);
    }

    #[test]
    fn ponerse_un_objeto_suma_con_tope() {
        let mut w = mundo();
        let a0 = w.player.atk_mul();
        let hp0 = w.player.hp_max;
        w.give_item(item_idx("choiceband").unwrap(), 3);
        assert_eq!(w.player.items.len(), 1);
        assert!((w.player.atk_mul() / a0 - 1.8).abs() < 1e-4);
        // Otro distinto con el hueco lleno: carta para cambiarlo o quedarte.
        w.give_item(item_idx("metalcoat").unwrap(), 0);
        let o = w.offer.clone().unwrap();
        assert_eq!(o.cards.len(), 2);
        w.choose(Input { confirm: true, ..Default::default() });
        assert_eq!(w.player.items[0].def().id, "metalcoat");
        assert!((w.player.atk_mul() - a0).abs() < 1e-4);
        assert!((w.player.hp_max - (hp0 * 1.12).round()).abs() < 1.01);
        // Quitarlo devuelve la vida de antes.
        w.player.items.clear();
        w.items_refresh();
        assert_eq!(w.player.hp_max, hp0);
    }

    #[test]
    fn banda_focus_salva_y_evoluciona() {
        let mut w = mundo();
        w.give_item(item_idx("focussash").unwrap(), 0);
        w.player.iframe = 0.0;
        w.hurt_player(99999.0, "", true);
        assert_eq!(w.player.hp, 1.0);
        // A los 600 s evoluciona.
        w.player.items[0].t = EVO_T - 0.001;
        w.tick_items();
        assert!(w.player.items[0].evo);
    }

    #[test]
    fn cofre_grande_puede_dar_objeto() {
        let mut w = mundo();
        let mut n = 0;
        for _ in 0..200 {
            let (k, r) = w.roll_item(true);
            assert!(k < ITEMS.len() && r <= 3);
            n += (r >= 2) as u32;
        }
        assert!(n > 30, "con suerte salen más épicos: {n}");
    }
}
