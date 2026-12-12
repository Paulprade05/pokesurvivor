//! Objetos del mapa en partida (world.js damageProp/destroyProp e interact.js): romper rocas y hierba con
//! los ataques y lo que sueltan, cofres (botón «abrir»), cofres con candado (mantenerlo 3,5 s), torres de
//! poder, manantiales y trampas. Y lo que se coge del suelo además de la experiencia (pickup.js / game.js
//! onCollect): bayas, imanes, bombas y monedas.

use super::ataques::FxKind;
use super::*;
use crate::map::PropT;

/// Lo que hay en el suelo.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Pick {
    #[default]
    Xp,
    /// Baya: cura el 30 % de la vida.
    Heal,
    /// Imán: todo lo del suelo vuela hacia ti.
    Magnet,
    /// Bomba: daña a todos los que se ven.
    Bomb,
    /// Monedas (cuántas).
    Coin(u32),
    /// Objeto equipable (índice en ITEMS, rareza).
    Item(usize, u8),
}

/// Cofre con candado: segundos con el botón mantenido.
pub const CHEST_TIME: f32 = 3.5;
/// Poder de una torre: segundos.
pub const POWER_TIME: f32 = 25.0;
const TRAP_R: f32 = 74.0;
/// Montones de 5 monedas de un jefe.
const BOSS_COINS: usize = 17;

impl World {
    fn drop_pick(&mut self, kind: Pick, at: V2) {
        self.gems.push(Gem { pos: at, xp: 0.0, pulled: false, kind });
    }

    fn drop_xp(&mut self, at: V2, xp: f32) {
        self.gems.push(Gem { pos: at, xp, pulled: false, kind: Pick::Xp });
    }

    /// Lo que suelta un enemigo al caer además de su experiencia (dropXp): a veces una baya, un imán o una bomba;
    /// un jefe, una baya, un imán y monedas.
    pub(super) fn kill_drops(&mut self, at: V2, boss: bool, legend: bool) {
        if boss {
            let coin = |w: &mut World, n: usize, v: u32, dx: f32, dy: f32| {
                for _ in 0..n {
                    let p = V2::new(at.x + w.rand(-dx, dx), at.y + w.rand(-dy, dy));
                    w.drop_pick(Pick::Coin(v), p);
                }
            };
            self.drop_pick(Pick::Heal, V2::new(at.x + 24.0, at.y));
            self.drop_pick(Pick::Magnet, V2::new(at.x - 24.0, at.y));
            // (Los legendarios, sus monedas aparte: enemy.js die.)
            if !legend {
                coin(self, BOSS_COINS, 5, 40.0, 28.0);
            }
            // Todos los jefes: 10 montones de 5 y siempre un objeto equipable (de los buenos).
            coin(self, 10, 5, 40.0, 30.0);
            let (k, r) = self.roll_item(true);
            self.drop_pick(Pick::Item(k, r), V2::new(at.x - 26.0, at.y - 10.0));
            if legend {
                coin(self, 10, 8, 50.0, 35.0);
                coin(self, 40, 5, 60.0, 42.0);
            }
            return;
        }
        let r = self.rng.next_f32();
        if r < 0.012 {
            let p = V2::new(at.x + self.rand(-8.0, 8.0), at.y);
            self.drop_pick(Pick::Heal, p);
        } else if r < 0.020 {
            self.drop_pick(Pick::Magnet, at);
        } else if r < 0.026 {
            self.drop_pick(Pick::Bomb, at);
        }
    }

    /// Coger algo que no es experiencia (onCollect).
    pub(super) fn pick_up(&mut self, kind: Pick) {
        match kind {
            Pick::Xp => {}
            Pick::Heal => self.heal_player(self.player.hp_max * 0.3),
            Pick::Item(k, r) => self.give_item(k, r),
            Pick::Magnet => {
                for g in &mut self.gems {
                    g.pulled = true;
                }
            }
            Pick::Bomb => {
                let pp = self.player.pos;
                let d = 60.0 + self.player.level as f32 * 14.0;
                // (Los que se ven: un círculo como la pantalla.)
                for ei in self.foes_in(pp, 700.0) {
                    let to = self.enemies[ei].pos.sub(pp);
                    self.hurt_raw(ei, d, to, 160.0);
                }
                self.fx(FxKind::Ring { r0: 20.0, r: 700.0 }, pp, 0.5, "fire");
            }
            Pick::Coin(n) => self.run_coins += n,
        }
    }

    /// Daño sin tipos ni ganchos (e.hurt): bombas y trampas.
    pub(super) fn hurt_raw(&mut self, ei: usize, d: f32, dir: V2, knock: f32) {
        let now = self.time;
        let e = &mut self.enemies[ei];
        if e.hp <= 0.0 {
            return;
        }
        let id = e.id;
        e.hp -= d;
        e.flash = 0.12;
        if knock > 0.0 && !e.boss {
            let n = dir.norm();
            e.pos = e.pos.add_scaled(n, knock * 0.12);
        }
        if e.hit_t0.is_none() {
            e.hit_t0 = Some(now);
        }
        self.note_dmg(id, d);
    }

    // ---------------- romper ----------------

    /// Daño a un objeto (damageProp) → true si se rompe.
    pub(super) fn damage_prop(&mut self, k: usize, amount: f32) -> bool {
        let p = &mut self.map.props[k];
        if p.gone || !p.destructible() || p.hp <= 0.0 {
            return false;
        }
        p.hp -= amount;
        p.flash = 0.08;
        if p.hp <= 0.0 {
            self.destroy_prop(k);
            return true;
        }
        false
    }

    /// Los objetos que se rompen dentro de un círculo (rocas y hierba), con ese daño.
    pub(super) fn props_area(&mut self, at: V2, r: f32, dmg: f32) {
        for k in self.map.props_in(at.x, at.y, r) {
            self.damage_prop(k, dmg);
        }
    }

    /// Los que tocan un segmento.
    pub(super) fn props_seg(&mut self, a: V2, b: V2, w: f32, dmg: f32) {
        let mid = V2::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
        for k in self.map.props_in(mid.x, mid.y, b.sub(a).len() / 2.0 + w) {
            let p = self.map.props[k].pos();
            if super::ataques::seg_dist2(a, b, p) <= (w / 2.0 + self.map.props[k].r).powi(2) {
                self.damage_prop(k, dmg);
            }
        }
    }

    /// Se rompe o se abre (destroyProp): lo que suelta.
    pub(super) fn destroy_prop(&mut self, k: usize) {
        self.map.remove_prop(k);
        let p = self.map.props[k].clone();
        let at = p.pos();
        self.sounds.push(crate::audio::Sfx::new(match p.t {
            PropT::Grass => "grass",
            PropT::Chest | PropT::BigChest => "chest",
            _ => "break",
        }));
        match p.t {
            PropT::Grass => {
                let r = self.rng.next_f32();
                if r < 0.05 {
                    self.drop_pick(Pick::Heal, at);
                } else if r < 0.11 {
                    self.drop_pick(Pick::Coin(1), at);
                }
            }
            PropT::Rock => {
                self.fx(FxKind::Ring { r0: 4.0, r: 26.0 }, at, 0.3, "rock");
                let r = self.rng.next_f32();
                if r < 0.40 {
                    self.drop_xp(at, 6.0);
                }
                if r > 0.75 {
                    self.drop_pick(Pick::Coin(2), at);
                }
                if r > 0.94 {
                    self.drop_pick(Pick::Heal, V2::new(at.x + 8.0, at.y));
                }
            }
            PropT::Chest => {
                self.fx(FxKind::Ring { r0: 6.0, r: 46.0 }, at, 0.45, "electric");
                let n = 4 + (self.rng.next_f32() * 4.0) as usize;
                for _ in 0..n {
                    let q = V2::new(at.x + self.rand(-14.0, 14.0), at.y + self.rand(-10.0, 10.0));
                    self.drop_pick(Pick::Coin(3), q);
                }
                let k = if self.rng.next_f32() < 0.5 { Pick::Heal } else { Pick::Magnet };
                self.drop_pick(k, at);
                self.drop_xp(at, 20.0);
                if self.rng.next_f32() < 0.08 {
                    let (k, r) = self.roll_item(false);
                    self.drop_pick(Pick::Item(k, r), V2::new(at.x, at.y - 12.0));
                }
                self.chests += 1;
            }
            PropT::BigChest => {
                self.log.chests += 1;
                self.fx(FxKind::Ring { r0: 6.0, r: 80.0 }, at, 0.6, "electric");
                for _ in 0..9 {
                    let q = V2::new(at.x + self.rand(-22.0, 22.0), at.y + self.rand(-14.0, 14.0));
                    self.drop_pick(Pick::Coin(4), q);
                }
                for _ in 0..18 {
                    let q = V2::new(at.x + self.rand(-26.0, 26.0), at.y + self.rand(-16.0, 16.0));
                    self.drop_pick(Pick::Coin(5), q);
                }
                // Un objeto de los buenos (50 %) y experiencia para subir un nivel (G.Game.levelXp).
                if self.rng.next_f32() < 0.5 {
                    let (k, r) = self.roll_item(true);
                    self.drop_pick(Pick::Item(k, r), V2::new(at.x + 14.0, at.y - 14.0));
                }
                let xp = self.player.xp_next;
                self.drop_xp(at, xp / self.player.xp_mul());
                self.chests += 1;
            }
            PropT::Trap => self.trap_effect(&p),
            _ => {}
        }
    }

    // ---------------- interactivos (interact.js) ----------------

    /// Cada paso: manantiales, torres, trampas y cofres alrededor de ti; el poder que llevas y los destellos.
    pub(super) fn tick_props(&mut self, open_held: bool) {
        for p in &mut self.map.props {
            if p.flash > 0.0 {
                p.flash -= DT;
            }
        }
        if self.player.power.1 > 0.0 {
            self.player.power.1 -= DT;
        }
        let pp = self.player.pos;
        let alive = self.player.hp > 0.0;
        let list = self.map.props_in(pp.x, pp.y, 720.0);
        // Cofres: sólo el más cercano a tu alcance.
        let mut near: Option<(usize, f32)> = None;
        for &k in &list {
            let p = &self.map.props[k];
            if !matches!(p.t, PropT::Chest | PropT::BigChest) {
                continue;
            }
            let d2 = (p.x - pp.x).powi(2) + (p.y - pp.y).powi(2);
            let reach = 46f32.max(p.r + PLAYER_R + 24.0);
            if alive && d2 < reach * reach && near.is_none_or(|n| d2 < n.1) {
                near = Some((k, d2));
            }
        }
        self.near_chest = near.map(|n| n.0);
        let held = near.is_some() && open_held;
        for &k in &list {
            let p = &mut self.map.props[k];
            if p.open > 0.0 && !(held && Some(k) == self.near_chest) {
                p.open = (p.open - DT * 1.5).max(0.0);
            }
        }
        if let Some(k) = self.near_chest {
            match self.map.props[k].t {
                PropT::Chest => {
                    if open_held && !self.open_was {
                        self.near_chest = None;
                        self.destroy_prop(k);
                    }
                }
                _ => {
                    if held {
                        self.map.props[k].open += DT;
                        if self.map.props[k].open >= CHEST_TIME {
                            self.map.props[k].open = 0.0;
                            self.near_chest = None;
                            self.destroy_prop(k);
                        }
                    }
                }
            }
        }
        self.open_was = open_held;
        for k in list {
            let p = &self.map.props[k];
            if p.gone {
                continue;
            }
            let fy = if matches!(p.t, PropT::Spring | PropT::Trap) { p.y - 8.0 } else { p.y };
            let d2 = (p.x - pp.x).powi(2) + (fy - pp.y).powi(2);
            match p.t {
                PropT::Spring => self.spring(k, d2),
                PropT::Altar => {
                    if !p.used && alive && d2 < 30f32.max(p.r + PLAYER_R + 14.0).powi(2) {
                        let (kind, at) = (p.kind, p.pos());
                        self.map.props[k].used = true;
                        self.player.power = (kind, POWER_TIME);
                        self.fx(FxKind::Ring { r0: 8.0, r: 90.0 }, V2::new(at.x, at.y - 20.0), 0.6, "electric");
                    }
                }
                PropT::Trap => {
                    let at = V2::new(p.x, p.y - 8.0);
                    let me = alive && d2 < 13.0 * 13.0;
                    let foe = self.foes_in(at, 3.0).into_iter().any(|i| !World::flies(&self.enemies[i]));
                    if me || foe {
                        self.destroy_prop(k);
                    }
                }
                _ => {}
            }
        }
    }

    fn spring(&mut self, k: usize, d2: f32) {
        let p = &mut self.map.props[k];
        if p.charge < 1.0 {
            p.charge = (p.charge + DT / 45.0).min(1.0);
        }
        // Seco hasta recargarse a 0,15.
        if p.dry && p.charge >= 0.15 {
            p.dry = false;
        }
        if p.charge >= 1.0 {
            p.told = false;
        }
        let pl = &mut self.player;
        if p.dry || pl.hp <= 0.0 || d2 > 26.0 * 26.0 || pl.hp >= pl.hp_max {
            return;
        }
        pl.hp = (pl.hp + pl.hp_max * 0.14 * DT).min(pl.hp_max);
        p.charge = (p.charge - DT * 0.09).max(0.0);
        if p.charge <= 0.02 {
            p.dry = true;
            p.told = true;
        }
    }

    /// Una trampa salta: veneno, pegajosa o explosiva, a los de alrededor y a ti si estás dentro.
    fn trap_effect(&mut self, p: &crate::map::Prop) {
        let at = V2::new(p.x, p.y - 8.0);
        let k = p.kind;
        let typ = ["poison", "grass", "fire"][k.min(2) as usize];
        self.fx(FxKind::Ring { r0: 6.0, r: TRAP_R }, at, 0.5, typ);
        let lvl = self.player.level as f32;
        for ei in self.foes_in(at, TRAP_R) {
            let d = self.enemies[ei].pos.sub(at);
            match k {
                0 => {
                    let e = &mut self.enemies[ei];
                    e.st.poison = (e.st.poison + 5.0).min(8.0);
                    e.st.poison_t = e.st.poison_t.max(4.0);
                    self.hurt_raw(ei, 14.0 + lvl * 3.0, d, 0.0);
                }
                1 => {
                    let e = &mut self.enemies[ei];
                    e.st.slow = e.st.slow.max(0.65);
                    e.st.slow_t = e.st.slow_t.max(4.5);
                    self.hurt_raw(ei, 4.0, d, 0.0);
                }
                _ => self.hurt_raw(ei, 90.0 + lvl * 18.0, d, 220.0),
            }
        }
        let pp = self.player.pos;
        // (Levitación y Muro Mágico: nada; Flexibilidad y parecidas, la pegajosa no frena.)
        let (lev, proof, steady) = self.ab.fx.as_ref().map_or((false, false, false), |f| (f.levitate, f.trap_proof, f.steady));
        if self.player.hp > 0.0 && pp.sub(at).len() < TRAP_R * 0.7 && !lev && !proof && !(k == 1 && steady) {
            self.player.iframe = 0.0;
            let mx = self.player.hp_max;
            match k {
                0 => {
                    self.hurt_player_raw(mx * 0.1);
                }
                1 => {
                    self.ps.slow = self.ps.slow.max(3.5);
                }
                _ => {
                    self.hurt_player_raw(mx * 0.2);
                }
            }
        }
    }

    /// Daño al jugador sin tipo (trampas).
    pub(super) fn hurt_player_raw(&mut self, d: f32) {
        if self.god {
            return;
        }
        self.dmg_taken += d.min(self.player.hp.max(0.0));
        self.player.hp -= d;
        self.player.hurt = 0.2;
        self.player.iframe = 0.45;
    }

    /// Los disparos tuyos contra los objetos (resolve): lo sólido que no se rompe los para; rocas y hierba
    /// se llevan el golpe (una vez por disparo) y lo sólido gasta perforación. → true: el disparo se acaba.
    pub(super) fn shot_props(&mut self, p: &mut super::ataques::Shot) -> bool {
        if !p.air && !p.ricochet && p.orb.is_none() {
            if let Some(k) = self.map.solid_prop_near(p.pos.x, p.pos.y, p.r) {
                if !self.map.props[k].destructible() {
                    return true;
                }
            }
        }
        for k in self.map.props_in(p.pos.x, p.pos.y, p.r) {
            let id = k as u32;
            if p.phits.contains(&id) {
                continue;
            }
            p.phits.push(id);
            let solid = self.map.props[k].solid;
            self.damage_prop(k, p.dmg);
            if solid && !p.air && p.orb.is_none() {
                if p.pierce > 0 {
                    p.pierce -= 1;
                } else {
                    return true;
                }
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::super::mech::prueba::*;
    use super::*;

    fn cerca(w: &World, t: PropT) -> usize {
        w.map.props.iter().enumerate().filter(|(_, p)| p.t == t && !p.gone).min_by(|a, b| (a.1.x.hypot(a.1.y)).total_cmp(&b.1.x.hypot(b.1.y))).unwrap().0
    }

    #[test]
    fn hierba_y_rocas_se_rompen() {
        let mut w = mundo_con("tackle", false);
        let g = cerca(&w, PropT::Grass);
        let at = w.map.props[g].pos();
        w.props_area(at, 10.0, 5.0);
        assert!(w.map.props[g].gone);
        let r = cerca(&w, PropT::Rock);
        let (tx, ty) = (w.map.props[r].tx, w.map.props[r].ty);
        assert!(w.map.prop_at_tile(tx, ty).is_some());
        let at = w.map.props[r].pos();
        w.props_area(at, 10.0, 100.0);
        assert!(w.map.props[r].gone);
        assert!(w.map.prop_at_tile(tx, ty).is_none());
    }

    #[test]
    fn cofre_se_abre_con_el_boton_y_suelta_botin() {
        let mut w = mundo_con("tackle", false);
        w.god = true;
        let c = cerca(&w, PropT::Chest);
        let at = w.map.props[c].pos();
        w.player.pos = V2::new(at.x, at.y + 30.0);
        let n0 = w.gems.len();
        w.tick_props(false);
        assert_eq!(w.near_chest, Some(c));
        w.tick_props(true);
        assert!(w.map.props[c].gone);
        assert!(w.gems.len() > n0 + 4);
    }

    #[test]
    fn cofre_con_candado_hay_que_mantener() {
        let mut w = mundo_con("tackle", false);
        let c = cerca(&w, PropT::BigChest);
        let at = w.map.props[c].pos();
        w.player.pos = V2::new(at.x, at.y + 34.0);
        for _ in 0..60 {
            w.tick_props(true);
        }
        assert!(!w.map.props[c].gone);
        for _ in 0..200 {
            w.tick_props(true);
        }
        assert!(w.map.props[c].gone);
        assert!(w.gems.iter().filter(|g| matches!(g.kind, Pick::Coin(_))).count() >= 27);
    }

    #[test]
    fn torre_da_poder_y_manantial_cura() {
        let mut w = mundo_con("tackle", false);
        let a = cerca(&w, PropT::Altar);
        let at = w.map.props[a].pos();
        w.player.pos = V2::new(at.x, at.y + 20.0);
        w.tick_props(false);
        assert!(w.map.props[a].used);
        assert!(w.player.power.1 > 0.0);
        let s = cerca(&w, PropT::Spring);
        let at = w.map.props[s].pos();
        w.player.pos = V2::new(at.x, at.y - 8.0);
        w.player.hp = w.player.hp_max * 0.5;
        let h0 = w.player.hp;
        for _ in 0..30 {
            w.tick_props(false);
        }
        assert!(w.player.hp > h0);
    }

    #[test]
    fn trampa_salta_con_un_enemigo() {
        let mut w = mundo_con("tackle", false);
        let t = cerca(&w, PropT::Trap);
        let at = w.map.props[t].pos();
        w.player.pos = V2::new(at.x + 300.0, at.y);
        let e = pon(&mut w, V2::new(at.x, at.y - 8.0));
        w.enemies[e].pos = V2::new(at.x, at.y - 8.0);
        w.tick_props(false);
        assert!(w.map.props[t].gone);
        assert!(w.enemies[e].hp < w.enemies[e].hp_max);
    }

    #[test]
    fn baya_iman_monedas() {
        let mut w = mundo_con("tackle", false);
        w.player.hp = 10.0;
        w.pick_up(Pick::Heal);
        assert!(w.player.hp > 10.0);
        w.pick_up(Pick::Coin(3));
        assert_eq!(w.run_coins, 3);
    }
}
