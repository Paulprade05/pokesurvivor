//! Simulación del prototipo nativo: no sabe nada de Windows ni de cómo se dibuja.
//! Paso fijo de 1/60 s, como la web. Se prueba en Linux con `cargo test`.
//!
//! Es un núcleo mínimo (moverse, enemigos que persiguen, disparo automático al más
//! cercano, gemas de experiencia y subir de nivel), no el combate de `js/systems/combat.js`.
//! Desde la fase 1 los enemigos (quién sale, cuándo, vida, velocidad, daño y experiencia)
//! salen de los datos de la web (`datos.rs`).
//! Sirve para medir el camino nativo; el plan para portar el juego entero está en el vault
//! («Versión nativa de Windows»).

use crate::datos::{CastTier, Datos};

pub const DT: f32 = 1.0 / 60.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V2 {
    pub x: f32,
    pub y: f32,
}

impl V2 {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
    pub fn len(self) -> f32 {
        (self.x * self.x + self.y * self.y).sqrt()
    }
    pub fn norm(self) -> Self {
        let l = self.len();
        if l > 1e-6 { Self::new(self.x / l, self.y / l) } else { Self::default() }
    }
    pub fn sub(self, o: Self) -> Self {
        Self::new(self.x - o.x, self.y - o.y)
    }
    pub fn add_scaled(self, o: Self, k: f32) -> Self {
        Self::new(self.x + o.x * k, self.y + o.y * k)
    }
}

/// Lo que llega del teclado o del mando, ya mezclado.
#[derive(Clone, Copy, Debug, Default)]
pub struct Input {
    /// Dirección de movimiento, de -1 a 1 en cada eje.
    pub mv: V2,
    pub restart: bool,
}

/// Generador xorshift32: partidas reproducibles con la misma semilla.
#[derive(Clone, Debug)]
pub struct Rng(u32);
impl Rng {
    pub fn new(seed: u32) -> Self {
        Self(seed.max(1))
    }
    pub fn next_f32(&mut self) -> f32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        (x >> 8) as f32 / (1u32 << 24) as f32
    }
}

#[derive(Clone, Debug)]
pub struct Player {
    pub pos: V2,
    pub face: V2,
    pub moving: bool,
    pub hp: f32,
    pub hp_max: f32,
    pub speed: f32,
    pub level: u32,
    pub xp: f32,
    pub shot_cd: f32,
    pub shot_every: f32,
    pub hurt: f32,
    /// Invulnerable tras un golpe (s).
    pub iframe: f32,
    pub dex: u32,
}

#[derive(Clone, Debug)]
pub struct Enemy {
    pub pos: V2,
    pub face: V2,
    pub hp: f32,
    pub speed: f32,
    pub dex: u32,
    pub dmg: f32,
    pub xp: f32,
    pub flash: f32,
}

#[derive(Clone, Debug)]
pub struct Shot {
    pub pos: V2,
    pub vel: V2,
    pub life: f32,
    pub dmg: f32,
}

#[derive(Clone, Debug)]
pub struct Gem {
    pub pos: V2,
    pub xp: f32,
}

#[derive(Clone, Debug)]
pub struct World {
    pub time: f32,
    pub player: Player,
    pub enemies: Vec<Enemy>,
    pub shots: Vec<Shot>,
    pub gems: Vec<Gem>,
    pub kills: u32,
    pub over: bool,
    spawn_cd: f32,
    rng: Rng,
    seed: u32,
    cast: Vec<CastTier>,
    start: (u32, f32, f32),
}

pub const PLAYER_R: f32 = 12.0;
pub const ENEMY_R: f32 = 12.0;
pub const SHOT_R: f32 = 5.0;
pub const PICKUP_R: f32 = 48.0;
const SPAWN_R: f32 = 420.0;
const MAX_ENEMIES: usize = 400;

/// Experiencia para pasar de nivel (provisional: la curva de la web llega en la fase 2).
pub fn xp_to_next(level: u32) -> f32 {
    10.0 + level as f32 * 8.0
}

impl World {
    /// Partida nueva con el Pokémon `dex` (vida y velocidad de la Pokédex de la web).
    pub fn new(seed: u32, datos: &Datos, dex: u32) -> Self {
        let (hp, spd) = datos.poke(dex).map(|p| (p.hp, p.spd)).unwrap_or((100.0, 95.0));
        Self::with(seed, datos.cast.clone(), (dex, hp, spd))
    }

    fn with(seed: u32, cast: Vec<CastTier>, start: (u32, f32, f32)) -> Self {
        let (dex, hp, spd) = start;
        Self {
            time: 0.0,
            player: Player {
                pos: V2::default(),
                face: V2::new(0.0, 1.0),
                moving: false,
                hp,
                hp_max: hp,
                speed: spd,
                level: 1,
                xp: 0.0,
                shot_cd: 0.0,
                shot_every: 0.55,
                hurt: 0.0,
                iframe: 0.0,
                dex,
            },
            enemies: Vec::new(),
            shots: Vec::new(),
            gems: Vec::new(),
            kills: 0,
            over: false,
            spawn_cd: 0.5,
            rng: Rng::new(seed),
            seed,
            cast,
            start,
        }
    }

    /// Un paso de 1/60 s.
    pub fn step(&mut self, input: Input) {
        if self.over {
            if input.restart {
                *self = World::with(self.seed.wrapping_add(1), std::mem::take(&mut self.cast), self.start);
            }
            return;
        }
        self.time += DT;
        self.move_player(input);
        self.spawn();
        self.move_enemies();
        self.shoot();
        self.move_shots();
        self.collect();
        if self.player.hp <= 0.0 {
            self.player.hp = 0.0;
            self.over = true;
        }
    }

    fn move_player(&mut self, input: Input) {
        let p = &mut self.player;
        let mut mv = input.mv;
        if mv.len() > 1.0 {
            mv = mv.norm();
        }
        p.moving = mv.len() > 0.15;
        if p.moving {
            p.face = mv.norm();
            p.pos = p.pos.add_scaled(mv, p.speed * DT);
        }
        p.hurt = (p.hurt - DT).max(0.0);
        p.iframe = (p.iframe - DT).max(0.0);
        p.shot_cd -= DT;
    }

    fn spawn(&mut self) {
        self.spawn_cd -= DT;
        if self.spawn_cd > 0.0 || self.enemies.len() >= MAX_ENEMIES {
            return;
        }
        // Cada vez salen más a menudo: 1 s al principio, 0,12 s a los 5 minutos.
        self.spawn_cd = (1.0 - self.time / 340.0).max(0.12);
        let a = self.rng.next_f32() * std::f32::consts::TAU;
        let t = self.time;
        let list = self.cast.iter().rev().find(|c| c.from <= t).or(self.cast.first()).map(|c| c.list.as_slice()).unwrap_or(&[]);
        if list.is_empty() {
            return;
        }
        let f = &list[((self.rng.next_f32() * list.len() as f32) as usize).min(list.len() - 1)];
        let pos = self.player.pos.add_scaled(V2::new(a.cos(), a.sin()), SPAWN_R);
        self.enemies.push(Enemy { pos, face: V2::new(0.0, 1.0), hp: f.hp, speed: f.spd, dex: f.dex, dmg: f.dmg, xp: f.xp, flash: 0.0 });
    }

    fn move_enemies(&mut self) {
        let pp = self.player.pos;
        let mut hit = 0.0f32;
        for e in &mut self.enemies {
            let d = pp.sub(e.pos);
            e.face = d.norm();
            e.pos = e.pos.add_scaled(e.face, e.speed * DT);
            e.flash = (e.flash - DT).max(0.0);
            if pp.sub(e.pos).len() < PLAYER_R + ENEMY_R {
                hit = hit.max(e.dmg);
            }
        }
        // Al tocarle, el golpe más fuerte y luego un momento invulnerable.
        if hit > 0.0 && self.player.iframe <= 0.0 {
            self.player.hp -= hit;
            self.player.hurt = 0.2;
            self.player.iframe = 0.6;
        }
        // Separación sencilla para que no se amontonen en un punto.
        let n = self.enemies.len();
        for i in 0..n {
            for j in (i + 1)..n {
                let d = self.enemies[j].pos.sub(self.enemies[i].pos);
                let l = d.len();
                if l > 0.0 && l < ENEMY_R * 1.6 {
                    let push = d.norm();
                    let k = (ENEMY_R * 1.6 - l) * 0.5;
                    self.enemies[i].pos = self.enemies[i].pos.add_scaled(push, -k);
                    self.enemies[j].pos = self.enemies[j].pos.add_scaled(push, k);
                }
            }
        }
    }

    fn shoot(&mut self) {
        if self.player.shot_cd > 0.0 {
            return;
        }
        let pp = self.player.pos;
        let near = self
            .enemies
            .iter()
            .map(|e| (e.pos.sub(pp).len(), e.pos))
            .filter(|(d, _)| *d < 360.0)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, target)) = near {
            self.player.shot_cd = self.player.shot_every;
            self.shots.push(Shot {
                pos: pp,
                vel: V2::default().add_scaled(target.sub(pp).norm(), 280.0),
                life: 1.6,
                dmg: 10.0,
            });
        }
    }

    fn move_shots(&mut self) {
        for s in &mut self.shots {
            s.pos = s.pos.add_scaled(s.vel, DT);
            s.life -= DT;
            for e in &mut self.enemies {
                if e.hp > 0.0 && s.life > 0.0 && s.pos.sub(e.pos).len() < SHOT_R + ENEMY_R {
                    e.hp -= s.dmg;
                    e.flash = 0.1;
                    s.life = 0.0;
                }
            }
        }
        self.shots.retain(|s| s.life > 0.0);
        let before = self.enemies.len();
        for e in self.enemies.iter().filter(|e| e.hp <= 0.0) {
            self.gems.push(Gem { pos: e.pos, xp: e.xp });
        }
        self.enemies.retain(|e| e.hp > 0.0);
        self.kills += (before - self.enemies.len()) as u32;
    }

    fn collect(&mut self) {
        let pp = self.player.pos;
        let mut got = 0.0;
        self.gems.retain(|g| {
            let take = g.pos.sub(pp).len() < PICKUP_R;
            if take {
                got += g.xp;
            }
            !take
        });
        let p = &mut self.player;
        p.xp += got;
        while p.xp >= xp_to_next(p.level) {
            p.xp -= xp_to_next(p.level);
            p.level += 1;
            // Subir de nivel: dispara más rápido y cura un poco (en el juego real, las cartas).
            p.shot_every = (p.shot_every * 0.9).max(0.12);
            p.hp = (p.hp + 15.0).min(p.hp_max);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::datos;

    fn nueva(seed: u32) -> World {
        World::new(seed, &datos::real(), 25)
    }

    fn foe(x: f32, hp: f32, speed: f32) -> Enemy {
        Enemy { pos: V2::new(x, 0.0), face: V2::default(), hp, speed, dex: 19, dmg: 5.0, xp: 1.0, flash: 0.0 }
    }

    #[test]
    fn misma_semilla_misma_partida() {
        let mut a = nueva(7);
        let mut b = nueva(7);
        for i in 0..3600 {
            let mv = V2::new(((i / 120) % 3) as f32 - 1.0, 0.0);
            a.step(Input { mv, restart: false });
            b.step(Input { mv, restart: false });
        }
        assert_eq!(a.kills, b.kills);
        assert_eq!(a.player.pos, b.player.pos);
        assert_eq!(a.enemies.len(), b.enemies.len());
    }

    #[test]
    fn los_enemigos_persiguen_y_hacen_dano() {
        let mut w = nueva(1);
        w.player.shot_every = 999.0; // sin disparar
        w.player.shot_cd = 999.0;
        for _ in 0..60 * 30 {
            w.step(Input::default());
        }
        assert!(w.player.hp < w.player.hp_max, "nadie llegó a tocar al jugador");
    }

    #[test]
    fn disparar_mata_y_da_experiencia() {
        let mut w = nueva(3);
        w.enemies.push(foe(100.0, 10.0, 0.0));
        w.spawn_cd = 999.0;
        for _ in 0..60 {
            w.step(Input::default());
        }
        assert_eq!(w.kills, 1);
        assert_eq!(w.gems.len(), 1);
        // Ir a por la gema.
        for _ in 0..90 {
            w.step(Input { mv: V2::new(1.0, 0.0), restart: false });
        }
        assert_eq!(w.player.xp, 1.0);
    }

    #[test]
    fn sube_de_nivel_y_dispara_mas_rapido() {
        let mut w = nueva(5);
        w.spawn_cd = 999.0;
        w.gems.push(Gem { pos: V2::default(), xp: xp_to_next(1) });
        w.step(Input::default());
        assert_eq!(w.player.level, 2);
        assert!(w.player.shot_every < 0.55);
    }

    #[test]
    fn se_acaba_y_se_reinicia() {
        let mut w = nueva(9);
        w.player.hp = 0.0;
        w.step(Input::default());
        assert!(w.over);
        w.step(Input { mv: V2::default(), restart: true });
        assert!(!w.over);
        assert_eq!(w.player.dex, 25);
        assert_eq!(w.player.hp, w.player.hp_max);
    }

    #[test]
    fn enemigos_de_la_web() {
        let d = datos::real();
        let mut w = World::new(2, &d, 25);
        assert_eq!(w.player.hp_max, d.poke(25).unwrap().hp);
        for _ in 0..60 * 5 {
            w.step(Input::default());
        }
        assert!(!w.enemies.is_empty());
        let first: Vec<u32> = d.cast_at(0.0).iter().map(|f| f.dex).collect();
        assert!(w.enemies.iter().all(|e| first.contains(&e.dex)), "salió alguno que no está en la lista del principio");
    }

    #[test]
    fn rinde_con_400_enemigos() {
        let mut w = nueva(11);
        for i in 0..400 {
            let a = i as f32 * 0.1;
            w.enemies.push(Enemy { pos: V2::new(a.cos() * 300.0, a.sin() * 300.0), ..foe(0.0, 1e9, 40.0) });
        }
        w.player.hp = 1e9;
        let t = std::time::Instant::now();
        for _ in 0..600 {
            w.step(Input::default());
        }
        let ms = t.elapsed().as_secs_f64() * 1000.0 / 600.0;
        eprintln!("400 enemigos: {ms:.3} ms por paso");
        assert!(ms < 8.0, "{ms} ms por paso");
    }
}
