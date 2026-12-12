//! Sonido (core/audio.js): todo se genera en el momento, como en la web (sin ficheros). Un sintetizador por
//! software con las mismas piezas que Web Audio usa allí: osciladores (seno, triángulo, cuadrada, sierra), ruido,
//! filtros (paso bajo, paso alto, paso banda), envolventes (set, rampa lineal, rampa exponencial, setTarget),
//! eco (reverberación), compresor y dos buses (música y efectos). La música sale de las partituras de
//! `data/music.js` (en juego.json: MUSIC) con el mismo secuenciador; los efectos, los mismos que SFX de la web.
//!
//! Este módulo sólo calcula muestras (estéreo, 48 kHz): el que las manda a los altavoces está en `audio_win.rs`
//! (XAudio2). Así se puede probar en cualquier sistema.

use serde_json::Value;
use std::collections::HashMap;

pub const SR: u32 = 48000;
const SRF: f64 = SR as f64;
/// Cada cuánto se recalculan envolventes y filtros (muestras).
const BLOCK: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Wave {
    Sine,
    Tri,
    Square,
    Saw,
    Noise,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Fk {
    Low,
    High,
    Band,
}

#[derive(Clone, Copy, Debug)]
enum Pe {
    Set(f32),
    Lin(f32),
    Exp(f32),
    /// setTargetAtTime (objetivo, constante de tiempo).
    Target(f32, f32),
}

/// Un valor que cambia con el tiempo (AudioParam).
#[derive(Clone, Debug)]
struct Param {
    v0: f32,
    ev: Vec<(f64, Pe)>,
}

impl Param {
    fn of(v: f32) -> Self {
        Param { v0: v, ev: vec![] }
    }
    fn set(mut self, t: f64, v: f32) -> Self {
        self.ev.push((t, Pe::Set(v)));
        self
    }
    fn lin(mut self, t: f64, v: f32) -> Self {
        self.ev.push((t, Pe::Lin(v)));
        self
    }
    fn exp(mut self, t: f64, v: f32) -> Self {
        self.ev.push((t, Pe::Exp(v)));
        self
    }
    fn target(mut self, t: f64, v: f32, tau: f32) -> Self {
        self.ev.push((t, Pe::Target(v, tau)));
        self
    }

    /// Lo que vale en el instante t (como Web Audio: las rampas van desde el evento anterior).
    fn at(&self, t: f64) -> f32 {
        let mut v = self.v0;
        let mut tv = 0.0f64;
        let mut tgt: Option<(f32, f32)> = None;
        let mut tp = 0.0f64;
        let cur = |v: f32, tv: f64, tgt: Option<(f32, f32)>, q: f64| -> f32 {
            match tgt {
                Some((g, tau)) => g + (v - g) * (-((q - tv).max(0.0)) / tau.max(1e-4) as f64).exp() as f32,
                None => v,
            }
        };
        for &(te, e) in &self.ev {
            match e {
                Pe::Set(x) => {
                    if t < te {
                        return cur(v, tv, tgt, t);
                    }
                    v = x;
                    tv = te;
                    tgt = None;
                }
                Pe::Lin(x) | Pe::Exp(x) => {
                    let vs = cur(v, tv, tgt, tp);
                    if t < te {
                        let k = if te > tp { ((t - tp) / (te - tp)).clamp(0.0, 1.0) as f32 } else { 1.0 };
                        return match e {
                            Pe::Exp(_) if vs > 0.0 && x > 0.0 => vs * (x / vs).powf(k),
                            _ => vs + (x - vs) * k,
                        };
                    }
                    v = x;
                    tv = te;
                    tgt = None;
                }
                Pe::Target(x, tau) => {
                    if t < te {
                        return cur(v, tv, tgt, t);
                    }
                    v = cur(v, tv, tgt, te);
                    tv = te;
                    tgt = Some((x, tau));
                }
            }
            tp = te;
        }
        cur(v, tv, tgt, t)
    }
}

/// Filtro biquad (fórmulas de RBJ, como BiquadFilterNode).
#[derive(Clone, Debug)]
struct Biquad {
    k: Fk,
    f: Param,
    q: f32,
    c: [f32; 5],
    z: [f32; 2],
}

impl Biquad {
    fn new(k: Fk, f: Param, q: f32) -> Self {
        Biquad { k, f, q, c: [1.0, 0.0, 0.0, 0.0, 0.0], z: [0.0; 2] }
    }
    fn update(&mut self, t: f64) {
        let f0 = self.f.at(t).clamp(10.0, SR as f32 * 0.45);
        let w = std::f32::consts::TAU * f0 / SR as f32;
        let (s, c) = w.sin_cos();
        // Paso bajo y alto: Q en dB (como Web Audio); paso banda: Q tal cual.
        let q = match self.k {
            Fk::Band => self.q.max(0.0001),
            _ => 10f32.powf(self.q / 20.0).max(0.0001),
        };
        let al = s / (2.0 * q);
        let (b0, b1, b2) = match self.k {
            Fk::Low => ((1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0),
            Fk::High => ((1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0),
            Fk::Band => (al, 0.0, -al),
        };
        let a0 = 1.0 + al;
        self.c = [b0 / a0, b1 / a0, b2 / a0, (-2.0 * c) / a0, (1.0 - al) / a0];
    }
    #[inline]
    fn run(&mut self, x: f32) -> f32 {
        // Forma directa II traspuesta.
        let y = self.c[0] * x + self.z[0];
        self.z[0] = self.c[1] * x - self.c[3] * y + self.z[1];
        self.z[1] = self.c[2] * x - self.c[4] * y;
        y
    }
}

/// Una voz: fuente → filtros → envolventes → bus (y un poco al eco).
#[derive(Clone, Debug)]
struct Voice {
    t0: f64,
    t1: f64,
    wave: Wave,
    freq: Param,
    /// Vibrato: (frecuencia, cuánto, que también va cambiando).
    vib: Option<(f32, Param)>,
    filt: Vec<Biquad>,
    gains: Vec<Param>,
    mul: f32,
    sfx: bool,
    send: f32,
    ph: f32,
    lph: f32,
    seed: u32,
    /// Para pasar del bus de una canción que se apaga.
    song: u32,
}

/// Lo que se le dice al sonido desde el juego.
#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    Sfx(Sfx),
    Music(Option<String>),
    /// Volúmenes de Ajustes (llegan con los menús, fase 4).
    #[allow(dead_code)]
    Vol { music: f32, sfx: f32, muted: bool },
}

/// Un efecto con sus opciones (shot: familia y tipo; burst/reveal: rareza).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Sfx {
    pub name: &'static str,
    pub kind: &'static str,
    pub typ: String,
    pub rarity: u32,
}

impl Sfx {
    pub fn new(name: &'static str) -> Self {
        Sfx { name, ..Default::default() }
    }
    pub fn shot(kind: &'static str, typ: &str) -> Self {
        Sfx { name: "shot", kind, typ: typ.to_string(), rarity: 0 }
    }
}

/// Familia de sonido de un ataque (player.js SND); el Rastro no suena.
pub fn shot_kind(k: &str) -> Option<&'static str> {
    Some(match k {
        "trail" => return None,
        "chain" | "column" | "sweep" | "beam" => "beam",
        "mine" | "meteor" | "cross" | "puddle" | "nova" => "nova",
        "turret" | "wipe" | "ward" | "ally" | "buff" => "buff",
        "dash" | "melee" => "melee",
        "dusting" | "aura" => "aura",
        "wings" | "orbit" => "orbit",
        _ => "projectile",
    })
}

/// Un paso de una canción ya compilada.
#[derive(Clone, Debug)]
struct NoteEv {
    inst: String,
    drum: bool,
    f: f32,
    len: f32,
    v: f32,
}

#[derive(Clone, Debug)]
struct Song {
    steps: usize,
    ev: Vec<Vec<NoteEv>>,
    bpm: f32,
    swing: f32,
}

/// La canción que suena (o se apaga).
#[derive(Clone, Debug)]
struct Playing {
    id: u32,
    song: Song,
    step: usize,
    next: f64,
    /// Fundido: (desde, valor al empezar, hacia, dura).
    fade: (f64, f32, f32, f32),
}

impl Playing {
    fn gain(&self, t: f64) -> f32 {
        let (t0, a, b, d) = self.fade;
        let k = ((t - t0) / d as f64).clamp(0.0, 1.0) as f32;
        a + (b - a) * k
    }
}

/// Eco: un Freeverb pequeño (4 peines y 2 pasa-todo) en vez de la respuesta al impulso de 1,8 s de la web.
struct Reverb {
    comb: Vec<(Vec<f32>, usize, f32)>,
    ap: Vec<(Vec<f32>, usize)>,
}

impl Reverb {
    fn new() -> Self {
        let k = SR as f32 / 44100.0;
        let comb = [1557, 1617, 1491, 1422].iter().map(|&n| (vec![0.0; (n as f32 * k) as usize], 0, 0.0)).collect();
        let ap = [556, 441].iter().map(|&n| (vec![0.0; (n as f32 * k) as usize], 0)).collect();
        Reverb { comb, ap }
    }
    #[inline]
    fn run(&mut self, x: f32) -> f32 {
        let mut out = 0.0;
        for (buf, i, lp) in &mut self.comb {
            let y = buf[*i];
            *lp = y * 0.8 + *lp * 0.2;
            buf[*i] = x + *lp * 0.84;
            *i = (*i + 1) % buf.len();
            out += y;
        }
        for (buf, i) in &mut self.ap {
            let b = buf[*i];
            let y = -out + b;
            buf[*i] = out + b * 0.5;
            *i = (*i + 1) % buf.len();
            out = y;
        }
        out * 0.25
    }
}

/// El mezclador: voces, canciones, eco y compresor. Se le piden muestras con `render`.
pub struct Mixer {
    t: f64,
    voices: Vec<Voice>,
    songs: HashMap<String, Value>,
    compiled: HashMap<String, Song>,
    playing: Vec<Playing>,
    song_id: u32,
    wanted: Option<String>,
    music_v: f32,
    sfx_v: f32,
    muted: bool,
    reverb: Reverb,
    env: f32,
    rng: u32,
    last: HashMap<String, f64>,
    busy: Vec<f64>,
    xp_combo: f32,
    xp_t: f64,
}

const SHOT_PITCH: [(&str, f32); 18] = [
    ("fire", 520.0),
    ("water", 700.0),
    ("electric", 1100.0),
    ("psychic", 800.0),
    ("grass", 640.0),
    ("ice", 900.0),
    ("poison", 400.0),
    ("ghost", 350.0),
    ("dragon", 300.0),
    ("fairy", 1200.0),
    ("normal", 600.0),
    ("fighting", 450.0),
    ("rock", 260.0),
    ("ground", 240.0),
    ("steel", 750.0),
    ("bug", 980.0),
    ("dark", 330.0),
    ("flying", 820.0),
];

/// Separación mínima entre repeticiones del mismo efecto (s).
fn min_gap(name: &str) -> f64 {
    match name {
        "hit" => 0.045,
        "faint" => 0.06,
        "xp" => 0.035,
        "coin" => 0.05,
        "grass" => 0.07,
        "shot" => 0.07,
        "hover" => 0.04,
        "break" => 0.06,
        "judge" => 0.08,
        "shake" => 0.09,
        "thud" => 0.08,
        _ => 0.0,
    }
}

fn midi_f(m: f32) -> f32 {
    440.0 * 2f32.powf((m - 69.0) / 12.0)
}

fn note_pc(l: char, acc: Option<char>) -> i32 {
    let n = match l {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => 0,
    };
    n + match acc {
        Some('#') => 1,
        Some('b') => -1,
        _ => 0,
    }
}

/// «A4», «C#5», «Bb3» → número MIDI.
fn midi_of(name: &str) -> Option<i32> {
    let mut ch = name.chars();
    let l = ch.next()?;
    if !('A'..='G').contains(&l) {
        return None;
    }
    let rest: String = ch.collect();
    let (acc, oct) = match rest.chars().next() {
        Some(c @ ('#' | 'b')) => (Some(c), &rest[1..]),
        _ => (None, rest.as_str()),
    };
    let o: i32 = oct.parse().ok()?;
    Some(12 * (o + 1) + note_pc(l, acc))
}

/// «F», «Dm», «C/E», «F#m» → (raíz, menor, bajo).
fn parse_chord(c: &str) -> (i32, bool, i32) {
    let (main, bass) = match c.split_once('/') {
        Some((a, b)) => (a, Some(b)),
        None => (c, None),
    };
    let mut it = main.chars();
    let l = it.next().unwrap_or('C');
    let rest: String = it.collect();
    let (acc, minor) = match rest.chars().next() {
        Some(a @ ('#' | 'b')) => (Some(a), rest[1..].starts_with('m')),
        _ => (None, rest.starts_with('m')),
    };
    let root = (note_pc(l, acc) + 12) % 12;
    let b = bass
        .map(|b| {
            let mut it = b.chars();
            let l = it.next().unwrap_or('C');
            (note_pc(l, it.next()) + 12) % 12
        })
        .unwrap_or(root);
    (root, minor, b)
}

/// Compila una canción de data/music.js a eventos por semicorchea (compile de la web).
fn compile(song: &Value) -> Song {
    let chords: Vec<(i32, bool, i32)> = song.get("chords").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(parse_chord).collect()).unwrap_or_default();
    let bars = song.get("bars").and_then(Value::as_u64).map(|b| b as usize).unwrap_or(chords.len()).max(1);
    let steps = bars * 16;
    let mut ev: Vec<Vec<NoteEv>> = vec![vec![]; steps];
    let num = |v: &Value, k: &str, d: f64| v.get(k).and_then(Value::as_f64).unwrap_or(d) as f32;
    for tr in song.get("melody").and_then(Value::as_array).into_iter().flatten() {
        let inst = tr.get("inst").and_then(Value::as_str).unwrap_or("lead").to_string();
        let shift = num(tr, "shift", 0.0) as i32;
        let vel = num(tr, "vel", 1.0);
        for (bi, bar) in tr.get("bars").and_then(Value::as_array).into_iter().flatten().enumerate() {
            let mut s = 0usize;
            for tok in bar.as_str().unwrap_or("").split_whitespace() {
                let (n, len) = tok.split_once(':').unwrap_or((tok, "1"));
                let l: usize = len.parse().unwrap_or(1).max(1);
                if n != "-" {
                    if let Some(m) = midi_of(n) {
                        ev[(bi * 16 + s) % steps].push(NoteEv { inst: inst.clone(), drum: false, f: midi_f((m + shift) as f32), len: l as f32, v: vel });
                    }
                }
                s += l;
            }
        }
    }
    let tone = |ch: (i32, bool, i32), i: usize, base: i32| -> i32 {
        let third = if ch.1 { 3 } else { 4 };
        let iv = [0, third, 7, 12, 12 + third, 19].get(i).copied().unwrap_or(0);
        base + ch.0 + iv
    };
    for b in 0..bars {
        let Some(&ch) = chords.get(b % chords.len().max(1)) else { break };
        for tr in song.get("parts").and_then(Value::as_array).into_iter().flatten() {
            let inst = tr.get("inst").and_then(Value::as_str).unwrap_or("pad").to_string();
            let pat: Vec<char> = tr.get("pattern").and_then(Value::as_str).unwrap_or("").chars().collect();
            let base = 12 * (num(tr, "octave", 3.0) as i32 + 1);
            let vel = num(tr, "vel", 1.0);
            let use_bass = tr.get("useBass").and_then(Value::as_bool).unwrap_or(false);
            for s in 0..16 {
                let Some(&c) = pat.get(s) else { continue };
                if c == '.' || c == '-' {
                    continue;
                }
                let mut len = 1;
                while s + len < 16 && pat.get(s + len) == Some(&'-') {
                    len += 1;
                }
                let midi = match c {
                    'R' => base + if use_bass { ch.2 } else { ch.0 },
                    'F' => base + ch.0 + 7,
                    'O' => base + ch.0 + 12,
                    'T' => base + ch.0 + if ch.1 { 3 } else { 4 },
                    'C' => {
                        for i in 0..3 {
                            ev[b * 16 + s].push(NoteEv { inst: inst.clone(), drum: false, f: midi_f(tone(ch, i, base) as f32), len: len as f32, v: vel });
                        }
                        continue;
                    }
                    d => tone(ch, d.to_digit(10).unwrap_or(0) as usize, base),
                };
                ev[b * 16 + s].push(NoteEv { inst: inst.clone(), drum: false, f: midi_f(midi as f32), len: len as f32, v: vel });
            }
        }
        if let Some(dr) = song.get("drums").and_then(Value::as_object) {
            for (inst, pat) in dr {
                let pat: Vec<char> = pat.as_str().unwrap_or("").chars().collect();
                for s in 0..16 {
                    let v = match pat.get(s) {
                        Some('X') => 1.0,
                        Some('x') => 0.75,
                        Some('.') | None => continue,
                        _ => 0.45,
                    };
                    ev[b * 16 + s].push(NoteEv { inst: inst.clone(), drum: true, f: 0.0, len: 1.0, v });
                }
            }
        }
    }
    Song { steps, ev, bpm: song.get("bpm").and_then(Value::as_f64).unwrap_or(110.0) as f32, swing: num(song, "swing", 0.0) }
}

/// Envolvente de nota (gainEnv de la web).
fn env(t: f64, a: f64, peak: f32, dur: f64, rel: f32, sus: f32) -> Param {
    Param::of(0.0001).set(t, 0.0001).lin(t + a, peak).target(t + a, peak * sus, (dur as f32 * 0.4).max(0.02)).target(t + dur, 0.0001, rel / 3.0)
}

impl Mixer {
    pub fn new(music: &Value) -> Self {
        let songs = music.as_object().map(|o| o.iter().map(|(k, v)| (k.clone(), v.clone())).collect()).unwrap_or_default();
        Mixer {
            t: 0.0,
            voices: Vec::with_capacity(256),
            songs,
            compiled: HashMap::new(),
            playing: vec![],
            song_id: 0,
            wanted: None,
            music_v: 0.55,
            sfx_v: 0.7,
            muted: false,
            reverb: Reverb::new(),
            env: 0.0,
            rng: 0x9E37_79B9,
            last: HashMap::new(),
            busy: vec![],
            xp_combo: 0.0,
            xp_t: -1.0,
        }
    }

    #[allow(dead_code)]
    pub fn track(&self) -> Option<&str> {
        self.wanted.as_deref()
    }

    pub fn cmd(&mut self, c: Cmd) {
        match c {
            Cmd::Sfx(s) => self.sfx(&s),
            Cmd::Music(m) => self.music(m),
            Cmd::Vol { music, sfx, muted } => {
                self.music_v = music.clamp(0.0, 1.0);
                self.sfx_v = sfx.clamp(0.0, 1.0);
                self.muted = muted;
            }
        }
    }

    fn rnd(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        (self.rng >> 8) as f32 / (1u32 << 24) as f32
    }

    // ---------------- piezas ----------------

    fn voice(&mut self, wave: Wave, freq: Param, t0: f64, t1: f64, gains: Vec<Param>, filt: Vec<Biquad>, mul: f32, sfx: bool, send: f32, song: u32) {
        if self.voices.len() > 400 {
            return;
        }
        let seed = (self.rnd() * 4e9) as u32 | 1;
        self.voices.push(Voice { t0, t1: t1 + 0.05, wave, freq, vib: None, filt, gains, mul, sfx, send, ph: 0.0, lph: 0.0, seed, song });
    }

    fn with_vib(&mut self, rate: f32, depth: Param) {
        if let Some(v) = self.voices.last_mut() {
            v.vib = Some((rate, depth));
        }
    }

    /// Una nota de un instrumento (INST de la web).
    fn inst(&mut self, name: &str, t: f64, f: f32, d: f64, v: f32, sfx: bool, song: u32) {
        let lp = |fr: f32, q: f32| Biquad::new(Fk::Low, Param::of(fr), q);
        match name {
            "flute" => {
                let g = env(t, 0.045, 0.2 * v, d, 0.14, 0.82);
                let vib = Param::of(0.0).set(t, 0.0).lin(t + d.min(0.35), f * 0.007);
                self.voice(Wave::Tri, Param::of(f), t, t + d + 0.3, vec![g.clone()], vec![lp(3600.0, 0.5)], 1.0, sfx, 0.35, song);
                self.with_vib(5.3, vib.clone());
                self.voice(Wave::Sine, Param::of(f * 2.0), t, t + d + 0.3, vec![g.clone()], vec![lp(3600.0, 0.5)], 0.18, sfx, 0.35, song);
                self.with_vib(5.3, vib);
                let ng = Param::of(0.25).set(t, 0.25).exp(t + 0.08, 0.001);
                self.voice(Wave::Noise, Param::of(0.0), t, t + 0.09, vec![g, ng], vec![Biquad::new(Fk::Band, Param::of(f * 2.2), 2.0), lp(3600.0, 0.5)], 1.0, sfx, 0.35, song);
            }
            "bell" => {
                let g = Param::of(0.0001).set(t, 0.0001).lin(t + 0.004, 0.22 * v).exp(t + d.min(0.45) + 0.45, 0.0008);
                self.voice(Wave::Sine, Param::of(f), t, t + 1.0, vec![g.clone()], vec![], 1.0, sfx, 0.3, song);
                let g2 = Param::of(0.35).set(t, 0.35).exp(t + 0.09, 0.001);
                self.voice(Wave::Sine, Param::of(f * 4.0), t, t + 0.12, vec![g, g2], vec![], 1.0, sfx, 0.3, song);
            }
            "pluck" => {
                let fl = Biquad::new(Fk::Low, Param::of(3200.0).set(t, 3200.0).exp(t + 0.22, (f * 1.8).max(300.0)), 2.0);
                let g = Param::of(0.0001).set(t, 0.0001).lin(t + 0.005, 0.11 * v).exp(t + d.min(0.35) + 0.25, 0.0008);
                self.voice(Wave::Saw, Param::of(f), t, t + 0.7, vec![g], vec![fl], 1.0, sfx, 0.2, song);
            }
            "bass" => {
                let g = env(t, 0.008, 0.34 * v, d * 0.9, 0.08, 0.65);
                self.voice(Wave::Tri, Param::of(f), t, t + d + 0.2, vec![g.clone()], vec![lp(900.0, 0.7)], 1.0, sfx, 0.0, song);
                self.voice(Wave::Square, Param::of(f), t, t + d + 0.2, vec![g], vec![lp(900.0, 0.7)], 0.25, sfx, 0.0, song);
            }
            "pad" => {
                let g = env(t, 0.35, 0.05 * v, d, 0.7, 0.9);
                self.voice(Wave::Saw, Param::of(f * 1.004), t, t + d + 1.0, vec![g.clone()], vec![lp(1100.0, 0.6)], 1.0, sfx, 0.5, song);
                self.voice(Wave::Saw, Param::of(f * 0.996), t, t + d + 1.0, vec![g], vec![lp(1100.0, 0.6)], 1.0, sfx, 0.5, song);
            }
            "lead" => {
                let g = env(t, 0.01, 0.075 * v, d, 0.08, 0.75);
                let vib = Param::of(0.0).set(t, 0.0).lin(t + 0.2, f * 0.008);
                for k in [1.0, 1.006] {
                    self.voice(Wave::Square, Param::of(f * k), t, t + d + 0.2, vec![g.clone()], vec![lp(2600.0, 1.0)], 1.0, sfx, 0.2, song);
                    self.with_vib(6.0, vib.clone());
                }
            }
            _ => {}
        }
    }

    fn drum(&mut self, name: &str, t: f64, v: f32, sfx: bool, song: u32) {
        match name {
            "kick" => {
                let g = Param::of(0.55 * v).set(t, 0.55 * v).exp(t + 0.22, 0.001);
                self.voice(Wave::Sine, Param::of(150.0).set(t, 150.0).exp(t + 0.13, 42.0), t, t + 0.25, vec![g], vec![], 1.0, sfx, 0.0, song);
            }
            "snare" => {
                let g = Param::of(0.22 * v).set(t, 0.22 * v).exp(t + 0.13, 0.001);
                self.voice(Wave::Noise, Param::of(0.0), t, t + 0.15, vec![g], vec![Biquad::new(Fk::High, Param::of(1300.0), 0.7)], 1.0, sfx, 0.15, song);
                let g2 = Param::of(0.12 * v).set(t, 0.12 * v).exp(t + 0.08, 0.001);
                self.voice(Wave::Tri, Param::of(190.0), t, t + 0.1, vec![g2], vec![], 1.0, sfx, 0.0, song);
            }
            "hat" => {
                let g = Param::of(0.08 * v).set(t, 0.08 * v).exp(t + 0.045, 0.001);
                self.voice(Wave::Noise, Param::of(0.0), t, t + 0.05, vec![g], vec![Biquad::new(Fk::High, Param::of(7500.0), 0.7)], 1.0, sfx, 0.0, song);
            }
            "shaker" => {
                let g = Param::of(0.0001).set(t, 0.0001).lin(t + 0.012, 0.07 * v).exp(t + 0.07, 0.001);
                self.voice(Wave::Noise, Param::of(0.0), t, t + 0.08, vec![g], vec![Biquad::new(Fk::Band, Param::of(5200.0), 1.2)], 1.0, sfx, 0.0, song);
            }
            _ => {}
        }
    }

    /// tone() de la web: una nota con caída exponencial (y su frecuencia que baja o sube).
    fn tone(&mut self, w: Wave, f0: f32, f1: f32, dur: f64, vol: f32, at: f64) {
        let t = self.t + at;
        let g = Param::of(0.0001).set(t, 0.0001).lin(t + 0.006, vol).exp(t + dur, 0.0005);
        let mut fr = Param::of(f0).set(t, f0);
        if f1 > 0.0 && f1 != f0 {
            fr = fr.exp(t + dur, f1);
        }
        self.voice(w, fr, t, t + dur, vec![g], vec![], 1.0, true, 0.0, 0);
    }

    /// hiss() de la web: ruido filtrado.
    fn hiss(&mut self, dur: f64, vol: f32, k: Fk, f0: f32, f1: f32, at: f64, q: f32) {
        let t = self.t + at;
        let mut fr = Param::of(f0).set(t, f0);
        if f1 > 0.0 {
            fr = fr.exp(t + dur, f1);
        }
        let g = Param::of(vol).set(t, vol).exp(t + dur, 0.0005);
        self.voice(Wave::Noise, Param::of(0.0), t, t + dur, vec![g], vec![Biquad::new(k, fr, q)], 1.0, true, 0.0, 0);
    }

    fn arp(&mut self, w: Wave, fs: &[f32], gap: f64, dur: f64, vol: f32) {
        for (i, &f) in fs.iter().enumerate() {
            self.tone(w, f, f, dur, vol, i as f64 * gap);
        }
    }

    // ---------------- efectos ----------------

    pub fn sfx(&mut self, s: &Sfx) {
        if self.muted || self.sfx_v <= 0.0 {
            return;
        }
        let key = if s.name == "shot" { format!("shot{}", s.kind) } else { s.name.to_string() };
        let now = self.t;
        if now - self.last.get(&key).copied().unwrap_or(-9.0) < min_gap(s.name) {
            return;
        }
        // Tope de voces simultáneas (cada efecto cuenta 150 ms).
        self.busy.retain(|&b| b > now);
        if self.busy.len() > 24 {
            return;
        }
        self.last.insert(key, now);
        self.busy.push(now + 0.15);
        self.play_sfx(s);
    }

    fn play_sfx(&mut self, s: &Sfx) {
        use Fk::*;
        use Wave::*;
        let t = self.t;
        match s.name {
            "hover" => self.tone(Square, 1400.0, 1400.0, 0.025, 0.025, 0.0),
            "click" => self.tone(Square, 660.0, 990.0, 0.05, 0.06, 0.0),
            "back" => self.tone(Square, 880.0, 520.0, 0.07, 0.05, 0.0),
            "confirm" => self.arp(Tri, &[784.0, 988.0, 1319.0], 0.05, 0.12, 0.09),
            "select" => self.tone(Square, 990.0, 1180.0, 0.04, 0.045, 0.0),
            "encounter" => self.arp(Tri, &[659.0, 880.0, 1175.0], 0.07, 0.16, 0.07),
            "error" => self.arp(Square, &[330.0, 262.0], 0.08, 0.09, 0.05),
            "shot" => {
                let f = SHOT_PITCH.iter().find(|x| x.0 == s.typ).map(|x| x.1).unwrap_or(600.0);
                match s.kind {
                    "melee" => self.hiss(0.12, 0.13, Band, 600.0, 2800.0, 0.0, 1.4),
                    "beam" => {
                        self.tone(Saw, f * 0.6, f * 0.35, 0.3, 0.05, 0.0);
                        self.hiss(0.25, 0.04, Band, f * 2.0, f, 0.0, 3.0);
                    }
                    "nova" => {
                        self.hiss(0.2, 0.1, Low, 2400.0, 300.0, 0.0, 1.0);
                        self.tone(Sine, 140.0, 60.0, 0.16, 0.12, 0.0);
                    }
                    "aura" => {
                        self.tone(Sine, f * 0.5, f * 0.55, 0.25, 0.04, 0.0);
                        self.tone(Sine, f * 0.75, f * 0.8, 0.25, 0.03, 0.0);
                    }
                    "buff" => self.arp(Sine, &[f, f * 1.25, f * 1.5], 0.05, 0.12, 0.05),
                    "orbit" => self.tone(Tri, f, f * 1.5, 0.15, 0.04, 0.0),
                    _ => {
                        self.tone(Tri, f * 1.5, f * 0.5, 0.09, 0.05, 0.0);
                        if s.typ == "fire" || s.typ == "electric" {
                            self.hiss(0.06, 0.03, High, 3000.0, 0.0, 0.0, 1.0);
                        }
                    }
                }
            }
            "hit" => self.tone(Tri, 230.0, 90.0, 0.045, 0.045, 0.0),
            "faint" => self.tone(Sine, 720.0, 240.0, 0.08, 0.04, 0.0),
            "bossDown" => {
                self.hiss(0.7, 0.18, Low, 1500.0, 100.0, 0.0, 1.0);
                self.arp(Tri, &[262.0, 330.0, 392.0, 523.0], 0.09, 0.4, 0.08);
            }
            "xp" => {
                self.xp_combo = if t - self.xp_t < 0.45 { (self.xp_combo + 1.0).min(24.0) } else { 0.0 };
                self.xp_t = t;
                self.tone(Sine, 880.0 * 2f32.powf(self.xp_combo / 12.0), 0.0, 0.06, 0.035, 0.0);
            }
            "coin" => {
                self.tone(Square, 1320.0, 1320.0, 0.05, 0.035, 0.0);
                self.tone(Square, 1760.0, 1760.0, 0.14, 0.035, 0.05);
            }
            "heal" => self.arp(Tri, &[523.0, 659.0, 784.0, 1047.0], 0.06, 0.18, 0.06),
            "levelup" => {
                self.arp(Square, &[523.0, 659.0, 784.0, 1047.0], 0.07, 0.14, 0.05);
                self.arp(Tri, &[1047.0, 1319.0, 1568.0], 0.07, 0.3, 0.05);
            }
            "hurt" => {
                self.tone(Square, 150.0, 70.0, 0.14, 0.06, 0.0);
                self.hiss(0.1, 0.06, Low, 900.0, 0.0, 0.0, 1.0);
            }
            "boss" => {
                for f in [82.0, 123.0, 165.0] {
                    self.tone(Saw, f, f * 0.98, 1.3, 0.05, 0.0);
                }
                self.drum("kick", t, 1.0, true, 0);
            }
            "surge" => self.hiss(0.7, 0.12, Low, 500.0, 120.0, 0.0, 1.0),
            "shiny" => {
                for (i, f) in [2093.0, 2637.0, 3136.0, 2349.0, 3520.0, 4186.0].into_iter().enumerate() {
                    self.inst("bell", t + i as f64 * 0.07, f, 0.3, 0.8, true, 0);
                }
            }
            "shinyGet" => {
                self.play_sfx(&Sfx::new("shiny"));
                self.arp(Square, &[784.0, 988.0, 1175.0, 1568.0], 0.1, 0.35, 0.05);
            }
            "break" => {
                self.hiss(0.16, 0.12, Low, 1100.0, 200.0, 0.0, 1.0);
                self.tone(Tri, 140.0, 60.0, 0.12, 0.08, 0.0);
            }
            "thud" => {
                self.hiss(0.1, 0.05, Low, 900.0, 200.0, 0.0, 1.0);
                self.tone(Tri, 120.0, 60.0, 0.08, 0.035, 0.0);
            }
            "chest" => {
                self.play_sfx(&Sfx::new("break"));
                self.arp(Square, &[1047.0, 1319.0, 1568.0, 2093.0], 0.06, 0.12, 0.04);
            }
            "grass" => self.hiss(0.06, 0.03, High, 2600.0, 0.0, 0.0, 1.0),
            "ball" => {
                self.tone(Tri, 220.0, 70.0, 0.12, 0.12, 0.0);
                self.hiss(0.08, 0.06, Low, 800.0, 0.0, 0.0, 1.0);
            }
            "shake" => self.tone(Square, 420.0, 380.0, 0.04, 0.05, 0.0),
            "burst" => {
                self.hiss(0.5, 0.14, Band, 400.0, 4000.0, 0.0, 0.8);
                let r = s.rarity.clamp(1, 6) as usize;
                let chords: [&[f32]; 6] = [
                    &[523.0, 659.0, 784.0],
                    &[587.0, 740.0, 880.0],
                    &[659.0, 831.0, 988.0],
                    &[698.0, 880.0, 1047.0],
                    &[784.0, 988.0, 1175.0, 1568.0],
                    &[880.0, 1109.0, 1319.0, 1760.0],
                ];
                for &f in chords[r - 1] {
                    self.tone(Tri, f, f, 0.6 + r as f64 * 0.15, 0.04, 0.0);
                }
            }
            "reveal" => {
                let f = [523.0, 659.0, 784.0, 988.0, 1319.0, 1568.0][s.rarity.clamp(1, 6) as usize - 1];
                self.inst("bell", t, f, 0.3, 0.8, true, 0);
            }
            "rift" => {
                for (i, f) in [196.0, 233.0, 277.0, 330.0].into_iter().enumerate() {
                    self.inst("pad", t + i as f64 * 0.08, f, 1.4, 1.2, true, 0);
                }
                self.hiss(0.9, 0.08, Band, 900.0, 300.0, 0.0, 1.0);
            }
            "legend" => {
                self.arp(Square, &[523.0, 659.0, 784.0, 1047.0, 1319.0, 1568.0], 0.08, 0.3, 0.05);
                self.play_sfx(&Sfx::new("shiny"));
            }
            "gameover" => self.arp(Tri, &[523.0, 440.0, 349.0, 262.0], 0.2, 0.35, 0.08),
            "biome" => {
                for f in [392.0, 494.0, 587.0, 784.0] {
                    self.inst("pad", t, f, 1.2, 1.4, true, 0);
                }
            }
            "quake" => {
                self.hiss(2.4, 0.18, Low, 320.0, 50.0, 0.0, 1.0);
                self.tone(Sine, 52.0, 30.0, 2.2, 0.22, 0.0);
            }
            "judge" => {
                self.tone(Sine, 1760.0, 700.0, 0.45, 0.04, 0.0);
                self.hiss(0.35, 0.07, High, 1800.0, 6000.0, 0.0, 1.0);
                self.tone(Tri, 120.0, 50.0, 0.3, 0.1, 0.0);
            }
            "toll" => {
                for (i, f) in [110.0, 165.0, 220.0, 330.0].into_iter().enumerate() {
                    self.inst("bell", t, f, 1.4, 1.5 - i as f32 * 0.3, true, 0);
                }
                self.inst("pad", t, 55.0, 2.4, 2.6, true, 0);
                self.inst("pad", t, 82.4, 2.4, 2.0, true, 0);
                self.tone(Sine, 55.0, 52.0, 2.4, 0.16, 0.0);
            }
            "descend" => {
                self.hiss(2.4, 0.07, Band, 300.0, 3200.0, 0.0, 0.7);
                for (i, f) in [262.0, 330.0, 392.0, 523.0, 659.0].into_iter().enumerate() {
                    self.inst("pad", t + i as f64 * 0.3, f, 2.2, 1.6, true, 0);
                }
            }
            "land" => {
                self.hiss(1.6, 0.32, Low, 2400.0, 50.0, 0.0, 1.0);
                self.tone(Sine, 95.0, 26.0, 1.4, 0.36, 0.0);
                self.drum("kick", t, 1.6, true, 0);
                self.drum("kick", t + 0.12, 1.1, true, 0);
                self.arp(Square, &[523.0, 659.0, 784.0, 1047.0, 1319.0], 0.07, 0.6, 0.045);
            }
            "pause" => self.arp(Square, &[784.0, 523.0], 0.06, 0.07, 0.04),
            "buy" => {
                self.play_sfx(&Sfx::new("coin"));
                self.arp(Tri, &[659.0, 784.0, 1047.0], 0.05, 0.12, 0.06);
            }
            _ => {}
        }
    }

    // ---------------- música ----------------

    /// Cambia de tema con fundido (None: silencio).
    pub fn music(&mut self, name: Option<String>) {
        if self.wanted == name {
            return;
        }
        self.wanted = name.clone();
        let t = self.t;
        for p in &mut self.playing {
            let g = p.gain(t);
            p.fade = (t, g, 0.0, 0.7);
        }
        let Some(n) = name else { return };
        if !self.songs.contains_key(&n) {
            return;
        }
        if !self.compiled.contains_key(&n) {
            let s = compile(&self.songs[&n]);
            self.compiled.insert(n.clone(), s);
        }
        self.song_id += 1;
        self.playing.push(Playing { id: self.song_id, song: self.compiled[&n].clone(), step: 0, next: t + 0.1, fade: (t, 0.0, 1.0, 0.8) });
    }

    /// Programa las notas que tocan antes de `until`.
    fn schedule(&mut self, until: f64) {
        let mut notes = vec![];
        for p in &mut self.playing {
            if p.fade.2 == 0.0 {
                continue;
            }
            let sd = 60.0 / p.song.bpm as f64 / 4.0;
            while p.next < until {
                let i = p.step % p.song.steps.max(1);
                let t = p.next + if i % 4 == 2 { p.song.swing as f64 * sd } else { 0.0 };
                for e in &p.song.ev[i] {
                    notes.push((e.clone(), t, e.len as f64 * sd, p.id));
                }
                p.next += sd;
                p.step += 1;
            }
        }
        for (e, t, d, id) in notes {
            if e.drum {
                self.drum(&e.inst, t, e.v, false, id);
            } else {
                self.inst(&e.inst, t, e.f, d, e.v, false, id);
            }
        }
    }

    // ---------------- mezcla ----------------

    /// Rellena `out` (estéreo intercalado: izquierda, derecha...) con lo que suena.
    pub fn render(&mut self, out: &mut [f32]) {
        let frames = out.len() / 2;
        let mut f = 0;
        let mut mus = [0f32; BLOCK];
        let mut fx = [0f32; BLOCK];
        let mut rev = [0f32; BLOCK];
        while f < frames {
            let n = BLOCK.min(frames - f);
            let t0 = self.t;
            let t1 = t0 + n as f64 / SRF;
            self.schedule(t1 + 0.05);
            mus[..n].fill(0.0);
            fx[..n].fill(0.0);
            rev[..n].fill(0.0);
            // Ganancia de cada canción (fundidos).
            let song_g: Vec<(u32, f32, f32)> = self.playing.iter().map(|p| (p.id, p.gain(t0), p.gain(t1))).collect();
            for v in &mut self.voices {
                if v.t0 >= t1 || v.t1 <= t0 {
                    continue;
                }
                let (sg0, sg1) = if v.song == 0 { (1.0, 1.0) } else { song_g.iter().find(|s| s.0 == v.song).map(|s| (s.1, s.2)).unwrap_or((0.0, 0.0)) };
                let g0: f32 = v.gains.iter().map(|p| p.at(t0)).product::<f32>() * v.mul * sg0;
                let g1: f32 = v.gains.iter().map(|p| p.at(t1)).product::<f32>() * v.mul * sg1;
                let f0 = v.freq.at(t0);
                let f1 = v.freq.at(t1);
                let vd = v.vib.as_ref().map(|(r, d)| (*r, d.at(t0)));
                for b in &mut v.filt {
                    b.update(t0);
                }
                let s0 = (((v.t0 - t0) * SRF).ceil().max(0.0) as usize).min(n);
                let s1 = (((v.t1 - t0) * SRF).ceil().max(0.0) as usize).min(n);
                let dst = if v.sfx { &mut fx } else { &mut mus };
                for i in s0..s1 {
                    let k = i as f32 / n as f32;
                    let mut fr = f0 + (f1 - f0) * k;
                    if let Some((r, d)) = vd {
                        v.lph = (v.lph + r / SR as f32) % 1.0;
                        fr += d * (v.lph * std::f32::consts::TAU).sin();
                    }
                    v.ph = (v.ph + fr / SR as f32) % 1.0;
                    let p = v.ph;
                    let mut x = match v.wave {
                        Wave::Sine => (p * std::f32::consts::TAU).sin(),
                        Wave::Tri => 1.0 - 4.0 * (p - 0.5).abs(),
                        Wave::Square => {
                            if p < 0.5 {
                                1.0
                            } else {
                                -1.0
                            }
                        }
                        Wave::Saw => 2.0 * p - 1.0,
                        Wave::Noise => {
                            v.seed ^= v.seed << 13;
                            v.seed ^= v.seed >> 17;
                            v.seed ^= v.seed << 5;
                            (v.seed as f32 / u32::MAX as f32) * 2.0 - 1.0
                        }
                    };
                    for b in &mut v.filt {
                        x = b.run(x);
                    }
                    let y = x * (g0 + (g1 - g0) * k);
                    dst[i] += y;
                    if v.send > 0.0 {
                        rev[i] += y * v.send;
                    }
                }
            }
            let (mv, sv) = if self.muted { (0.0, 0.0) } else { (self.music_v * 0.7, self.sfx_v * 2.4) };
            for i in 0..n {
                let wet = self.reverb.run(rev[i]) * 0.3;
                let x = (mus[i] + wet) * mv + fx[i] * sv;
                // Compresor (umbral -14 dB, 4:1) y salida ×0,9.
                let a = x.abs();
                let k = if a > self.env { 0.3 } else { 0.0008 };
                self.env += (a - self.env) * k;
                let th = 0.2;
                let g = if self.env > th { (th + (self.env - th) / 4.0) / self.env } else { 1.0 };
                let y = (x * g * 0.9).clamp(-1.0, 1.0);
                out[(f + i) * 2] = y;
                out[(f + i) * 2 + 1] = y;
            }
            self.t = t1;
            f += n;
            // Fuera las voces acabadas y las canciones ya apagadas.
            let t = self.t;
            self.voices.retain(|v| v.t1 > t);
            self.playing.retain(|p| !(p.fade.2 == 0.0 && t > p.fade.0 + p.fade.3 as f64));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mixer() -> Mixer {
        let d: Value = serde_json::from_str(&std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/datos/juego.json")).unwrap()).unwrap();
        Mixer::new(&d["MUSIC"])
    }

    fn rms(m: &mut Mixer, secs: f32) -> (f32, f32) {
        let mut buf = vec![0f32; (SR as f32 * secs) as usize * 2];
        m.render(&mut buf);
        let peak = buf.iter().fold(0f32, |a, &b| a.max(b.abs()));
        let r = (buf.iter().map(|x| x * x).sum::<f32>() / buf.len() as f32).sqrt();
        (peak, r)
    }

    #[test]
    fn notas_y_acordes() {
        assert_eq!(midi_of("A4"), Some(69));
        assert_eq!(midi_of("C#5"), Some(73));
        assert_eq!(midi_of("Bb3"), Some(58));
        assert_eq!(parse_chord("C/E"), (0, false, 4));
        assert_eq!(parse_chord("F#m"), (6, true, 6));
        let p = Param::of(0.0).set(0.0, 0.0).lin(1.0, 1.0).exp(2.0, 0.1);
        assert!((p.at(0.5) - 0.5).abs() < 1e-4);
        assert!((p.at(1.5) - 0.316).abs() < 0.01);
    }

    #[test]
    fn suena_la_musica_y_los_efectos() {
        let mut m = mixer();
        let (p, _) = rms(&mut m, 0.3);
        assert_eq!(p, 0.0, "sin nada, silencio");
        for name in ["village", "forest", "cave", "volcano", "boss", "rift", "judgment"] {
            let mut m = mixer();
            m.music(Some(name.into()));
            let (p, r) = rms(&mut m, 4.0);
            assert!(p > 0.05 && p <= 1.0 && r > 0.005, "{name}: pico {p} rms {r}");
        }
        for name in ["click", "hit", "xp", "coin", "levelup", "hurt", "boss", "bossDown", "chest", "legend", "rift", "gameover", "land"] {
            let mut m = mixer();
            m.sfx(&Sfx::new(name));
            let (p, _) = rms(&mut m, 1.0);
            assert!(p > 0.005 && p <= 1.0, "{name}: pico {p}");
        }
        let mut m = mixer();
        m.sfx(&Sfx::shot("beam", "fire"));
        assert!(rms(&mut m, 0.5).0 > 0.005);
    }

    #[test]
    fn el_cambio_de_tema_funde() {
        let mut m = mixer();
        m.music(Some("forest".into()));
        rms(&mut m, 1.0);
        m.music(Some("boss".into()));
        assert_eq!(m.playing.len(), 2);
        rms(&mut m, 1.5);
        assert_eq!(m.playing.len(), 1);
        m.music(None);
        rms(&mut m, 1.5);
        assert!(m.playing.is_empty());
        let (p, _) = rms(&mut m, 2.5);
        assert!(p < 0.02, "se apaga: {p}");
    }

    #[test]
    fn mezcla_en_tiempo_real() {
        // Un minuto de la canción del jefe con efectos debe calcularse mucho más rápido que en tiempo real.
        let mut m = mixer();
        m.music(Some("boss".into()));
        let t = std::time::Instant::now();
        let mut buf = vec![0f32; 480 * 2];
        for k in 0..6000 {
            if k % 7 == 0 {
                m.sfx(&Sfx::shot("projectile", "fire"));
                m.sfx(&Sfx::new("hit"));
                m.sfx(&Sfx::new("xp"));
            }
            m.render(&mut buf);
        }
        let el = t.elapsed().as_secs_f32();
        assert!(el < 20.0, "60 s de sonido en {el} s");
    }
}

#[cfg(test)]
mod niveles {
    use super::*;
    #[test]
    #[ignore]
    fn niveles_de_cada_tema() {
        let d: Value = serde_json::from_str(&std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/datos/juego.json")).unwrap()).unwrap();
        for name in ["village", "forest", "boss"] {
            let mut m = Mixer::new(&d["MUSIC"]);
            m.music(Some(name.into()));
            let mut buf = vec![0f32; SR as usize * 2 * 8];
            m.render(&mut buf);
            let peak = buf.iter().fold(0f32, |a, &b| a.max(b.abs()));
            let r = (buf.iter().map(|x| x * x).sum::<f32>() / buf.len() as f32).sqrt();
            println!("{name}: pico {peak:.3} rms {r:.4}");
        }
    }
}
