//! Motor de los ataques únicos (combat.js `MECH[id]`): cada ataque con mecánica propia la lanza aquí en vez de
//! (o además de) su familia, y puede cambiar sus golpes (×daño, crítico, lo de después) y sus disparos.
//!
//! Ganchos (los mismos nombres que la web):
//! - `cast`: lo lanza en lugar de su familia (`Some(false)`: además, la familia).
//! - `pp`: lo que llevan sus disparos (`MxShot`); `shot_upd` cada paso; `shot_hit` al golpear (onHit/afterP);
//!   `shot_k` × al daño del disparo.
//! - `k`, `crit`, `after`: × al daño de un golpe suyo, crítico de más y lo de después.
//! - Campos propios: `FieldKind::Mx` con su `MxF` (etiqueta y números); `field` cada paso; sus figuras en `looks`.
//!   `field_extra`: lo que añade a un campo de su familia (Campo Psíquico).
//!
//! Los ataques van por tipos en mech_*.rs (como los bloques de combat.js).

use super::ataques::{Cast, Field, FieldKind, Look, Shot};
use super::estados::{K, StO};
use super::*;
use std::rc::Rc;

/// Lo que lleva un disparo con mecánica propia (las propiedades sueltas de la web: wa, wf, pa, amp...).
#[derive(Clone, Debug, Default)]
pub struct MxShot {
    pub tag: &'static str,
    pub a: f32,
    pub b: f32,
    pub c: f32,
    pub d: f32,
    pub v: V2,
    /// Enemigos (por id) que lleva: arrastrados por un tornado...
    pub ids: Vec<u32>,
}

/// Un campo propio de un ataque único (los `addField` de la web): etiqueta y sus números.
#[derive(Clone, Debug, Default)]
pub struct MxF {
    pub tag: &'static str,
    /// Enemigos (por id) que lleva: tocados, levantados...
    pub ids: Vec<u32>,
    /// Parejas (lanzado, contra quién).
    pub pairs: Vec<(u32, Option<u32>)>,
    /// Puntos (pilares de Géiser Fotónico...) con su ancho.
    pub pts: Vec<(V2, f32)>,
    pub a: f32,
    pub b: f32,
    pub k: i32,
    /// Cuándo golpeó a cada uno (id, t).
    pub log: Vec<(u32, f32)>,
    pub done: bool,
    pub done2: bool,
    /// Zona elemental (etiqueta "zone").
    pub z: Option<Box<super::mech_zona::Zone>>,
    pub tick: f32,
}

/// Bits de `Shot::flags` y `FoeShot::flags`.
pub const F_TERRAIN: u8 = 1;
pub const F_MIST: u8 = 2;
pub const F_MUD: u8 = 4;

impl World {
    // ---------------- ganchos ----------------

    /// Lo lanza con su mecánica → Some(true) hecho; Some(false) además su familia; None: sin mecánica propia.
    pub(super) fn mech_cast(&mut self, c: &Rc<Cast>, target: Option<usize>) -> Option<bool> {
        if c.sub {
            return None;
        }
        match c.id.as_str() {
            "psybeam" => Some(self.psybeam(c)),
            "psychic" => Some(self.psychic_tk(c)),
            "psycho-cut" => Some(self.psycho_cut(c)),
            "extrasensory" => Some(self.extrasensory(c)),
            "photon-geyser" => Some(self.photon_geyser(c, target)),
            "sludge" => Some(self.sludge_bomb(c, target)),
            "poison-sting" => Some(self.poison_sting(c)),
            "toxic" => Some(self.toxic(c)),
            "toxic-spikes" => Some(self.toxic_spikes(c)),
            "cross-poison" => Some(self.cross_poison(c, target)),
            _ => self.cast_tierra(c, target).or_else(|| self.cast_volador(c, target)).or_else(|| self.cast_bicho(c, target)).or_else(|| self.cast_lucha(c, target)).or_else(|| self.cast_roca(c, target)).or_else(|| self.cast_fantasma(c, target)).or_else(|| self.cast_dragon(c, target)).or_else(|| self.cast_hada(c, target)).or_else(|| self.cast_acero(c, target)).or_else(|| self.cast_siniestro(c, target)).or_else(|| self.cast_normal(c, target)).or_else(|| self.cast_fuego(c, target)).or_else(|| self.cast_agua(c, target)).or_else(|| self.cast_planta(c, target)).or_else(|| self.cast_electrico(c, target)).or_else(|| self.cast_hielo(c, target)),
        }
    }

    /// Lo que llevan sus disparos (pp).
    pub(super) fn mech_pp(c: &Cast) -> Option<MxShot> {
        if c.sub {
            return None;
        }
        match c.id.as_str() {
            "confusion" => Some(MxShot { tag: "wave", a: c.arr("wave", 0, 24.0), b: c.arr("wave", 1, 7.0), ..Default::default() }),
            "mist-ball" => Some(MxShot { tag: "mist", ..Default::default() }),
            "sludge" | "acid-spray" | "mud-shot" => Some(MxShot { tag: "hit", ..Default::default() }),
            "bone-club" => Some(MxShot { tag: "plant", ..Default::default() }),
            "gust" | "air-slash" | "signal-beam" | "pin-missile" => Some(MxShot { tag: "hit", ..Default::default() }),
            "feather-dance" => Some(MxShot { tag: "fd", ..Default::default() }),
            "aura-sphere" if !c.evolved => Some(MxShot { tag: "trav", ..Default::default() }),
            "cross-chop" => Some(MxShot { tag: "mill", ..Default::default() }),
            "rock-throw" => Some(MxShot { tag: "stone", ..Default::default() }),
            "power-gem" => Some(MxShot { tag: "gem", a: c.st.bounce, ..Default::default() }),
            "rollout" => Some(MxShot { tag: "roll", ..Default::default() }),
            "shadow-ball" if c.evolved && c.num("phase", 0.0) > 0.0 => Some(MxShot { tag: "phase", ..Default::default() }),
            "shadow-ball" | "astral-barrage" | "scale-shot" => Some(MxShot { tag: "hit", ..Default::default() }),
            "dragon-breath" => Some(MxShot { tag: "dist", ..Default::default() }),
            "twister" => Some(MxShot { tag: "tw", ..Default::default() }),
            "fairy-wind" => Some(MxShot { tag: "pk", ..Default::default() }),
            "dark-pulse" => Some(MxShot { tag: "dpk", ..Default::default() }),
            "draining-kiss" | "springtide-storm" => Some(MxShot { tag: "hit", ..Default::default() }),
            "thunder-shock" => Some(MxShot { tag: "zig", ..Default::default() }),
            "electro-ball" => Some(MxShot { tag: "eb", ..Default::default() }),
            "aura-wheel" => Some(MxShot { tag: "aw", ..Default::default() }),
            _ => None,
        }
    }

    /// Cada paso de un disparo con mecánica (después de moverse) → true: se acaba.
    pub(super) fn mech_shot_upd(&mut self, p: &mut Shot) -> bool {
        let Some(mx) = p.mx.as_mut() else { return false };
        match mx.tag {
            // Onda: se aparta de su línea amp·sin(f·t).
            "wave" => {
                let sp = p.vel.len().max(1.0);
                let n = V2::new(-p.vel.y / sp, p.vel.x / sp);
                let o = mx.a * (mx.b * p.t * 1.3).sin();
                let d = o - mx.c;
                p.pos = p.pos.add_scaled(n, d);
                mx.c = o;
                false
            }
            "pend" => self.pend_upd(p),
            "cross" => self.cross_upd(p),
            "bone" => self.bone_upd(p),
            "plant" => self.plant_upd(p),
            "seek" => self.seek_upd(p),
            "trav" | "focus" => self.trav_upd(p),
            "gem" => {
                // La gema no rebota: se parte (gem_split).
                if mx.b == 0.0 {
                    mx.b = 1.0;
                    p.bounce = 0;
                }
                false
            }
            "blast" => self.blast_upd(p),
            "roll" => self.rollout_upd(p),
            "phase" => self.phase_upd(p),
            "lock" => self.lock_upd(p),
            "dist" => {
                if mx.b == 0.0 {
                    mx.b = 1.0;
                    mx.v = p.prev;
                }
                false
            }
            "dart" => self.dart_upd(p),
            "tw" => self.twister_upd(p),
            "pk" => self.pk_upd(p),
            "coin" => self.coin_upd(p),
            "swift" => self.normal_shot_upd(p),
            "wisp" | "pyro" => self.fuego_shot_upd(p),
            "bub" | "bwave" | "cannon" | "wsh" => self.agua_shot_upd(p),
            "leaf" | "eball" => self.planta_shot_upd(p),
            "zig" | "zcan" | "eb" => self.electrico_shot_upd(p),
            "dpk" => {
                if mx.a == 0.0 {
                    mx.a = self.uq_val("dp_g");
                }
                false
            }
            _ => false,
        }
    }

    /// Un disparo con mecánica se acaba (end).
    pub(super) fn mech_shot_end(&mut self, s: &Shot) {
        let Some(mx) = s.mx.clone() else { return };
        match mx.tag {
            "fd" => self.feather_end(&s.c),
            "mill" => self.mill_at(&s.c, s.pos, s.r, s.dmg, s.vel),
            "focus" => self.focus_boom(&s.c, s.pos, s.dmg, &mx),
            "stone" if mx.d == 0.0 => self.stone_at(&s.c, s.pos, s.r, s.dmg),
            "gem" => self.gem_end(&s.c, s.pos, &mx),
            "head" => self.head_end(&s.c, s.pos, &mx),
            "bwave" => self.float_bubble(s),
            "cannon" if mx.d == 0.0 => self.cannon_burst(&s.c, s.pos, s.dmg),
            "seed" => self.seed_drop(s),
            "seedb" if mx.d == 0.0 => {
                let c = s.c.clone();
                self.sprout(&c, s.pos, 0);
            }
            _ => {}
        }
    }

    /// × al daño de un golpe de un disparo suyo (hitK).
    pub(super) fn mech_shot_k(&self, p: &Shot, ei: usize) -> f32 {
        let e = &self.enemies[ei];
        match p.c.id.as_str() {
            "psycho-cut" if p.c.evolved && e.fa.shield > 0.0 => 1.5,
            "aura-sphere" => p.mx.as_ref().map(World::trav_k).unwrap_or(1.0),
            "rollout" => p.mx.as_ref().map(|m| m.a.max(1.0)).unwrap_or(1.0),
            "dragon-breath" => World::breath_k(p),
            "water-shuriken" => self.wsh_k(p, ei),
            "aura-wheel" if p.mx.as_ref().is_some_and(|m| m.a > 0.0) => 1.3,
            // Con sol, ×1,3.
            "energy-ball" if self.wx() == Some("sun") => 1.3,
            _ => 1.0,
        }
    }

    /// Un disparo suyo acaba de golpear a `ei` (onHit / afterP).
    pub(super) fn mech_shot_hit(&mut self, p: &mut Shot, ei: usize) {
        let c = p.c.clone();
        if c.sub {
            return;
        }
        match c.id.as_str() {
            "confusion" => {
                if c.evolved && self.enemies[ei].st_has(K::Confuse) {
                    if self.st_add(ei, K::Control, 2.5, 0.0, StO::default()) {
                        let (pos, r) = (self.enemies[ei].pos, self.enemies[ei].r);
                        self.fx_ring(pos, r * 2.5, "psychic");
                    }
                } else {
                    self.confuse_on(ei, &c, 0.25, 1.5);
                }
            }
            "psycho-cut" => {
                if c.evolved && self.enemies[ei].fa.shield > 0.0 {
                    self.enemies[ei].fa.shield = 0.0;
                    self.enemies[ei].fa.shield_t = 0.0;
                }
            }
            "mist-ball" => {
                let at = self.enemies[ei].pos;
                self.mist_at(&c, at);
            }
            _ => {
                let _ = !self.veneno_shot_hit(p, ei) && !self.tierra_shot_hit(&c, ei) && !self.volador_shot_hit(p, ei) && !self.bicho_shot_hit(p, ei) && !self.lucha_shot_hit(p, ei) && !self.roca_shot_hit(p, ei) && !self.fantasma_shot_hit(p, ei) && !self.dragon_shot_hit(p, ei) && !self.hada_shot_hit(p, ei) && !self.siniestro_shot_hit(p, ei) && !self.normal_shot_hit(p, ei) && !self.fuego_shot_hit(p, ei) && !self.agua_shot_hit(p, ei) && !self.planta_shot_hit(p, ei) && !self.electrico_shot_hit(p, ei);
            }
        }
    }

    /// × al daño de un golpe suyo (M.k).
    pub(super) fn mech_k(&self, c: &Cast, ei: usize, _base: f32) -> f32 {
        match c.id.as_str() {
            "twister" if World::flies(&self.enemies[ei]) => 1.5,
            "whirlpool" if c.evolved && self.enemies[ei].hp < self.enemies[ei].hp_max * 0.5 => 2.0,
            "ice-beam" if c.evolved && self.wx() == Some("snow") => 1.5,
            "energy-ball" if self.wx() == Some("sun") => 1.3,
            _ => self.hada_k(c, ei) * self.acero_k(c) * self.siniestro_k(c, ei) * self.normal_k(c, ei) * self.electrico_k(c),
        }
    }

    /// Crítico de más (M.crit): ≥ 1 seguro; si no, probabilidad que se suma.
    pub(super) fn mech_crit(&self, c: &Cast, ei: usize) -> f32 {
        if c.id == "water-shuriken" && c.evolved {
            return 1.0;
        }
        if c.id == "razor-leaf" {
            return 0.25 + self.siniestro_crit(c, ei);
        }
        c.num("crit2", 0.0) + self.siniestro_crit(c, ei)
    }

    /// Tras un golpe directo suyo (M.after).
    pub(super) fn mech_after(&mut self, c: &Cast, ei: usize, _d: f32, crit: bool) {
        self.bicho_after(c, ei);
        self.lucha_after(c, ei, crit);
        self.fantasma_after(c, ei);
        self.hada_after(c, ei);
        self.acero_after(c, ei);
        self.siniestro_after(c, ei);
        self.electrico_after(c, ei);
        self.hielo_after(c, ei);
    }

    /// Un paso de un campo propio → true: se acaba.
    pub(super) fn mech_field(&mut self, f: &mut Field) -> bool {
        let FieldKind::Mx(mx) = &mut f.kind else { return false };
        let mut mx = std::mem::take(mx);
        let out = match mx.tag {
            "later" => false,
            "zone" => self.zone_upd(f, &mut mx),
            "bpop" => self.bpop_upd(f, &mut mx),
            "pull" => self.pull_upd(f, &mut mx),
            "spark" => self.spark_upd(f, &mut mx),
            "vines" => self.vines_upd(f, &mut mx),
            "lspiral" => self.lspiral_upd(f, &mut mx),
            "petals" => self.petals_upd(f, &mut mx),
            "roots" => self.roots_upd(f, &mut mx),
            "sprout" => self.sprout_upd(f, &mut mx),
            "trunk" => self.trunk_upd(f, &mut mx),
            "drain" => self.drain_upd(f, &mut mx),
            "sblade" => self.sblade_upd(f, &mut mx),
            "fulgor" => self.fulgor_upd(f, &mut mx),
            "surf" => self.surf_upd(f, &mut mx),
            "jet" => self.jet_upd(f, &mut mx),
            "aring" => self.aring_upd(f, &mut mx),
            "fbub" => self.fbub_upd(f, &mut mx),
            "atail" => self.atail_upd(f, &mut mx),
            "wpool" => self.wpool_upd(f, &mut mx),
            "wburst" => self.wburst_upd(f, &mut mx),
            "wfall" => self.wfall_upd(f, &mut mx),
            "flame" => self.flame_upd(f, &mut mx),
            "cage" => self.cage_upd(f, &mut mx),
            "hwave" => self.hwave_upd(f, &mut mx),
            "erock" => self.erock_upd(f, &mut mx),
            "wisps" => self.wisps_upd(f, &mut mx),
            "hblast" => self.hblast_upd(f, &mut mx),
            "lball" => self.lball_upd(f, &mut mx),
            "swords" => self.swords_upd(f, &mut mx),
            "slam" => self.slam_upd(f, &mut mx),
            "voice" => self.voice_upd(f, &mut mx),
            "uproar" => self.uproar_upd(f, &mut mx),
            "doll" => self.doll_upd(f, &mut mx),
            "team" => self.team_upd(f, &mut mx),
            "hbeam" => self.hbeam_upd(f, &mut mx),
            "rspin" => self.rspin_upd(f, &mut mx),
            "perish" => self.perish_upd(f, &mut mx),
            "eye" => self.eye_upd(f, &mut mx),
            "tk" => self.tk_upd(f, &mut mx),
            "wave" => self.esp_wave_upd(f, &mut mx),
            "mist" => self.mist_upd(f, &mut mx),
            "gey" => self.geyser_upd(f, &mut mx),
            "pool" => self.pool_upd(f, &mut mx),
            "bomb" => self.bomb_upd(f, &mut mx),
            "slime" => self.slime_upd(f, &mut mx),
            "patch" => self.patch_upd(f, &mut mx),
            "gas" => self.gas_upd(f, &mut mx),
            "tsp" => self.tsp_upd(f, &mut mx),
            "xz" => self.xz_upd(f, &mut mx),
            "bunker" | "acid" => self.bunker_upd(f, &mut mx),
            "erupt" => self.erupt_upd(f, &mut mx),
            "stomp" => self.stomp_upd(f, &mut mx),
            "cal" => self.cal_upd(f, &mut mx),
            "fis" => self.fis_upd(f, &mut mx),
            "qs" => self.qs_upd(f, &mut mx),
            "hoof" | "mag" => self.hoof_upd(f, &mut mx),
            "drill" => self.drill_upd(f, &mut mx),
            "post" => self.post_upd(f, &mut mx),
            "recoil" => self.recoil_upd(f, &mut mx),
            "acro" => self.acro_upd(f, &mut mx),
            "tor" => self.tor_upd(f, &mut mx),
            "aa" => self.aa_upd(f, &mut mx),
            "birds" => self.birds_upd(f, &mut mx),
            "tie" => self.tie_upd(f, &mut mx),
            "web" => self.web_upd(f, &mut mx),
            "horn" => self.horn_upd(f, &mut mx),
            "back" => self.back_upd(f, &mut mx),
            "hive" => self.hive_upd(f, &mut mx),
            "cc" => self.cc_upd(f, &mut mx),
            "roll" => self.roll_upd(f, &mut mx),
            "hjkw" => self.hjkw_upd(f, &mut mx),
            "hjk" => self.hjk_upd(f, &mut mx),
            "vac" => self.vac_upd(f, &mut mx),
            "dp" => self.dp_upd(f, &mut mx),
            "crater" => self.crater_upd(f, &mut mx),
            "mill" => self.mill_upd(f, &mut mx),
            "holy" => self.holy_upd(f, &mut mx),
            "jug" => self.jug_upd(f, &mut mx),
            "focus" => self.focus_upd(f, &mut mx),
            "stone" => self.stone_upd(f, &mut mx),
            "slide" => self.slide_upd(f, &mut mx),
            "srock" => self.srock_upd(f, &mut mx),
            "tomb" => self.tomb_upd(f, &mut mx),
            "gemback" => self.gemback_upd(f, &mut mx),
            "sneak" => false,
            "owind" => self.owind_upd(f, &mut mx),
            "corona" => self.corona_upd(f, &mut mx),
            "crack" => self.crack_upd(f, &mut mx),
            "comet" => self.comet_upd(f, &mut mx),
            "frenzy" => self.frenzy_upd(f, &mut mx),
            "sclend" => self.sclend_upd(f, &mut mx),
            "dtrail" => self.dtrail_upd(f, &mut mx),
            "moon" => self.moon_upd(f, &mut mx),
            "mist3" => self.fog_upd(f, &mut mx),
            "brawl" => self.brawl_upd(f, &mut mx),
            "fleur" => self.fleur_upd(f, &mut mx),
            "flower" => self.flower_upd(f, &mut mx),
            "claw2" => self.claw2_upd(f, &mut mx),
            "laser" => self.laser_upd(f, &mut mx),
            "mash" => self.mash_upd(f, &mut mx),
            "magnet" => self.magnet_upd(f, &mut mx),
            "mirror" => self.mirror_upd(f, &mut mx),
            "blade" => self.blade_upd(f, &mut mx),
            "swing" => self.swing_upd(f, &mut mx),
            "pass" => self.pass_upd(f, &mut mx),
            "scrater" => self.scrater_upd(f, &mut mx),
            "coinrain" => self.coinrain_upd(f, &mut mx),
            "gcoin" => self.gcoin_upd(f, &mut mx),
            "wish" => self.wish_upd(f, &mut mx),
            "grab" => self.grab_upd(f, &mut mx),
            "dpw" => false,
            "dpulse" => self.dpulse_upd(f, &mut mx),
            "lariat" => self.lariat_upd(f, &mut mx),
            "bhole" => self.bhole_upd(f, &mut mx),
            "portal" => self.portal_upd(f, &mut mx),
            _ => self.hielo_field(f, &mut mx).unwrap_or(false),
        };
        f.kind = FieldKind::Mx(mx);
        out
    }

    /// Hasta dónde llega para lanzarse, si no es lo de su familia (M.reach).
    pub(super) fn mech_reach(c: &Cast) -> Option<f32> {
        match c.id.as_str() {
            "shadow-sneak" => Some(c.num("range", 200.0) + 20.0),
            "fire-spin" => Some(260.0),
            "ice-shard" => Some(World::shard_r(c) + 10.0),
            _ => None,
        }
    }

    /// ¿Puede lanzarse ya? (M.ready: Terratemblor, sólo si andas)
    pub(super) fn mech_ready(&self, c: &Cast) -> bool {
        match c.id.as_str() {
            "bulldoze" => c.evolved || self.player.moving,
            // (Rayo Solar se lanza solo desde su paso: planta_tick.)
            "solar-beam" | "discharge" => false,
            _ => true,
        }
    }

    /// Al parar un golpe con un escudo (M.block).
    pub(super) fn mech_block(&mut self, c: &Rc<Cast>) {
        match c.id.as_str() {
            "baneful-bunker" => self.bunker_block(c),
            "kings-shield" => self.kings_block(c),
            "spiky-shield" => self.spiky_block(c),
            _ => {}
        }
    }

    /// Lo que añade a un campo de su familia (M.field).
    pub(super) fn mech_field_extra(&mut self, f: &mut Field) {
        match f.c.id.as_str() {
            "psychic-terrain" => self.terrain_upd(f),
            "mud-bomb" => self.mudbomb_upd(f),
            "fire-pledge" => self.pledge_upd(f),
            _ => {}
        }
    }

    /// Lo de cada paso de un ataque (M.tick / M.idle).
    pub(super) fn mech_tick(&mut self, c: &Cast) {
        self.normal_tick(c);
        self.fuego_tick(c);
        self.planta_tick(c);
        self.electrico_tick(c);
        self.hielo_tick(c);
    }

    /// Un enemigo te toca (mxTouched: Cuerpo Pesado, Fortaleza...).
    pub(super) fn mech_touched(&mut self, ei: usize) {
        self.acero_touched(ei);
        if ei < self.enemies.len() {
            self.harden_touched(ei);
            self.spiky_touched(ei);
        }
    }

    /// Las figuras de los campos propios y de los estados.
    pub(super) fn mech_looks(&self, out: &mut Vec<(Look, String, f32)>) {
        for f in &self.fields {
            let FieldKind::Mx(mx) = &f.kind else { continue };
            let typ = f.c.typ.clone();
            let fade = ((f.life - f.t) * 4.0).clamp(0.0, 1.0);
            match mx.tag {
                "eye" => {
                    for id in &mx.ids {
                        if let Some(e) = self.enemies.iter().find(|e| e.id == *id && e.hp > 0.0) {
                            if f.t < 2.0 {
                                out.push((Look::Disc { pos: V2::new(e.pos.x, e.pos.y - e.r * 2.0 - 10.0), r: 4.0 }, "psychic".into(), 0.9));
                            } else {
                                let w = 7.0 * (1.0 - (f.t - 2.0) / 0.4).max(0.0) + 2.0;
                                out.push((Look::Line { a: e.pos, b: V2::new(e.pos.x, e.pos.y - 200.0), w: w * 2.0 }, "psychic".into(), 0.8 * fade));
                            }
                        }
                    }
                }
                "tk" => {
                    for id in &mx.ids {
                        if let Some(e) = self.enemies.iter().find(|e| e.id == *id && e.hp > 0.0) {
                            out.push((Look::Ring { pos: e.pos, r: e.r * 1.3, w: 2.0 }, "psychic".into(), 0.5));
                        }
                    }
                }
                "wave" => {
                    if !mx.done {
                        let r = 70.0 * (1.0 - (f.t * 3.0) % 1.0);
                        out.push((Look::Ring { pos: f.pos, r, w: 2.0 }, "psychic".into(), 0.6));
                    }
                }
                "mist" => {
                    let a = ((f.life - f.t) * 2.0).min(f.t * 5.0).clamp(0.0, 1.0);
                    let flash = f.c.evolved && mx.a > 0.4;
                    out.push((Look::Disc { pos: f.pos, r: f.r }, if flash { "water".into() } else { "ice".into() }, 0.22 * a));
                    out.push((Look::Disc { pos: f.pos, r: f.r * 0.6 }, "normal".into(), 0.15 * a));
                }
                "gey" => {
                    let a = ((f.life - f.t) / 0.12).min(f.t / 0.06).clamp(0.0, 1.0);
                    let h = f.c.st.height.max(120.0);
                    for (p, w) in &mx.pts {
                        let w = if *w > 0.0 { *w } else { mx.a };
                        out.push((Look::Rect { pos: V2::new(p.x, p.y - h / 2.0), hw: w / 2.0, hh: h / 2.0 }, "electric".into(), 0.4 * a));
                        out.push((Look::Rect { pos: V2::new(p.x, p.y - h / 2.0), hw: w * 0.12, hh: h / 2.0 }, "normal".into(), 0.7 * a));
                        out.push((Look::Disc { pos: *p, r: w * 0.6 }, typ.clone(), 0.5 * a));
                    }
                }
                "pool" | "patch" | "gas" | "bunker" | "acid" | "tsp" => {
                    let a = ((f.life - f.t) * 2.0).min(f.t * 6.0).clamp(0.0, 1.0);
                    let a = if f.life <= 0.0 { 1.0 } else { a };
                    let k = if mx.tag == "tsp" && mx.k >= 2 { "grass" } else { "poison" };
                    out.push((Look::Disc { pos: f.pos, r: f.r }, k.into(), 0.3 * a));
                    if mx.tag == "tsp" {
                        out.push((Look::Ring { pos: f.pos, r: f.r * 0.8, w: 2.0 }, "poison".into(), 0.6 * a));
                    }
                }
                "slime" => {
                    for (d, t) in &mx.pts {
                        out.push((Look::Disc { pos: *d, r: 6.0 }, "poison".into(), 0.6 * (1.0 - t / 1.5).max(0.0)));
                    }
                }
                "bomb" => {
                    out.push((Look::Disc { pos: f.pos, r: 6.0 }, String::new(), 0.3));
                    out.push((Look::Disc { pos: V2::new(f.pos.x, f.pos.y - mx.a - 6.0), r: 7.0 }, "poison".into(), 0.9));
                }
                "erupt" => {
                    let a = if mx.done { (1.0 - (f.t - 0.25) / 0.3).max(0.0) } else { 0.7 };
                    out.push((Look::Rect { pos: V2::new(f.pos.x, f.pos.y - 30.0), hw: 10.0 + 2.0 * mx.k as f32, hh: if mx.done { 30.0 + 10.0 * mx.k as f32 } else { 2.0 } }, "fire".into(), a));
                }
                "eq" => out.push((Look::Ring { pos: f.pos, r: 380.0 * (f.t / 0.3).min(1.0), w: 3.0 }, "ground".into(), 0.5 * (1.0 - f.t / f.life))),
                "stomp" => out.push((Look::Ring { pos: f.pos, r: f.r * (f.t / 0.4).min(1.0), w: 4.0 }, "ground".into(), 0.6)),
                "cal" => {
                    for (p, live) in &mx.pts {
                        if *live > 0.0 {
                            out.push((Look::Disc { pos: *p, r: f.r * 0.8 }, "steel".into(), 0.8));
                        }
                    }
                }
                "fis" => {
                    for j in 0..mx.pts.len().saturating_sub(1) {
                        out.push((Look::Line { a: mx.pts[j].0, b: mx.pts[j + 1].0, w: 6.0 }, String::new(), 0.6 * fade));
                    }
                }
                "qs" => {
                    out.push((Look::Disc { pos: f.pos, r: f.r }, "ground".into(), 0.35 * fade));
                    out.push((Look::Ring { pos: f.pos, r: f.r * (0.35 + 0.25 * ((self.time * 2.0) % 2.0)), w: 2.0 }, "rock".into(), 0.6 * fade));
                }
                "drill" => out.push((Look::Disc { pos: V2::new(f.pos.x, f.pos.y - 8.0), r: 8.0 }, "steel".into(), 0.9)),
                "post" => {
                    out.push((Look::Rect { pos: V2::new(f.pos.x, f.pos.y - 12.0), hw: 3.0, hh: 12.0 }, "ground".into(), 0.9 * fade));
                    if f.c.evolved {
                        out.push((Look::Disc { pos: f.pos, r: 70.0 }, "ghost".into(), 0.2 * fade));
                    }
                }
                "tor" => {
                    out.push((Look::Disc { pos: f.pos, r: f.r }, "flying".into(), 0.2 * fade));
                    for k in 0..4 {
                        let h = k as f32 * 16.0;
                        out.push((Look::Ring { pos: V2::new(f.pos.x, f.pos.y - h), r: 8.0 + k as f32 * 7.0, w: 2.0 }, "flying".into(), 0.6 * fade));
                    }
                }
                "aa" => out.push((Look::Ring { pos: f.pos, r: PLAYER_R * (3.0 - 2.0 * f.t / 0.5), w: 3.0 }, "electric".into(), 0.5)),
                "birds" => {
                    for (b, (p, _)) in mx.pts.iter().enumerate() {
                        let st = mx.ids.get(b * 4 + 1).copied().unwrap_or(0);
                        let h = if st >= 2 { 10.0 } else { super::mech_volador::BIRD_H };
                        out.push((Look::Disc { pos: *p, r: 5.0 }, String::new(), 0.22));
                        out.push((Look::Arc { pos: V2::new(p.x, p.y - h), r: 8.0, dir: -PI / 2.0, arc: 2.4 }, if f.c.evolved { "dark".into() } else { "flying".into() }, 0.95));
                    }
                }
                "tie" => {
                    let mut ps: Vec<V2> = mx.pts.iter().map(|p| p.0).collect();
                    ps.extend(mx.ids.iter().filter_map(|&id| self.enemies.iter().find(|e| e.id == id && e.hp > 0.0)).map(|e| V2::new(e.pos.x, e.pos.y - e.r)));
                    for k in 0..ps.len().saturating_sub(1) {
                        out.push((Look::Line { a: ps[k], b: ps[k + 1], w: 1.5 }, "normal".into(), 0.85 * fade));
                    }
                }
                "web" => {
                    out.push((Look::Disc { pos: f.pos, r: f.r }, "normal".into(), 0.12 * fade));
                    for k in 0..6 {
                        let a = k as f32 / 6.0 * PI;
                        let d = V2::new(a.cos() * f.r, a.sin() * f.r * 0.6);
                        out.push((Look::Line { a: f.pos.sub(d), b: f.pos.add_scaled(d, 1.0), w: 1.0 }, "normal".into(), 0.6 * fade));
                    }
                    out.push((Look::Ring { pos: f.pos, r: f.r * 0.5, w: 1.0 }, "normal".into(), 0.6 * fade));
                }
                "horn" => out.push((Look::Rect { pos: f.pos, hw: 6.0, hh: 1.5 }, "electric".into(), 0.4)),
                "hive" => out.push((Look::Disc { pos: V2::new(f.pos.x, f.pos.y - 10.0), r: 8.0 }, "electric".into(), 0.9 * fade)),
                "dp" => {
                    if !mx.done {
                        let k = (f.t / 0.45).clamp(0.0, 1.0);
                        out.push((Look::Disc { pos: f.pos, r: f.r * k }, "fire".into(), 0.15 + 0.25 * k));
                        out.push((Look::Ring { pos: f.pos, r: f.r, w: 2.0 }, "fire".into(), 0.8));
                        let off = if mx.done2 { 0.0 } else { k * k * 26.0 };
                        out.push((Look::Disc { pos: V2::new(f.pos.x + off, f.pos.y - 140.0 * (1.0 - k) - 10.0), r: 12.0 }, "fighting".into(), 0.95));
                    }
                }
                "crater" => {
                    out.push((Look::Disc { pos: f.pos, r: f.r * 0.8 }, "ground".into(), 0.45 * fade));
                    out.push((Look::Ring { pos: f.pos, r: f.r * 0.85, w: 3.0 }, "rock".into(), 0.7 * fade));
                }
                "mill" => {
                    for i in 0..4 {
                        let a = mx.a + f.t * 22.0 + i as f32 * PI / 2.0;
                        let d = V2::from_angle(a).scale(f.r * 0.5);
                        out.push((Look::Arc { pos: f.pos.add_scaled(d, 1.0), r: 8.0, dir: a, arc: 2.0 }, "fighting".into(), fade));
                    }
                }
                "holy" => {
                    let a = ((f.life - f.t) * 2.0).min(f.t * 4.0).clamp(0.0, 1.0);
                    out.push((Look::Disc { pos: f.pos, r: f.r }, "electric".into(), 0.12 * a));
                    out.push((Look::Ring { pos: f.pos, r: f.r, w: 2.0 }, "electric".into(), 0.6 * a));
                    let k = (f.t / 0.2).min(1.0);
                    for (s, _) in &mx.pts {
                        out.push((Look::Rect { pos: V2::new(s.x, s.y - 14.0 - (1.0 - k) * 120.0), hw: 2.5, hh: 12.0 }, "electric".into(), a));
                    }
                }
                "focus" => {
                    if !mx.done {
                        let k = (f.t / 0.7).min(1.0);
                        out.push((Look::Ring { pos: f.pos, r: PLAYER_R * (3.0 - 1.8 * k), w: 2.0 }, "normal".into(), 0.2 + 0.4 * k));
                    }
                }
                "vac" => out.push((Look::Ring { pos: f.pos, r: f.r * (1.0 - f.t / 0.3).max(0.2), w: 3.0 }, "fighting".into(), 0.5)),
                "hjk" => out.push((Look::Disc { pos: f.pos, r: 10.0 + mx.a * 0.2 }, String::new(), 0.25)),
                "xz" => {
                    let a = ((f.life - f.t) * 2.0).min(f.t * 8.0).clamp(0.0, 1.0);
                    for b in [mx.a + 0.785, mx.a - 0.785] {
                        let d = V2::new(b.cos() * f.r, b.sin() * f.r * 0.7);
                        out.push((Look::Line { a: f.pos.sub(d), b: f.pos.add_scaled(d, 1.0), w: 8.0 }, "poison".into(), 0.6 * a));
                    }
                }
                _ => {
                    self.roca_looks(f, mx, out);
                    self.fantasma_looks(f, mx, out);
                    self.dragon_looks(f, mx, out);
                    self.hada_looks(f, mx, out);
                    self.acero_looks(f, mx, out);
                    self.siniestro_looks(f, mx, out);
                    self.normal_looks(f, mx, fade, out);
                    self.fuego_looks(f, mx, fade, out);
                    self.agua_looks(f, mx, fade, out);
                    self.planta_looks(f, mx, fade, out);
                    self.electrico_looks(f, mx, fade, out);
                    self.hielo_looks(f, mx, fade, out);
                    World::zone_looks(f, mx, fade, out);
                }
            }
        }
        self.stuck_looks(out);
        self.solar_looks(out);
        self.discharge_looks(out);
    }

    // ---------------- ayudas comunes (las de combat.js) ----------------

    /// Un campo propio.
    pub(super) fn mx_field(&mut self, c: &Rc<Cast>, tag: &'static str, pos: V2, life: f32, r: f32, dmg: f32, mx: MxF) {
        self.fields.push(Field { kind: FieldKind::Mx(MxF { tag, ..mx }), pos, t: 0.0, life, r, dmg, c: c.clone(), gone: false });
    }

    /// Deja como mucho `keep` campos propios de esa etiqueta y ataque (se van los más viejos).
    pub(super) fn mx_trim(&mut self, tag: &str, id: &str, keep: usize) {
        let mut k = 0;
        for f in self.fields.iter_mut().rev() {
            if f.gone || f.c.id != id {
                continue;
            }
            if let FieldKind::Mx(m) = &f.kind {
                if m.tag == tag {
                    k += 1;
                    if k > keep {
                        f.gone = true;
                    }
                }
            }
        }
    }

    /// Índices de los enemigos vivos en el círculo.
    pub(super) fn foes_in(&self, p: V2, r: f32) -> Vec<usize> {
        (0..self.enemies.len()).filter(|&i| self.enemies[i].hp > 0.0 && self.enemies[i].pos.sub(p).len() <= r + self.enemies[i].r * 0.5).collect()
    }

    /// Golpe en un círculo (areaHit) → los golpeados.
    pub(super) fn area_hit(&mut self, c: &Cast, p: V2, r: f32, dmg: f32, knock: f32) -> Vec<usize> {
        let list = self.foes_in(p, r);
        for &ei in &list {
            let d = self.enemies[ei].pos.sub(p);
            self.hit(ei, dmg, c, d, knock);
        }
        if dmg > 0.0 {
            self.props_area(p, r, dmg);
        }
        list
    }

    /// Enemigos en el tramo a-b de ancho w, del principio al final (onSeg).
    pub(super) fn on_seg(&self, a: V2, b: V2, w: f32) -> Vec<usize> {
        let mut out: Vec<usize> =
            (0..self.enemies.len()).filter(|&i| self.enemies[i].hp > 0.0 && super::ataques::seg_dist2(a, b, self.enemies[i].pos) <= (w / 2.0 + self.enemies[i].r).powi(2)).collect();
        out.sort_by(|&x, &y| self.enemies[x].pos.sub(a).len().total_cmp(&self.enemies[y].pos.sub(a).len()));
        out
    }

    /// Golpea lo que hay en el tramo (hitSeg) → los golpeados.
    pub(super) fn hit_seg(&mut self, c: &Cast, a: V2, b: V2, w: f32, dmg: f32, knock: f32) -> Vec<usize> {
        let list = self.on_seg(a, b, w);
        for &ei in &list {
            self.hit(ei, dmg, c, b.sub(a), knock);
        }
        self.props_seg(a, b, w, dmg);
        list
    }

    /// Hasta dónde llega un rayo desde p con ángulo `ang` antes de una pared (rayLen).
    pub(super) fn ray_len(&self, p: V2, ang: f32, max: f32) -> f32 {
        let d = V2::from_angle(ang);
        let mut l = 8.0;
        while l < max {
            let q = p.add_scaled(d, l);
            if self.map.solid_at(q.x, q.y) {
                return l;
            }
            l += 8.0;
        }
        max
    }

    /// Lleva a un enemigo a (x, y) si cabe (si no, cerca) (tpEnemy).
    pub(super) fn tp_enemy(&mut self, ei: usize, to: V2) {
        for k in 0..6 {
            let q = if k == 0 { to } else { V2::new(to.x + self.rand(-30.0, 30.0), to.y + self.rand(-24.0, 24.0)) };
            if !self.map.solid_at(q.x, q.y) {
                self.enemies[ei].pos = q;
                return;
            }
        }
    }

    /// Confusión al tocar (confuseOn): con la probabilidad y los segundos del ataque (conf) o los dados.
    pub(super) fn confuse_on(&mut self, ei: usize, c: &Cast, p0: f32, t0: f32) {
        let (p, t) = (c.arr("conf", 0, p0), c.arr("conf", 1, t0));
        if self.rng.next_f32() < p {
            self.st_add(ei, K::Confuse, t, 0.0, StO::default());
        }
    }

    /// El enemigo más cercano a p a menos de r (sin `skip`).
    pub(super) fn nearest_skip(&self, p: V2, r: f32, skip: &[u32]) -> Option<usize> {
        let mut best: Option<(usize, f32)> = None;
        for (i, e) in self.enemies.iter().enumerate() {
            if e.hp <= 0.0 || skip.contains(&e.id) {
                continue;
            }
            let d = e.pos.sub(p).len();
            if d < r && best.is_none_or(|b| d < b.1) {
                best = Some((i, d));
            }
        }
        best.map(|b| b.0)
    }

    pub(super) fn idx_of(&self, id: u32) -> Option<usize> {
        self.enemies.iter().position(|e| e.id == id && e.hp > 0.0)
    }
}

/// Ayudas para las pruebas de los ataques únicos.
#[cfg(test)]
pub(super) mod prueba {
    use super::*;

    pub fn mundo_con(id: &str, evolved: bool) -> World {
        let mut w = World::new(9, Rc::new(crate::datos::real()), 25);
        w.spawn_off = true;
        w.player.moves = vec![OwnedMove { id: id.into(), lvl: 1, cd: 0.0, charges: 0, evolved, rr: vec![], pp: 0 }];
        w.player.hp_max = 1e9;
        w.player.hp = 1e9;
        w
    }

    pub fn pon(w: &mut World, pos: V2) -> usize {
        let f = w.datos.cast[0].list[0].clone();
        let mut e = w.make_enemy(&f, pos, 1.0, 0.0, 0.0, 1.0);
        e.hp = 1e6;
        e.hp_max = 1e6;
        e.dmg = 0.0;
        e.speed = 0.0;
        e.fa.behavior = "chase".into();
        e.types.clear();
        w.enemies.push(e);
        w.enemies.len() - 1
    }

    pub fn dano(w: &World, i: usize) -> f32 {
        w.enemies[i].hp_max - w.enemies[i].hp
    }

    /// Pasos con el jugador quieto.
    pub fn pasos(w: &mut World, n: usize) {
        for _ in 0..n {
            w.step(Input::default());
        }
    }
}
