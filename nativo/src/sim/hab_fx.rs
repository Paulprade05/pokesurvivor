//! Lo que hace cada habilidad (data/ability-fx.js FX), traducida una a una.
//! Los colores de la web van como el tipo de su color (para los destellos).

use super::ataques::Cast;
use super::habilidad::{Eff, Fx};
use super::World;

// ---------------- ayudas ----------------
/// Físico 'p', especial 's' o nada.
pub(super) fn cls(c: &Cast) -> char {
    match c.cat.as_str() {
        "physical" => 'p',
        "special" => 's',
        _ => ' ',
    }
}
/// Cuerpo a cuerpo o embestida.
pub(super) fn close(c: &Cast) -> bool {
    c.kind == "melee" || c.kind == "dash"
}
pub(super) fn is_type(c: &Cast, ts: &[&str]) -> bool {
    ts.contains(&c.typ.as_str())
}
pub(super) fn own_type(w: &World, c: &Cast) -> bool {
    w.player.types.iter().any(|t| *t == c.typ)
}
pub(super) fn re(c: &Cast, parts: &[&str]) -> bool {
    parts.iter().any(|p| c.id.contains(p))
}
pub(super) fn e_boss(w: &World, ei: Option<usize>) -> bool {
    ei.is_some_and(|i| w.enemies[i].boss)
}
pub(super) fn e_poison(w: &World, ei: Option<usize>) -> bool {
    ei.is_some_and(|i| w.enemies[i].st.poison > 0.0)
}
pub(super) fn e_hp_k(w: &World, ei: Option<usize>) -> Option<f32> {
    ei.map(|i| w.enemies[i].hp / w.enemies[i].hp_max.max(1.0))
}
pub(super) fn e_has_type(w: &World, ei: Option<usize>, t: &str) -> bool {
    ei.is_some_and(|i| w.enemies[i].types.iter().any(|x| x == t))
}
pub(super) fn e_dist2(w: &World, ei: Option<usize>) -> f32 {
    ei.map(|i| {
        let d = w.enemies[i].pos.sub(w.player.pos);
        d.x * d.x + d.y * d.y
    })
    .unwrap_or(1e18)
}
pub(super) fn wx_is(w: &World, k: &str) -> bool {
    w.wx() == Some(k)
}

macro_rules! fx {
    ($($k:ident : $v:expr),* $(,)?) => {{
        #[allow(unused_mut)]
        let mut f = Fx::new();
        $( fx!(@set f, $k, $v); )*
        f
    }};
    (@set $f:ident, out, $v:expr) => { $f.out = Some(Box::new($v)); };
    (@set $f:ident, in_mul, $v:expr) => { $f.in_mul = Some(Box::new($v)); };
    (@set $f:ident, dodge, $v:expr) => { $f.dodge = Some(Box::new($v)); };
    (@set $f:ident, tick, $v:expr) => { $f.tick = Some(Box::new($v)); };
    (@set $f:ident, start, $v:expr) => { $f.start = Some(Box::new($v)); };
    (@set $f:ident, hit, $v:expr) => { $f.hit = Some(Box::new($v)); };
    (@set $f:ident, kill, $v:expr) => { $f.kill = Some(Box::new($v)); };
    (@set $f:ident, contact, $v:expr) => { $f.contact = Some(Box::new($v)); };
    (@set $f:ident, hurt, $v:expr) => { $f.hurt = Some(Box::new($v)); };
    (@set $f:ident, taken, $v:expr) => { $f.taken = Some(Box::new($v)); };
    (@set $f:ident, fall, $v:expr) => { $f.fall = Some(Box::new($v)); };
    (@set $f:ident, speed, $v:expr) => { $f.speed = Some(Box::new($v)); };
    (@set $f:ident, mon, $v:expr) => { $f.mon = Some(Box::new($v)); };
    (@set $f:ident, $k:ident, $v:expr) => { $f.$k = $v; };
}
pub(super) use fx;

// ---------------- plantillas ----------------
/// Espesura, Mar Llamas, Torrente, Enjambre: su tipo pega más (mucho más con poca vida) y con poca vida, onda cada 6 s.
pub(super) fn pinch(typ: &'static str, f: Eff, k: f32, k_low: f32) -> Fx {
    fx! {
        out: move |w: &World, c: &Cast, _| if c.typ == typ { 1.0 + if w.half() { k_low } else { k } / 100.0 } else { 1.06 },
        tick: move |w: &mut World| {
            if w.half() && w.every("pinch", 6.0) > 0 {
                w.nova(130.0, 3.0, typ, f, 140.0);
            }
        },
    }
}
pub(super) fn boost(typ: &'static str, k: f32) -> Fx {
    fx! { out: move |_: &World, c: &Cast, _| if c.typ == typ { 1.0 + k / 100.0 } else { 1.0 } }
}
pub(super) fn rush(wk: &'static str) -> Fx {
    fx! { speed: move |w: &World| if wx_is(w, wk) { 1.4 } else { 1.08 } }
}
pub(super) fn wheal(wk: &'static str) -> Fx {
    fx! { tick: move |w: &mut World| { let k = if wx_is(w, wk) { 0.02 } else { 0.006 }; w.ab_heal(k * super::DT); } }
}
pub(super) fn veil(wk: &'static str) -> Fx {
    fx! { dodge: move |w: &World, _: &str, _| if wx_is(w, wk) { 0.25 } else { 0.07 } }
}
pub(super) fn summon(wk: &'static str) -> Fx {
    fx! { summon: wk }
}
pub(super) fn absorb(typ: &'static str) -> Fx {
    fx! { absorb: typ }
}
pub(super) fn steady() -> Fx {
    fx! { steady: true }
}
/// Contacto: recibe un 12 % menos cuerpo a cuerpo y quien le toca lo paga.
pub(super) fn contact(f: impl Fn(&mut World, usize) + 'static) -> Fx {
    fx! { contact: f, in_mul: |w: &mut World, _: &str, _, _| if w.ab_touch() { 0.88 } else { 1.0 } }
}
pub(super) fn dmg_back(w: &World) -> f32 {
    20.0 + w.player.level as f32 * 6.0
}
/// Escudos que paran un golpe entero cada `sec` s (only: sólo los físicos).
pub(super) fn guard(sec: f32, only: char, then: Option<fn(&mut World)>) -> Fx {
    fx! {
        in_mul: move |w: &mut World, _: &str, c: char, _| {
            if only != ' ' && c != only {
                return 1.0;
            }
            if w.ago("blockAt") < sec {
                return 1.0;
            }
            w.now_mark("blockAt");
            if let Some(t) = then {
                t(w);
            }
            0.0
        },
    }
}
pub(super) fn ranged(k: f32) -> Fx {
    fx! { in_mul: move |w: &mut World, _: &str, _, _| if w.ab_touch() { 1.0 } else { k } }
}
pub(super) fn magnet(k: f32) -> Fx {
    fx! { start: move |w: &mut World| w.player.magnet *= k }
}
pub(super) fn regen(k: f32) -> Fx {
    fx! { regen_k: k }
}
/// Una baya cada `sec` s que se come en cuanto le falta vida: cura k.
pub(super) fn berry(sec: f32, k: f32) -> Fx {
    fx! {
        tick: move |w: &mut World| {
            let t = (w.sget("berryT") + super::DT).min(sec);
            w.sset("berryT", t);
            if t >= sec && w.player.hp < w.player.hp_max * 0.99 {
                w.sset("berryT", 0.0);
                w.ab_heal(k);
            }
        },
    }
}
/// Al recibir un golpe, +amount de stat durante dur s (hasta max veces).
pub(super) fn on_hurt(stat: &'static str, amount: f32, dur: f32, max: u32, cond: Option<fn(&World, &str, char) -> bool>) -> Fx {
    fx! {
        hurt: move |w: &mut World, t: &str, c: char, _| {
            if cond.is_none_or(|f| f(w, t, c)) {
                w.player.add_buff(stat, amount, dur, max, "ab");
            }
        },
    }
}
/// Fusiona dos Fx: lo de `b` pisa a lo de `a` (Object.assign).
pub(super) fn with(a: Fx, b: Fx) -> Fx {
    Fx {
        out: b.out.or(a.out),
        in_mul: b.in_mul.or(a.in_mul),
        dodge: b.dodge.or(a.dodge),
        tick: b.tick.or(a.tick),
        start: b.start.or(a.start),
        hit: b.hit.or(a.hit),
        kill: b.kill.or(a.kill),
        contact: b.contact.or(a.contact),
        hurt: b.hurt.or(a.hurt),
        taken: b.taken.or(a.taken),
        fall: b.fall.or(a.fall),
        speed: b.speed.or(a.speed),
        mon: b.mon.or(a.mon),
        regen_k: if b.regen_k != 0.0 { b.regen_k } else { a.regen_k },
        hp_mul: if b.hp_mul != 1.0 { b.hp_mul } else { a.hp_mul },
        cd_mul: if b.cd_mul != 1.0 { b.cd_mul } else { a.cd_mul },
        heal_mul: if b.heal_mul != 1.0 { b.heal_mul } else { a.heal_mul },
        status_cd: if b.status_cd != 1.0 { b.status_cd } else { a.status_cd },
        crit_mul: if b.crit_mul != 0.0 { b.crit_mul } else { a.crit_mul },
        absorb: if !b.absorb.is_empty() { b.absorb } else { a.absorb },
        summon: if !b.summon.is_empty() { b.summon } else { a.summon },
        steady: a.steady || b.steady,
        levitate: a.levitate || b.levitate,
        lava_proof: a.lava_proof || b.lava_proof,
        trap_proof: a.trap_proof || b.trap_proof,
        damp: a.damp || b.damp,
        sheer: a.sheer || b.sheer,
        serene: a.serene || b.serene,
        touch_poison: a.touch_poison || b.touch_poison,
        sturdy: a.sturdy || b.sturdy,
        generic: false,
    }
}
pub(super) fn crit_up(w: &mut World, chance: f32, dmg: f32) {
    w.player.crit0 += chance;
    w.player.crit_d0 += dmg;
}
pub(super) fn all_out(k: f32) -> impl Fn(&World, &Cast, Option<usize>) -> f32 {
    move |_, _, _| k
}
pub(super) fn all_in(k: f32) -> impl Fn(&mut World, &str, char, Option<usize>) -> f32 {
    move |_, _, _, _| k
}

/// Pasiva genérica (por si una habilidad aún no tiene efecto): +8 % con los movimientos de su tipo principal.
fn generic(types: &[String]) -> Fx {
    let t = types.first().cloned().unwrap_or_default();
    let mut f = fx! { out: move |_: &World, c: &Cast, _| if c.typ == t { 1.08 } else { 1.0 } };
    f.generic = true;
    f
}

/// Efecto de la habilidad `id` (nunca vacío).
pub fn of(id: &str, types: &[String]) -> Fx {
    fx_a(id).or_else(|| fx_b(id)).unwrap_or_else(|| generic(types))
}

/// Más daño, velocidad y climas (ability-fx.js: hasta «climas»).
fn fx_a(id: &str) -> Option<Fx> {
    Some(match id {
        "overgrow" => pinch("grass", Eff::Slow(0.45, 2.0), 12.0, 35.0),
        "blaze" => pinch("fire", Eff::Burn(2.0), 12.0, 35.0),
        "torrent" => pinch("water", Eff::Slow(0.3, 1.5), 12.0, 35.0),
        "swarm" => pinch("bug", Eff::Poison(1.0), 18.0, 45.0),
        "steely-spirit" => boost("steel", 25.0),
        "grassy-surge" => fx! { out: |_: &World, c: &Cast, _| if c.typ == "grass" { 1.12 } else { 1.0 }, regen_k: 0.005 },
        "electric-surge" => fx! {
            out: |_: &World, c: &Cast, _| if c.typ == "electric" { 1.12 } else { 1.0 },
            tick: |w: &mut World| { if !w.ab_live() { return; } for _ in 0..w.every("esurge", 1.5) { w.zap(1, 150.0, 1.2, "electric", Eff::Slow(0.4, 1.0), false); } },
        },
        "psychic-surge" => fx! {
            out: |_: &World, c: &Cast, _| if c.typ == "psychic" { 1.12 } else { 1.0 },
            tick: |w: &mut World| { w.aura("psurge", 0.5, 110.0, 0.0, Eff::Slow(0.25, 0.7), 0.0); w.aura("psurgeD", 1.0, 110.0, 0.5, Eff::None, 0.0); },
        },
        "misty-surge" => fx! { in_mul: |_: &mut World, t: &str, _, _| if t == "dragon" { 0.5 } else { 0.9 } },
        "rock-head" => fx! {
            in_mul: |w: &mut World, _: &str, _, _| if w.ab_touch() { 0.85 } else { 1.0 },
            hit: |w: &mut World, ei: usize, c: &Cast| { if close(c) && w.rng.next_f32() < 0.25 { w.eff(ei, Eff::Stun(0.35)); } },
        },
        "wonder-skin" => fx! { dodge: |w: &World, _: &str, _| if w.ab_touch() { 0.0 } else { 0.22 } },
        "steelworker" => fx! { in_mul: all_in(0.92), out: |_: &World, c: &Cast, _| if c.typ == "steel" { 1.15 } else { 1.0 } },
        "water-bubble" => fx! {
            out: |_: &World, c: &Cast, _| if c.typ == "water" { 1.12 } else { 1.0 },
            in_mul: |_: &mut World, t: &str, _, _| if t == "fire" { 0.5 } else { 1.0 },
        },
        "technician" => fx! { out: |w: &World, c: &Cast, _| if w.datos.mv(&c.id).map(|m| m.dmg).unwrap_or(c.st.dmg) <= 12.0 { 1.4 } else { 1.0 } },
        "huge-power" | "pure-power" => fx! { mon: |s: &mut [f32; 4]| s[0] = s[0].max(s[1]) * 1.2 },
        "hustle" => fx! { out: |w: &World, c: &Cast, _| if cls(c) != 'p' { 1.0 } else if w.ab_roll() < 1.0 / 8.0 { 0.4 } else { 1.3 } },
        "guts" => fx! { out: |w: &World, c: &Cast, _| if cls(c) == 'p' { if w.half() { 1.4 } else { 1.12 } } else { 1.0 } },
        "toxic-boost" => fx! {
            out: |w: &World, _: &Cast, e| if e_poison(w, e) { 1.3 } else { 1.08 },
            hit: |w: &mut World, ei: usize, _: &Cast| { if w.rng.next_f32() < 1.0 / 3.0 { w.eff(ei, Eff::Poison(1.0)); } },
        },
        "flare-boost" => fx! {
            out: |w: &World, c: &Cast, _| if w.half() && cls(c) == 's' { 1.4 } else { 1.1 },
            hit: |w: &mut World, ei: usize, _: &Cast| { if w.half() { w.eff(ei, Eff::Burn(1.0)); } },
        },
        "adaptability" => fx! { out: |w: &World, c: &Cast, _| if own_type(w, c) { 1.25 } else { 1.0 } },
        "stalwart" => with(steady(), fx! { out: |w: &World, c: &Cast, _| if own_type(w, c) { 1.15 } else { 1.0 } }),
        "protean" | "libero" => fx! { out: |w: &World, c: &Cast, _| if own_type(w, c) { 1.06 } else { 1.22 } },
        "quark-drive" => fx! {
            tick: |w: &mut World| { if w.ago("quark") >= 20.0 { w.now_mark("quark"); let p = w.player.pos; w.fx(super::ataques::FxKind::Ring { r0: 12.0, r: 90.0 }, p, 0.4, "electric"); } },
            out: |w: &World, _: &Cast, _| if w.ago("quark") < 6.0 { 1.35 } else { 1.0 },
            speed: |w: &World| if w.ago("quark") < 6.0 { 1.2 } else { 1.0 },
        },
        "power-spot" => fx! { out: |w: &World, _: &Cast, e| if e_dist2(w, e) < 150.0 * 150.0 { 1.16 } else { 1.0 } },
        "sheer-force" => fx! { out: |_: &World, c: &Cast, _| if c.st.burn > 0.0 || c.st.poison > 0.0 || c.st.slow > 0.0 || c.st.knock > 0.0 { 1.2 } else { 1.0 }, sheer: true },
        "serene-grace" => fx! { serene: true, start: |w: &mut World| crit_up(w, 0.12, 0.3) },
        "tough-claws" => fx! { out: |_: &World, c: &Cast, _| if close(c) { 1.35 } else if cls(c) == 'p' { 1.1 } else { 1.0 } },
        "reckless" => fx! { out: |_: &World, c: &Cast, _| if c.kind == "dash" { 1.4 } else if cls(c) == 'p' { 1.12 } else { 1.0 } },
        "iron-fist" => fx! { out: |_: &World, c: &Cast, _| if re(c, &["punch", "uppercut"]) || c.kind == "melee" { 1.2 } else if cls(c) == 'p' { 1.08 } else { 1.0 } },
        "strong-jaw" => fx! { out: |_: &World, c: &Cast, _| if re(c, &["bite", "fang", "crunch", "jaw"]) { 1.4 } else if cls(c) == 'p' { 1.12 } else { 1.0 } },
        "sharpness" => fx! {
            out: |_: &World, c: &Cast, _| {
                let cut = c.id.starts_with("cut") || c.id.contains("-cut") || re(c, &["slash", "blade", "razor", "scissor", "sword", "cross-poison", "leaf-blade"]);
                if cut { 1.4 } else if cls(c) == 'p' { 1.12 } else { 1.0 }
            },
        },
        "mega-launcher" => fx! { out: |_: &World, c: &Cast, _| if re(c, &["pulse", "aura-sphere"]) { 1.4 } else if close(c) { 1.0 } else { 1.15 } },
        "punk-rock" => fx! { out: |_: &World, c: &Cast, _| if re(c, &["voice", "buzz", "boom", "noise", "sing", "song", "echo", "uproar", "snarl"]) { 1.4 } else if cls(c) == 's' { 1.12 } else { 1.0 } },
        "liquid-voice" => fx! { out: |_: &World, c: &Cast, _| if c.typ == "water" || re(c, &["voice", "buzz", "noise", "sing", "song", "echo"]) { 1.15 } else { 1.0 } },
        "tinted-lens" => fx! { out: |w: &World, c: &Cast, e| { let k = w.mult_vs(&c.typ, e); if k < 1.0 && k > 0.0 { (1.0 / k).min(1.0 / 0.6) } else { 1.0 } } },
        "scrappy" => fx! {
            out: |w: &World, c: &Cast, e| {
                if c.typ != "normal" && c.typ != "fighting" { return 1.0; }
                1.1 * if e_has_type(w, e, "ghost") { (1.0 / w.mult_vs(&c.typ, e).max(0.3)).min(2.0) } else { 1.0 }
            },
        },
        "sand-force" => fx! { out: |w: &World, c: &Cast, _| if is_type(c, &["rock", "ground", "steel"]) { if wx_is(w, "sand") { 1.35 } else { 1.12 } } else { 1.0 } },
        "solar-power" => fx! {
            out: |w: &World, c: &Cast, _| if cls(c) == 's' { if wx_is(w, "sun") { 1.45 } else { 1.12 } } else { 1.0 },
            tick: |w: &mut World| { if wx_is(w, "sun") && w.player.hp > w.player.hp_max * 0.1 { w.player.hp -= w.player.hp_max * 0.003 * super::DT; } },
        },
        "protosynthesis" => fx! {
            tick: |w: &mut World| { if w.ago("proto") >= 25.0 { w.now_mark("proto"); } },
            out: |w: &World, _: &Cast, _| if wx_is(w, "sun") || w.ago("proto") < 8.0 { 1.3 } else { 1.0 },
            in_mul: |w: &mut World, _: &str, _, _| if wx_is(w, "sun") || w.ago("proto") < 8.0 { 0.85 } else { 1.0 },
        },
        "flower-gift" => fx! {
            out: |w: &World, _: &Cast, _| if wx_is(w, "sun") { 1.25 } else { 1.08 },
            in_mul: |w: &mut World, _: &str, _, _| if wx_is(w, "sun") { 0.88 } else { 0.96 },
        },
        "forecast" => fx! { out: |w: &World, _: &Cast, _| if w.wx().is_some() { 1.35 } else { 1.1 } },
        "sniper" => fx! { crit_mul: 2.2, start: |w: &mut World| crit_up(w, 0.05, 0.0) },
        "super-luck" => fx! { start: |w: &mut World| crit_up(w, 0.15, 0.3) },
        "compound-eyes" => fx! { start: |w: &mut World| crit_up(w, 0.22, 0.0) },
        "keen-eye" => fx! { out: |_: &World, c: &Cast, _| if close(c) { 1.0 } else { 1.1 }, start: |w: &mut World| crit_up(w, 0.1, 0.0) },
        "moxie" => fx! { kill: |w: &mut World, _| w.sadd("moxie", 0.005, 0.18), out: |w: &World, _: &Cast, _| 1.0 + w.sget("moxie") },
        "beast-boost" => fx! {
            kill: |w: &mut World, _| w.now_mark("beast"),
            out: |w: &World, _: &Cast, _| if w.ago("beast") < 1.5 { 1.08 } else { 1.0 },
            speed: |w: &World| if w.ago("beast") < 1.5 { 1.08 } else { 1.0 },
        },
        "supreme-overlord" => fx! {
            kill: |w: &mut World, ei| { if w.enemies[ei].boss { w.sadd("lordK", 0.08, 1e9); } w.sadd("lordN", 0.003, 0.12); },
            out: |w: &World, _: &Cast, _| 1.0 + w.sget("lordN") + w.sget("lordK"),
        },
        "receiver" => fx! {
            kill: |w: &mut World, _| { w.sadd("recN", 1.0, 1e9); if w.sget("recN") >= 20.0 { w.sset("recN", 0.0); w.now_mark("rec"); } },
            out: |w: &World, _: &Cast, _| if w.ago("rec") < 10.0 { 1.3 } else { 1.0 },
        },
        "mycelium-might" => fx! { out: |w: &World, _: &Cast, e| if e_poison(w, e) { 1.25 } else { 1.1 } },
        "rocky-payload" => boost("rock", 20.0),
        "parental-bond" => fx! { out: all_out(1.2) },
        "piercing-drill" => fx! { out: |_: &World, c: &Cast, _| if close(c) { 1.25 } else { 1.12 } },
        "eelevate" => fx! { levitate: true, kill: |w: &mut World, _| w.sadd("eelK", 0.005, 0.15), out: |w: &World, _: &Cast, _| 1.0 + w.sget("eelK") },
        "merciless" => fx! { out: |w: &World, _: &Cast, e| if e_poison(w, e) || e_hp_k(w, e).is_some_and(|k| k < 0.5) { 1.35 } else { 1.0 } },
        "analytic" => fx! { out: |w: &World, _: &Cast, e| if e_hp_k(w, e).is_some_and(|k| k < 0.5) { 1.35 } else { 1.0 } },
        "stakeout" => fx! { out: |w: &World, _: &Cast, e| if e_hp_k(w, e).is_some_and(|k| k >= 0.99) { 1.4 } else { 1.0 } },
        "mold-breaker" => fx! { out: |w: &World, _: &Cast, e| if e_boss(w, e) { 1.35 } else { 1.1 } },
        "infiltrator" => fx! { out: all_out(1.12), hit: |w: &mut World, ei: usize, _: &Cast| w.break_shield(ei) },
        "rivalry" => fx! { out: |w: &World, _: &Cast, e| if e.is_some_and(|i| w.enemies[i].types.iter().any(|t| w.player.types.contains(t))) { 1.3 } else { 1.1 } },
        "justified" => fx! {
            hurt: |w: &mut World, t: &str, _, _| { if t == "dark" { w.now_mark("just"); } },
            out: |w: &World, _: &Cast, e| (if e_has_type(w, e, "dark") { 1.4 } else { 1.1 }) * if w.ago("just") < 8.0 { 1.25 } else { 1.0 },
        },
        "plus" => fx! { hurt: |w: &mut World, _: &str, _, _| w.player.add_buff("satk", 0.1, 12.0, 5, "ab") },
        "minus" => fx! { out: all_out(1.12), hit: |w: &mut World, ei: usize, c: &Cast| { if cls(c) == 's' { w.eff(ei, Eff::Slow(0.25, 1.2)); } } },
        "hyper-cutter" => fx! { out: |_: &World, c: &Cast, _| if cls(c) == 'p' { 1.16 } else { 1.0 } },
        "download" => fx! {
            out: |w: &World, c: &Cast, e| {
                let Some(p) = e.and_then(|i| w.datos.poke(w.enemies[i].dex)) else { return 1.05 };
                if p.df <= 0.0 || p.sd <= 0.0 { return 1.05; }
                let k = cls(c);
                if (k == 's' && p.sd < p.df) || (k == 'p' && p.df < p.sd) { 1.22 } else { 1.0 }
            },
        },
        "no-guard" => fx! { out: all_out(1.2), in_mul: all_in(1.05) },
        "skill-link" => fx! { out: |_: &World, c: &Cast, _| if c.st.count.max(1.0) >= 2.0 || c.st.bounce > 0.0 { 1.25 } else { 1.1 } },
        "long-reach" => fx! { in_mul: |w: &mut World, _: &str, _, _| if w.ab_touch() { 0.85 } else { 1.0 } },
        "normalize" => fx! { out: |_: &World, c: &Cast, _| if c.typ == "normal" { 1.2 } else { 1.0 } },
        "refrigerate" => fx! { out: |_: &World, c: &Cast, _| if is_type(c, &["normal", "ice"]) { 1.2 } else { 1.1 } },
        "pixilate" => fx! { out: |_: &World, c: &Cast, _| if is_type(c, &["normal", "fairy"]) { 1.15 } else { 1.0 } },
        "corrosion" => fx! {
            out: |w: &World, c: &Cast, e| {
                let Some(i) = e else { return 1.0 };
                let t = &w.enemies[i].types;
                if c.typ != "poison" || !(t.iter().any(|x| x == "steel" || x == "poison")) { return 1.0; }
                let rest: Vec<String> = t.iter().filter(|x| *x != "steel" && *x != "poison").cloned().collect();
                w.datos.type_mult("poison", &rest) / w.datos.type_mult("poison", t).max(0.3)
            },
            hit: |w: &mut World, ei: usize, _: &Cast| { if w.rng.next_f32() < 0.3 { w.eff(ei, Eff::Poison(1.0)); } },
        },
        "toxic-chain" => fx! { hit: |w: &mut World, ei: usize, _: &Cast| { if w.rng.next_f32() < 1.0 / 3.0 { w.eff(ei, Eff::Poison(1.0)); } } },
        "poison-touch" => fx! { touch_poison: true },
        "magician" => fx! { out: all_out(1.1), kill: |w: &mut World, ei| { if w.rng.next_f32() < 1.0 / 8.0 { let p = w.enemies[ei].pos; w.drop_coin(p, 1); } } },
        "simple" => fx! { out: all_out(1.08), speed: |_: &World| 1.08 },
        "trace" => fx! {
            hurt: |w: &mut World, t: &str, _, _| { if !t.is_empty() { w.ab.t.insert("traceT", t.to_string()); } w.now_mark("trace"); },
            out: |w: &World, c: &Cast, _| if w.ago("trace") < 6.0 { if w.ab.t.get("traceT") == Some(&c.typ) { 1.35 } else { 1.15 } } else { 1.0 },
        },
        "commander" => fx! {
            out: |w: &World, _: &Cast, e| w.marked(e),
            tick: |w: &mut World| {
                if !w.ab_live() || w.every("cmd", 8.0) == 0 { return; }
                let mut l = w.ab_foes(w.player.pos, 260.0);
                l.sort_by(|a, b| { let (x, y) = (&w.enemies[*a], &w.enemies[*b]); (y.boss as u8).cmp(&(x.boss as u8)).then(y.hp_max.total_cmp(&x.hp_max)) });
                if let Some(&t) = l.first() { w.mark(t, 1.4, 5.0); }
                w.nova(130.0, 3.0, "water", Eff::None, 220.0);
            },
        },
        "thermal-exchange" => fx! {
            in_mul: |_: &mut World, t: &str, _, _| if t == "fire" { 0.5 } else { 1.0 },
            out: |_: &World, c: &Cast, _| if cls(c) == 'p' { 1.08 } else { 1.0 },
        },
        "zero-to-hero" => fx! { out: |w: &World, _: &Cast, _| if w.time >= 60.0 { 1.16 } else { 1.0 } },
        // ---------------- velocidad ----------------
        "speed-boost" => fx! {
            tick: |w: &mut World| { let t = w.sget("boostT") + super::DT; w.sset("boostT", t); if t >= 10.0 { w.sset("boostT", 0.0); w.sadd("abSpd", 0.02, 0.12); } },
            speed: |w: &World| 1.0 + w.sget("abSpd"),
        },
        "swift-swim" => rush("rain"),
        "chlorophyll" => rush("sun"),
        "sand-rush" => rush("sand"),
        "slush-rush" => rush("snow"),
        "run-away" => fx! { speed: |w: &World| if w.half() { 1.3 } else { 1.08 } },
        "quick-feet" => with(steady(), fx! { speed: |w: &World| if w.half() { 1.3 } else { 1.08 } }),
        "light-metal" => fx! { speed: |_: &World| 1.12 },
        "propeller-tail" => fx! { speed: |_: &World| 1.1, out: |_: &World, c: &Cast, _| if c.kind == "dash" { 1.25 } else { 1.0 } },
        "dancer" => fx! {
            tick: |w: &mut World| { if w.ab_live() && w.every("dance", 5.0) > 0 { w.now_mark("danceAt"); w.nova(90.0, 0.0, "fairy", Eff::Slow(0.4, 1.5), 140.0); } },
            speed: |w: &World| if w.ago("danceAt") < 2.0 { 1.15 } else { 1.0 },
        },
        "unburden" => fx! { speed: |w: &World| if w.player.items.is_empty() { 1.15 } else { 1.0 } },
        "gale-wings" => fx! {
            speed: |w: &World| if w.near_full() { 1.1 } else { 1.0 },
            out: |w: &World, c: &Cast, _| if c.typ == "flying" && w.near_full() { 1.15 } else { 1.0 },
        },
        "wind-rider" => fx! { speed: |w: &World| if w.wx().is_some() { 1.3 } else { 1.08 } },
        "wimp-out" => fx! {
            speed: |w: &World| if w.half() { 1.35 } else { 1.0 },
            in_mul: |w: &mut World, _: &str, _, _| if w.half() { 0.8 } else { 1.0 },
        },
        "emergency-exit" => fx! {
            tick: |w: &mut World| { if w.half() && w.cool("exit", 40.0) { w.player.iframe = w.player.iframe.max(2.0); } },
            speed: |w: &World| if w.ago("exit") < 5.0 { 1.5 } else { 1.0 },
        },
        "hunger-switch" => fx! {
            tick: |w: &mut World| { let t = w.sget("hungerT") + super::DT; w.sset("hungerT", t); if t >= 10.0 { w.sset("hungerT", 0.0); let h = w.sget("hangry"); w.sset("hangry", 1.0 - h); } },
            out: |w: &World, _: &Cast, _| if w.sget("hangry") > 0.0 { 1.0 } else { 1.15 },
            speed: |w: &World| if w.sget("hangry") > 0.0 { 1.09 } else { 1.0 },
        },
        // ---------------- climas ----------------
        "drought" => with(summon("sun"), fx! { out: |w: &World, c: &Cast, _| if is_type(c, &["ground", "fire"]) && wx_is(w, "sun") { 1.3 } else { 1.0 } }),
        "drizzle" => with(summon("rain"), fx! { out: |_: &World, c: &Cast, _| if c.typ == "water" { 1.2 } else { 1.0 } }),
        "sand-stream" => with(summon("sand"), fx! { tick: |w: &mut World| { if wx_is(w, "sand") { w.aura("sand", 1.0, 130.0, 0.8, Eff::None, 0.0); } } }),
        "snow-warning" => with(summon("snow"), fx! { out: |_: &World, c: &Cast, _| if c.typ == "ice" { 1.2 } else { 1.0 } }),
        "rain-dish" => wheal("rain"),
        "ice-body" => wheal("snow"),
        "sand-veil" => veil("sand"),
        "snow-cloak" => veil("snow"),
        "dry-skin" => with(absorb("water"), fx! { in_mul: |_: &mut World, t: &str, _, _| if t == "fire" { 1.35 } else { 1.0 } }),
        "hydration" => with(steady(), fx! { tick: |w: &mut World| { let k = if wx_is(w, "rain") { 0.02 } else { 0.006 }; w.ab_heal(k * super::DT); } }),
        "leaf-guard" => fx! {
            tick: |w: &mut World| { if wx_is(w, "sun") { w.ps.slow = 0.0; } },
            in_mul: |w: &mut World, _: &str, _, _| if wx_is(w, "sun") { 0.75 } else { 0.93 },
        },
        "cloud-nine" => fx! { in_mul: |w: &mut World, t: &str, _, _| 0.9 / if t.is_empty() { 1.0 } else { w.wx_mult(t).max(1.0) } },
        _ => return None,
    })
}

/// Defensa y lo demás (ability-fx.js: desde «defensa»).
fn fx_b(id: &str) -> Option<Fx> {
    super::hab_fx2::fx(id)
}

