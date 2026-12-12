//! Habilidades, segunda parte (ability-fx.js: defensa, contraataques, golpes recibidos, curas y botín).

use super::ataques::Cast;
use super::hab_fx::*;
use super::habilidad::{Eff, Fx};
use super::{World, DT};

fn src_boss(w: &World, src: Option<usize>) -> bool {
    w.foe_of(src).is_some_and(|i| w.enemies[i].boss)
}
fn touch_in() -> impl Fn(&mut World, &str, char, Option<usize>) -> f32 {
    |w, _, _, _| if w.ab_touch() { 0.88 } else { 1.0 }
}

pub(super) fn fx(id: &str) -> Option<Fx> {
    Some(match id {
        // ---------------- defensa ----------------
        "levitate" => fx! {
            levitate: true,
            in_mul: |_: &mut World, t: &str, _, _| if t == "ground" { 0.3 } else { 1.0 },
            dodge: |w: &World, _: &str, _| if w.ab_touch() { 0.12 } else { 0.0 },
        },
        "thick-fat" => fx! { in_mul: |_: &mut World, t: &str, _, _| if t == "fire" || t == "ice" { 0.5 } else { 0.96 } },
        "heatproof" => fx! { lava_proof: true, in_mul: |_: &mut World, t: &str, _, _| if t == "fire" { 0.5 } else { 1.0 } },
        "water-veil" => fx! { lava_proof: true, in_mul: |_: &mut World, t: &str, _, _| if t == "fire" { 0.5 } else { 0.96 } },
        "magma-armor" => fx! { lava_proof: true, in_mul: |_: &mut World, t: &str, _, _| if t == "water" || t == "ice" { 0.8 } else { 1.0 } },
        "immunity" => fx! { in_mul: |_: &mut World, t: &str, _, _| if t == "poison" { 0.3 } else { 0.94 } },
        "purifying-salt" => with(steady(), fx! { in_mul: |_: &mut World, t: &str, _, _| if t == "ghost" { 0.5 } else { 0.94 } }),
        "water-compaction" => fx! {
            in_mul: |_: &mut World, t: &str, _, _| if t == "water" { 0.65 } else { 1.0 },
            hurt: |w: &mut World, t: &str, _, _| { if t == "water" { w.player.add_buff("def", 0.1, 8.0, 3, "ab"); } },
        },
        "water-absorb" => with(absorb("water"), fx! { regen_k: 0.002 }),
        "storm-drain" => with(absorb("water"), fx! { out: |_: &World, c: &Cast, _| if c.typ == "water" { 1.1 } else { 1.0 } }),
        "volt-absorb" => with(absorb("electric"), fx! { regen_k: 0.003 }),
        "lightning-rod" => with(absorb("electric"), fx! { out: |_: &World, c: &Cast, _| if cls(c) == 's' { 1.12 } else { 1.0 } }),
        "motor-drive" => with(absorb("electric"), fx! { speed: |_: &World| 1.06 }),
        "flash-fire" => with(absorb("fire"), fx! { out: |_: &World, c: &Cast, _| if c.typ == "fire" { 1.15 } else { 1.0 } }),
        "well-baked-body" => absorb("fire"),
        "sap-sipper" => with(absorb("grass"), fx! { in_mul: |w: &mut World, _: &str, _, _| if w.ab_touch() { 0.94 } else { 1.0 } }),
        "earth-eater" => with(absorb("ground"), fx! { regen_k: 0.003 }),
        "multiscale" => fx! { in_mul: |w: &mut World, _: &str, _, _| if w.near_full() { 0.6 } else { 1.0 } },
        "filter" => fx! { in_mul: |w: &mut World, t: &str, _, _| if w.super_eff(t) { 0.7 } else { 0.96 } },
        "solid-rock" => fx! { in_mul: |w: &mut World, t: &str, _, _| if w.super_eff(t) { 0.75 } else { 1.0 } },
        "color-change" => fx! {
            hurt: |w: &mut World, t: &str, _, _| { if !t.is_empty() { w.ab.t.insert("colT", t.to_string()); w.now_mark("col"); } },
            in_mul: |w: &mut World, t: &str, _, _| if !t.is_empty() && w.ab.t.get("colT").is_some_and(|x| x == t) && w.ago("col") < 20.0 { 0.5 } else { 0.92 },
        },
        "fur-coat" => fx! { in_mul: |_: &mut World, _: &str, c: char, _| if c == 'p' { 0.82 } else { 1.0 } },
        "big-pecks" => fx! { in_mul: |_: &mut World, _: &str, c: char, _| if c == 'p' { 0.85 } else { 1.0 } },
        "fluffy" => fx! { in_mul: |w: &mut World, t: &str, _, _| if t == "fire" { 1.5 } else if w.ab_touch() { 0.75 } else { 1.0 } },
        "ice-scales" => fx! { in_mul: |w: &mut World, _: &str, c: char, _| if c == 's' { if w.wx() == Some("snow") { 0.55 } else { 0.75 } } else { 1.0 } },
        "soundproof" => fx! { in_mul: |_: &mut World, _: &str, c: char, _| if c == 's' { 0.7 } else { 1.0 } },
        "shell-armor" => fx! { in_mul: all_in(0.95), taken: |w: &mut World, d: f32, _| d.min(w.player.hp_max * 0.12) },
        "battle-armor" => fx! { in_mul: |w: &mut World, _: &str, _, s| if src_boss(w, s) { 0.75 } else { 0.94 } },
        "pressure" => fx! {
            in_mul: |w: &mut World, _: &str, _, s| if w.near_src(s, 150.0) { 0.85 } else { 1.0 },
            tick: |w: &mut World| w.aura("press", 0.5, 150.0, 0.0, Eff::Slow(0.15, 0.7), 0.0),
        },
        "friend-guard" => fx! { tick: |w: &mut World| { if w.every("fguard", 15.0) > 0 { w.ab_shield(0.1); } } },
        "armor-tail" => guard(50.0, ' ', Some(|w: &mut World| { w.nova(110.0, 0.0, "rock", Eff::Stun(1.0), 140.0); })),
        "grass-pelt" => fx! { tick: |w: &mut World| { if w.player.moving { w.ab_heal(0.008 * DT); } } },
        "unaware" => fx! { taken: |w: &mut World, d: f32, _| { let t = w.player.hp_max * 0.08; if d > t { t + (d - t) * 0.5 } else { d } } },
        "unnerve" => fx! { tick: |w: &mut World| { if w.ab_live() && w.every("unnerve", 5.0) > 0 { w.nova(140.0, 2.5, "ghost", Eff::Slow(0.45, 2.0), 140.0); } } },
        "neutralizing-gas" => fx! { tick: |w: &mut World| w.aura("gas", 1.5, 100.0, 0.0, Eff::Poison(1.0), 0.0) },
        "queenly-majesty" => fx! {
            tick: |w: &mut World| {
                if !w.ab_live() { return; }
                for _ in 0..w.every("queen", 0.3) {
                    for ei in w.ab_foes(w.player.pos, 80.0) {
                        let id = w.enemies[ei].id;
                        if w.ab.until.get(&(id, "qm")).is_some_and(|t| *t > w.time) { continue; }
                        w.ab.until.insert((id, "qm"), w.time + 3.0);
                        w.eff(ei, Eff::Stun(0.8));
                        w.strike(ei, 2.5, 0.0);
                    }
                }
            },
        },
        "dazzling" => fx! { tick: |w: &mut World| { if w.ab_live() && w.every("dazzle", 8.0) > 0 { w.nova(130.0, 2.5, "electric", Eff::Stun(0.8), 140.0); } } },
        "intimidate" => fx! {
            in_mul: |_: &mut World, _: &str, c: char, _| if c == 'p' { 0.88 } else { 1.0 },
            contact: |w: &mut World, ei: usize| w.foe_hurt(ei, 1.0, 260.0),
        },
        "overcoat" => fx! { trap_proof: true, in_mul: |w: &mut World, _: &str, _, _| if w.ab_touch() { 1.0 } else { 0.78 } },
        "bulletproof" => ranged(0.75),
        "mirror-armor" => fx! {
            in_mul: |w: &mut World, _: &str, _, _| if w.ab_touch() { 1.0 } else { 0.88 },
            hurt: |w: &mut World, _: &str, _, _| { if !w.ab_touch() && w.cool("mirror", 0.6) { w.zap(1, 260.0, 2.5, "steel", Eff::None, true); } },
        },
        "shield-dust" => fx! {
            trap_proof: true,
            in_mul: |w: &mut World, _: &str, _, _| if w.ab_touch() { 1.0 } else { 0.88 },
            hurt: |w: &mut World, _: &str, _, s| { if let Some(f) = w.foe_of(s) { if !w.ab_touch() { w.eff(f, Eff::Slow(0.4, 2.0)); } } },
        },
        "magic-bounce" => with(ranged(0.86), fx! { dodge: |w: &World, _: &str, _| if w.ab_touch() { 0.0 } else { 0.08 } }),
        "good-as-gold" => with(steady(), fx! { in_mul: |w: &mut World, _: &str, _, _| if w.ab_touch() { 1.0 } else { 0.78 } }),
        "sturdy" => fx! {
            sturdy: true,
            in_mul: all_in(0.94),
            fall: |w: &mut World| {
                if !w.cool("sturdy", 90.0) { return false; }
                w.player.hp = 1.0;
                w.player.iframe = w.player.iframe.max(1.2);
                w.nova(120.0, 0.0, "rock", Eff::None, 320.0);
                true
            },
        },
        "regenerator" => regen(0.008),
        "hospitality" => fx! {
            heal_mul: 1.3,
            tick: |w: &mut World| { let t = (w.sget("teaT") + DT).min(20.0); w.sset("teaT", t); if t >= 20.0 && w.player.hp < w.player.hp_max * 0.9 { w.sset("teaT", 0.0); w.ab_heal(0.15); } },
        },
        "poison-heal" => fx! { tick: |w: &mut World| { let k = if w.half() { 0.012 } else { 0.003 }; w.ab_heal(k * DT); } },
        "natural-cure" => fx! {
            hurt: |w: &mut World, _: &str, _, _| w.now_mark("nc"),
            tick: |w: &mut World| { let k = if w.ago("nc") > 4.0 { 0.015 } else { 0.004 }; w.ab_heal(k * DT); },
        },
        "healer" => fx! { regen_k: 0.005, heal_mul: 1.4 },
        "magic-guard" => fx! { lava_proof: true, trap_proof: true, damp: true, in_mul: |w: &mut World, _: &str, _, _| if w.ab_touch() { 1.0 } else { 0.88 } },
        "stamina" => on_hurt("def", 0.06, 6.0, 3, None),
        "marvel-scale" => fx! { in_mul: |w: &mut World, _: &str, _, _| if w.half() { 0.75 } else { 0.94 } },
        "shields-down" => fx! {
            in_mul: |w: &mut World, _: &str, _, _| if w.half() { 1.0 } else { 0.9 },
            out: |w: &World, _: &Cast, _| if w.half() { 1.2 } else { 1.0 },
        },
        "heavy-metal" => fx! { in_mul: all_in(0.86), speed: |_: &World| 0.95 },
        "stall" => fx! { cd_mul: 1.1, out: all_out(1.25) },
        "wonder-guard" => fx! { in_mul: |w: &mut World, t: &str, _, _| if t.is_empty() { 1.0 } else if w.super_eff(t) { 1.4 } else { 0.6 } },
        "disguise" => guard(60.0, ' ', None),
        "ice-face" => guard(60.0, 'p', None),
        "illusion" => guard(45.0, ' ', None),
        "telepathy" => fx! { dodge: |w: &World, _: &str, _| if w.ab_touch() { 0.0 } else { 0.14 } },
        "anticipation" => fx! { hurt: |w: &mut World, _: &str, _, _| { if w.cool("antic", 6.0) { w.player.iframe = w.player.iframe.max(1.0); } } },
        "forewarn" => fx! {
            out: |w: &World, _: &Cast, e| if e.is_some_and(|i| w.enemies[i].boss) { 1.25 } else { 1.0 },
            in_mul: |w: &mut World, _: &str, _, s| if src_boss(w, s) { 0.85 } else { 1.0 },
        },
        "damp" => fx! { damp: true, in_mul: all_in(0.94) },
        "suction-cups" => with(steady(), fx! { out: |_: &World, c: &Cast, _| if close(c) { 1.25 } else { 1.12 } }),
        "comatose" => with(steady(), fx! { in_mul: all_in(0.86), speed: |_: &World| 0.95 }),
        "aroma-veil" => fx! { in_mul: |w: &mut World, _: &str, _, s| if w.near_src(s, 100.0) { 0.85 } else { 1.0 } },
        "flower-veil" => fx! { in_mul: |w: &mut World, _: &str, _, _| if w.player.hp > w.player.hp_max * 0.75 { 0.8 } else { 1.0 } },
        "sweet-veil" => fx! { in_mul: all_in(0.92), heal_mul: 1.3 },
        "oblivious" => with(steady(), fx! { hp_mul: 1.1 }),
        "clear-body" => with(steady(), fx! { in_mul: all_in(0.9) }),
        "white-smoke" => fx! { tick: |w: &mut World| { if w.ab_live() && w.every("smoke", 8.0) > 0 { w.nova(130.0, 2.5, "normal", Eff::BurnSlow(2.0, 0.5, 3.0), 140.0); } } },
        "limber" => with(steady(), fx! { dodge: |_: &World, _: &str, _| 0.1 }),
        "own-tempo" => with(steady(), fx! { speed: |_: &World| 1.12 }),
        "inner-focus" => with(steady(), fx! { cd_mul: 0.89 }),
        "insomnia" => with(steady(), fx! { start: |w: &mut World| w.player.xp_k *= 1.2 }),
        "vital-spirit" => fx! { start: |w: &mut World| w.player.xp_k *= 1.1, speed: |_: &World| 1.06 },
        "early-bird" => fx! {
            tick: |w: &mut World| {
                let eb = w.sget("eb");
                if eb == 0.0 && w.time < 300.0 { w.sset("eb", 1.0); w.player.xp_k *= 2.0; }
                else if eb == 1.0 && w.time >= 300.0 { w.sset("eb", 2.0); w.player.xp_k /= 2.0; }
            },
        },
        // ---------------- contraataques ----------------
        "static" => contact(|w: &mut World, ei| { w.eff(ei, Eff::Slow(0.5, 2.5)); if w.rng.next_f32() < 1.0 / 3.0 { w.eff(ei, Eff::Stun(0.5)); } }),
        "flame-body" => contact(|w: &mut World, ei| w.eff(ei, Eff::Burn(2.0))),
        "poison-point" => contact(|w: &mut World, ei| w.eff(ei, Eff::Poison(2.0))),
        "liquid-ooze" => fx! { tick: |w: &mut World| { if w.ab_live() && w.every("ooze", 6.0) > 0 { w.nova(110.0, 1.5, "poison", Eff::Poison(2.0), 140.0); } } },
        "toxic-debris" => fx! { hurt: |w: &mut World, _: &str, c: char, _| { if c == 'p' && w.cool("debris", 2.0) { w.nova(110.0, 2.5, "poison", Eff::Poison(2.0), 140.0); } } },
        "cute-charm" => contact(|w: &mut World, ei| w.eff(ei, Eff::Stun(1.2))),
        "effect-spore" => contact(|w: &mut World, ei| { let f = if w.rng.next_f32() < 0.5 { Eff::Slow(0.45, 2.5) } else { Eff::Poison(2.0) }; w.eff(ei, f); }),
        "rough-skin" => contact(|w: &mut World, ei| { let d = dmg_back(w) * 1.5; w.foe_hurt(ei, d, 0.0); }),
        "iron-barbs" => contact(|w: &mut World, ei| { let d = dmg_back(w); w.foe_hurt(ei, d, 0.0); w.eff(ei, Eff::Slow(0.35, 1.5)); }),
        "innards-out" => fx! { hurt: |w: &mut World, _: &str, _, _| { w.sadd("inn", 1.0, 1e9); if w.sget("inn") >= 6.0 && w.ab_live() { w.sset("inn", 0.0); w.nova(150.0, 8.0, "fairy", Eff::None, 220.0); } } },
        "perish-body" => fx! {
            in_mul: touch_in(),
            contact: |w: &mut World, ei: usize| { let id = w.enemies[ei].id; if !w.ab.until.get(&(id, "perish")).is_some_and(|t| *t > w.time) { w.ab.until.insert((id, "perish"), w.time + 3.0); } },
            tick: |w: &mut World| {
                let due: Vec<u32> = w.ab.until.iter().filter(|((_, k), t)| *k == "perish" && **t <= w.time).map(|((id, _), _)| *id).collect();
                for id in due {
                    w.ab.until.remove(&(id, "perish"));
                    if let Some(ei) = w.idx_of(id) { if w.enemies[ei].hp > 0.0 { w.strike(ei, 4.0, 0.0); } }
                }
            },
        },
        "gulp-missile" => fx! { hurt: |w: &mut World, _: &str, _, _| { if w.cool("gulp", 3.0) { w.zap(1, 240.0, 7.0, "water", Eff::Slow(0.5, 2.0), true); } } },
        "synchronize" => fx! {
            in_mul: touch_in(),
            hurt: |w: &mut World, _: &str, _, s| { if let Some(f) = w.foe_of(s) { if w.cool("sync", 1.0) { w.strike(f, 2.0, 0.0); } } },
        },
        "cursed-body" => contact(|w: &mut World, ei| { if w.rng.next_f32() < 0.3 { w.eff(ei, Eff::Stun(1.2)); } }),
        "gooey" => contact(|w: &mut World, ei| w.eff(ei, Eff::Slow(0.5, 2.5))),
        "cotton-down" => fx! { hurt: |w: &mut World, _: &str, _, _| { if w.cool("cotton", 1.5) { w.nova(120.0, 2.5, "normal", Eff::Slow(0.45, 2.0), 140.0); } } },
        "arena-trap" => fx! { tick: |w: &mut World| { w.aura("arena", 0.4, 100.0, 0.0, Eff::Slow(0.55, 0.6), 0.0); w.aura("arenaD", 1.0, 100.0, 0.7, Eff::None, 0.0); } },
        "shadow-tag" => contact(|w: &mut World, ei| w.eff(ei, Eff::Stun(1.0))),
        "sand-spit" => fx! { hurt: |w: &mut World, _: &str, _, _| { if w.cool("spit", 3.0) { w.nova(110.0, 4.0, "ground", Eff::Slow(0.5, 2.0), 140.0); } } },
        "mummy" => contact(|w: &mut World, ei| w.eff(ei, Eff::PoisonSlow(1.0, 0.5, 2.5))),
        "lingering-aroma" => with(contact(|w: &mut World, ei| w.mark(ei, 1.3, 5.0)), fx! { out: |w: &World, _: &Cast, e| w.marked(e) }),
        "wandering-spirit" => contact(|w: &mut World, ei| { w.eff(ei, Eff::Stun(0.8)); w.ab_heal(0.02); }),
        "stench" => fx! {
            in_mul: |w: &mut World, _: &str, _, _| if w.ab_touch() { 0.9 } else { 1.0 },
            tick: |w: &mut World| {
                if !w.ab_live() { return; }
                for _ in 0..w.every("stench", 2.0) { for ei in w.ab_foes(w.player.pos, 70.0) { w.foe_hurt(ei, 1.0, 240.0); } }
            },
        },
        "aftermath" => fx! {
            kill: |w: &mut World, ei: usize| {
                if w.rng.next_f32() >= 0.5 || !w.ab_live() { return; }
                let p = w.enemies[ei].pos;
                w.fx(super::ataques::FxKind::Ring { r0: 6.0, r: 90.0 }, p, 0.35, "fire");
                for f in w.ab_foes(p, 90.0) { if f != ei { w.strike(f, 3.0, 120.0); } }
            },
        },
        "pickpocket" => fx! {
            contact: |w: &mut World, _| {
                w.ab_heal(0.04);
                if w.rng.next_f32() < 0.15 { let p = w.player.pos; let (dx, dy) = (w.rand(-10.0, 10.0), w.rand(-10.0, 10.0)); w.drop_coin(super::V2::new(p.x + dx, p.y + dy), 2); }
            },
        },
        // ---------------- al recibir golpes ----------------
        "weak-armor" => on_hurt("spd", 0.25, 3.0, 1, Some(|_: &World, _: &str, c: char| c == 'p')),
        "steadfast" => on_hurt("spd", 0.08, 4.0, 3, None),
        "steam-engine" => fx! { hurt: |w: &mut World, t: &str, _, _| { if t == "fire" || t == "water" { w.player.add_buff("spd", 0.6, 6.0, 1, "ab"); } else { w.player.add_buff("spd", 0.15, 3.0, 1, "ab"); } } },
        "rattled" => fx! { hurt: |w: &mut World, _: &str, _, _| { w.player.add_buff("spd", 0.3, 2.0, 1, "ab"); w.player.iframe = w.player.iframe.max(0.5); } },
        "contrary" => on_hurt("atk", 0.08, 8.0, 3, None),
        "defiant" => on_hurt("patk", 0.12, 8.0, 2, None),
        "competitive" => on_hurt("satk", 0.12, 8.0, 2, None),
        "electromorphosis" => on_hurt("atk", 0.2, 6.0, 1, None),
        "wind-power" => fx! {
            hurt: |w: &mut World, _: &str, _, _| w.sset("windC", 1.0),
            hit: |w: &mut World, _: usize, c: &Cast| { if w.sget("windC") > 0.0 && c.typ == "electric" && w.cool("wind", 1.0) { w.sset("windC", 0.0); w.zap(1, 260.0, 3.0, "electric", Eff::None, true); } },
        },
        "seed-sower" => fx! { hurt: |w: &mut World, _: &str, _, _| w.ab_heal(0.04) },
        "tangled-feet" => fx! {
            hurt: |w: &mut World, _: &str, _, _| w.now_mark("tangleAt"),
            dodge: |w: &World, _: &str, _| if w.ago("tangleAt") < 3.0 { 0.2 } else { 0.0 },
        },
        "anger-point" => fx! {
            tick: |w: &mut World| { if w.half() && w.ago("angryAt") >= 30.0 { w.now_mark("angryAt"); } },
            out: |w: &World, _: &Cast, _| if w.ago("angryAt") < 10.0 { 1.35 } else { 1.1 },
        },
        "berserk" => fx! {
            out: |w: &World, c: &Cast, _| if w.half() && cls(c) == 's' { 1.3 } else { 1.1 },
            speed: |w: &World| if w.half() { 1.15 } else { 1.0 },
        },
        // ---------------- curas, botín y experiencia ----------------
        "pickup" => with(berry(10.0, 0.05), fx! { start: |w: &mut World| w.player.coin_k *= 1.15 }),
        "honey-gather" => fx! { start: |w: &mut World| w.player.coin_k *= 1.3 },
        "harvest" => berry(8.0, 0.07),
        "gluttony" => fx! { heal_mul: 1.6, kill: |w: &mut World, _| w.ab_heal(0.004) },
        "cheek-pouch" => fx! {
            tick: |w: &mut World| { let t = (w.sget("pouchT") + DT).min(12.0); w.sset("pouchT", t); if t >= 12.0 && w.player.hp < w.player.hp_max * 2.0 / 3.0 { w.sset("pouchT", 0.0); w.ab_heal(0.18); } },
        },
        "ripen" => fx! { heal_mul: 2.0, regen_k: 0.0025 },
        "cud-chew" => fx! {
            tick: |w: &mut World| {
                if w.every("cud", 20.0) > 0 {
                    let lost = w.dmg_taken - w.sget("cud0");
                    w.sset("cud0", w.dmg_taken);
                    if lost > 0.0 { w.player.hp = (w.player.hp + lost * 0.35).min(w.player.hp_max); }
                }
            },
        },
        "triage" => fx! { heal_mul: 2.0, tick: |w: &mut World| { if w.every("triage", 12.0) > 0 { w.ab_heal(0.04); } } },
        "symbiosis" => fx! {
            tick: |w: &mut World| { if w.every("symb", 25.0) > 0 { w.ab_heal(0.1); w.now_mark("symb2"); } },
            out: |w: &World, _: &Cast, _| if w.ago("symb2") < 6.0 { 1.15 } else { 1.0 },
        },
        "supersweet-syrup" => fx! { heal_mul: 1.5, start: |w: &mut World| w.player.magnet *= 1.3 },
        "shed-skin" => fx! {
            tick: |w: &mut World| {
                let t = (w.sget("shedT") + DT).min(4.0);
                w.sset("shedT", t);
                if t >= 4.0 && (w.ps.slow > 0.0 || w.player.hp < w.player.hp_max * 0.99) { w.sset("shedT", 0.0); w.ps.slow = 0.0; w.ab_heal(0.035); }
            },
        },
        "frisk" => fx! { start: |w: &mut World| { w.player.magnet *= 1.35; w.player.coin_k *= 1.1; } },
        "magnet-pull" => fx! {
            start: |w: &mut World| w.player.magnet *= 1.2,
            tick: |w: &mut World| { if w.ab_live() && w.every("mpull", 30.0) > 0 { for g in &mut w.gems { g.pulled = true; } } },
        },
        "sticky-hold" => magnet(1.4),
        "illuminate" => fx! { start: |w: &mut World| { w.player.magnet *= 1.25; w.player.xp_k *= 1.12; } },
        _ => return super::hab_fx3::fx(id),
    })
}
