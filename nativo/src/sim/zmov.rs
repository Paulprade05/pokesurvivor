//! Movimiento Z (combat.js zOf / zPick / zUse / zTick y moves.js Z). Con la Pulsera Z en tu Pokémon, el Cristal Z
//! de un tipo y 2 ataques de ese tipo en tus huecos, Z (X del mando) lo lanza solo durante 60 s, a la vez que tus
//! ataques; luego 4 min de recarga. Daño × (1 + 0,14 por nivel, hasta ×7,2), físico o especial según tu lado fuerte;
//! cuentan los pasivos. Con varios cristales listos, una carta pregunta cuál (sólo esta partida).

use super::ataques::Cast;
use super::{Banner, Card, Offer, World, DT};

pub const Z_DUR: f32 = 60.0;
pub const Z_CD: f32 = 240.0;
const Z_KL: f32 = 0.14;
const Z_KMAX: f32 = 7.2;

pub fn z_power(lvl: u32) -> f32 {
    Z_KMAX.min(1.0 + Z_KL * (lvl.max(1) - 1) as f32)
}

/// Estado del Z (pl.z). None si tu Pokémon no lleva la Pulsera Z (o lleva la megapiedra).
#[derive(Clone, Debug, Default)]
pub struct ZSt {
    /// Tus cristales (tipos) y el tipo elegido para los empates.
    pub owned: Vec<String>,
    pub pref: Option<String>,
    /// El tipo listo (o None), cuántos ataques suyos llevas y, si ninguno, el más cercano y cuántos llevas de él.
    pub typ: Option<String>,
    pub n: u32,
    pub need: Option<String>,
    pub need_n: u32,
    seen: Vec<String>,
    ask: Option<Vec<String>>,
    pick: Option<String>,
    /// Ataques que llevabas la última vez que se miró (-1: nunca).
    nm: i32,
    /// Lo que le queda activo, la recarga y la del disparo.
    pub t: f32,
    pub cd: f32,
    mcd: f32,
    /// Nivel y lado (physical / special) al pulsarlo.
    lvl: u32,
    side: String,
    pub uses: u32,
    pub hint_at: f32,
}

impl World {
    /// Pone la Pulsera Z (al empezar) con tus cristales.
    pub fn set_z(&mut self, owned: Vec<String>, pref: Option<String>) {
        self.z = Some(ZSt { owned, pref, nm: -1, ..Default::default() });
        self.z_pick();
    }
    pub fn z_active(&self) -> bool {
        self.z.as_ref().is_some_and(|z| z.t > 0.0)
    }

    /// zState: el cristal que va con los ataques que llevas (o la pista).
    fn z_pick(&mut self) {
        let Some(z) = &self.z else { return };
        let first = z.nm == -1;
        let was = z.typ.clone();
        let mtypes: Vec<String> = self.player.moves.iter().map(|m| self.datos.mv(&m.id).map(|x| x.typ.clone()).unwrap_or_default()).collect();
        let mut have: Vec<(String, u32, usize)> = z.owned.iter().map(|t| (t.clone(), 0, usize::MAX)).collect();
        for (i, t) in mtypes.iter().enumerate() {
            if let Some(h) = have.iter_mut().find(|h| &h.0 == t) {
                h.1 += 1;
                h.2 = h.2.min(i);
            }
        }
        let mut ok: Vec<&(String, u32, usize)> = have.iter().filter(|h| h.1 >= crate::tienda::Z_NEED).collect();
        ok.sort_by(|a, b| b.1.cmp(&a.1).then(a.2.cmp(&b.2)));
        let best = ok.iter().find(|h| Some(&h.0) == z.pref.as_ref() && h.1 == ok[0].1).or(ok.first()).map(|h| h.0.clone());
        let mine = self.player.types.clone();
        let near = if best.is_some() {
            None
        } else {
            let mut l: Vec<&(String, u32, usize)> = have.iter().collect();
            let pref = z.pref.clone();
            let own = z.owned.clone();
            l.sort_by(|a, b| {
                b.1.cmp(&a.1)
                    .then(((Some(&b.0) == pref.as_ref()) as u8).cmp(&((Some(&a.0) == pref.as_ref()) as u8)))
                    .then(a.2.cmp(&b.2))
                    .then((mine.contains(&b.0) as u8).cmp(&(mine.contains(&a.0) as u8)))
                    .then(own.iter().position(|x| *x == a.0).cmp(&own.iter().position(|x| *x == b.0)))
            });
            l.first().map(|h| (h.0.clone(), h.1))
        };
        let oks: Vec<String> = ok.iter().map(|h| h.0.clone()).collect();
        let nmoves = self.player.moves.len() as i32;
        let time = self.time;
        let z = self.z.as_mut().unwrap();
        z.nm = nmoves;
        let fresh: Vec<String> = oks.iter().filter(|t| !z.seen.contains(t)).cloned().collect();
        z.seen.extend(fresh.iter().cloned());
        if oks.len() < 2 {
            z.ask = None;
        } else if !fresh.is_empty() || z.ask.is_some() {
            z.ask = Some(oks.clone());
        }
        z.typ = match (&z.pick, &z.ask, &was) {
            (Some(p), _, _) if oks.contains(p) => Some(p.clone()),
            (_, Some(_), Some(w)) if oks.contains(w) => Some(w.clone()),
            _ => best,
        };
        z.n = z.typ.as_ref().and_then(|t| have.iter().find(|h| &h.0 == t)).map_or(0, |h| h.1);
        z.need = near.as_ref().map(|x| x.0.clone());
        z.need_n = near.map_or(0, |x| x.1);
        let (typ, nd, nn) = (z.typ.clone(), z.need.clone(), z.need_n);
        if typ.is_some() && typ != was {
            if !first {
                let name = self.z_name(typ.as_deref().unwrap());
                self.banner = Some((Banner::Text(format!("¡Movimiento Z listo: {}!", name.0), format!("Z-Move ready: {}!", name.1)), 3.0));
                self.sounds.push(crate::audio::Sfx::new("confirm"));
            }
        } else if typ.is_none() && (first || nd.is_some() || nn > 0) {
            self.z.as_mut().unwrap().hint_at = time;
        }
    }

    /// Nombre del movimiento Z de un tipo (es, en).
    pub fn z_name(&self, t: &str) -> (String, String) {
        let n = self.datos.mv(&format!("z-{t}")).map(|m| m.name.clone()).unwrap_or_default();
        let en = self.datos.tr(&n, true).to_string();
        (n, en)
    }

    /// Elegido en la carta: va ése mientras tengas sus 2 ataques.
    pub(super) fn z_choose(&mut self, t: &str) {
        let Some(z) = self.z.as_mut() else { return };
        z.pick = Some(t.to_string());
        if z.t <= 0.0 {
            z.nm = -2;
            self.z_pick();
        }
    }

    /// Pulsar Z. → true si se ha activado.
    pub fn z_use(&mut self) -> bool {
        let Some(z) = &self.z else { return false };
        if self.player.hp <= 0.0 {
            return false;
        }
        let Some(typ) = z.typ.clone() else {
            let t = self.time;
            self.z.as_mut().unwrap().hint_at = t;
            self.sounds.push(crate::audio::Sfx::new("error"));
            return false;
        };
        if z.t > 0.0 || z.cd > 0.0 {
            self.sounds.push(crate::audio::Sfx::new("error"));
            return false;
        }
        let lvl = self.player.level;
        let side = self.datos.poke(self.player.dex).map_or("physical", |p| p.side()).to_string();
        let z = self.z.as_mut().unwrap();
        z.t = Z_DUR;
        z.mcd = 0.0;
        z.uses += 1;
        z.lvl = lvl;
        z.side = side;
        let name = self.z_name(&typ);
        self.banner = Some((Banner::Text(name.0, name.1), 2.4));
        self.sounds.push(crate::audio::Sfx::new("legend"));
        true
    }

    /// El movimiento Z listo para lanzar (zInstance): su nivel único, los pasivos y el daño de tu nivel.
    pub fn z_cast(&self) -> Option<Cast> {
        let z = self.z.as_ref()?;
        let typ = z.typ.as_ref()?;
        let m = self.datos.mv(&format!("z-{typ}"))?;
        let mut st = *m.lvls.first()?;
        let p = &self.player;
        let (a, d, s, n) = (p.area(), p.dur_k(), p.pspd_k(), p.n("amt"));
        if let Some(r) = self.datos.pass_rules.get(&m.kind) {
            let mut mul = |keys: &Vec<String>, k: f32| {
                for key in keys {
                    if let Some(v) = st.key_mut(key) {
                        *v *= k;
                    }
                }
            };
            mul(&r.a, a);
            mul(&r.ah, 1.0 + (a - 1.0) / 2.0);
            mul(&r.d, d);
            mul(&r.s, s);
            mul(&r.s2, s * s);
            mul(&r.si, 1.0 / s);
            if r.n > 0.0 && n > 0.0 {
                st.count += r.n * n;
            }
        }
        st.count = st.count.min(m.lvls[0].count + self.datos.extra_max);
        let side = if z.side.is_empty() { m.cat.clone() } else { z.side.clone() };
        let dmg = st.dmg * z_power(z.lvl.max(1)) * self.atk_for(&side) * p.atk_mul();
        Some(Cast {
            id: m.id.clone(),
            kind: m.kind.clone(),
            typ: m.typ.clone(),
            cat: side,
            anchor: m.anchor.clone(),
            mode: m.mode.clone(),
            stat: m.stat.clone(),
            st,
            dmg,
            evolved: false,
            sub: false,
            x: m.xl.first().cloned().unwrap_or_default(),
        })
    }

    /// Cada paso: lo lanza mientras dura y luego corre su recarga.
    pub(super) fn z_tick(&mut self) {
        let Some(z) = &self.z else { return };
        if z.t <= 0.0 && z.nm != self.player.moves.len() as i32 {
            self.z_pick();
        }
        let z = self.z.as_mut().unwrap();
        if z.t <= 0.0 && self.offer.is_none() && self.player.hp > 0.0 {
            if let Some(opts) = z.ask.take() {
                let cur = z.typ.clone();
                let mut cards: Vec<Card> = opts.into_iter().map(Card::ZType).collect();
                if let Some(i) = cur.and_then(|c| cards.iter().position(|x| matches!(x, Card::ZType(t) if *t == c))) {
                    cards.swap(0, i);
                }
                self.offer = Some(Offer { cards, sel: 0, lvl: false });
                return;
            }
        }
        let z = self.z.as_mut().unwrap();
        if z.typ.is_none() && z.cd <= 0.0 {
            return;
        }
        if z.t > 0.0 {
            z.t -= DT;
            let done = z.t <= 0.0;
            if self.player.hp > 0.0 {
                if let Some(c) = self.z_cast() {
                    let mut cd = self.z.as_ref().unwrap().mcd;
                    self.fire_extra(c, &mut cd);
                    self.z.as_mut().unwrap().mcd = cd;
                }
            }
            if done {
                let z = self.z.as_mut().unwrap();
                z.t = 0.0;
                z.cd = Z_CD;
            }
        } else if z.cd > 0.0 {
            z.cd -= DT;
            if z.cd <= 0.0 {
                z.cd = 0.0;
                self.sounds.push(crate::audio::Sfx::new("confirm"));
            }
        }
    }

    /// Texto de la carta para elegir el tipo Z.
    pub(super) fn z_card_text(&self, t: &str, en: bool) -> (String, String) {
        let n = self.z_name(t);
        let d = self.datos.mv(&format!("z-{t}")).map(|m| self.datos.tr(&m.desc, en).to_string()).unwrap_or_default();
        (format!("{} ({})", if en { n.1 } else { n.0 }, super::type_label(t, en)), d)
    }

    /// La pista del Z apagado.
    pub fn z_hint(&self, en: bool) -> String {
        let Some(z) = &self.z else { return String::new() };
        match &z.need {
            Some(t) => {
                let tl = super::type_label(t, en);
                if en {
                    format!("Z: {} of {} {tl} moves", z.need_n, crate::tienda::Z_NEED)
                } else {
                    format!("Z: {} de {} ataques {tl}", z.need_n, crate::tienda::Z_NEED)
                }
            }
            None => (if en { "Z: buy a Z-Crystal" } else { "Z: compra un Cristal Z" }).to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::rc::Rc;

    #[test]
    fn z_con_cristal_y_dos_ataques() {
        let d = Rc::new(crate::datos::real());
        assert_eq!(d.mv("z-fire").map(|m| m.kind.as_str()), Some("lob"));
        assert!((z_power(1) - 1.0).abs() < 1e-6 && (z_power(100) - 7.2).abs() < 1e-6);
        let mut w = World::new(3, d.clone(), 6);
        w.spawn_off = true;
        w.god = true;
        w.set_moves(vec!["ember".into()]);
        w.set_z(vec!["fire".into()], None);
        assert!(w.z.as_ref().unwrap().typ.is_none());
        assert_eq!(w.z.as_ref().unwrap().need.as_deref(), Some("fire"));
        assert_eq!(w.z.as_ref().unwrap().need_n, 1);
        assert!(!w.z_use());
        w.set_moves(vec!["ember".into(), "flamethrower".into()]);
        w.step(crate::sim::Input::default());
        assert_eq!(w.z.as_ref().unwrap().typ.as_deref(), Some("fire"));
        let c = w.z_cast().unwrap();
        assert_eq!(c.kind, "lob");
        assert!(w.z_use());
        // Con un enemigo cerca lo lanza.
        let f = w.datos.cast[0].list[0].clone();
        let mut e = w.make_enemy(&f, w.player.pos.add_scaled(crate::sim::V2::new(1.0, 0.0), 80.0), 1.0, 0.0, 0.0, 1.0);
        (e.hp, e.hp_max, e.dmg, e.speed) = (1e6, 1e6, 0.0, 0.0);
        e.types.clear();
        w.enemies.push(e);
        w.player.moves.clear();
        for _ in 0..120 {
            w.step(crate::sim::Input::default());
        }
        assert!(w.enemies.iter().any(|e| e.hp < e.hp_max), "el Z hace daño");
        for _ in 0..((Z_DUR + 1.0) / DT) as u32 {
            w.step(crate::sim::Input::default());
        }
        assert!(!w.z_active());
        assert!(w.z.as_ref().unwrap().cd > Z_CD - 5.0);
        assert!(!w.z_use(), "recargando");
    }

    #[test]
    fn dos_cristales_listos_sale_carta() {
        let d = Rc::new(crate::datos::real());
        let mut w = World::new(3, d, 6);
        w.spawn_off = true;
        w.god = true;
        w.set_moves(vec!["ember".into(), "flamethrower".into(), "water-gun".into(), "bubble".into()]);
        w.set_z(vec!["fire".into(), "water".into()], None);
        w.step(crate::sim::Input::default());
        let o = w.offer.as_ref().expect("carta");
        assert_eq!(o.cards.len(), 2);
        w.offer.as_mut().unwrap().sel = 1;
        w.step(crate::sim::Input { confirm: true, ..Default::default() });
        assert_eq!(w.z.as_ref().unwrap().typ.as_deref(), Some("water"));
    }
}
