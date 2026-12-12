//! Tu Pokémon evoluciona en partida (`G.Evo` de `systems/mons.js` y `Player.evolve`): empiezas en la primera fase
//! de la línea del que elegiste (Pikachu → empiezas de Pichu) y evolucionas a un nivel de la partida o, si no
//! llegas, en un minuto fijo (la primera hacia el 5-6, la segunda hacia el 13; los bebés en el 2). Algunas van por
//! otra cosa (pasos, KO, jefes, daño recibido, un movimiento) con un nivel de reserva. Pasado el elegido sigue
//! evolucionando (Pikachu → Raichu).
//!
//! Los que empiezan como preevolución reciben un 25 % menos hasta el minuto 8, y vuelven a lo normal en el 14
//! (`G.Enemies.youngK`). Fuera de momento: elegir rama con carta (Eevee: va a la primera), la piedra que sale en el
//! suelo (evoluciona directamente), el clima y el intercambio en grupo.

use super::*;

const QUICK: f32 = 3.0;
const LATE: f32 = 8.0;
const STEP: f32 = 32.0;
const T_MIN: [f32; 3] = [0.0, 5.5, 13.0];
const T_LV: [f32; 3] = [0.0, 8.0, 18.0];
const T_PER: f32 = 0.35;
const T_SPAN: [(f32, f32); 3] = [(0.0, 0.0), (4.0, 9.0), (11.0, 17.0)];
const T_BABY: f32 = 2.0;
const T_RARE: f32 = 2.0;
const YOUNG_K: f32 = 0.75;
const YOUNG_T0: f32 = 480.0;
const YOUNG_T1: f32 = 840.0;
/// Lo que dura la evolución (invulnerable): Player.EVO_TIME + 0,3.
const EVO_GRACE: f32 = 1.55;

/// Lo de la evolución en la partida (pl.evo).
#[derive(Clone, Debug, Default)]
pub struct EvoState {
    pub plan: Vec<u32>,
    pub i: usize,
    pub steps: f32,
    pub last: V2,
    pub t: f32,
}

fn run_level(lv: f32) -> f32 {
    (if lv <= 36.0 { lv / 2.0 } else { 18.0 + (lv - 36.0) * 0.4 }).round().max(2.0)
}

fn rare(k: &str) -> bool {
    matches!(k, "coins" | "steps" | "bosses" | "damage" | "kills")
}

impl Datos {
    /// Cómo se llega a dex (si viene de uno que está en el juego).
    pub fn evo_rule(&self, dex: u32) -> Option<&datos::EvoRule> {
        let r = self.evo.get(&dex)?;
        (self.poke(dex).is_some() && self.poke(r.f).is_some()).then_some(r)
    }

    /// En qué evoluciona dex.
    pub fn evo_kids(&self, dex: u32) -> Vec<u32> {
        let mut k: Vec<u32> = self.evo.keys().copied().filter(|&d| self.evo_rule(d).is_some_and(|r| r.f == dex)).collect();
        k.sort();
        k
    }

    /// De la primera fase al elegido: Charizard → [4, 5, 6].
    pub fn evo_path(&self, dex: u32) -> Vec<u32> {
        let mut out = vec![dex];
        for _ in 0..6 {
            match self.evo_rule(out[0]) {
                Some(r) => out.insert(0, r.f),
                None => break,
            }
        }
        out
    }

    /// Formas finales a las que llega (G.Fam.finalsOf; en las ramas, todas).
    pub fn finals_of(&self, dex: u32) -> Vec<u32> {
        let path = self.evo_path(dex);
        let mut todo = vec![dex];
        let mut out = vec![];
        let mut seen = vec![];
        while let Some(d) = todo.pop() {
            if seen.contains(&d) || seen.len() > 30 {
                continue;
            }
            seen.push(d);
            let k = self.evo_kids(d);
            if k.is_empty() && self.finals.contains(&d) {
                out.push(d);
            }
            todo.extend(k);
        }
        if out.is_empty() {
            out.push(*path.last().unwrap_or(&dex));
        }
        out.sort();
        out
    }
    /// Ataque de serie (G.baseStartOf de su primera fase): el del inicial o el primero de su tipo.
    pub fn base_start(&self, dex: u32) -> Option<String> {
        self.start_move_for(self.evo_path(dex)[0])
    }

    /// Toda su línea (para tener sus hojas listas).
    pub fn evo_family(&self, dex: u32) -> Vec<u32> {
        let mut out: Vec<u32> = vec![];
        let mut todo = vec![self.evo_path(dex)[0]];
        while let Some(d) = todo.pop() {
            if out.contains(&d) || out.len() >= 20 {
                continue;
            }
            out.push(d);
            todo.extend(self.evo_kids(d));
        }
        out
    }

    fn evo_level(r: &datos::EvoRule) -> f32 {
        if r.q { QUICK } else { run_level(if r.lv > 0.0 { r.lv } else { 30.0 }) }
    }

    /// 1 la primera evolución, 2 la segunda (sin contar la de bebé).
    fn evo_stage(&self, dex: u32) -> usize {
        let mut s = 0;
        let mut d = dex;
        for _ in 0..6 {
            let Some(r) = self.evo_rule(d) else { break };
            if !r.q {
                s += 1;
            }
            d = r.f;
        }
        s.clamp(1, 2)
    }

    /// Minuto en que llega aunque no se cumpla lo demás.
    pub fn evo_minute(&self, dex: u32) -> f32 {
        let Some(r) = self.evo_rule(dex) else { return f32::INFINITY };
        if r.q {
            return T_BABY;
        }
        let s = self.evo_stage(dex);
        let m = (T_MIN[s] + (Self::evo_level(r) - T_LV[s]) * T_PER).clamp(T_SPAN[s].0, T_SPAN[s].1).round();
        if rare(&r.k) { m + T_RARE } else { m }
    }
}

impl World {
    /// Las evoluciones a las que puede ir ahora.
    fn evo_options(&self) -> Vec<u32> {
        let ev = &self.evo;
        if ev.i + 1 < ev.plan.len() {
            vec![ev.plan[ev.i + 1]]
        } else {
            ev.plan.get(ev.i).map(|&d| self.datos.evo_kids(d)).unwrap_or_default()
        }
    }

    /// ¿Se cumple ya lo que pide para evolucionar a dex?
    fn evo_ready(&self, dex: u32) -> bool {
        let Some(r) = self.datos.evo_rule(dex) else { return false };
        if self.time >= self.datos.evo_minute(dex) * 60.0 {
            return true;
        }
        let lv = self.player.level as f32;
        let l = Datos::evo_level(r);
        match r.k.as_str() {
            "move" => {
                lv >= l
                    || self.player.moves.iter().any(|m| {
                        !self.start_moves_set.contains(&m.id)
                            && (m.id == r.mv || (!r.mt.is_empty() && self.datos.mv(&m.id).is_some_and(|x| x.typ == r.mt)))
                    })
            }
            "steps" => self.evo.steps >= r.n * STEP || lv >= l + LATE,
            "kills" => self.kills as f32 >= r.n || lv >= l + LATE,
            "bosses" => self.bosses_down as f32 >= r.n || lv >= l + LATE,
            "damage" => self.dmg_taken >= r.n || lv >= l + LATE,
            "coins" => lv >= l + LATE,
            _ => lv >= l,
        }
    }

    /// Cada fotograma: pasos y, 4 veces por segundo, si toca evolucionar.
    pub(super) fn tick_evo(&mut self) {
        let p = self.player.pos;
        let d = p.sub(self.evo.last).len();
        if d < 200.0 {
            self.evo.steps += d;
        }
        self.evo.last = p;
        self.evo.t -= DT;
        if self.evo.t > 0.0 {
            return;
        }
        self.evo.t = 0.25;
        let opts = self.evo_options();
        // (Con rama, la web la deja elegir con una carta; aquí, la primera que se cumpla.)
        if let Some(&dex) = opts.iter().find(|&&d| self.evo_ready(d)) {
            self.evolve_to(dex);
        }
    }

    /// Evoluciona (Player.evolve): la vida máxima sube lo que sube la base y cura un 25 %; tipos, ataque, defensa y
    /// velocidad de la nueva; un momento invulnerable.
    pub fn evolve_to(&mut self, dex: u32) {
        let (Some(old), Some(new)) = (self.datos.poke(self.player.dex).cloned(), self.datos.poke(dex).cloned()) else { return };
        let p = &mut self.player;
        let up = (new.hp - old.hp).round();
        p.hp_max = (p.hp_max + up).max(1.0);
        p.hp = (p.hp + up.max(0.0)).clamp(1.0, p.hp_max);
        p.hp = (p.hp + p.hp_max * 0.25).min(p.hp_max);
        p.dex = dex;
        p.types = new.types.clone();
        p.iframe = p.iframe.max(EVO_GRACE);
        self.form_stats(&new);
        if self.evo.plan.get(self.evo.i + 1) != Some(&dex) {
            self.evo.plan.truncate(self.evo.i + 1);
            self.evo.plan.push(dex);
        }
        self.evo.i += 1;
        self.evo.t = 0.5;
        self.banner = Some((Banner::Evolved(new.name.clone()), 2.6));
        // (Mineral Evolutivo: entero sólo mientras aún pueda evolucionar.)
        if !self.player.items.is_empty() {
            self.items_refresh();
        }
    }

    /// Los que empiezan como preevolución reciben menos al principio (youngK).
    pub(super) fn young_k(&self) -> f32 {
        let t = self.time;
        if t >= YOUNG_T1 || self.evo.plan.len() <= 1 {
            return 1.0;
        }
        YOUNG_K + (1.0 - YOUNG_K) * ((t - YOUNG_T0) / (YOUNG_T1 - YOUNG_T0)).clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lineas_y_minutos_como_la_web() {
        let d = crate::datos::real();
        assert_eq!(d.evo_path(6), vec![4, 5, 6]);
        assert_eq!(d.evo_path(25), vec![172, 25]);
        assert_eq!(d.evo_kids(25), vec![26]);
        assert_eq!(d.evo_minute(25), 2.0); // bebé
        assert_eq!(d.evo_minute(5), 6.0); // Charmeleon: nivel 8 → minuto 5,5 → 6
        assert_eq!(d.evo_minute(6), 13.0); // Charizard: nivel 18 → minuto 13
        assert!(d.evo_family(25).contains(&26));
    }

    #[test]
    fn empieza_en_la_primera_fase_y_evoluciona() {
        let d = Rc::new(crate::datos::real());
        let mut w = World::new(3, d, 25);
        assert_eq!(w.player.dex, 172, "Pikachu empieza de Pichu");
        assert_eq!(w.chosen, 25);
        assert!(w.young_k() < 1.0);
        let hp0 = w.player.hp_max;
        w.spawn_off = true;
        w.god = true;
        w.player.level = 3;
        for _ in 0..30 {
            w.step(Input::default());
        }
        assert_eq!(w.player.dex, 25, "a Pikachu al nivel 3");
        assert!(w.player.hp_max > hp0);
        assert!(matches!(w.banner, Some((Banner::Evolved(_), _))));
        // Raichu: por piedra (aquí, directo) a nivel 15 o en el minuto 8.
        w.player.level = 15;
        for _ in 0..30 {
            w.step(Input::default());
        }
        assert_eq!(w.player.dex, 26);
    }
}
