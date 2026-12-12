//! Habilidades, cuarta parte: legendarios de Hoenn (final), Sinnoh, Teselia y Kalos.

use super::ataques::{Cast, FxKind};
use super::hab_fx::*;
use super::hab_fx3::{pick, rise, tick, type_k};
use super::habilidad::{Eff, Fx};
use super::{World, DT};

fn e_stun(w: &World, e: Option<usize>) -> bool {
    e.is_some_and(|i| w.enemies[i].st.stun_t > 0.0)
}

pub(super) fn fx(id: &str) -> Option<Fx> {
    let _ = pick::<u8>;
    Some(match id {
        "primordial-sea" => fx! {
            summon: "rain",
            out: type_k(&["water"], 1.15),
            in_mul: |_: &mut World, t: &str, _, _| if t == "fire" { 0.5 } else { 1.0 },
            tick: |w: &mut World| {
                if w.ab_live() && w.every("tide", 12.0) > 0 { w.nova(210.0, 3.5, "water", Eff::Slow(0.4, 2.0), 320.0); }
                if w.every("seaW", 60.0) > 0 && w.wx().is_none() { w.wx_start("rain", 50.0); }
            },
        },
        "desolate-land" => fx! {
            summon: "sun",
            lava_proof: true,
            out: type_k(&["fire", "ground"], 1.15),
            in_mul: |_: &mut World, t: &str, _, _| if t == "water" { 0.5 } else { 1.0 },
            tick: |w: &mut World| { if w.every("landW", 60.0) > 0 && w.wx().is_none() { w.wx_start("sun", 50.0); } },
        },
        "delta-stream" => fx! {
            speed: |_: &World| 1.1,
            in_mul: |w: &mut World, t: &str, _, _| 1.0 / if t.is_empty() { 1.0 } else { w.wx_mult(t).max(1.0) },
            tick: tick("delta", 8.0, |w| { w.zap(3, 300.0, 6.0, "dragon", Eff::None, false); }),
        },
        "wish-star" => fx! {
            start: |w: &mut World| w.player.crit0 += 0.1,
            tick: |w: &mut World| { if w.every("wish", 20.0) > 0 { w.ab_heal(0.2); w.now_mark("wishT"); let p = w.player.pos; w.fx(FxKind::Ring { r0: 80.0, r: 6.0 }, p, 0.6, "electric"); } },
            out: |w: &World, _: &Cast, _| if w.ago("wishT") < 6.0 { 1.3 } else { 1.0 },
        },
        "shifting-form" => fx! {
            // form: 1 atk, 2 def, 3 spd (empieza en def, como la web: formI 1).
            tick: |w: &mut World| {
                if w.sget("form") == 0.0 || w.every("form", 12.0) > 0 {
                    let i = w.sget("formI") + 1.0;
                    w.sset("formI", i);
                    w.sset("form", [1.0, 2.0, 3.0][i as usize % 3]);
                }
            },
            out: |w: &World, _: &Cast, _| if w.sget("form") == 1.0 { 1.25 } else { 1.0 },
            in_mul: |w: &mut World, _: &str, _, _| if w.sget("form") == 2.0 { 0.75 } else { 1.0 },
            speed: |w: &World| if w.sget("form") == 3.0 { 1.25 } else { 1.0 },
        },
        // --- Sinnoh ---
        "clear-mind" => fx! {
            cd_mul: 0.9,
            start: |w: &mut World| w.player.xp_k *= 1.2,
            tick: tick("mind", 15.0, |w| { w.nova(170.0, 1.5, "electric", Eff::Stun(2.0), 140.0); }),
        },
        "emotion-pulse" => fx! {
            regen_k: 0.005,
            hurt: |w: &mut World, _: &str, _, _| { if w.cool("emo", 3.0) { w.nova(130.0, 3.5, "psychic", Eff::Slow(0.5, 2.0), 140.0); } },
        },
        "willpower" => fx! {
            out: |w: &World, _: &Cast, _| if w.half() { 1.4 } else { 1.05 },
            speed: |w: &World| if w.half() { 1.2 } else { 1.0 },
            fall: |w: &mut World| { if !w.cool("will", 60.0) { return false; } w.player.hp = 1.0; w.player.iframe = 1.2; true },
        },
        "time-roar" => fx! { cd_mul: 0.88, tick: tick("troar", 25.0, |w| { w.nova(420.0, 0.0, "dragon", Eff::Stun(2.5), 140.0); }) },
        "spatial-rend" => fx! {
            start: |w: &mut World| w.player.magnet *= 1.3,
            tick: tick("rend", 7.0, |w| {
                for e in w.zap(6, 320.0, 3.0, "dragon", Eff::None, false) {
                    let p = w.enemies[e].pos;
                    let a = w.rand(0.0, 6.28);
                    w.fx(FxKind::Arc { r: 30.0, dir: a, arc: 1.6 }, p, 0.3, "fairy");
                }
            }),
        },
        "living-magma" => fx! { absorb: "fire", lava_proof: true, tick: |w: &mut World| w.aura("magma", 1.0, 100.0, 0.8, Eff::Burn(1.0), 0.0) },
        "slow-start" => fx! {
            out: |w: &World, _: &Cast, _| if w.time < 45.0 { 0.7 } else { 1.2 },
            speed: |w: &World| if w.time < 45.0 { 0.85 } else { 1.0 },
            tick: |w: &mut World| { if w.time >= 45.0 && w.ab_live() && w.every("giga", 14.0) > 0 { w.nova(180.0, 5.0, "normal", Eff::Stun(0.8), 260.0); } },
        },
        "distortion-world" => fx! {
            out: all_out(1.15),
            tick: |w: &mut World| {
                if w.player.hp < w.player.hp_max / 4.0 && w.ab_live() && w.cool("dist", 60.0) { w.player.iframe = w.player.iframe.max(3.0); w.now_mark("distT"); w.sset("distOn", 1.0); }
                if w.sget("distOn") > 0.0 && w.ago("distT") >= 3.0 { w.sset("distOn", 0.0); w.nova(200.0, 7.0, "ghost", Eff::Stun(0.8), 260.0); }
            },
        },
        "lunar-light" => fx! { regen_k: 0.008, heal_mul: 1.5, tick: |w: &mut World| { if w.every("moon", 15.0) > 0 { w.ab_shield(0.15); } } },
        "sea-bubble" => fx! {
            tick: |w: &mut World| { if w.every("bubble", 10.0) > 0 { w.ab_shield(0.1); } },
            speed: |w: &World| if w.ab.shield > 0.0 { 1.15 } else { 1.0 },
        },
        "heart-swap" => fx! {
            out: type_k(&["water"], 1.1),
            tick: tick("heart", 8.0, |w| { let n = w.zap(3, 220.0, 4.0, "fairy", Eff::None, true).len(); w.ab_heal(0.02 * n as f32); }),
        },
        "bad-dreams" => fx! {
            out: |w: &World, _: &Cast, e| if e_stun(w, e) { 1.35 } else { 1.0 },
            tick: tick("dream", 8.0, |w| { w.nova(170.0, 2.0, "dark", Eff::Stun(2.0), 140.0); }),
        },
        "bloom" => fx! {
            tick: |w: &mut World| {
                if w.player.moving { w.ab_heal(0.007 * DT); }
                if w.ab_live() && w.every("seed", 11.0) > 0 { w.nova(180.0, 5.5, "grass", Eff::None, 140.0); }
            },
        },
        "multitype" => fx! { out: all_out(1.1), in_mul: all_in(0.92), tick: tick("judge", 14.0, |w| { w.zap(6, 340.0, 3.5, "normal", Eff::None, false); }) },
        // --- Teselia ---
        "victory-star" => fx! {
            crit_mul: 2.0,
            start: |w: &mut World| w.player.crit0 += 0.15,
            tick: tick("vcreate", 14.0, |w| { w.nova(150.0, 6.0, "fire", Eff::Burn(2.0), 140.0); }),
        },
        "justice-shield" => fx! {
            out: |w: &World, _: &Cast, e| if e_has_type(w, e, "dark") { 1.4 } else { 1.1 },
            tick: |w: &mut World| { if w.every("jshield", 10.0) > 0 { w.ab_shield(0.12); } },
        },
        "stone-charge" => fx! {
            out: |_: &World, c: &Cast, _| if close(c) { 1.35 } else { 1.05 },
            tick: tick("stoneC", 9.0, |w| { w.nova(140.0, 5.0, "rock", Eff::None, 300.0); }),
        },
        "leaf-dance" => fx! {
            speed: |_: &World| 1.1,
            tick: |w: &mut World| { if w.player.moving && w.ab_live() && w.every("leaf", 5.0) > 0 { w.zap(5, 260.0, 2.2, "grass", Eff::None, true); } },
        },
        "hurricane-wind" => fx! { speed: |_: &World| 1.1, tick: |w: &mut World| w.aura("hurr", 1.0, 95.0, 0.6, Eff::None, 320.0) },
        "thundercloud" => fx! {
            in_mul: |w: &mut World, _: &str, _, _| if w.ab_touch() { 1.0 } else { 0.9 },
            tick: tick("cloud", 1.5, |w| { w.zap(1, 230.0, 3.0, "electric", Eff::Stun(0.25), true); }),
        },
        "turboblaze" => fx! {
            out: |w: &World, c: &Cast, e| (if c.typ == "fire" { 1.25 } else { 1.0 }) * if e.is_some_and(|i| w.enemies[i].st.burn > 0.0) { 1.15 } else { 1.0 },
            hit: |w: &mut World, ei: usize, _: &Cast| w.eff(ei, Eff::Burn(1.0)),
            tick: tick("blueF", 8.0, |w| w.lance(320.0, 50.0, 7.0, "fire", Eff::Burn(3.0))),
        },
        "teravolt" => fx! {
            out: |w: &World, c: &Cast, e| (if c.typ == "electric" { 1.25 } else { 1.0 }) * if e_stun(w, e) { 1.25 } else { 1.0 },
            hit: |w: &mut World, ei: usize, _: &Cast| { if w.rng.next_f32() < 1.0 / 6.0 { w.eff(ei, Eff::Stun(0.6)); } },
            tick: tick("blackV", 8.0, |w| { w.zap(4, 280.0, 5.0, "electric", Eff::Stun(0.6), false); }),
        },
        "earth-force" => fx! { out: type_k(&["ground", "rock", "steel"], 1.15), tick: tick("quake", 10.0, |w| { w.nova(200.0, 4.0, "ground", Eff::Slow(0.5, 2.0), 140.0); }) },
        "absolute-zero" => fx! {
            out: |w: &World, _: &Cast, e| if e.is_some_and(|i| w.enemies[i].st.slow > 0.0) { 1.2 } else { 1.0 },
            hit: |w: &mut World, ei: usize, _: &Cast| w.eff(ei, Eff::Slow(0.25, 1.5)),
            tick: tick("zero", 14.0, |w| { w.nova(200.0, 6.0, "ice", Eff::Stun(1.5), 140.0); }),
        },
        "secret-sword" => fx! {
            out: |w: &World, _: &Cast, _| if w.half() { 1.0 } else { 1.15 },
            tick: tick("ssword", 7.0, |w| { let (p, a) = (w.player.pos, w.pl_aim()); w.fx(FxKind::Arc { r: 110.0, dir: a, arc: 6.2 }, p, 0.3, "water"); w.nova(115.0, 4.0, "water", Eff::None, 140.0); }),
        },
        "relic-song" => fx! {
            tick: |w: &mut World| {
                if w.every("song", 10.0) > 0 { let d = w.sget("dance"); w.sset("dance", 1.0 - d); }
                if w.sget("dance") == 0.0 { w.ab_heal(0.01 * DT); w.aura("songA", 0.5, 140.0, 0.0, Eff::Slow(0.35, 0.7), 0.0); }
            },
            out: |w: &World, _: &Cast, _| if w.sget("dance") > 0.0 { 1.2 } else { 1.0 },
            speed: |w: &World| if w.sget("dance") > 0.0 { 1.15 } else { 1.0 },
        },
        "techno-drive" => fx! {
            tick: tick("techno", 3.0, |w| {
                let c = (w.sget("drive") as u32 + 1) % 4;
                w.sset("drive", c as f32);
                let (t, f) = [("fire", Eff::Burn(2.0)), ("water", Eff::Slow(0.5, 2.0)), ("electric", Eff::Stun(0.6)), ("ice", Eff::Stun(1.0))][c as usize];
                w.zap(1, 280.0, 6.0, t, f, true);
            }),
        },
        // --- Kalos ---
        "fairy-aura" => fx! {
            regen_k: 0.004,
            tick: |w: &mut World| { if w.ago("geo") >= 30.0 { w.now_mark("geo"); let p = w.player.pos; w.fx(FxKind::Ring { r0: 12.0, r: 120.0 }, p, 0.6, "fairy"); } },
            out: |w: &World, c: &Cast, _| (if c.typ == "fairy" { 1.2 } else { 1.0 }) * if w.ago("geo") < 8.0 { 1.4 } else { 1.0 },
            speed: |w: &World| if w.ago("geo") < 8.0 { 1.2 } else { 1.0 },
        },
        "dark-aura" => fx! {
            out: type_k(&["dark"], 1.2),
            hit: |w: &mut World, _: usize, _: &Cast| {
                if w.player.hp < w.player.hp_max {
                    let d = w.dmg_dealt - w.sget("dkD");
                    w.sset("dkD", w.dmg_dealt);
                    if d > 0.0 { w.player.hp = (w.player.hp + (w.player.hp_max * 0.01).min(d * 0.03)).min(w.player.hp_max); }
                }
            },
            tick: tick("oblivion", 15.0, |w| { let n = w.nova(180.0, 6.0, "dark", Eff::None, 140.0).len(); w.ab_heal(0.01 * n as f32); }),
        },
        "aura-break" => fx! {
            tick: |w: &mut World| { if w.half() && w.cool("perfect", 120.0) { w.ab_heal(0.4); w.now_mark("perfT"); let p = w.player.pos; w.fx(FxKind::Ring { r0: 6.0, r: 160.0 }, p, 0.6, "grass"); } },
            out: |w: &World, _: &Cast, _| if w.ago("perfT") < 15.0 { 1.3 } else { 1.05 },
            in_mul: |w: &mut World, _: &str, _, _| if w.ago("perfT") < 15.0 { 0.75 } else { 1.0 },
        },
        "diamond-shell" => fx! {
            tick: |w: &mut World| {
                if w.sget("dia") > 0.0 && w.ab.shield <= 0.0 { w.sset("dia", 0.0); w.nova(130.0, 5.0, "fairy", Eff::None, 140.0); }
                if w.every("diamond", 12.0) > 0 { w.ab_shield(0.15); w.sset("dia", 1.0); }
            },
        },
        "dimension-rings" => fx! {
            start: |w: &mut World| w.player.coin_k *= 1.25,
            tick: tick("rings", 10.0, |w| { for g in &mut w.gems { g.pulled = true; } w.zap(3, 300.0, 5.0, "psychic", Eff::None, false); }),
        },
        _ => return super::hab_fx5::fx(id),
    })
}

#[allow(dead_code)]
fn _r() -> impl Fn(&mut World) -> bool {
    rise(1.0, 1.0, "fire", None)
}
