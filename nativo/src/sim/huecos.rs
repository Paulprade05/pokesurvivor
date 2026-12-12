//! Huecos de ataque (player.js slots / setActive / cycle) y vínculos (fuse / overFuse) como la web.
//!
//! Sólo se lanzan los ataques del hueco ACTIVO; las recargas de los demás también corren. Se cambia de hueco con
//! 1-4, Q / E (o Tab) y LB / RB del mando. Al cambiar, el hueco nuevo no dispara antes de cuando lo habría hecho el
//! que dejas (swapLock), así cambiar rápido no da más disparos. Cada grieta ganada da un vínculo: une dos ataques
//! sueltos en un hueco (se lanzan a la vez) o añade uno al grupo, hasta 4; con los 4 juntos, cada vínculo más da
//! +8 % de daño a ese grupo (sobrefusión, hasta 8) y se abre el segundo hueco de objeto.

use super::*;

/// Ataques como mucho en un grupo (Player.BOND_MAX) y la sobrefusión (OVER_K, OVER_MAX).
pub const BOND_MAX: usize = 4;
pub const OVER_K: f32 = 0.08;
pub const OVER_MAX: u32 = 8;

/// Familias que no hacen daño (G.Moves.nonAttacking): con ellas la Cinta Elección deja cambiar.
pub(crate) fn non_attacking(kind: &str) -> bool {
    matches!(kind, "buff" | "ward" | "wipe")
}

impl Player {
    /// Los ataques del hueco activo (índices en `moves`).
    pub fn active_group(&self) -> &[usize] {
        self.slots.get(self.active).map(Vec::as_slice).unwrap_or(&[])
    }
    /// El grupo lleno (los 4 fusionados).
    pub fn full_group(&self) -> Option<&Vec<usize>> {
        self.slots.iter().find(|s| s.len() >= BOND_MAX)
    }
    /// Huecos de objeto: dos con los 4 fusionados.
    pub fn item_slots(&self) -> usize {
        if self.slot2 || self.full_group().is_some() { 2 } else { 1 }
    }
    /// × de la sobrefusión para el ataque i.
    pub fn over_k(&self, i: usize) -> f32 {
        match self.full_group() {
            Some(g) if self.over > 0 && g.contains(&i) => 1.0 + OVER_K * self.over as f32,
            _ => 1.0,
        }
    }
    pub fn can_over_fuse(&self) -> bool {
        self.bonds > 0 && self.over < OVER_MAX && self.full_group().is_some()
    }
}

/// Qué se puede hacer con un vínculo: (grupo a medias al que añadir, ataques sueltos). None: nada.
pub struct BondOpt {
    pub grow: Option<usize>,
    pub loose: Vec<usize>,
}

impl World {
    /// Huecos al día con los ataques (los aprendidos van a un hueco nuevo; fuera los que ya no están).
    pub(super) fn sync_slots(&mut self) {
        let n = self.player.moves.len();
        let p = &mut self.player;
        let total: usize = p.slots.iter().map(Vec::len).sum();
        if total == n && p.slots.iter().flatten().all(|&i| i < n) {
            return;
        }
        for s in &mut p.slots {
            s.retain(|&i| i < n);
        }
        p.slots.retain(|s| !s.is_empty());
        for i in 0..n {
            if !p.slots.iter().any(|s| s.contains(&i)) {
                p.slots.push(vec![i]);
            }
        }
        if p.active >= p.slots.len() {
            p.active = 0;
        }
    }

    /// Cambia al hueco i (setActive).
    pub fn set_active(&mut self, i: usize) {
        self.sync_slots();
        if i >= self.player.slots.len() || i == self.player.active {
            return;
        }
        let cur: Vec<usize> = self.player.active_group().to_vec();
        let kind = |w: &World, k: usize| w.datos.mv(&w.player.moves[k].id).map(|m| m.kind.clone()).unwrap_or_default();
        // Cinta Elección: no se cambia (salvo si el que llevas no hace daño).
        if self.player.item("choiceband").is_some_and(|it| !it.evo) && cur.iter().any(|&k| !non_attacking(&kind(self, k))) {
            return;
        }
        let mut own = f32::INFINITY;
        for &k in &cur {
            if kind(self, k) != "orbit" {
                own = own.min(self.player.moves[k].cd.max(0.0));
            }
        }
        let lock = (if own.is_finite() { own } else { 0.0 }).max(self.player.swap_lock);
        self.player.swap_lock = lock;
        self.player.active = i;
        // (Las órbitas del hueco que dejas se van.)
        self.shots.retain(|s| s.orb.is_none());
        for k in self.player.slots[i].clone() {
            if kind(self, k) == "orbit" {
                continue;
            }
            if let Some(c) = self.baked(k) {
                let cd = self.cooldown(&c);
                let m = &mut self.player.moves[k];
                m.cd = m.cd.max(lock.min(cd));
            }
        }
    }

    /// Hueco anterior (-1) o siguiente (+1).
    pub fn cycle_slot(&mut self, dir: i32) {
        self.sync_slots();
        let n = self.player.slots.len() as i32;
        if n == 0 {
            return;
        }
        let i = (self.player.active as i32 + dir).rem_euclid(n) as usize;
        self.set_active(i);
    }

    /// Lo que puede hacer ahora un vínculo (bondOptions).
    pub fn bond_options(&mut self) -> Option<BondOpt> {
        self.sync_slots();
        let p = &self.player;
        let loose: Vec<usize> = p.slots.iter().filter(|s| s.len() == 1).map(|s| s[0]).collect();
        let grow = p.slots.iter().position(|s| s.len() > 1 && s.len() < BOND_MAX);
        match grow {
            Some(g) if !loose.is_empty() => Some(BondOpt { grow: Some(g), loose }),
            Some(_) => None,
            None if loose.len() >= 2 => Some(BondOpt { grow: None, loose }),
            None => None,
        }
    }

    /// Ofrece el vínculo (game.js offerBond): cartas para unir ataques o, con los 4 juntos, la sobrefusión.
    pub(super) fn offer_bond(&mut self) {
        if self.player.bonds == 0 || self.offer.is_some() || self.player.hp <= 0.0 {
            return;
        }
        let Some(o) = self.bond_options() else {
            // Sin sueltos que unir y con el grupo lleno: sobrefusión directa.
            if self.player.can_over_fuse() {
                self.player.over += 1;
                self.player.bonds -= 1;
            }
            return;
        };
        let mut cards = vec![];
        match o.grow {
            Some(_) => {
                for &m in &o.loose {
                    cards.push(Card::Fuse(m, usize::MAX));
                }
            }
            None => {
                for (a, &x) in o.loose.iter().enumerate() {
                    for &y in &o.loose[a + 1..] {
                        cards.push(Card::Fuse(x, y));
                    }
                }
            }
        }
        if self.player.can_over_fuse() {
            cards.push(Card::Over);
        }
        self.offer = Some(Offer { cards, sel: 0, lvl: false });
    }

    /// Junta ataques (fuse): `b` = usize::MAX añade `a` al grupo a medias; si no, une `a` y `b` en un hueco nuevo.
    pub(super) fn fuse(&mut self, a: usize, b: usize) {
        self.sync_slots();
        let p = &mut self.player;
        let cur = p.slots.get(p.active).cloned();
        let target = if b == usize::MAX {
            match p.slots.iter().position(|s| s.len() > 1 && s.len() < BOND_MAX) {
                Some(g) => g,
                None => return,
            }
        } else {
            match p.slots.iter().position(|s| s.len() == 1 && s[0] == b) {
                Some(g) => g,
                None => return,
            }
        };
        let Some(from) = p.slots.iter().position(|s| s.len() == 1 && s[0] == a) else { return };
        if from == target {
            return;
        }
        p.slots[target].push(a);
        let tg = p.slots[target].clone();
        p.slots.remove(from);
        // Se pasa al grupo (con la Cinta Elección, sigues donde estabas si queda).
        let locked = p.item("choiceband").is_some_and(|it| !it.evo);
        let keep = cur.and_then(|c| p.slots.iter().position(|s| *s == c));
        p.active = match (locked, keep) {
            (true, Some(k)) => k,
            _ => p.slots.iter().position(|s| *s == tg).unwrap_or(0),
        };
        p.bonds = p.bonds.saturating_sub(1);
        self.shots.retain(|s| s.orb.is_none());
        let slots0 = 1;
        if self.player.item_slots() > slots0 {
            self.banner = Some((Banner::Item(String::new(), 3), 3.2));
        }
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

    fn mv(id: &str) -> OwnedMove {
        OwnedMove { id: id.into(), lvl: 1, cd: 0.0, charges: 0, evolved: false, rr: vec![], pp: 0 }
    }

    #[test]
    fn solo_dispara_el_hueco_activo() {
        let mut w = mundo();
        w.player.moves = vec![mv("ember"), mv("water-gun")];
        w.enemies.push(crate::sim::tests_foe(80.0, 1e6, 0.0));
        for _ in 0..30 {
            w.step(Input::default());
        }
        assert!(w.shots.iter().all(|s| s.c.id == "ember"), "sólo Ascuas");
        // Recargas: corren también en el otro hueco.
        w.player.moves[1].cd = 1.0;
        w.step(Input::default());
        assert!(w.player.moves[1].cd < 1.0);
        // Cambiar: el nuevo no dispara antes que el de antes.
        w.player.moves[0].cd = 0.5;
        w.player.moves[1].cd = 0.0;
        w.set_active(1);
        assert_eq!(w.player.active, 1);
        let cd = w.cooldown(&w.baked(1).unwrap());
        assert!(w.player.moves[1].cd >= 0.5f32.min(cd) - 1e-4 && w.player.moves[1].cd > 0.0);
    }

    #[test]
    fn vinculo_une_y_sobrefusion() {
        let mut w = mundo();
        w.player.moves = vec![mv("ember"), mv("water-gun"), mv("tackle"), mv("gust")];
        w.player.bonds = 1;
        w.offer_bond();
        let o = w.offer.clone().unwrap();
        assert_eq!(o.cards.len(), 6);
        w.choose(Input { confirm: true, ..Default::default() });
        assert_eq!(w.player.slots.len(), 3);
        assert_eq!(w.player.active_group().len(), 2);
        // Dos más: los 4 juntos y dos huecos de objeto.
        for _ in 0..2 {
            w.player.bonds = 1;
            w.offer_bond();
            w.choose(Input { confirm: true, ..Default::default() });
        }
        assert_eq!(w.player.slots.len(), 1);
        assert_eq!(w.player.item_slots(), 2);
        w.player.bonds = 1;
        w.offer_bond();
        assert_eq!(w.player.over, 1);
        assert!((w.player.over_k(0) - 1.08).abs() < 1e-5);
    }
}
