//! Megaevolución en la partida (systems/mega.js). Tu Pokémon lleva la megapiedra (la compra en la tienda con el
//! Mega-Aro y su versión con mega del gacha) y la usa con Z / X del mando. La Energía Mega se llena con enemigos
//! derrotados (kills + jefes × 30, hacen falta 300); sólo en su forma final. Dura 75 s: stats, tipos, habilidad y
//! sprite de la mega, y recibe un 15 % menos. Con dos (X e Y) sale una carta para elegir.

use std::rc::Rc;

use super::{Banner, Card, Offer, World};

pub const DUR: f32 = 75.0;
pub const NEED: f32 = 300.0;
pub const BOSS: u32 = 30;
pub const IN_K: f32 = 0.85;

/// Estado de la mega (pl.mg). None si tu Pokémon no lleva piedra.
#[derive(Clone, Debug, Default)]
pub struct MegaSt {
    /// Las que puede usar (la última comprada primero) y la de ahora.
    pub ids: Vec<u32>,
    pub id: u32,
    /// Lo que queda activa (s); 0 si no.
    pub t: f32,
    /// Lo contado al empezar a cargar.
    pub k0: u32,
    pub uses: u32,
    pub said: bool,
    /// Cuándo se pulsó sin estar lista (para enseñar la pista).
    pub hint_at: f32,
    /// Forma y habilidad de antes.
    base: u32,
    own: String,
}

impl World {
    /// Pone las megas que lleva (al empezar).
    pub fn set_megas(&mut self, ids: Vec<u32>) {
        let ids: Vec<u32> = ids.into_iter().filter(|&i| self.datos.mega(i).is_some()).collect();
        self.mega = ids.first().copied().map(|id| MegaSt { id, ids, ..Default::default() });
    }
    fn mega_score(&self) -> u32 {
        self.kills + self.bosses_down * BOSS
    }
    pub fn mega_active(&self) -> bool {
        self.mega.as_ref().is_some_and(|g| g.t > 0.0)
    }
    /// Energía de 0 a 1 (mientras dura no carga).
    pub fn mega_energy(&self) -> f32 {
        match &self.mega {
            Some(g) if g.t <= 0.0 => ((self.mega_score().saturating_sub(g.k0)) as f32 / NEED).clamp(0.0, 1.0),
            _ => 0.0,
        }
    }
    /// ¿Ya está en su forma final?
    pub fn mega_final(&self) -> bool {
        self.player.dex == self.chosen || self.mega_active()
    }
    pub fn mega_ready(&self) -> bool {
        self.mega.as_ref().is_some_and(|g| g.t <= 0.0) && self.mega_final() && self.mega_energy() >= 1.0
    }

    /// Pulsar Z. Con dos megas y sin id, sale la carta para elegir.
    pub fn mega_use(&mut self, id: Option<u32>) -> bool {
        let Some(g) = &self.mega else { return false };
        if self.player.hp <= 0.0 {
            return false;
        }
        if !self.mega_ready() {
            let t = self.time;
            if let Some(g) = &mut self.mega {
                g.hint_at = t;
            }
            self.sounds.push(crate::audio::Sfx::new("error"));
            return false;
        }
        if id.is_some_and(|i| !g.ids.contains(&i)) {
            return false;
        }
        if id.is_none() && g.ids.len() > 1 {
            self.offer = Some(Offer { cards: g.ids.iter().map(|&i| Card::Mega(i)).collect(), sel: 0, lvl: false });
            return false;
        }
        let id = id.unwrap_or(g.id);
        let Some(m) = self.datos.mega(id).cloned() else { return false };
        let (base, own) = (self.player.dex, self.ab.id.clone());
        let g = self.mega.as_mut().unwrap();
        g.id = id;
        g.base = base;
        g.own = own;
        g.t = DUR;
        g.uses += 1;
        let abil = if m.abil.is_empty() { None } else { Some(m.abil.clone()) };
        self.mega_swap(id, abil.as_deref());
        self.player.iframe = self.player.iframe.max(1.55);
        self.evo.t = 0.5;
        let from = self.datos.poke(self.chosen).map(|p| p.name.clone()).unwrap_or_default();
        let from_en = self.datos.tr(&from, true).to_string();
        self.banner = Some((Banner::Text(format!("¡{from} megaevoluciona en {}!", m.name.0), format!("{from_en} Mega Evolves into {}!", m.name.1)), 3.0));
        self.sounds.push(crate::audio::Sfx::new("legend"));
        self.log.megas += 1;
        true
    }

    /// Cambia de forma sin la evolución de verdad (Player.evolve sin curar): la vida máxima sube o baja lo que la base.
    fn mega_swap(&mut self, to: u32, abil: Option<&str>) {
        let (Some(old), Some(new)) = (self.datos.poke(self.player.dex).cloned(), self.datos.poke(to).cloned()) else { return };
        if let Some(a) = abil {
            self.ab.id = a.to_string();
        }
        if !self.ab.id.is_empty() {
            self.ab.fx = Some(Rc::new(super::hab_fx::of(&self.ab.id, &new.types)));
        }
        let hp_mul = self.ab.fx.as_ref().map_or(1.0, |f| f.hp_mul);
        let p = &mut self.player;
        let up = ((new.hp - old.hp) * hp_mul).round();
        p.hp_max = (p.hp_max + up).max(1.0);
        p.hp = (p.hp + up.max(0.0)).clamp(1.0, p.hp_max);
        p.dex = to;
        p.types = new.types.clone();
        self.form_stats(&new);
        if !self.player.items.is_empty() {
            self.items_refresh();
        }
    }

    /// Vuelve a la forma normal.
    fn mega_end(&mut self) {
        let score = self.mega_score();
        let Some(g) = self.mega.as_mut() else { return };
        g.t = 0.0;
        g.k0 = score;
        g.said = false;
        let (base, own) = (g.base, g.own.clone());
        self.ab.id = own;
        self.mega_swap(base, None);
    }

    /// Cada paso.
    pub(super) fn mega_tick(&mut self, dt: f32) {
        let Some(g) = self.mega.as_mut() else { return };
        if g.t > 0.0 {
            g.t -= dt;
            if g.t <= 0.0 {
                self.mega_end();
            }
            return;
        }
        if !g.said && self.mega_ready() {
            self.mega.as_mut().unwrap().said = true;
            self.banner = Some((Banner::Text("¡Megaevolución lista!".into(), "Mega Evolution ready!".into()), 3.0));
            self.sounds.push(crate::audio::Sfx::new("confirm"));
        }
    }

    /// Texto de la carta para elegir mega (X o Y).
    pub(super) fn mega_card_text(&self, id: u32, en: bool) -> (String, String) {
        let Some(m) = self.datos.mega(id) else { return (String::new(), String::new()) };
        let types: Vec<String> = m.mon.types.iter().map(|t| super::type_label(t, en)).collect();
        let ab = self.datos.abil.get(&m.abil).map(|a| if en { a.1.clone() } else { a.0.clone() }).unwrap_or_default();
        let name = if en { &m.name.1 } else { &m.name.0 };
        (name.clone(), format!("{} · {}{ab}", types.join(" / "), if ab.is_empty() { "" } else if en { "Ability: " } else { "Habilidad: " }))
    }

    /// La pista del hueco cuando no está lista.
    pub fn mega_hint(&self, en: bool) -> String {
        if !self.mega_final() {
            let n = self.datos.poke(self.chosen).map(|p| self.datos.tr(&p.name, en).to_string()).unwrap_or_default();
            return if en { format!("Mega: on reaching {n}") } else { format!("Mega: al llegar a {n}") };
        }
        (if en { "Mega: defeat enemies" } else { "Mega: derrota enemigos" }).to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn megaevoluciona_y_vuelve() {
        let d = Rc::new(crate::datos::real());
        assert_eq!(d.mega_ids(6), &[10034, 10035]);
        let m = d.mega(10033).unwrap();
        assert_eq!((m.dex, m.name.0.as_str(), m.abil.as_str()), (3, "Mega-Venusaur", "thick-fat"));
        assert!(d.poke(10033).is_some_and(|p| p.types == ["grass", "poison"]));
        let mut w = World::new(3, d.clone(), 3);
        w.spawn_off = true;
        w.god = true;
        w.set_megas(vec![10033]);
        assert!(!w.mega_ready(), "Bulbasaur: aún no es la final");
        w.evolve_to(2);
        w.evolve_to(3);
        assert!(w.mega_final());
        assert!(!w.mega_ready(), "sin energía");
        assert!(!w.mega_use(None));
        w.kills = 290;
        w.bosses_down = 1;
        assert!(w.mega_ready());
        let (hp0, df0, pa0) = (w.player.hp_max, w.player.taken_ph, w.player.pa);
        assert!(w.mega_use(None));
        assert_eq!(w.player.dex, 10033);
        assert_eq!(w.ab.id, "thick-fat");
        assert!(w.player.pa > pa0 && w.player.taken_ph < df0);
        let a = w.incoming(100.0, "", true);
        assert!(w.mega_energy() == 0.0);
        for _ in 0..((DUR + 0.5) / crate::sim::DT) as u32 {
            w.step(crate::sim::Input::default());
        }
        assert_eq!(w.player.dex, 3, "vuelve a Venusaur");
        assert_eq!(w.player.hp_max, hp0);
        assert!((w.player.pa - pa0).abs() < 1e-4);
        assert!(w.incoming(100.0, "", true) > a / IN_K * 0.99);
        assert!(!w.mega_ready(), "la energía vuelve a 0");
        assert_eq!(w.log.megas, 1);
    }

    #[test]
    fn dos_megas_sale_carta() {
        let d = Rc::new(crate::datos::real());
        let mut w = World::new(3, d, 6);
        w.spawn_off = true;
        w.god = true;
        w.set_megas(vec![10035, 10034]);
        w.evolve_to(5);
        w.evolve_to(6);
        w.kills = 300;
        assert!(!w.mega_use(None));
        assert!(matches!(w.offer.as_ref().unwrap().cards[..], [Card::Mega(10035), Card::Mega(10034)]));
        w.offer.as_mut().unwrap().sel = 1;
        w.step(crate::sim::Input { confirm: true, ..Default::default() });
        assert_eq!(w.player.dex, 10034);
    }
}
