//! Tienda Kecleon y Mochila (data/shop.js, systems/mons.js): Menta, Cápsula Habilidad (y la Oculta) y las 8 MT del día
//! (iguales para todos: semilla con la fecha de España). Lo comprado va a la Mochila (save.bag, save.tms) y se usa en
//! el Pokémon elegido: naturaleza (save.pnat), habilidad (save.pabil) o MT aprendida (save.ptm, entra en sus cartas).
//! (Cristales Z, Pulsera Z y megapiedras, cuando el nativo tenga movimientos Z y megaevolución.)

use serde_json::json;

use crate::datos::Datos;
use crate::guardado::{now_ms, Save};

/// (id, nombre (es, en), precio).
pub const ITEMS: [(&str, (&str, &str), u32); 3] = [("mint", ("Menta", "Mint"), 1500), ("cap", ("Cápsula Habilidad", "Ability Capsule"), 1500), ("caph", ("Cápsula Habilidad Oculta", "Hidden Ability Capsule"), 5000)];
pub const DAILY: usize = 8;

pub fn count(s: &Save, id: &str) -> u32 {
    s.0["bag"][id].as_u64().unwrap_or(0) as u32
}
pub fn tm_count(s: &Save, id: &str) -> u32 {
    s.0["tms"][id].as_u64().unwrap_or(0) as u32
}
fn add(s: &mut Save, k: &str, id: &str, n: i64) {
    if !s.0[k].is_object() {
        s.0[k] = json!({});
    }
    let v = s.0[k][id].as_i64().unwrap_or(0) + n;
    if v <= 0 {
        s.0[k].as_object_mut().unwrap().remove(id);
    } else {
        s.0[k][id] = json!(v);
    }
}

/// Precio de una MT (G.TM_PRICE, 400 si no está).
pub fn tm_price(d: &Datos, id: &str) -> u32 {
    d.tm_price.get(id).copied().unwrap_or(400)
}
/// ¿Lo sabe sin MT (es de sus tipos)?
pub fn natural(d: &Datos, dex: u32, id: &str) -> bool {
    d.poke(dex).is_some_and(|p| d.pool_for(&p.types).iter().any(|x| x == id))
}
pub fn taught(s: &Save, d: &Datos, dex: u32) -> Vec<String> {
    s.0["ptm"][dex.to_string()].as_array().map(|l| l.iter().filter_map(|x| x.as_str()).filter(|x| d.mv(x).is_some()).map(String::from).collect()).unwrap_or_default()
}
/// MT que puede aprender (las que no sabe ya).
pub fn learnable(s: &Save, d: &Datos, dex: u32) -> Vec<String> {
    let t = taught(s, d, dex);
    let mut l: Vec<String> = d.tm_moves.iter().filter(|(id, l)| l.contains(&dex) && d.mv(id).is_some() && !natural(d, dex, id) && !t.contains(id)).map(|(id, _)| id.clone()).collect();
    l.sort();
    l
}

fn rng(seed: &str) -> crate::sim::encuentros::Mulberry {
    let mut h: u32 = 2166136261;
    for c in seed.encode_utf16() {
        h ^= c as u32;
        h = h.wrapping_mul(16777619);
    }
    crate::sim::encuentros::Mulberry(h)
}

/// Las 8 MT a la venta hoy (dailyTms): las que algún Pokémon puede aprender, barajadas con «kecleon:AAAAMMDD»;
/// si ninguna le sirve a tu compañero, la última se cambia por una suya.
pub fn daily_tms(s: &Save, d: &Datos, secs: i64) -> Vec<String> {
    let (y, m, dd) = crate::progreso::madrid(secs);
    let day = format!("{y}{m:02}{dd:02}");
    let mut all: Vec<String> = d.tm_moves.iter().filter(|(id, l)| d.mv(id).is_some() && l.iter().any(|&x| d.poke(x).is_some() && !natural(d, x, id))).map(|(id, _)| id.clone()).collect();
    all.sort();
    let mut r = rng(&format!("kecleon:{day}"));
    for i in (1..all.len()).rev() {
        let j = (r.next() * (i + 1) as f64) as usize;
        all.swap(i, j);
    }
    let mut list: Vec<String> = all.into_iter().take(DAILY).collect();
    if let Some(dex) = s.0["partner"].as_u64().map(|x| x as u32) {
        let mine = learnable(s, d, dex);
        if !list.iter().any(|id| mine.contains(id)) && !mine.is_empty() && list.len() == DAILY {
            list[DAILY - 1] = mine[(rng(&format!("kecleon:{day}:{dex}")).next() * mine.len() as f64) as usize].clone();
        }
    }
    list
}

/// Compra un objeto o una MT («tm:id») → false si no te llega.
pub fn buy(s: &mut Save, d: &Datos, what: &str) -> bool {
    let (price, k, id) = match what.strip_prefix("tm:") {
        Some(id) => (tm_price(d, id), "tms", id),
        None => match ITEMS.iter().find(|x| x.0 == what) {
            Some(x) => (x.2, "bag", x.0),
            None => return false,
        },
    };
    if s.coins() < price {
        return false;
    }
    s.0["coins"] = json!(s.coins() - price);
    add(s, k, id, 1);
    true
}

// ---------------- movimiento Z (shop.js) ----------------

/// Cristales Z: (tipo, nombre en español; el inglés sale de la traducción), en el orden de los tipos.
pub const Z_NAME: [(&str, &str); 18] = [
    ("normal", "Normastal Z"),
    ("fire", "Pirostal Z"),
    ("water", "Hidrostal Z"),
    ("grass", "Fitostal Z"),
    ("electric", "Electrostal Z"),
    ("ice", "Criostal Z"),
    ("fighting", "Lizastal Z"),
    ("poison", "Toxistal Z"),
    ("ground", "Geostal Z"),
    ("flying", "Aerostal Z"),
    ("psychic", "Psicostal Z"),
    ("bug", "Insectostal Z"),
    ("rock", "Litostal Z"),
    ("ghost", "Espectrostal Z"),
    ("dragon", "Dracostal Z"),
    ("dark", "Nictostal Z"),
    ("steel", "Metalostal Z"),
    ("fairy", "Feeristal Z"),
];
pub const Z_PRICE: u32 = 6000;
pub const RING_PRICE: u32 = 3000;
/// Ataques del tipo del cristal que hay que llevar.
pub const Z_NEED: u32 = 2;

fn on(v: &serde_json::Value) -> bool {
    !v.is_null() && *v != json!(false) && *v != json!(0)
}
pub fn z_has(s: &Save, t: &str) -> bool {
    Z_NAME.iter().any(|z| z.0 == t) && on(&s.0["zc"][t])
}
/// Tus cristales, en el orden de siempre.
pub fn z_owned(s: &Save) -> Vec<String> {
    Z_NAME.iter().filter(|z| z_has(s, z.0)).map(|z| z.0.to_string()).collect()
}
pub fn ring_has(s: &Save, dex: u32) -> bool {
    on(&s.0["pz"][dex.to_string()])
}
/// El tipo Z elegido para los empates (Mejoras → Pulsera Z).
pub fn z_pref(s: &Save, dex: u32) -> Option<String> {
    s.0["pzt"][dex.to_string()].as_str().filter(|t| Z_NAME.iter().any(|z| z.0 == *t)).map(String::from)
}
/// Qué lleva: «mega», «z» o nada (una cosa u otra; con las dos, lo elegido o lo último comprado).
pub fn wears(s: &Save, d: &Datos, dex: u32) -> Option<&'static str> {
    let worn = mega_worn(s, d, dex);
    let z = ring_has(s, dex);
    match (!worn.is_empty(), z) {
        (true, false) => Some("mega"),
        (false, true) => Some("z"),
        (false, false) => None,
        (true, true) => match s.0["pmg"][dex.to_string()][0].as_str() {
            Some("mega") => Some("mega"),
            Some("z") => Some("z"),
            _ => Some(if stamp(s, "mst", worn[0]) >= stamp(s, "pz", dex) { "mega" } else { "z" }),
        },
    }
}
/// Comprar un cristal («z:tipo») o la Pulsera Z de un Pokémon tuyo («zr:dex»).
pub fn buy_z(s: &mut Save, what: &str) -> Result<(), (&'static str, &'static str)> {
    let (k, id, price) = if let Some(dex) = what.strip_prefix("zr:") {
        if s.0["owned"][dex].is_null() {
            return Err(("", ""));
        }
        if on(&s.0["pz"][dex]) {
            return Err(("Ese Pokémon ya lleva la Pulsera Z.", "That Pokémon already has the Z-Ring."));
        }
        ("pz", dex.to_string(), RING_PRICE)
    } else if let Some(t) = what.strip_prefix("z:") {
        if !Z_NAME.iter().any(|z| z.0 == t) {
            return Err(("", ""));
        }
        if z_has(s, t) {
            return Err(("Ya tienes ese Cristal Z.", "You already have that Z-Crystal."));
        }
        ("zc", t.to_string(), Z_PRICE)
    } else {
        return Err(("", ""));
    };
    if s.coins() < price {
        return Err(("No tienes Pokémonedas suficientes.", "You don't have enough PokéCoins."));
    }
    s.0["coins"] = json!(s.coins() - price);
    if !s.0[k].is_object() {
        s.0[k] = json!({});
    }
    s.0[k][id] = json!(now_ms());
    Ok(())
}

// ---------------- megaevolución (shop.js) ----------------

/// ¿Tienes el Mega-Aro? Es el premio del logro de la primera grieta.
pub fn aro_has(s: &Save) -> bool {
    !s.0["ach"]["rift1"].is_null() && s.0["ach"]["rift1"] != json!(false)
}
fn stamp(s: &Save, k: &str, id: u32) -> f64 {
    s.0[k][id.to_string()].as_f64().unwrap_or(0.0)
}
pub fn stone_has(s: &Save, id: u32) -> bool {
    let v = &s.0["mst"][id.to_string()];
    !v.is_null() && *v != json!(false) && *v != json!(0)
}
/// ¿Tienes su versión con mega (gacha)? Una piedra comprada antes también cuenta.
pub fn mega_open(s: &Save, id: u32) -> bool {
    let v = &s.0["mop"][id.to_string()];
    (!v.is_null() && *v != json!(false) && *v != json!(0)) || stone_has(s, id)
}
/// Las megas que puede usar en la partida: piedra comprada y Mega-Aro, la última comprada primero.
pub fn mega_worn(s: &Save, d: &Datos, dex: u32) -> Vec<u32> {
    if !aro_has(s) {
        return vec![];
    }
    let mut l: Vec<u32> = d.mega_ids(dex).iter().copied().filter(|&id| stone_has(s, id)).collect();
    l.sort_by(|&a, &b| stamp(s, "mst", b).partial_cmp(&stamp(s, "mst", a)).unwrap_or(std::cmp::Ordering::Equal).then(a.cmp(&b)));
    l
}
/// Precio de la megapiedra: 10 000 legendarios y 5★, 7 500 los 4★, 5 000 el resto.
pub fn stone_price(d: &Datos, id: u32) -> u32 {
    match d.mega(id).and_then(|m| d.poke(m.dex)) {
        Some(p) if !p.leg && p.rarity < 5 => {
            if p.rarity == 4 {
                7500
            } else {
                5000
            }
        }
        _ => 10000,
    }
}
/// Comprar una megapiedra. Err con el motivo (es, en).
pub fn buy_stone(s: &mut Save, d: &Datos, id: u32) -> Result<(), (&'static str, &'static str)> {
    let Some(m) = d.mega(id) else { return Err(("", "")) };
    if s.0["owned"][m.dex.to_string()].is_null() {
        return Err(("", ""));
    }
    if stone_has(s, id) {
        return Err(("Ya tienes esa megapiedra.", "You already have that Mega Stone."));
    }
    if !mega_open(s, id) {
        return Err(("Antes necesitas su versión con mega: sale en el gacha.", "First you need its Mega version: it comes from the gacha."));
    }
    if !aro_has(s) {
        return Err(("Antes necesitas el Mega-Aro: gana tu primera grieta.", "First you need the Mega Ring: win your first rift."));
    }
    let price = stone_price(d, id);
    if s.coins() < price {
        return Err(("No tienes Pokémonedas suficientes.", "You don't have enough PokéCoins."));
    }
    s.0["coins"] = json!(s.coins() - price);
    if !s.0["mst"].is_object() {
        s.0["mst"] = json!({});
    }
    s.0["mst"][id.to_string()] = json!(now_ms());
    Ok(())
}

/// Menta: pone la naturaleza elegida (se gasta una).
pub fn use_mint(s: &mut Save, dex: u32, nat: &str) -> bool {
    if count(s, "mint") == 0 || crate::mons::nature_by(nat).is_none() {
        return false;
    }
    add(s, "bag", "mint", -1);
    if !s.0["pnat"].is_object() {
        s.0["pnat"] = json!({});
    }
    s.0["pnat"][dex.to_string()] = json!([nat, now_ms()]);
    true
}

/// Huecos de habilidad a los que se puede cambiar (abilityChoices; la oculta, sólo con la Cápsula Oculta).
pub fn ability_choices(s: &Save, d: &Datos, dex: u32, hidden: bool) -> Vec<usize> {
    let Some(l) = d.dex_abil.get(&dex) else { return vec![] };
    let cur = s.ability_of(d, dex, false);
    let cur_slot = (0..3).find(|&i| l[i] == cur).unwrap_or(0);
    (0..3).filter(|&i| !l[i].is_empty() && i != cur_slot && (i < 2 || hidden) && !(i == 1 && l[1] == l[0])).collect()
}
/// Cápsula: cambia al hueco elegido (se gasta la cápsula que toque).
pub fn use_capsule(s: &mut Save, d: &Datos, dex: u32, slot: usize, hidden: bool) -> bool {
    let item = if hidden { "caph" } else { "cap" };
    if count(s, item) == 0 || !ability_choices(s, d, dex, hidden).contains(&slot) {
        return false;
    }
    add(s, "bag", item, -1);
    if !s.0["pabil"].is_object() {
        s.0["pabil"] = json!({});
    }
    s.0["pabil"][dex.to_string()] = json!([slot, now_ms()]);
    true
}

/// Enseña una MT de la Mochila (se gasta).
pub fn teach(s: &mut Save, d: &Datos, dex: u32, id: &str) -> bool {
    if tm_count(s, id) == 0 || !learnable(s, d, dex).iter().any(|x| x == id) {
        return false;
    }
    add(s, "tms", id, -1);
    let mut t = taught(s, d, dex);
    t.push(id.to_string());
    if !s.0["ptm"].is_object() {
        s.0["ptm"] = json!({});
    }
    s.0["ptm"][dex.to_string()] = json!(t);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::datos;

    #[test]
    fn megapiedra_y_version_con_mega_del_gacha() {
        let d = datos::real();
        let mut s = Save::new("");
        s.0["coins"] = json!(20000);
        assert_eq!(stone_price(&d, 10033), 7500, "Venusaur 4★");
        assert_eq!(stone_price(&d, 10043), 10000, "Mewtwo");
        assert!(buy_stone(&mut s, &d, 10034).is_err(), "sin Charizard");
        s.0["owned"]["6"] = json!({ "at": 1 });
        assert_eq!(buy_stone(&mut s, &d, 10034).unwrap_err().0, "Antes necesitas su versión con mega: sale en el gacha.");
        // El gacha: segura a las 1500 tiradas en Kanto, sólo las de Charizard (lo tiene).
        let g = crate::gacha::Gacha::new(&d);
        assert_eq!(crate::gacha::Gacha::mega_pool(&s, &d, 1), vec![10034, 10035]);
        s.0["pityM"] = json!({ "1": 1499 });
        s.add_tickets(1, 0);
        let mut rng = crate::sim::Rng::new(5);
        let r = g.pull(&mut s, &d, &mut rng, 1, 1, false).unwrap();
        assert_eq!((r[0].rarity, r[0].dex), (6, 6));
        let id = r[0].mega;
        assert!(mega_open(&s, id));
        assert_eq!(crate::gacha::Gacha::mega_pool(&s, &d, 1).len(), 1);
        assert_eq!(buy_stone(&mut s, &d, id).unwrap_err().1, "First you need the Mega Ring: win your first rift.");
        s.0["ach"]["rift1"] = json!(1);
        assert!(buy_stone(&mut s, &d, id).is_ok());
        assert_eq!(s.coins(), 20000 - 7500);
        assert_eq!(mega_worn(&s, &d, 6), vec![id]);
        assert!(buy_stone(&mut s, &d, id).is_err(), "ya la tiene");
    }

    #[test]
    fn tienda_y_mochila() {
        let d = datos::real();
        let mut s = Save::new("");
        s.0["coins"] = json!(20000);
        let t = 1797076800; // 12-12-2026 12:00 UTC
        let l = daily_tms(&s, &d, t);
        assert_eq!(l.len(), DAILY);
        assert_eq!(l, daily_tms(&s, &d, t), "igual todo el día");
        // Las mismas que la web ese día (node, dailyTms sin compañero).
        assert_eq!(l.join(","), "solar-beam,psychic,thunderbolt,energy-ball,sand-tomb,ice-beam,toxic,will-o-wisp");
        // Menta.
        assert!(!use_mint(&mut s, 6, "adamant"), "sin menta");
        assert!(buy(&mut s, &d, "mint"));
        assert_eq!(s.coins(), 20000 - 1500);
        assert!(use_mint(&mut s, 6, "adamant"));
        assert_eq!(s.nature_of(6).0, "adamant");
        // Cápsula: a otro hueco de los suyos.
        assert!(buy(&mut s, &d, "caph"));
        let ch = ability_choices(&s, &d, 6, true);
        assert!(!ch.is_empty());
        assert!(use_capsule(&mut s, &d, 6, ch[0], true));
        assert_eq!(s.ability_of(&d, 6, false), d.dex_abil[&6][ch[0]]);
        // MT: una que pueda aprender Charizard.
        let mt = learnable(&s, &d, 6)[0].clone();
        assert!(buy(&mut s, &d, &format!("tm:{mt}")));
        assert!(teach(&mut s, &d, 6, &mt));
        assert_eq!(taught(&s, &d, 6), vec![mt.clone()]);
        assert!(!learnable(&s, &d, 6).contains(&mt));
        assert_eq!(tm_count(&s, &mt), 0);
    }
}
