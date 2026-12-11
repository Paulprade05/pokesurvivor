//! Simulación del prototipo nativo: no sabe nada de Windows ni de cómo se dibuja.
//! Paso fijo de 1/60 s, como la web. Se prueba en Linux con `cargo test`.
//!
//! Es un núcleo mínimo (moverse, enemigos que persiguen, disparo automático al más
//! cercano, gemas de experiencia y subir de nivel), no el combate de `js/systems/combat.js`.
//! Sirve para medir el camino nativo; el plan para portar el juego entero está en el vault
//! («Versión nativa de Windows»).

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
    pub xp: u32,
    pub shot_cd: f32,
    pub shot_every: f32,
    pub hurt: f32,
}

#[derive(Clone, Debug)]
pub struct Enemy {
    pub pos: V2,
    pub face: V2,
    pub hp: f32,
    pub speed: f32,
    /// 0 = Rattata, 1 = Pidgey (sólo cambia el dibujo y la velocidad).
    pub kind: u8,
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
    pub xp: u32,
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
}

pub const PLAYER_R: f32 = 12.0;
pub const ENEMY_R: f32 = 12.0;
pub const SHOT_R: f32 = 5.0;
pub const PICKUP_R: f32 = 48.0;
const SPAWN_R: f32 = 420.0;
const MAX_ENEMIES: usize = 400;

pub fn xp_to_next(level: u32) -> u32 {
    5 + level * 3
}

impl World {
    pub fn new(seed: u32) -> Self {
        Self {
            time: 0.0,
            player: Player {
                pos: V2::default(),
                face: V2::new(0.0, 1.0),
                moving: false,
                hp: 100.0,
                hp_max: 100.0,
                speed: 95.0,
                level: 1,
                xp: 0,
                shot_cd: 0.0,
                shot_every: 0.55,
                hurt: 0.0,
            },
            enemies: Vec::new(),
            shots: Vec::new(),
            gems: Vec::new(),
            kills: 0,
            over: false,
            spawn_cd: 0.5,
            rng: Rng::new(seed),
            seed,
        }
    }

    /// Un paso de 1/60 s.
    pub fn step(&mut self, input: Input) {
        if self.over {
            if input.restart {
                *self = World::new(self.seed.wrapping_add(1));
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
        let kind = if self.rng.next_f32() < 0.3 { 1 } else { 0 };
        let pos = self.player.pos.add_scaled(V2::new(a.cos(), a.sin()), SPAWN_R);
        self.enemies.push(Enemy {
            pos,
            face: V2::new(0.0, 1.0),
            hp: 18.0 + self.time / 20.0,
            speed: if kind == 1 { 58.0 } else { 44.0 },
            kind,
            flash: 0.0,
        });
    }

    fn move_enemies(&mut self) {
        let pp = self.player.pos;
        let mut touched = false;
        for e in &mut self.enemies {
            let d = pp.sub(e.pos);
            e.face = d.norm();
            e.pos = e.pos.add_scaled(e.face, e.speed * DT);
            e.flash = (e.flash - DT).max(0.0);
            if pp.sub(e.pos).len() < PLAYER_R + ENEMY_R {
                touched = true;
                self.player.hp -= 12.0 * DT;
            }
        }
        if touched {
            self.player.hurt = 0.2;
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
            self.gems.push(Gem { pos: e.pos, xp: 1 + e.kind as u32 });
        }
        self.enemies.retain(|e| e.hp > 0.0);
        self.kills += (before - self.enemies.len()) as u32;
    }

    fn collect(&mut self) {
        let pp = self.player.pos;
        let mut got = 0;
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

    #[test]
    fn misma_semilla_misma_partida() {
        let mut a = World::new(7);
        let mut b = World::new(7);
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
        let mut w = World::new(1);
        w.player.shot_every = 999.0; // sin disparar
        w.player.shot_cd = 999.0;
        for _ in 0..60 * 30 {
            w.step(Input::default());
        }
        assert!(w.player.hp < 100.0, "nadie llegó a tocar al jugador");
    }

    #[test]
    fn disparar_mata_y_da_experiencia() {
        let mut w = World::new(3);
        w.enemies.push(Enemy { pos: V2::new(100.0, 0.0), face: V2::default(), hp: 10.0, speed: 0.0, kind: 0, flash: 0.0 });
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
        assert_eq!(w.player.xp, 1);
    }

    #[test]
    fn sube_de_nivel_y_dispara_mas_rapido() {
        let mut w = World::new(5);
        w.spawn_cd = 999.0;
        w.gems.push(Gem { pos: V2::default(), xp: xp_to_next(1) });
        w.step(Input::default());
        assert_eq!(w.player.level, 2);
        assert!(w.player.shot_every < 0.55);
    }

    #[test]
    fn se_acaba_y_se_reinicia() {
        let mut w = World::new(9);
        w.player.hp = 0.0;
        w.step(Input::default());
        assert!(w.over);
        w.step(Input { mv: V2::default(), restart: true });
        assert!(!w.over);
        assert_eq!(w.player.hp, 100.0);
    }

    #[test]
    fn rinde_con_400_enemigos() {
        let mut w = World::new(11);
        for i in 0..400 {
            let a = i as f32 * 0.1;
            w.enemies.push(Enemy { pos: V2::new(a.cos() * 300.0, a.sin() * 300.0), face: V2::default(), hp: 1e9, speed: 40.0, kind: 0, flash: 0.0 });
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
