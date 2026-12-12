//! Habilidades, quinta parte: legendarios de Kalos (final), Alola, Galar y Paldea.

use super::ataques::{Cast, FxKind};
use super::hab_fx::*;
use super::hab_fx3::{tick, type_k};
use super::habilidad::{Eff, Fx};
use super::World;

fn e_poison_i(w: &World, i: usize) -> bool {
    w.enemies[i].st.poison > 0.0
}

pub(super) fn fx(id: &str) -> Option<Fx> {
    Some(match id {
        "steam-blast" => fx! { absorb: "water", out: type_k(&["fire", "water"], 1.12), tick: |w: &mut World| w.aura("steam", 1.2, 100.0, 0.4, Eff::Burn(1.0), 0.0) },
        // --- Alola ---
        "rks-system" => fx! {
            tick: tick("rks", 14.0, |w| { w.nova(170.0, 3.5, "steel", Eff::None, 140.0); }),
            out: |w: &World, c: &Cast, e| { let k = w.mult_vs(&c.typ, e); if k > 0.0 && k < 1.0 { 1.0 / k } else { 1.0 } },
        },
        "electric-field" => fx! { speed: |_: &World| 1.1, tick: |w: &mut World| w.aura("efield", 1.0, 140.0, 0.6, Eff::Slow(0.3, 1.0), 0.0) },
        "psychic-field" => fx! { out: type_k(&["psychic"], 1.2), tick: |w: &mut World| w.aura("pfield", 0.5, 85.0, 0.7, Eff::None, 260.0) },
        "grassy-field" => fx! { regen_k: 0.012, tick: |w: &mut World| w.aura("gfield", 0.5, 140.0, 0.0, Eff::Slow(0.3, 0.7), 0.0) },
        "misty-field" => fx! {
            steady: true,
            in_mul: |_: &mut World, t: &str, _, _| if t == "dragon" { 0.5 } else { 0.88 },
            tick: |w: &mut World| { if w.every("mfield", 12.0) > 0 { w.ab_heal(0.08); w.ps.slow = 0.0; } },
        },
        "full-metal-body" => fx! { steady: true, in_mul: all_in(0.9), tick: tick("flare", 12.0, |w| { w.nova(200.0, 4.0, "electric", Eff::Burn(2.0), 140.0); }) },
        "shadow-shield" => fx! {
            in_mul: |w: &mut World, _: &str, _, _| if w.near_full() { 0.6 } else { 1.0 },
            tick: tick("eclipse", 12.0, |w| { w.nova(220.0, 3.0, "ghost", Eff::Slow(0.5, 3.0), 140.0); }),
        },
        "prism-armor" => fx! {
            in_mul: |w: &mut World, t: &str, _, _| if w.super_eff(t) { 0.65 } else { 1.0 },
            kill: |w: &mut World, _| w.sadd("prismK", 0.001, 0.15),
            out: |w: &World, _: &Cast, _| 1.0 + w.sget("prismK"),
            tick: tick("prism", 15.0, |w| { w.zap(6, 300.0, 3.0, "psychic", Eff::None, false); }),
        },
        "soul-heart" => fx! {
            cd_mul: 0.9,
            kill: |w: &mut World, _| w.sadd("soulK", 0.003, 0.3),
            out: |w: &World, c: &Cast, _| if cls(c) == 's' { 1.0 + w.sget("soulK") } else { 1.0 },
        },
        "shadow-thief" => fx! {
            out: |_: &World, c: &Cast, _| if close(c) { 1.3 } else { 1.05 },
            tick: tick("sthief", 5.0, |w| { w.zap(2, 200.0, 5.0, "ghost", Eff::Stun(0.5), true); }),
        },
        "volt-rush" => fx! {
            speed: |_: &World| 1.15,
            tick: |w: &mut World| { if w.player.moving && w.ab_live() && w.every("vrush", 4.0) > 0 { w.nova(110.0, 3.5, "electric", Eff::Slow(0.5, 1.5), 140.0); } },
        },
        "molten-metal" => fx! {
            in_mul: |_: &mut World, _: &str, c: char, _| if c == 'p' { 0.8 } else { 1.0 },
            hurt: |w: &mut World, _: &str, _, _| { w.sadd("melN", 1.0, 1e9); if w.sget("melN") >= 10.0 && w.ab_live() { w.sset("melN", 0.0); w.nova(160.0, 10.0, "steel", Eff::None, 300.0); } },
        },
        // --- Galar ---
        "intrepid-sword" => fx! {
            out: all_out(1.1),
            tick: tick("isword", 10.0, |w| { let (p, a) = (w.player.pos, w.pl_aim()); w.fx(FxKind::Arc { r: 150.0, dir: a, arc: 6.2 }, p, 0.3, "water"); w.nova(150.0, 5.0, "water", Eff::None, 140.0); }),
        },
        "dauntless-shield" => with(
            guard(25.0, ' ', Some(|w: &mut World| { w.nova(130.0, 3.0, "fire", Eff::Stun(1.2), 300.0); })),
            fx! { out: |_: &World, c: &Cast, _| if close(c) { 1.15 } else { 1.0 } },
        ),
        "eternabeam" => fx! { hp_mul: 1.15, tick: tick("eterna", 15.0, |w| w.lance(460.0, 60.0, 13.0, "dragon", Eff::None)) },
        "unseen-fist" => fx! {
            out: |_: &World, c: &Cast, _| if close(c) { 1.35 } else { 1.15 },
            start: |w: &mut World| w.player.crit0 += 0.12,
            hit: |w: &mut World, ei: usize, _: &Cast| w.break_shield(ei),
        },
        "transistor" => fx! { out: type_k(&["electric"], 1.3), speed: |_: &World| 1.1, tick: tick("trans", 3.0, |w| { w.zap(1, 240.0, 2.5, "electric", Eff::None, true); }) },
        "dragons-maw" => fx! {
            out: type_k(&["dragon"], 1.2),
            tick: tick("maw", 10.0, |w| { let k = 2.0 + 5.0 * w.player.hp / w.player.hp_max; w.nova(170.0, k, "dragon", Eff::None, 140.0); }),
        },
        "chilling-neigh" => fx! {
            kill: |w: &mut World, ei: usize| {
                w.sadd("chillK", 0.01, 0.2);
                if w.rng.next_f32() < 1.0 / 3.0 && w.ab_live() {
                    let p = w.enemies[ei].pos;
                    w.fx(FxKind::Ring { r0: 6.0, r: 70.0 }, p, 0.35, "ice");
                    for f in w.ab_foes(p, 70.0) { w.eff(f, Eff::Stun(0.8)); }
                }
            },
            out: |w: &World, _: &Cast, _| 1.0 + w.sget("chillK"),
        },
        "grim-neigh" => fx! {
            kill: |w: &mut World, _| { w.sadd("grimK", 0.01, 0.2); if w.ab_live() && w.cool("grim", 1.0) { w.zap(1, 220.0, 5.0, "ghost", Eff::None, true); } },
            out: |w: &World, c: &Cast, _| if cls(c) == 's' { 1.0 + w.sget("grimK") } else { 1.0 },
        },
        "as-one" => fx! {
            out: all_out(1.1),
            speed: |_: &World| 1.1,
            tick: tick("asone", 12.0, |w| { let n = w.zap(6, 280.0, 1.5, "grass", Eff::None, false).len(); w.ab_heal(0.01 * n as f32); }),
        },
        "overflowing-love" => fx! {
            out: type_k(&["fairy"], 1.2),
            contact: |w: &mut World, ei: usize| w.eff(ei, Eff::Stun(1.2)),
            tick: tick("love", 12.0, |w| { w.nova(160.0, 3.0, "fairy", Eff::Stun(1.2), 140.0); }),
        },
        // --- Paldea ---
        "beads-of-ruin" => fx! {
            out: |w: &World, _: &Cast, e| if e_dist2(w, e) < 160.0 * 160.0 { 1.25 } else { 1.0 },
            tick: |w: &mut World| w.aura("beads", 1.0, 80.0, 0.0, Eff::Burn(1.0), 0.0),
        },
        "orichalcum-pulse" => fx! {
            summon: "sun",
            out: |w: &World, c: &Cast, _| if cls(c) == 'p' { if wx_is(w, "sun") { 1.3 } else { 1.12 } } else { 1.04 },
            kill: |w: &mut World, _| { if wx_is(w, "sun") { w.ab_heal(0.004); } },
        },
        "toxic-mind" => fx! {
            hit: |w: &mut World, ei: usize, _: &Cast| { if w.rng.next_f32() < 1.0 / 3.0 { w.eff(ei, Eff::Poison(1.0)); } },
            tick: |w: &mut World| {
                if !w.ab_live() { return; }
                for _ in 0..w.every("tmind", 1.0) {
                    for ei in w.ab_foes(w.player.pos, 220.0) { if e_poison_i(w, ei) { w.strike(ei, 1.2, 0.0); } }
                }
                for _ in 0..w.every("tmind2", 6.0) { w.zap(3, 260.0, 2.0, "poison", Eff::Poison(2.0), false); }
            },
        },
        "toxic-perfume" => fx! {
            out: |w: &World, _: &Cast, e| if e_poison(w, e) { 1.15 } else { 1.0 },
            tick: |w: &mut World| w.aura("perfume", 1.0, 120.0, 0.0, Eff::PoisonSlow(1.0, 0.3, 1.2), 0.0),
        },
        "masked-fury" => fx! {
            hurt: |w: &mut World, _: &str, _, _| {
                w.player.add_buff("atk", 0.06, 8.0, 5, "ab");
                w.sadd("ogN", 1.0, 1e9);
                if w.sget("ogN") >= 5.0 && w.ab_live() && w.cool("og", 6.0) { w.sset("ogN", 0.0); w.nova(150.0, 8.0, "grass", Eff::None, 260.0); }
            },
        },
        "tera-shift" => fx! {
            out: all_out(1.12),
            tick: |w: &mut World| { if w.ago("tera") >= 20.0 { w.now_mark("tera"); let p = w.player.pos; w.fx(FxKind::Ring { r0: 36.0, r: 12.0 }, p, 0.5, "ice"); } },
            in_mul: |w: &mut World, _: &str, _, _| if w.ago("tera") < 6.0 { 0.5 } else { 1.0 },
        },
        "poison-puppeteer" => fx! {
            touch_poison: true,
            out: |w: &World, _: &Cast, e| if e_poison(w, e) { 1.2 } else { 1.0 },
            hit: |w: &mut World, ei: usize, _: &Cast| { if w.rng.next_f32() < 0.2 { w.eff(ei, Eff::Poison(1.0)); } },
            tick: |w: &mut World| {
                if !w.ab_live() { return; }
                for _ in 0..w.every("puppet", 0.5) {
                    for ei in w.ab_foes(w.player.pos, 150.0) { if e_poison_i(w, ei) { w.eff(ei, Eff::Slow(0.5, 0.7)); } }
                }
                for _ in 0..w.every("chains", 6.0) { w.zap(4, 260.0, 3.0, "poison", Eff::Poison(2.0), false); }
            },
        },
        _ => return None,
    })
}
