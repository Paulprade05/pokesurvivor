//! Habilidades, tercera parte: las que quedan de las normales y los legendarios de Kanto a Hoenn.

use super::ataques::{Cast, FxKind};
use super::hab_fx::*;
use super::habilidad::{Eff, Fx};
use super::{World, DT};

/// Cada `s` s (si vive): f.
pub(super) fn tick(key: &'static str, s: f32, f: impl Fn(&mut World) + 'static) -> impl Fn(&mut World) {
    move |w: &mut World| {
        if !w.ab_live() {
            return;
        }
        for _ in 0..w.every(key, s) {
            f(w);
        }
    }
}
/// × k con los movimientos de esos tipos.
pub(super) fn type_k(types: &'static [&'static str], k: f32) -> impl Fn(&World, &Cast, Option<usize>) -> f32 {
    move |_, c, _| if types.contains(&c.typ.as_str()) { k } else { 1.0 }
}
/// Le salva de caer una vez cada `sec` s: vuelve con k de vida y hace f.
pub(super) fn rise(sec: f32, k: f32, typ: &'static str, f: Option<fn(&mut World)>) -> impl Fn(&mut World) -> bool {
    move |w: &mut World| {
        if !w.cool("rise", sec) {
            return false;
        }
        w.player.hp = w.player.hp_max * k;
        w.player.iframe = w.player.iframe.max(1.5);
        let p = w.player.pos;
        w.fx(FxKind::Ring { r0: 6.0, r: 200.0 }, p, 0.7, typ);
        if let Some(f) = f {
            f(w);
        }
        true
    }
}
/// Uno de la lista al azar.
pub(super) fn pick<T: Copy>(w: &mut World, l: &[T]) -> T {
    l[w.rng.below(l.len())]
}

pub(super) fn fx(id: &str) -> Option<Fx> {
    Some(match id {
        "ball-fetch" => fx! { start: |w: &mut World| { w.player.coin_k *= 1.2; w.player.magnet *= 1.2; } },
        "prankster" => fx! { status_cd: 0.645, cd_mul: 0.93 },
        "battery" => fx! { cd_mul: 0.89 },
        // ---------------- las que en los juegos son un lastre ----------------
        "truant" => fx! { cd_mul: 1.4, out: all_out(1.6) },
        "defeatist" => fx! { out: |w: &World, _: &Cast, _| if w.half() { 0.75 } else { 1.16 } },
        "schooling" => fx! { hp_mul: 1.08, out: |w: &World, _: &Cast, _| if w.player.hp > w.player.hp_max / 4.0 { 1.1 } else { 1.0 } },
        "zen-mode" => fx! { out: |w: &World, _: &Cast, _| if w.half() { 1.4 } else { 1.1 } },
        "stance-change" => fx! {
            tick: |w: &mut World| { let t = w.sget("stanceT") + DT; w.sset("stanceT", t); if t >= 8.0 { w.sset("stanceT", 0.0); let f = w.sget("shieldForm"); w.sset("shieldForm", 1.0 - f); } },
            out: |w: &World, _: &Cast, _| if w.sget("shieldForm") > 0.0 { 1.0 } else { 1.12 },
            in_mul: |w: &mut World, _: &str, _, _| if w.sget("shieldForm") > 0.0 { 0.88 } else { 1.0 },
        },
        "imposter" => fx! {
            mon: |s: &mut [f32; 4]| { let a = s[0].max(s[1]).max(0.95); s[0] = a; s[1] = a; s[2] = s[2].max(58.0); s[3] = s[3].max(58.0); },
        },
        "moody" => fx! {
            // mood: 1 atk, 2 spa, 3 spd, 4 def.
            tick: |w: &mut World| {
                let t = w.sget("moodT") - DT;
                w.sset("moodT", t);
                if t > 0.0 { return; }
                w.sset("moodT", 10.0);
                let m = pick(w, &[1.0, 2.0, 3.0, 4.0]);
                w.sset("mood", m);
            },
            out: |w: &World, c: &Cast, _| if w.sget("mood") == if cls(c) == 's' { 2.0 } else { 1.0 } { 1.15 } else { 1.0 },
            speed: |w: &World| if w.sget("mood") == 3.0 { 1.15 } else { 1.0 },
            in_mul: |w: &mut World, _: &str, _, _| if w.sget("mood") == 4.0 { 0.85 } else { 1.0 },
        },
        "klutz" => fx! { out: |w: &World, _: &Cast, _| if w.player.items.is_empty() { 1.18 } else { 1.0 } },
        // ================= LEGENDARIOS Y SINGULARES =================
        // --- Kanto ---
        "endless-blizzard" => fx! {
            tick: |w: &mut World| {
                w.aura("bliz", 0.5, 150.0, 0.0, Eff::Slow(0.3, 0.7), 0.0);
                if w.ab_live() && w.every("blizN", 10.0) > 0 { w.nova(170.0, 5.0, "ice", Eff::Stun(1.2), 140.0); }
            },
        },
        "thunderstorm" => fx! { out: type_k(&["electric"], 1.2), tick: tick("storm", 2.5, |w| { w.zap(2, 280.0, 3.5, "electric", Eff::Slow(0.5, 2.0), false); }) },
        "blazing-trail" => fx! { speed: |_: &World| 1.1, tick: |w: &mut World| w.aura("trail", 0.5, 85.0, 0.6, Eff::Burn(1.0), 0.0) },
        "absolute-psyche" => fx! { out: all_out(1.12), tick: tick("psyche", 12.0, |w| { w.nova(200.0, 4.5, "psychic", Eff::Stun(0.6), 340.0); }) },
        "ancestral-genome" => fx! {
            // gene: 1 atk, 2 spd, 3 def, 4 heal.
            tick: |w: &mut World| {
                if w.every("gene", 15.0) > 0 {
                    let g = pick(w, &[1.0, 2.0, 3.0, 4.0]);
                    w.sset("geneK", g);
                    w.now_mark("geneT");
                    if g == 4.0 { w.ab_heal(0.2); }
                    let p = w.player.pos;
                    w.fx(FxKind::Ring { r0: 12.0, r: 90.0 }, p, 0.5, "psychic");
                }
            },
            out: |w: &World, _: &Cast, _| if w.sget("geneK") == 1.0 && w.ago("geneT") < 8.0 { 1.4 } else { 1.1 },
            speed: |w: &World| if w.sget("geneK") == 2.0 && w.ago("geneT") < 8.0 { 1.4 } else { 1.0 },
            in_mul: |w: &mut World, _: &str, _, _| if w.sget("geneK") == 3.0 && w.ago("geneT") < 8.0 { 0.6 } else { 1.0 },
        },
        // --- Johto ---
        "thunder-roar" => fx! {
            speed: |_: &World| 1.12,
            tick: tick("roar", 6.0, |w| {
                let pp = w.player.pos;
                let d2 = |w: &World, i: usize, p: super::V2| { let d = w.enemies[i].pos.sub(p); d.x * d.x + d.y * d.y };
                let mut l = w.ab_foes(pp, 260.0);
                l.sort_by(|a, b| d2(w, *a, pp).total_cmp(&d2(w, *b, pp)));
                let mut cur = l.first().copied();
                let mut from = pp;
                let mut done: Vec<usize> = vec![];
                for _ in 0..5 {
                    let Some(c) = cur else { break };
                    done.push(c);
                    let cp = w.enemies[c].pos;
                    w.fx(FxKind::Line { b: cp, w: 6.0 }, from, 0.3, "electric");
                    w.strike(c, 2.5, 40.0);
                    w.eff(c, Eff::Slow(0.5, 1.5));
                    from = cp;
                    let mut n: Vec<usize> = w.ab_foes(cp, 160.0).into_iter().filter(|e| !done.contains(e)).collect();
                    n.sort_by(|a, b| d2(w, *a, from).total_cmp(&d2(w, *b, from)));
                    cur = n.first().copied();
                }
            }),
        },
        "volcanic-eruption" => fx! {
            lava_proof: true,
            tick: tick("erupt", 7.0, |w| {
                for t in w.zap(4, 260.0, 0.0, "fire", Eff::None, false) {
                    let p = w.enemies[t].pos;
                    w.fx(FxKind::Ring { r0: 6.0, r: 60.0 }, p, 0.4, "fire");
                    for e in w.ab_foes(p, 60.0) { w.strike(e, 4.0, 90.0); w.eff(e, Eff::Burn(2.0)); }
                }
            }),
        },
        "purifying-aurora" => fx! {
            steady: true,
            regen_k: 0.008,
            tick: tick("aurora", 14.0, |w| { w.ab_heal(0.08); w.nova(190.0, 2.0, "ice", Eff::Slow(0.45, 3.0), 140.0); }),
        },
        "deep-sea-ward" => fx! {
            in_mul: |w: &mut World, _: &str, _, _| if w.near_full() { 0.5 } else { 1.0 },
            tick: tick("aero", 10.0, |w| { w.nova(170.0, 4.0, "flying", Eff::None, 420.0); }),
        },
        "sacred-phoenix" => fx! { regen_k: 0.004, fall: rise(240.0, 0.6, "fire", Some(|w: &mut World| { w.nova(220.0, 9.0, "fire", Eff::Burn(3.0), 300.0); })) },
        "time-rewind" => fx! {
            out: all_out(1.15),
            tick: |w: &mut World| {
                let t = w.sget("histT") + DT;
                w.sset("histT", t);
                if t >= 1.0 {
                    w.sset("histT", 0.0);
                    w.ab.hist.push(w.player.hp);
                    if w.ab.hist.len() > 6 { w.ab.hist.remove(0); }
                }
                let h0 = w.ab.hist.first().copied().unwrap_or(0.0);
                if w.player.hp < w.player.hp_max / 3.0 && w.ab.hist.len() >= 6 && h0 > w.player.hp && w.cool("rewind", 40.0) {
                    w.player.hp = w.player.hp_max.min(h0);
                    let p = w.player.pos;
                    w.fx(FxKind::Ring { r0: 90.0, r: 6.0 }, p, 0.6, "grass");
                }
            },
        },
        // --- Hoenn ---
        "tectonic-stomp" => fx! {
            in_mul: |_: &mut World, _: &str, c: char, _| if c == 'p' { 0.85 } else { 1.0 },
            tick: tick("stomp", 10.0, |w| { w.nova(160.0, 4.0, "rock", Eff::Stun(0.7), 140.0); }),
        },
        "glacial-body" => fx! {
            in_mul: all_in(0.9),
            contact: |w: &mut World, ei: usize| w.eff(ei, Eff::Stun(1.5)),
            tick: |w: &mut World| w.aura("glac", 0.5, 110.0, 0.0, Eff::Slow(0.25, 0.7), 0.0),
        },
        "unyielding-steel" => fx! { steady: true, trap_proof: true, taken: |w: &mut World, d: f32, _| d.min(w.player.hp_max * 0.09) },
        "mist-veil" => fx! {
            dodge: |_: &World, _: &str, _| 0.12,
            tick: |w: &mut World| { if w.every("mist", 16.0) > 0 { w.player.iframe = w.player.iframe.max(1.5); w.ab_heal(0.06); } },
        },
        "luster-purge" => fx! {
            out: |_: &World, c: &Cast, _| if cls(c) == 's' { 1.1 } else { 1.0 },
            tick: tick("luster", 4.0, |w| w.lance(320.0, 46.0, 8.0, "psychic", Eff::None)),
        },
        _ => return super::hab_fx4::fx(id),
    })
}
