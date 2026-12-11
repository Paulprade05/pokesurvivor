//! El «director» de la web (`js/systems/director.js`, 2.0 bloque 2): mira lo rápido que matas y cómo vas
//! de vida, y lo traduce en vida y daño de los enemigos que salen. Copia de sus tablas y su control
//! cada 2 s (si cambian allí, `tests/nativo-curva.test.cjs` avisa). Sólo un jugador.

/// Tiempo objetivo para tumbar a un enemigo normal (s) y tope de la vida extra, por reloj.
const TTK_T: [(f32, f32); 5] = [(0.0, 0.5), (300.0, 0.9), (600.0, 1.3), (1200.0, 1.9), (1800.0, 2.4)];
const HP_MAX: [(f32, f32); 6] = [(0.0, 1.0), (180.0, 1.0), (300.0, 1.2), (600.0, 1.8), (1200.0, 2.6), (1800.0, 3.5)];
/// Nivel típico sin mejoras en cada minuto: por encima, más vida y daño.
const LV_REF: [(f32, f32); 6] = [(0.0, 1.0), (300.0, 10.0), (600.0, 20.0), (900.0, 30.0), (1200.0, 38.0), (1800.0, 57.0)];
const LV_HP: f32 = 0.03;
const LV_DMG: f32 = 0.02;
const LV_DMG_MAX: f32 = 1.15;
const DMG_MAX: [(f32, f32); 4] = [(180.0, 1.0), (600.0, 1.1), (1200.0, 1.2), (1800.0, 1.2)];
const HP_UP: f32 = 1.03;
const DMG_UP: f32 = 1.02;
const TAU: f32 = 20.0;
const STEP: f32 = 2.0;
const MIN_KILLS: f32 = 8.0;
const DANGER_HP: f32 = 0.3;
const FALL_T: f32 = 25.0;
const COMFY: f32 = 0.8;
const DMG_FROM: f32 = 180.0;

fn lerp(tab: &[(f32, f32)], t: f32) -> f32 {
    if t <= tab[0].0 {
        return tab[0].1;
    }
    for w in tab.windows(2) {
        let ((t0, v0), (t1, v1)) = (w[0], w[1]);
        if t <= t1 {
            return v0 + (v1 - v0) * (t - t0) / (t1 - t0);
        }
    }
    tab[tab.len() - 1].1
}

#[derive(Clone, Debug)]
pub struct Director {
    hp_mul: f32,
    dmg_mul: f32,
    ln_sum: f32,
    w_sum: f32,
    comfort: f32,
    step_t: f32,
    now: f32,
    last_fall: f32,
    worst: f32,
    lvl: u32,
}

impl Default for Director {
    fn default() -> Self {
        Self { hp_mul: 1.0, dmg_mul: 1.0, ln_sum: 0.0, w_sum: 0.0, comfort: 1.0, step_t: STEP, now: 0.0, last_fall: f32::NEG_INFINITY, worst: 1.0, lvl: 1 }
    }
}

impl Director {
    /// Un enemigo normal ha caído: `max_hp`, daño recibido y segundos desde su primer golpe.
    pub fn kill(&mut self, max_hp: f32, dmg_in: f32, ttk: f32) {
        if dmg_in <= 0.0 {
            return;
        }
        let te = max_hp / (dmg_in / ttk.max(0.25));
        if te > 0.0 && te.is_finite() {
            self.ln_sum += te.ln();
            self.w_sum += 1.0;
        }
    }

    pub fn note_fall(&mut self) {
        self.last_fall = self.now;
    }

    fn danger(&self) -> bool {
        self.now - self.last_fall < FALL_T || self.worst < DANGER_HP
    }

    /// Cada paso: `hp_frac` = vida del jugador de 0 a 1.
    pub fn update(&mut self, dt: f32, t: f32, hp_frac: f32, level: u32) {
        self.now = t;
        self.lvl = self.lvl.max(level);
        self.worst = hp_frac.clamp(0.0, 1.0);
        let k = (-dt / TAU).exp();
        self.ln_sum *= k;
        self.w_sum *= k;
        self.comfort = self.comfort * k + self.worst * (1.0 - k);
        self.step_t -= dt;
        if self.step_t > 0.0 {
            return;
        }
        self.step_t = STEP;
        self.step(t);
    }

    fn step(&mut self, t: f32) {
        let dg = self.danger();
        if self.w_sum >= MIN_KILLS {
            let g = (self.ln_sum / self.w_sum).exp();
            let tgt = lerp(&TTK_T, t);
            if g < tgt && !dg {
                self.hp_mul = lerp(&HP_MAX, t).min(self.hp_mul * HP_UP.min((tgt / g).powf(0.4)));
            } else if g > 1.3 * tgt || dg {
                self.hp_mul = (self.hp_mul * 0.92).max(1.0);
            }
        } else if dg {
            self.hp_mul = (self.hp_mul * 0.92).max(1.0);
        }
        self.hp_mul = self.hp_mul.min(lerp(&HP_MAX, t).max(1.0)).max(1.0);
        if dg {
            self.dmg_mul = (self.dmg_mul * 0.9).max(1.0);
        } else if self.comfort > COMFY && t > DMG_FROM {
            self.dmg_mul = lerp(&DMG_MAX, t).min(self.dmg_mul * DMG_UP);
        }
        self.dmg_mul = self.dmg_mul.min(lerp(&DMG_MAX, t)).max(1.0);
    }

    fn over(&self) -> f32 {
        (self.lvl as f32 - lerp(&LV_REF, self.now)).max(0.0)
    }
    pub fn lv_hp(&self) -> f32 {
        1.0 + LV_HP * self.over()
    }
    fn h(&self) -> f32 {
        self.hp_mul * self.lv_hp()
    }
    /// Daño de todos los enemigos (comodidad × nivel).
    pub fn dmg(&self) -> f32 {
        self.dmg_mul * (1.0 + LV_DMG * self.over()).min(LV_DMG_MAX)
    }
    /// Lo que va a vida al crear un enemigo normal…
    pub fn hp_part(&self) -> f32 {
        self.h().powf(0.6)
    }
    /// …y lo que va a «defensa» (multiplica el daño que recibe).
    pub fn def_k(&self) -> f32 {
        self.h().powf(-0.4)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn si_matas_rapido_sube_la_vida_y_con_peligro_baja() {
        let mut d = Director::default();
        // Minuto 10: se mata en 0,3 s (objetivo 1,3) y vas con toda la vida.
        let mut t = 600.0;
        for _ in 0..200 {
            d.kill(100.0, 100.0, 0.3);
            d.update(0.25, t, 1.0, 20);
            t += 0.25;
        }
        assert!(d.hp_part() > 1.1, "{}", d.hp_part());
        assert!(d.def_k() < 1.0);
        assert!(d.dmg() > 1.0);
        let before = d.hp_part();
        d.note_fall();
        for _ in 0..40 {
            d.update(0.25, t, 0.2, 20);
            t += 0.25;
        }
        assert!(d.hp_part() < before);
    }

    #[test]
    fn el_nivel_cuenta() {
        let mut d = Director::default();
        d.update(0.1, 300.0, 1.0, 20); // nivel típico en el 5: 10
        assert!((d.lv_hp() - 1.3).abs() < 1e-4);
        assert!((d.dmg() - 1.15).abs() < 1e-4); // tope del nivel
    }

    #[test]
    fn nunca_baja_de_uno() {
        let mut d = Director::default();
        for i in 0..100 {
            d.update(0.5, i as f32, 0.1, 1);
        }
        assert_eq!(d.hp_part(), 1.0);
        assert_eq!(d.dmg(), 1.0);
    }
}
