//! Capa de Windows: ventana Win32, Direct2D (dibujo por GPU), WIC (cargar PNG),
//! DirectWrite (texto) y XInput (mando). Todo del crate `windows`, que ya usa desktop-rust.

use crate::datos::Datos;
use crate::map;
use crate::menu::{self, Game};
use crate::meta::{self, Anim};
use std::collections::HashMap;
use std::rc::Rc;
use crate::sim::{self, Input, V2};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Gdi::{BeginPaint, EndPaint, PAINTSTRUCT};
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::Globalization::GetUserDefaultUILanguage;
use windows::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Input::XboxController::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

static RESIZED: AtomicBool = AtomicBool::new(false);

extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_DESTROY => {
                PostQuitMessage(0);
                LRESULT(0)
            }
            WM_SIZE => {
                RESIZED.store(true, Ordering::Relaxed);
                LRESULT(0)
            }
            WM_PAINT => {
                // Se pinta en el bucle; aquí sólo se da por pintado.
                let mut ps = PAINTSTRUCT::default();
                BeginPaint(hwnd, &mut ps);
                let _ = EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}

/// Un Pokémon listo para dibujar: su hoja de «Walk» en la GPU y sus medidas.
struct Sprite {
    file: PathBuf,
    anim: Anim,
    bmp: Option<ID2D1Bitmap>,
}

/// Lo que depende de la tarjeta gráfica. Si Direct2D dice que se perdió (D2DERR_RECREATE_TARGET),
/// se tira y se vuelve a crear.
struct Gpu {
    rt: ID2D1HwndRenderTarget,
    brush: ID2D1SolidColorBrush,
}

struct App {
    hwnd: HWND,
    d2d: ID2D1Factory,
    wic: IWICImagingFactory,
    text: IDWriteTextFormat,
    text_big: IDWriteTextFormat,
    text_small: IDWriteTextFormat,
    /// Textos en inglés (con `--en` o si Windows está en inglés).
    en: bool,
    gpu: Option<Gpu>,
    /// Por número de Pokédex; se cargan la primera vez que salen.
    sprites: HashMap<u32, Sprite>,
    /// La hoja del bioma de la partida (`assets/tiles-pmd/<bioma>/sheet.png`) y de qué bioma es.
    tiles: Option<(usize, ID2D1Bitmap)>,
    root: PathBuf,
    meta_src: String,
    /// `--perf`: ms acumulados (paso, suelo, resto del mundo, menú, EndDraw) y fotogramas.
    perf: Option<[f64; 6]>,
}

/// Óvalo relleno (w = 0) o sólo el borde (de grosor w), con rectángulos redondeados (sin el crate de vectores).
fn ell(rt: &ID2D1HwndRenderTarget, br: &ID2D1SolidColorBrush, x: f32, y: f32, rx: f32, ry: f32, w: f32) {
    let r = D2D1_ROUNDED_RECT { rect: rect(x - rx, y - ry, x + rx, y + ry), radiusX: rx, radiusY: ry };
    unsafe {
        if w > 0.0 {
            rt.DrawRoundedRectangle(&r, br, w, None);
        } else {
            rt.FillRoundedRectangle(&r, br);
        }
    }
}

fn color(r: f32, g: f32, b: f32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r, g, b, a }
}

fn rect(l: f32, t: f32, r: f32, b: f32) -> D2D_RECT_F {
    D2D_RECT_F { left: l, top: t, right: r, bottom: b }
}

/// Color de un tipo (blanco si no lo hay).
fn tcol(d: &Datos, typ: &str) -> (f32, f32, f32) {
    // Lo de Arceus (sin tipo): dorado.
    if typ == "pure" {
        return (1.0, 0.82, 0.37);
    }
    d.type_color.get(typ).copied().unwrap_or((1.0, 1.0, 1.0))
}

/// Clave de sprite de la versión shiny: dex + SHINY.
const SHINY: u32 = 1_000_000;

fn l_(en: bool, es: &str, e: &str) -> String {
    if en { e.to_string() } else { es.to_string() }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

impl App {
    fn client_size(&self) -> (u32, u32) {
        let mut rc = RECT::default();
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut rc);
        }
        (((rc.right - rc.left).max(1)) as u32, ((rc.bottom - rc.top).max(1)) as u32)
    }

    fn make_gpu(&mut self) -> Result<()> {
        let (w, h) = self.client_size();
        unsafe {
            let rt = self.d2d.CreateHwndRenderTarget(
                &D2D1_RENDER_TARGET_PROPERTIES::default(),
                &D2D1_HWND_RENDER_TARGET_PROPERTIES {
                    hwnd: self.hwnd,
                    pixelSize: D2D_SIZE_U { width: w, height: h },
                    // Sin D2D1_PRESENT_OPTIONS_IMMEDIATELY: espera al refresco del monitor (vsync).
                    presentOptions: D2D1_PRESENT_OPTIONS_NONE,
                },
            )?;
            // Un píxel de dibujo = un píxel de la ventana (con la escala de Windows al 125 % se salía todo por la derecha y abajo).
            rt.SetDpi(96.0, 96.0);
            let brush = rt.CreateSolidColorBrush(&color(1.0, 1.0, 1.0, 1.0), None)?;
            for s in self.sprites.values_mut() {
                s.bmp = load_png(&self.wic, &rt, &s.file).ok();
            }
            self.tiles = None;
            self.gpu = Some(Gpu { rt, brush });
        }
        Ok(())
    }

    /// Carga la hoja «Walk» de un Pokémon si aún no está.
    fn ensure_sprite(&mut self, dex: u32) {
        if self.sprites.contains_key(&dex) {
            return;
        }
        let fallback = Anim { w: 32, h: 32, frames: 1, rows: 1, dur: 8, ax: 16.0, ay: 24.0 };
        // (dex + SHINY: su versión shiny, en la carpeta «s».)
        let (real, sub) = if dex >= SHINY { (dex - SHINY, "s/") } else { (dex, "") };
        let mut file = self.root.join(format!("assets/pokemon/{real}/{sub}Walk.png"));
        if !file.exists() {
            file = self.root.join(format!("assets/pokemon/{real}/Walk.png"));
        }
        let bmp = self.gpu.as_ref().and_then(|g| load_png(&self.wic, &g.rt, &file).ok());
        let anim = meta::parse_anim(&self.meta_src, real, "Walk").unwrap_or(fallback);
        self.sprites.insert(dex, Sprite { file, anim, bmp });
    }

    /// Una figura de un ataque (campos, destellos, escudos) en el color de su tipo; sin tipo, sombra negra.
    #[allow(clippy::too_many_arguments)]
    fn draw_look(&self, rt: &ID2D1HwndRenderTarget, br: &ID2D1SolidColorBrush, d: &Datos, l: &sim::Look, typ: &str, a: f32, to_screen: &dyn Fn(V2) -> V2, zoom: f32) {
        let (r, g, b) = if typ.is_empty() { (0.0, 0.0, 0.0) } else { tcol(d, typ) };
        unsafe {
            br.SetColor(&color(r, g, b, a));
            let disc = |p: V2, rr: f32| {
                rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rect(p.x - rr, p.y - rr, p.x + rr, p.y + rr), radiusX: rr, radiusY: rr }, br);
            };
            match l {
                sim::Look::Disc { pos, r } => disc(to_screen(*pos), r * zoom),
                sim::Look::Ring { pos, r, w } => {
                    let p = to_screen(*pos);
                    let rr = r * zoom;
                    rt.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rect(p.x - rr, p.y - rr, p.x + rr, p.y + rr), radiusX: rr, radiusY: rr }, br, w * zoom, None);
                }
                sim::Look::Rect { pos, hw, hh } => {
                    let p = to_screen(*pos);
                    rt.FillRectangle(&rect(p.x - hw * zoom, p.y - hh * zoom, p.x + hw * zoom, p.y + hh * zoom), br);
                }
                // Rayos: un cuadrilátero liso (una geometría de Direct2D); los arcos, una fila de círculos.
                sim::Look::Line { a, b, w } => {
                    let (pa, pb) = (to_screen(*a), to_screen(*b));
                    let d = pb.sub(pa);
                    let len = d.len();
                    if len < 0.5 {
                        disc(pa, (w * zoom / 2.0).max(1.5));
                        return;
                    }
                    let hw = (w * zoom / 2.0).max(1.0);
                    let n = V2::new(-d.y / len * hw, d.x / len * hw);
                    // El punto de Direct2D es un Vector2 (dos f32 seguidos, repr(C)) del crate windows-numerics;
                    // para no añadirlo como dependencia se pasa un [f32; 2] con transmute (mismo tamaño y forma).
                    let quad = [pa.add_scaled(n, 1.0), pb.add_scaled(n, 1.0), pb.sub(n), pa.sub(n)].map(|v| [v.x, v.y]);
                    if let Ok(geo) = self.d2d.CreatePathGeometry() {
                        if let Ok(sink) = geo.Open() {
                            sink.BeginFigure(std::mem::transmute::<[f32; 2], _>(quad[0]), D2D1_FIGURE_BEGIN_FILLED);
                            for q in &quad[1..] {
                                sink.AddLine(std::mem::transmute::<[f32; 2], _>(*q));
                            }
                            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                            if sink.Close().is_ok() {
                                rt.FillGeometry(&geo, br, None);
                            }
                        }
                    }
                }
                sim::Look::Arc { pos, r, dir, arc } => {
                    let p = to_screen(*pos);
                    let rr = r * zoom;
                    let n = ((arc * rr / (3.0 * zoom)).ceil() as i32).clamp(2, 80);
                    for k in 0..=n {
                        let ang = dir - arc / 2.0 + arc * k as f32 / n as f32;
                        disc(p.add_scaled(V2::from_angle(ang), rr * 0.85), 2.5 * zoom);
                    }
                }
            }
        }
    }

    fn draw(&mut self, game: &Game, fps: f32) -> Result<()> {
        let w = &game.world;
        if self.gpu.is_none() {
            self.make_gpu()?;
        }
        if RESIZED.swap(false, Ordering::Relaxed) {
            let (cw, ch) = self.client_size();
            if let Some(g) = &self.gpu {
                unsafe { g.rt.Resize(&D2D_SIZE_U { width: cw, height: ch })? };
            }
        }
        if game.scene == crate::menu::Scene::Village || (game.scene == crate::menu::Scene::Settings && game.set_from == crate::menu::Scene::Village) {
            if let Some(v) = &game.vil {
                self.ensure_sprite(game.cur_dex());
                for n in &v.npcs {
                    self.ensure_sprite(n.dex);
                }
                return self.draw_village(game, v);
            }
        }
        let me = if w.shiny { w.player.dex + SHINY } else { w.player.dex };
        self.ensure_sprite(me);
        if w.judge.is_some() {
            self.ensure_sprite(sim::ARCEUS);
            if let Some(j) = &w.judge {
                for &d in j.q.iter().take(12) {
                    self.ensure_sprite(d);
                }
            }
        }
        for e in &w.enemies {
            self.ensure_sprite(e.dex);
        }
        for e in &w.enc.list {
            if let Some(d) = e.t.dex() {
                self.ensure_sprite(d);
            }
        }
        if let Some(c) = w.comp.as_ref().filter(|c| !c.egg) {
            self.ensure_sprite(c.dex);
        }
        // Los que esperan en su sitio (perdido y con monedas), si están cerca.
        for e in w.enc.list.iter().filter(|e| !e.used && matches!(e.t, sim::EncT::Lost | sim::EncT::Thief) && e.pos.sub(w.player.pos).len() < 1600.0) {
            self.ensure_sprite(w.spot_dex(e.t, e.k));
        }
        if let Some(l) = &w.ev.lost {
            self.ensure_sprite(l.dex);
        }
        // Menús: los de la rejilla cerca del marcado y lo que acaba de salir en el gacha.
        if game.scene == menu::Scene::Pick {
            let r = game.roster();
            let a = game.pick.saturating_sub(menu::COLS * 4);
            for &d in r.iter().skip(a).take(menu::COLS * 9) {
                self.ensure_sprite(if game.save.wants_shiny(d) { d + SHINY } else { d });
            }
        }
        for r in &game.got {
            self.ensure_sprite(if r.mega > 0 { r.mega } else { r.dex });
        }
        let (cw, ch) = self.client_size();
        let (cw, ch) = (cw as f32, ch as f32);
        // Como la web: 24 px de arte por casilla de 48 (arte ×2). Escala de arte entera para que se vea nítido;
        // a 1080 p, ×3 (unas 15 casillas de alto).
        let art = (ch / 360.0).round().max(1.0);
        let zoom = art / 2.0;
        let cam = w.player.pos;
        let to_screen = |p: V2| V2::new((p.x - cam.x) * zoom + cw / 2.0, (p.y - cam.y) * zoom + ch / 2.0);
        // Hoja del bioma.
        let bi = w.map.biome;
        if self.tiles.as_ref().is_none_or(|t| t.0 != bi) {
            if let (Some(g), Some(key)) = (self.gpu.as_ref(), w.datos.tilesets.get(bi)) {
                let file = self.root.join(format!("assets/tiles-pmd/{key}/sheet.png"));
                self.tiles = load_png(&self.wic, &g.rt, &file).ok().map(|b| (bi, b));
            }
        }

        let t0 = Instant::now();
        let mut marks = [0.0f64; 4];
        let g = self.gpu.as_ref().unwrap();
        let rt = &g.rt;
        let br = &g.brush;
        let frame60 = (w.time * 60.0) as u32;
        unsafe {
            rt.BeginDraw();
            rt.Clear(Some(&color(0.33, 0.55, 0.30, 1.0)));

            // Suelo, agua y paredes del mapa (tileset PMD con autotiling; sin la hoja, colores lisos).
            let tile = map::TS * zoom;
            let (tx0, ty0) = map::Map::tile_of(cam.x - cw / 2.0 / zoom, cam.y - ch / 2.0 / zoom);
            let (tx1, ty1) = map::Map::tile_of(cam.x + cw / 2.0 / zoom, cam.y + ch / 2.0 / zoom);
            for ty in ty0..=ty1 {
                for tx in tx0..=tx1 {
                    let p = to_screen(V2::new(tx as f32 * map::TS, ty as f32 * map::TS));
                    let dst = rect(p.x.floor(), p.y.floor(), (p.x + tile).floor(), (p.y + tile).floor());
                    if let Some((_, sheet)) = &self.tiles {
                        let (c, r) = w.map.sheet_cell(tx, ty);
                        let src = rect(c as f32 * 24.0, r as f32 * 24.0, (c + 1) as f32 * 24.0, (r + 1) as f32 * 24.0);
                        rt.DrawBitmap(sheet, Some(&dst), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR, Some(&src));
                    } else {
                        br.SetColor(&match w.map.at(tx, ty) {
                            map::WALL => color(0.25, 0.22, 0.18, 1.0),
                            map::LIQUID => color(0.25, 0.45, 0.8, 1.0),
                            _ => color(0.33, 0.55, 0.30, 1.0),
                        });
                        rt.FillRectangle(&dst, br);
                    }
                }
            }

            marks[0] = t0.elapsed().as_secs_f64();
            // La grieta: un óvalo morado que late (sin su hoja de arte todavía) y una flecha si no se ve.
            if let Some(r) = &w.rift {
                let s = to_screen(r.pos);
                let pu = 0.5 + (r.t * 2.6).sin() * 0.5;
                let fade = (r.t * 2.0).min(1.0) * (r.ttl / 1.5).min(1.0);
                br.SetColor(&color(0.54, 0.30, 1.0, 0.35 * fade));
                let (rx, ry) = ((60.0 + pu * 10.0) * zoom, (24.0 + pu * 4.0) * zoom);
                rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rect(s.x - rx, s.y - ry, s.x + rx, s.y + ry), radiusX: rx, radiusY: ry }, br);
                br.SetColor(&color(0.79, 0.65, 1.0, 0.9 * fade));
                let (qx, qy) = (14.0 * zoom, 52.0 * zoom);
                rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rect(s.x - qx, s.y - qy * 2.0, s.x + qx, s.y), radiusX: qx, radiusY: qx }, br);
                if s.x < 0.0 || s.y < 0.0 || s.x > cw || s.y > ch {
                    let c = V2::new(cw / 2.0, ch / 2.0);
                    let d = s.sub(c).norm();
                    let e = c.add_scaled(d, (ch / 2.0 - 40.0).min(cw / 2.0 - 40.0));
                    rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rect(e.x - 12.0, e.y - 12.0, e.x + 12.0, e.y + 12.0), radiusX: 12.0, radiusY: 12.0 }, br);
                }
            }
            // Encuentros con zona (templo dorado, reto rojo, maldito morado): su círculo en el suelo; apagado si ya se usó.
            for e in &w.enc.list {
                if e.zone <= 0.0 || matches!(e.t, sim::EncT::Egg | sim::EncT::Lost | sim::EncT::Thief) {
                    continue;
                }
                let s = to_screen(e.pos);
                let (rx, ry) = (e.zone * zoom, e.zone * zoom * 0.8);
                if s.x + rx < 0.0 || s.x - rx > cw || s.y + ry < 0.0 || s.y - ry > ch {
                    continue;
                }
                let (r, g, b) = match e.t {
                    sim::EncT::Temple => (1.0, 0.82, 0.25),
                    sim::EncT::Challenge => (1.0, 0.42, 0.42),
                    _ => (0.71, 0.42, 1.0),
                };
                let on = !e.used && !e.done;
                let a = if on { 1.0 } else { 0.3 };
                let ov = D2D1_ROUNDED_RECT { rect: rect(s.x - rx, s.y - ry, s.x + rx, s.y + ry), radiusX: rx, radiusY: ry };
                br.SetColor(&color(r, g, b, 0.10 * a + 0.25 * e.charge));
                rt.FillRoundedRectangle(&ov, br);
                br.SetColor(&color(r, g, b, 0.8 * a));
                rt.DrawRoundedRectangle(&ov, br, 3.0, None);
                // La piedra del centro (sin su arte 3D todavía).
                let (qx, qy) = (16.0 * zoom, 46.0 * zoom);
                br.SetColor(&color(r * 0.6, g * 0.6, b * 0.6, a));
                rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rect(s.x - qx, s.y - qy, s.x + qx, s.y), radiusX: 6.0, radiusY: 6.0 }, br);
                if on {
                    br.SetColor(&color(r, g, b, 0.35));
                    rt.FillRectangle(&rect(s.x - 5.0 * zoom, s.y - 900.0, s.x + 5.0 * zoom, s.y - qy), br);
                }
            }
            // La marca verde del Pokémon perdido.
            if let Some(l) = &w.ev.lost {
                let s = to_screen(l.to);
                let k = 0.5 + (w.time * 4.0).sin() * 0.5;
                let (rx, ry) = (56.0 * zoom, 40.0 * zoom);
                let ov = D2D1_ROUNDED_RECT { rect: rect(s.x - rx, s.y - ry, s.x + rx, s.y + ry), radiusX: rx, radiusY: ry };
                br.SetColor(&color(0.37, 0.88, 0.54, 0.25 + k * 0.15));
                rt.FillRoundedRectangle(&ov, br);
                br.SetColor(&color(0.49, 1.0, 0.69, 0.9));
                rt.DrawRoundedRectangle(&ov, br, 2.0, None);
                if s.x < 0.0 || s.y < 0.0 || s.x > cw || s.y > ch {
                    let c = V2::new(cw / 2.0, ch / 2.0);
                    let d = s.sub(c).norm();
                    let e = c.add_scaled(d, (ch / 2.0 - 40.0).min(cw / 2.0 - 40.0));
                    rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rect(e.x - 10.0, e.y - 10.0, e.x + 10.0, e.y + 10.0), radiusX: 10.0, radiusY: 10.0 }, br);
                }
            }
            // Objetos del mapa: árboles (la pared suelta del tileset), rocas, hierba, cofres, altares, manantiales y trampas.
            let (vx0, vy0) = (cam.x - cw / 2.0 / zoom - 60.0, cam.y - ch / 2.0 / zoom - 60.0);
            let (vx1, vy1) = (cam.x + cw / 2.0 / zoom + 60.0, cam.y + ch / 2.0 / zoom + 60.0);
            for k in w.map.props_in((vx0 + vx1) / 2.0, (vy0 + vy1) / 2.0, ((vx1 - vx0).max(vy1 - vy0)) * 0.75) {
                let pr = &w.map.props[k];
                if pr.x < vx0 || pr.x > vx1 || pr.y < vy0 || pr.y > vy1 {
                    continue;
                }
                let s = to_screen(V2::new(pr.x, pr.y));
                let z = zoom;
                let oval = |x: f32, y: f32, rx: f32, ry: f32| rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rect(x - rx, y - ry, x + rx, y + ry), radiusX: rx, radiusY: ry }, br);
                let flash = if pr.flash > 0.0 { 1.0 } else { 0.0 };
                match pr.t {
                    map::PropT::Tree => {
                        let p = to_screen(V2::new(pr.tx as f32 * map::TS, pr.ty as f32 * map::TS));
                        let dst = rect(p.x.floor(), p.y.floor(), (p.x + tile).floor(), (p.y + tile).floor());
                        if let Some((_, sheet)) = &self.tiles {
                            let (c, r) = map::Map::lone_wall_cell();
                            let src = rect(c as f32 * 24.0, r as f32 * 24.0, (c + 1) as f32 * 24.0, (r + 1) as f32 * 24.0);
                            rt.DrawBitmap(sheet, Some(&dst), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR, Some(&src));
                        } else {
                            br.SetColor(&color(0.12, 0.35, 0.17, 1.0));
                            oval(s.x, s.y - 14.0 * z, 13.0 * z, 14.0 * z);
                        }
                    }
                    map::PropT::Rock => {
                        br.SetColor(&color(0.48 + 0.5 * flash, 0.5 + 0.5 * flash, 0.54 + 0.4 * flash, 1.0));
                        oval(s.x, s.y - 8.0 * z, 12.0 * z, 9.0 * z);
                        br.SetColor(&color(0.7, 0.72, 0.76, 1.0));
                        oval(s.x - 3.0 * z, s.y - 11.0 * z, 4.0 * z, 3.0 * z);
                    }
                    map::PropT::Grass => {
                        br.SetColor(&color(0.16, 0.5, 0.22, 0.9));
                        for i in 0..4 {
                            let ox = (i as f32 - 1.5) * 7.0 * z;
                            let sw = ((w.time * 2.0 + pr.x * 0.05 + i as f32).sin()) * 2.0 * z;
                            let hgt = (12.0 + (i % 2) as f32 * 5.0) * z;
                            rt.FillRectangle(&rect(s.x + ox + sw * 0.5 - 1.5 * z, s.y - hgt, s.x + ox + sw * 0.5 + 1.5 * z, s.y), br);
                        }
                    }
                    map::PropT::Chest | map::PropT::BigChest => {
                        let k = if pr.t == map::PropT::BigChest { 1.3 } else { 1.0 };
                        br.SetColor(&color(0.55, 0.33, 0.15, 1.0));
                        rt.FillRectangle(&rect(s.x - 11.0 * z * k, s.y - 16.0 * z * k, s.x + 11.0 * z * k, s.y), br);
                        br.SetColor(&color(0.95, 0.77, 0.26, 1.0));
                        rt.FillRectangle(&rect(s.x - 11.0 * z * k, s.y - 11.0 * z * k, s.x + 11.0 * z * k, s.y - 8.0 * z * k), br);
                        if pr.t == map::PropT::BigChest && pr.open > 0.0 {
                            // Lo que lleva abierto.
                            let f = (pr.open / 3.5).min(1.0);
                            rt.FillRectangle(&rect(s.x - 14.0 * z, s.y - 26.0 * z, s.x - 14.0 * z + 28.0 * z * f, s.y - 23.0 * z), br);
                        }
                    }
                    map::PropT::Altar => {
                        let c = [(1.0, 0.37, 0.43), (0.37, 0.83, 1.0), (1.0, 0.54, 0.85), (1.0, 0.82, 0.25)][pr.kind.min(3) as usize];
                        let a = if pr.used { 0.35 } else { 1.0 };
                        br.SetColor(&color(0.6, 0.58, 0.62, 1.0));
                        rt.FillRectangle(&rect(s.x - 7.0 * z, s.y - 26.0 * z, s.x + 7.0 * z, s.y), br);
                        br.SetColor(&color(c.0, c.1, c.2, a));
                        oval(s.x, s.y - 32.0 * z, 5.0 * z, 5.0 * z);
                    }
                    map::PropT::Spring => {
                        let a = if pr.dry { 0.25 } else { 0.4 + 0.5 * pr.charge };
                        br.SetColor(&color(0.35, 0.75, 1.0, a));
                        oval(s.x, s.y - 8.0 * z, 22.0 * z, 12.0 * z);
                    }
                    map::PropT::Trap => {
                        let c = [(0.78, 0.42, 0.86), (0.55, 0.85, 0.29), (1.0, 0.48, 0.24)][pr.kind.min(2) as usize];
                        br.SetColor(&color(c.0, c.1, c.2, 0.55));
                        oval(s.x, s.y - 8.0 * z, 9.0 * z, 5.0 * z);
                    }
                }
            }

            // Ataques: lo que está en el suelo (charcos, zonas, columnas, minas sin armar...).
            // Avisos de los enemigos en el suelo (debajo de todo) y luego lo de los ataques.
            for (l, t, a) in w.hazard_looks() {
                self.draw_look(rt, br, &w.datos, &l, &t, a, &to_screen, zoom);
            }
            let mut looks = w.looks();
            looks.extend(w.sig_looks());
            for (l, t, a) in looks.iter().filter(|x| x.2 <= 0.35) {
                self.draw_look(rt, br, &w.datos, l, t, *a, &to_screen, zoom);
            }

            // Gemas y lo demás del suelo (bayas, imanes, bombas, monedas).
            for gm in &w.gems {
                let s = to_screen(gm.pos);
                let r = 3.0 * zoom;
                br.SetColor(&match gm.kind {
                    sim::Pick::Xp => color(0.45, 0.85, 1.0, 1.0),
                    sim::Pick::Heal => color(0.95, 0.35, 0.5, 1.0),
                    sim::Pick::Magnet => color(1.0, 0.55, 0.85, 1.0),
                    sim::Pick::Bomb => color(0.25, 0.25, 0.3, 1.0),
                    sim::Pick::Coin(_) => color(1.0, 0.82, 0.25, 1.0),
                    sim::Pick::Item(_, r) => {
                        let c = RAR_COL[r as usize];
                        color(c.0, c.1, c.2, 1.0)
                    }
                });
                let r = if gm.kind == sim::Pick::Xp { r } else { r * 1.3 };
                rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rect(s.x - r, s.y - r, s.x + r, s.y + r), radiusX: r * 0.4, radiusY: r * 0.4 }, br);
            }

            // Pokémon, de arriba abajo para que el de delante tape al de detrás.
            // (y, dex, posición, mirada, andando, destello, tamaño): los jefes ×1,6 y las élites ×1,2.
            // (y, dex, posición, mirada, andando, destello, tamaño, altura del salto)
            let mut order: Vec<(f32, u32, V2, V2, bool, f32, f32, f32)> = w
                .enemies
                .iter()
                .filter(|e| !e.ai.as_ref().is_some_and(|a| a.sg.hidden))
                .map(|e| {
                    let lift = e.ai.as_ref().map(|a| a.lift()).unwrap_or(0.0) + e.st_lift();
                    (e.pos.y, e.dex, e.pos, e.face, true, e.flash, if e.boss { 1.6 } else if e.champ { 1.5 } else if e.elite { 1.2 } else { 1.0 }, lift)
                })
                .collect();
            order.push((w.player.pos.y, if w.shiny { w.player.dex + SHINY } else { w.player.dex }, w.player.pos, w.player.face, w.player.moving, w.player.hurt, 1.0, 0.0));
            // Tu compañero (caído, no se ve hasta que vuelve).
            if let Some(c) = w.comp.as_ref().filter(|c| !c.egg && !c.dead) {
                order.push((c.pos.y, c.dex, c.pos, c.face, c.moving, c.flash, 1.0, 0.0));
            }
            // El Pokémon perdido que te sigue y los que esperan en su sitio.
            if let Some(l) = &w.ev.lost {
                order.push((l.pos.y, l.dex, l.pos, l.face, l.moving, l.flash, 1.0, 0.0));
            }
            for e in w.enc.list.iter().filter(|e| !e.used && matches!(e.t, sim::EncT::Lost | sim::EncT::Thief) && e.pos.sub(w.player.pos).len() < 1600.0) {
                order.push((e.pos.y, w.spot_dex(e.t, e.k), e.pos, V2::new(0.0, 1.0), false, 0.0, 1.0, 0.0));
            }
            // Kecleon, Smeargle, Porygon y Chansey: miran hacia ti.
            for e in w.enc.list.iter().filter(|e| !e.done && !e.used) {
                if let Some(d) = e.t.dex() {
                    let face = w.player.pos.sub(e.pos).norm();
                    order.push((e.pos.y, d, e.pos, face, false, 0.0, 1.0, 0.0));
                }
            }
            // Copias falsas de un jefe (Bola Sombra de Gengar).
            for f in &w.sfields {
                if let sim::SKind::Decoy { dex } = f.kind {
                    let face = w.player.pos.sub(f.pos).norm();
                    order.push((f.pos.y, dex, f.pos, face, true, 0.0, 1.6, 0.0));
                }
            }
            // Arceus (la Sentencia): con su aura y su rueda dorada; mientras baja, alto en el cielo.
            if let Some(a) = w.judge.as_ref().and_then(|j| j.a.as_ref()) {
                order.push((a.pos.y, sim::ARCEUS, a.pos, a.face, a.moving, 0.0, 1.5, a.lift));
                let s = to_screen(a.pos);
                if a.lift < 40.0 {
                    br.SetColor(&color(1.0, 0.82, 0.37, 0.22 + (w.time * 3.0).sin() * 0.06));
                    ell(rt, br, s.x, s.y, a.r * 2.2 * zoom, a.r * 0.8 * zoom, 0.0);
                }
                let wy = s.y - (a.lift + 70.0) * zoom;
                let rr = 46.0 * zoom;
                br.SetColor(&color(1.0, 0.82, 0.37, 0.55));
                ell(rt, br, s.x, wy, rr, rr, (rr * 0.07).max(2.0));
                ell(rt, br, s.x, wy, rr * 0.82, rr * 0.82, (rr * 0.025).max(1.0));
                const GEMS: [(f32, f32, f32); 6] = [(1.0, 0.42, 0.3), (0.31, 0.66, 1.0), (0.37, 0.88, 0.54), (1.0, 0.88, 0.3), (0.7, 0.48, 1.0), (0.79, 0.82, 0.87)];
                for i in 0..12 {
                    let an = a.spin * 0.6 + i as f32 * std::f32::consts::TAU / 12.0;
                    let g = GEMS[i % 6];
                    br.SetColor(&color(g.0, g.1, g.2, 0.8));
                    let gx = s.x + an.cos() * rr * 0.91;
                    let gy = wy + an.sin() * rr * 0.91;
                    ell(rt, br, gx, gy, rr * 0.07, rr * 0.07, 0.0);
                }
            }
            order.sort_by(|a, b| a.0.total_cmp(&b.0));
            for (_, si, pos, face, moving, flash, k, up) in order {
                let s = to_screen(pos);
                let s_up = V2::new(s.x, s.y - up * zoom);
                let zoom = zoom * k;
                let az = zoom * 2.0; // arte ×2 en el mundo
                // Sombra.
                br.SetColor(&color(0.0, 0.0, 0.0, 0.25));
                rt.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT { rect: rect(s.x - 9.0 * az, s.y - 3.0 * az, s.x + 9.0 * az, s.y + 3.0 * az), radiusX: 9.0 * az, radiusY: 3.0 * az },
                    br,
                );
                let Some(sp) = self.sprites.get(&si) else { continue };
                let a = sp.anim;
                if let Some(bmp) = &sp.bmp {
                    let f = if moving { (frame60 / a.dur.max(1)) % a.frames } else { 0 };
                    let r = meta::row_for(face.x, face.y).min(a.rows - 1);
                    let src = rect((f * a.w) as f32, (r * a.h) as f32, ((f + 1) * a.w) as f32, ((r + 1) * a.h) as f32);
                    let dx = s.x - a.ax * az;
                    let dy = s_up.y - a.ay * az;
                    let dst = rect(dx, dy, dx + a.w as f32 * az, dy + a.h as f32 * az);
                    let op = if flash > 0.0 && (frame60 / 3) % 2 == 0 { 0.45 } else { 1.0 };
                    rt.DrawBitmap(bmp, Some(&dst), op, D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR, Some(&src));
                } else {
                    br.SetColor(&if si % SHINY == w.player.dex { color(1.0, 0.85, 0.2, 1.0) } else { color(0.6, 0.4, 0.7, 1.0) });
                    let r = 10.0 * zoom;
                    rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rect(s.x - r, s_up.y - 2.0 * r, s.x + r, s_up.y), radiusX: r, radiusY: r }, br);
                }
            }

            // El huevo (a tu lado, con lo que le falta) y lo que hace el compañero: zarpazo, rayo y disparos.
            if let Some(c) = &w.comp {
                if c.egg {
                    let s = to_screen(w.player.pos);
                    let (x, y) = (s.x + 22.0 * zoom, s.y - 10.0 * zoom);
                    br.SetColor(&color(1.0, 0.97, 0.88, 1.0));
                    rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rect(x - 7.0 * zoom, y - 9.0 * zoom, x + 7.0 * zoom, y + 9.0 * zoom), radiusX: 7.0 * zoom, radiusY: 9.0 * zoom }, br);
                    let f = (c.walked / sim::companero_hatch()).min(1.0);
                    br.SetColor(&color(0.0, 0.0, 0.0, 0.55));
                    rt.FillRectangle(&rect(x - 12.0 * zoom, y + 12.0 * zoom, x + 12.0 * zoom, y + 15.0 * zoom), br);
                    br.SetColor(&color(1.0, 0.91, 0.66, 1.0));
                    rt.FillRectangle(&rect(x - 12.0 * zoom, y + 12.0 * zoom, x - 12.0 * zoom + 24.0 * zoom * f, y + 15.0 * zoom), br);
                } else {
                    let (r, g, b) = tcol(&w.datos, &c.typ);
                    if c.swing.1 > 0.0 {
                        let a = c.swing.1 / 0.25;
                        let p0 = to_screen(V2::new(c.pos.x, c.pos.y - 12.0));
                        br.SetColor(&color(r, g, b, 0.8 * a));
                        if c.swing.0 {
                            for k in 0..7 {
                                let t = c.aim - 1.2 + k as f32 * 0.4;
                                let q = V2::new(p0.x + t.cos() * 72.0 * zoom, p0.y + t.sin() * 72.0 * zoom);
                                rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rect(q.x - 4.0 * zoom, q.y - 4.0 * zoom, q.x + 4.0 * zoom, q.y + 4.0 * zoom), radiusX: 4.0 * zoom, radiusY: 4.0 * zoom }, br);
                            }
                        } else {
                            // (El rayo, como una fila de puntos: sin línea de Direct2D, que pide el punto de windows-numerics.)
                            for k in 0..20 {
                                let d = k as f32 * 15.0 * zoom;
                                let q = V2::new(p0.x + c.aim.cos() * d, p0.y + c.aim.sin() * d);
                                rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rect(q.x - 5.0 * zoom, q.y - 5.0 * zoom, q.x + 5.0 * zoom, q.y + 5.0 * zoom), radiusX: 5.0 * zoom, radiusY: 5.0 * zoom }, br);
                            }
                        }
                    }
                    br.SetColor(&color(r, g, b, 1.0));
                    for sh in &c.shots {
                        let q = to_screen(V2::new(sh.pos.x, sh.pos.y - 12.0));
                        rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rect(q.x - 6.0 * zoom, q.y - 6.0 * zoom, q.x + 6.0 * zoom, q.y + 6.0 * zoom), radiusX: 6.0 * zoom, radiusY: 6.0 * zoom }, br);
                    }
                }
            }
            // Encima de los que esperan: «!» (perdido) o una moneda (con monedas).
            for e in w.enc.list.iter().filter(|e| !e.used && matches!(e.t, sim::EncT::Lost | sim::EncT::Thief)) {
                let s = to_screen(e.pos);
                if s.x < -40.0 || s.y < -40.0 || s.x > cw + 40.0 || s.y > ch + 80.0 {
                    continue;
                }
                let by = s.y - 64.0 * zoom - (w.time * 5.0).sin().abs() * 6.0 * zoom;
                if e.t == sim::EncT::Thief {
                    br.SetColor(&color(1.0, 0.82, 0.25, 1.0));
                    rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rect(s.x - 7.0 * zoom, by - 7.0 * zoom, s.x + 7.0 * zoom, by + 7.0 * zoom), radiusX: 7.0 * zoom, radiusY: 7.0 * zoom }, br);
                } else {
                    br.SetColor(&color(0.49, 1.0, 0.69, 1.0));
                    rt.DrawText(&wide("!"), &self.text_big, &rect(s.x - 20.0, by - 24.0, s.x + 20.0, by + 12.0), br, D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
                }
            }
            // Estados en el cuerpo (hielo, parálisis, raíces, confusión...).
            for (l, t, a) in w.status_looks() {
                self.draw_look(rt, br, &w.datos, &l, &t, a, &to_screen, zoom);
            }
            // Ataques: lo de encima (rayos, aros, aves, escudos...).
            for (l, t, a) in looks.iter().filter(|x| x.2 > 0.35) {
                self.draw_look(rt, br, &w.datos, l, t, *a, &to_screen, zoom);
            }

            // Disparos del jugador (color de su tipo) y de los enemigos (morado).
            let lift = 12.0 * zoom;
            for sh in &w.shots {
                // Estela, cuerpo del color del tipo y centro claro (la web los dibuja con sprites de VFX, más grandes).
                let (r, g, b) = tcol(&w.datos, &sh.c.typ);
                let s = to_screen(sh.pos);
                let rr = sh.r.max(5.0) * zoom * 1.1;
                if sh.orb.is_none() {
                    let back = sh.vel.scale(-0.05 * zoom);
                    br.SetColor(&color(r, g, b, 0.35));
                    for k in 1..=3 {
                        let q = s.add_scaled(back, k as f32 / 3.0);
                        let r2 = rr * (1.0 - k as f32 * 0.2);
                        rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rect(q.x - r2, q.y - lift - r2, q.x + r2, q.y - lift + r2), radiusX: r2, radiusY: r2 }, br);
                    }
                }
                br.SetColor(&color(r, g, b, 1.0));
                rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rect(s.x - rr, s.y - lift - rr, s.x + rr, s.y - lift + rr), radiusX: rr, radiusY: rr }, br);
                let c = rr * 0.45;
                br.SetColor(&color(1.0, 1.0, 1.0, 0.85));
                rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rect(s.x - c, s.y - lift - c, s.x + c, s.y - lift + c), radiusX: c, radiusY: c }, br);
            }
            // Disparos de los enemigos: borde rosa (#ff7a9e de la web) y el color de su tipo dentro.
            for sh in &w.foe_shots {
                let s = to_screen(sh.pos);
                let rr = sh.r * zoom;
                br.SetColor(&color(1.0, 0.48, 0.62, 1.0));
                rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rect(s.x - rr, s.y - lift - rr, s.x + rr, s.y - lift + rr), radiusX: rr, radiusY: rr }, br);
                let (r, g, b) = tcol(&w.datos, &sh.typ);
                let c = rr * 0.65;
                br.SetColor(&color(r, g, b, 1.0));
                rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rect(s.x - c, s.y - lift - c, s.x + c, s.y - lift + c), radiusX: c, radiusY: c }, br);
            }

            // Vida de los enemigos tocados.
            // Los campeones: barra siempre a la vista, más larga y naranja (y un aura debajo).
            for e in w.enemies.iter().filter(|e| e.champ) {
                let s = to_screen(e.pos);
                let rr = e.r * 1.6 * zoom;
                br.SetColor(&color(1.0, 0.48, 0.18, 0.28));
                rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rect(s.x - rr, s.y - rr * 0.5, s.x + rr, s.y + rr * 0.5), radiusX: rr, radiusY: rr * 0.5 }, br);
            }
            for e in w.enemies.iter().filter(|e| e.hp < e.hp_max || e.champ) {
                let s = to_screen(e.pos);
                let wbar = if e.champ { 50.0 } else { 20.0 } * zoom;
                br.SetColor(&color(0.0, 0.0, 0.0, 0.6));
                rt.FillRectangle(&rect(s.x - wbar / 2.0, s.y + 3.0 * zoom, s.x + wbar / 2.0, s.y + 5.0 * zoom), br);
                br.SetColor(&if e.champ { color(1.0, 0.6, 0.24, 1.0) } else { color(0.9, 0.25, 0.25, 1.0) });
                rt.FillRectangle(&rect(s.x - wbar / 2.0, s.y + 3.0 * zoom, s.x - wbar / 2.0 + wbar * (e.hp / e.hp_max).max(0.0), s.y + 5.0 * zoom), br);
            }

            // Clima: un tinte leve sobre el mundo (weather.js draw).
            if let Some(k) = w.wx() {
                let t = match k {
                    "sun" => (1.0, 0.75, 0.35, 0.07),
                    "rain" => (0.2, 0.35, 0.67, 0.09),
                    "sand" => (0.78, 0.63, 0.35, 0.09),
                    "snow" => (0.82, 0.9, 1.0, 0.08),
                    _ => (0.75, 0.76, 0.82, 0.12),
                };
                br.SetColor(&color(t.0, t.1, t.2, t.3 * w.wx_level()));
                rt.FillRectangle(&rect(0.0, 0.0, cw, ch), br);
            }
            // Interfaz: vida, experiencia, tiempo, FPS.
            let p = &w.player;
            br.SetColor(&color(0.0, 0.0, 0.0, 0.55));
            rt.FillRectangle(&rect(16.0, 16.0, 336.0, 70.0), br);
            br.SetColor(&color(0.85, 0.2, 0.25, 1.0));
            rt.FillRectangle(&rect(24.0, 24.0, 24.0 + 304.0 * (p.hp / p.hp_max), 38.0), br);
            br.SetColor(&color(0.35, 0.75, 1.0, 1.0));
            let xpk = p.xp / p.xp_next;
            rt.FillRectangle(&rect(24.0, 42.0, 24.0 + 304.0 * xpk, 48.0), br);
            br.SetColor(&color(1.0, 1.0, 1.0, 1.0));
            let secs = w.time as u32;
            let mut hud = format!(
                "Nv {}   {:02}:{:02}   KO {}   Enemigos {}   Monedas {}   {:.0} FPS",
                p.level,
                secs / 60,
                secs % 60,
                w.kills,
                w.enemies.len(),
                w.run_coins,
                fps
            );
            for it in &p.items {
                let left = (sim::equipo_evo_t() - it.t).max(0.0) as u32;
                let star = if it.evo { "★".to_string() } else { format!(" {}:{:02}", left / 60, left % 60) };
                hud += &format!("   {}{}", w.datos.tr(it.name(), self.en), star);
            }
            if let Some(k) = w.wx() {
                let (es, en, ..) = wx_text(k);
                let left = w.weather.as_ref().map_or(0.0, |x| (x.dur - x.t).max(0.0));
                hud += &format!("   {} {:.0} s", if self.en { en } else { es }, left);
            }
            if let Some(a) = &w.arena {
                hud += &format!("   {} {:.0} s", if self.en { "Rift" } else { "Grieta" }, a.time_left());
            } else if let Some(r) = &w.rift {
                hud += &format!("   {} {:.0} s", if self.en { "Rift open" } else { "Grieta abierta" }, r.ttl);
            }
            if p.bonds > 0 {
                hud += &format!("   {} {}", if self.en { "Bonds" } else { "Vínculos" }, p.bonds);
            }
            if p.fortune > 0.0 {
                hud += &format!("   {} {:.0} %", if self.en { "Luck" } else { "Suerte" }, p.fortune * 100.0);
            }
            if let Some(e) = &w.ev.cur {
                let left = (30.0 - e.t).max(0.0);
                if e.gold {
                    hud += &format!("   {} {:.0} s", if self.en { "Golden hour" } else { "Hora dorada" }, left);
                } else {
                    hud += &format!("   {} {} {:.0} s", if self.en { "Horde" } else { "Horda" }, sim::type_label(&e.typ, self.en), left);
                }
            }
            if let Some(l) = &w.ev.lost {
                hud += &format!("   {} {:.0} s", if self.en { "Lost Pokémon" } else { "Perdido" }, (120.0 - l.t).max(0.0));
            }
            if let Some(c) = &w.comp {
                let n = w.comp_name(self.en);
                if c.egg {
                    hud += &format!("   {} {:.0} %", if self.en { "Egg" } else { "Huevo" }, (c.walked / sim::companero_hatch() * 100.0).min(100.0));
                } else if c.dead {
                    hud += &format!("   {n} {:.0} s", c.down.max(0.0));
                } else {
                    hud += &format!("   {n} {:.0}/{:.0}", c.hp, c.hp_max);
                }
            }
            if w.enc.curse > 0 {
                hud += &format!("   {} {}/{}", if self.en { "Curse" } else { "Maldición" }, w.enc.curse, sim::CURSE_MAX);
            }
            if let Some(e) = w.enc.list.iter().find(|e| e.t == sim::EncT::Temple && e.charge > 0.0 && !e.used) {
                hud += &format!("   {} {:.0} %", if self.en { "Temple" } else { "Templo" }, e.charge * 100.0);
            }
            if let Some(c) = &w.enc.chal {
                hud += &format!("   {} {:.0} s", if self.en { "Challenge" } else { "Reto" }, (30.0 - c.t).max(0.0));
            }
            if let Some(t) = &w.enc.trap {
                hud += &format!("   {} {:.0} s", if self.en { "Offering" } else { "Ofrenda" }, (10.0 - t.t).max(0.0));
            }
            if let Some(z) = &w.z {
                hud += &if w.z_active() {
                    format!("   Z {:.0} s", z.t)
                } else if z.cd > 0.0 {
                    format!("   Z {}:{:02}", z.cd as u32 / 60, z.cd as u32 % 60)
                } else if let Some(t) = &z.typ {
                    let n = w.z_name(t);
                    format!("   {} (Z / X)", if self.en { n.1 } else { n.0 })
                } else {
                    format!("   {}", w.z_hint(self.en))
                };
            }
            if let Some(g) = &w.mega {
                hud += &if g.t > 0.0 {
                    format!("   Mega {:.0} s", g.t)
                } else if w.mega_ready() {
                    (if self.en { "   MEGA ready! (Z / X)" } else { "   ¡MEGA lista! (Z / X)" }).to_string()
                } else if w.time - g.hint_at < 2.5 && g.hint_at > 0.0 || !w.mega_final() {
                    format!("   {}", w.mega_hint(self.en))
                } else {
                    format!("   Mega {:.0} %", w.mega_energy() * 100.0)
                };
            }
            if p.power.1 > 0.0 {
                let names = if self.en { ["Fury", "Bolt", "Magnet", "Haste"] } else { ["Furia", "Rayo", "Imán", "Prisa"] };
                hud += &format!("   {} {:.0} s", names[p.power.0.min(3) as usize], p.power.1);
            }
            rt.DrawText(&wide(&hud), &self.text, &rect(24.0, 50.0, 900.0, 76.0), br, D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
            // El cofre a tu alcance: cómo se abre.
            if let Some(k) = w.near_chest {
                let big = w.map.props[k].t == map::PropT::BigChest;
                let t = match (self.en, big) {
                    (false, false) => "F / A: abrir el cofre",
                    (false, true) => "Mantén F / A para abrir el cofre",
                    (true, false) => "F / A: open the chest",
                    (true, true) => "Hold F / A to open the chest",
                };
                let s = to_screen(w.map.props[k].pos());
                br.SetColor(&color(0.0, 0.0, 0.0, 0.55));
                rt.FillRectangle(&rect(s.x - 150.0, s.y - 70.0 * zoom - 4.0, s.x + 150.0, s.y - 70.0 * zoom + 22.0), br);
                br.SetColor(&color(1.0, 1.0, 1.0, 1.0));
                rt.DrawText(&wide(t), &self.text_small, &rect(s.x - 146.0, s.y - 70.0 * zoom, s.x + 146.0, s.y - 70.0 * zoom + 22.0), br, D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
            }
            // El encuentro a tu alcance: su botón.
            if let Some(i) = w.enc.near {
                let e = &w.enc.list[i];
                let what = match (e.t, self.en) {
                    (sim::EncT::Challenge, false) => "F / A: retar".to_string(),
                    (sim::EncT::Challenge, true) => "F / A: challenge".to_string(),
                    (sim::EncT::Curse, false) => "F / A: tocar el santuario".to_string(),
                    (sim::EncT::Curse, true) => "F / A: touch the shrine".to_string(),
                    (t, false) => format!("F / A: hablar con {}", t.name(false)),
                    (t, true) => format!("F / A: talk to {}", t.name(true)),
                };
                let s = to_screen(e.pos);
                let y = if e.zone > 0.0 { ch / 2.0 - 90.0 } else { s.y - 70.0 * zoom };
                let x = if e.zone > 0.0 { cw / 2.0 } else { s.x };
                br.SetColor(&color(0.0, 0.0, 0.0, 0.55));
                rt.FillRectangle(&rect(x - 170.0, y - 4.0, x + 170.0, y + 22.0), br);
                br.SetColor(&color(1.0, 1.0, 1.0, 1.0));
                rt.DrawText(&wide(&what), &self.text_small, &rect(x - 166.0, y, x + 166.0, y + 22.0), br, D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
            }
            // Jefe: su vida arriba en el centro y su nombre al salir.
            if let Some(b) = w.enemies.iter().find(|e| e.boss) {
                let bw = 520.0f32.min(cw - 80.0);
                let x = (cw - bw) / 2.0;
                br.SetColor(&color(0.0, 0.0, 0.0, 0.6));
                rt.FillRectangle(&rect(x - 4.0, 14.0, x + bw + 4.0, 34.0), br);
                br.SetColor(&color(0.95, 0.35, 0.3, 1.0));
                rt.FillRectangle(&rect(x, 18.0, x + bw * (b.hp / b.hp_max).max(0.0), 30.0), br);
                br.SetColor(&color(1.0, 1.0, 1.0, 1.0));
                let name = w.datos.poke(b.dex).map(|p| p.name.clone()).unwrap_or_default();
                rt.DrawText(&wide(&name), &self.text, &rect(x, 34.0, x + bw, 58.0), br, D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
            }
            if let Some((bn, _)) = &w.banner {
                let t = match bn {
                    sim::Banner::Text(es, en) => {
                        br.SetColor(&color(1.0, 0.85, 0.45, 1.0));
                        (if self.en { en } else { es }).clone()
                    }
                    sim::Banner::Boss(name) => {
                        br.SetColor(&color(1.0, 0.45, 0.42, 1.0));
                        if self.en { format!("Boss: {name}!") } else { format!("¡Jefe: {name}!") }
                    }
                    sim::Banner::Phase(name) => {
                        br.SetColor(&color(1.0, 0.75, 0.4, 1.0));
                        if self.en { format!("{name} changes phase!") } else { format!("¡{name} cambia de fase!") }
                    }
                    sim::Banner::Fury(name) => {
                        br.SetColor(&color(1.0, 0.3, 0.3, 1.0));
                        if self.en { format!("{name} is enraged!") } else { format!("¡{name} se ha enfurecido!") }
                    }
                    sim::Banner::Sig(name, mv) => {
                        br.SetColor(&color(0.85, 0.65, 1.0, 1.0));
                        let mv = if self.en { sim::sig_name_en(mv).unwrap_or_else(|| w.datos.tr(mv, true)) } else { mv.as_str() };
                        if self.en { format!("{name} used {mv}!") } else { format!("¡{name} usó {mv}!") }
                    }
                    sim::Banner::Evolved(name) => {
                        br.SetColor(&color(0.55, 0.95, 1.0, 1.0));
                        if self.en { format!("You evolved into {name}!") } else { format!("¡Has evolucionado a {name}!") }
                    }
                    sim::Banner::Magnitude(n) => {
                        br.SetColor(&if *n >= 9 { color(1.0, 0.6, 0.24, 1.0) } else if *n >= 7 { color(1.0, 0.82, 0.25, 1.0) } else { color(0.86, 0.71, 0.42, 1.0) });
                        if self.en { format!("Magnitude {n}") } else { format!("Magnitud {n}") }
                    }
                    sim::Banner::Weather(k) => {
                        let (es, en, hint_es, hint_en, c) = wx_text(k);
                        br.SetColor(&color(c.0, c.1, c.2, 1.0));
                        if self.en { format!("{en}: {hint_en}") } else { format!("{es}: {hint_es}") }
                    }
                    sim::Banner::Item(name, k) => {
                        br.SetColor(&color(1.0, 0.85, 0.45, 1.0));
                        let n = w.datos.tr(name, self.en);
                        let evo = sim::ITEMS.iter().find(|d| d.name == name.as_str()).map(|d| w.datos.tr(d.evo, self.en)).unwrap_or_default();
                        match (k, self.en) {
                            (3, false) => "¡Segundo hueco de objeto! Ya puedes llevar dos".to_string(),
                            (3, true) => "Second item slot! You can now hold two".to_string(),
                            (0, false) => format!("¡Llevas {n}!"),
                            (0, true) => format!("You hold {n}!"),
                            (1, false) => format!("¡{n} ha evolucionado a {evo}!"),
                            (1, true) => format!("{n} evolved into {evo}!"),
                            (_, false) => format!("Ya llevas {n}"),
                            (_, true) => format!("You already hold {n}"),
                        }
                    }
                    sim::Banner::Rift => {
                        br.SetColor(&color(0.79, 0.65, 1.0, 1.0));
                        (if self.en { "A rift has opened! Step in to face a legend" } else { "¡Se ha abierto una grieta! Entra para luchar contra un legendario" }).to_string()
                    }
                    sim::Banner::RiftIn => {
                        br.SetColor(&color(0.79, 0.65, 1.0, 1.0));
                        (if self.en { "You entered the rift…" } else { "Has entrado en la grieta…" }).to_string()
                    }
                    sim::Banner::RiftWon => {
                        br.SetColor(&color(1.0, 0.54, 0.85, 1.0));
                        (if self.en { "You beat the legends! Bond earned" } else { "¡Has vencido! Ganas un vínculo" }).to_string()
                    }
                    sim::Banner::RiftLost => {
                        br.SetColor(&color(0.79, 0.65, 1.0, 1.0));
                        (if self.en { "The rift threw you out…" } else { "La grieta te ha expulsado…" }).to_string()
                    }
                    sim::Banner::Legends(names) => {
                        br.SetColor(&color(1.0, 0.45, 0.42, 1.0));
                        let list = match names.len() {
                            0 | 1 => names.join(""),
                            n => format!("{} {} {}", names[..n - 1].join(", "), if self.en { "and" } else { "y" }, names[n - 1]),
                        };
                        if self.en { format!("{list} awaited you in the rift!") } else { format!("¡{list} te {} en la grieta!", if names.len() > 1 { "esperaban" } else { "esperaba" }) }
                    }
                    sim::Banner::Biome(b) => {
                        let n = w.datos.biome_names.get(*b).map(String::as_str).unwrap_or("");
                        format!("— {} —", w.datos.tr(n, self.en))
                    }
                };
                rt.DrawText(&wide(&t), &self.text_big, &rect(0.0, ch * 0.22, cw, ch * 0.22 + 50.0), br, D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
                br.SetColor(&color(1.0, 1.0, 1.0, 1.0));
            }

            // Ataques que lleva, debajo de la vida.
            // Por huecos: el activo con ▶ y los fusionados unidos con +.
            let one = |i: usize| {
                let o = &w.player.moves[i];
                format!("{} {}{}", w.move_name(i, self.en), o.lvl, if o.evolved { "★" } else { "" })
            };
            let moves: Vec<String> = w
                .player
                .slots
                .iter()
                .enumerate()
                .map(|(k, g)| {
                    let names: Vec<String> = g.iter().filter(|&&i| i < w.player.moves.len()).map(|&i| one(i)).collect();
                    format!("{}{} {}", if k == w.player.active { "▶" } else { "" }, k + 1, names.join(" + "))
                })
                .collect();
            rt.DrawText(&wide(&moves.join("   ")), &self.text, &rect(24.0, 76.0, 900.0, 100.0), br, D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);

            // Cartas de nivel: arriba/abajo para elegir, Intro o A para coger.
            if let Some(o) = &w.offer {
                br.SetColor(&color(0.0, 0.0, 0.0, 0.55));
                rt.FillRectangle(&rect(0.0, 0.0, cw, ch), br);
                let cardw = 560.0f32.min(cw - 40.0);
                let cardh = 96.0;
                let x0 = (cw - cardw) / 2.0;
                let y0 = ch / 2.0 - (o.cards.len() as f32 * (cardh + 14.0)) / 2.0;
                br.SetColor(&color(1.0, 1.0, 1.0, 1.0));
                let is_item = o.cards.iter().any(|c| matches!(c, sim::Card::Keep));
                let is_bond = o.cards.iter().any(|c| matches!(c, sim::Card::Fuse(..) | sim::Card::Over));
                let head = match (is_item, self.en) {
                    _ if w.enc.cur.is_some() => w.enc_head(self.en).unwrap_or_default(),
                    _ if is_bond => (if self.en { "Bond! Choose what to fuse" } else { "¡Vínculo! Elige qué unir" }).to_string(),
                    _ if o.cards.iter().any(|c| matches!(c, sim::Card::Mega(_))) => (if self.en { "Mega Evolution! Choose which" } else { "¡Megaevolución! Elige cuál" }).to_string(),
                    _ if o.cards.iter().any(|c| matches!(c, sim::Card::ZType(_))) => (if self.en { "Z-Move: choose the type" } else { "Movimiento Z: elige el tipo" }).to_string(),
                    (true, false) => "Nuevo objeto: ¿te lo pones?".to_string(),
                    (true, true) => "New item: equip it?".to_string(),
                    (false, true) => format!("Level {}! Choose one", p.level),
                    (false, false) => format!("¡Nivel {}! Elige una", p.level),
                };
                rt.DrawText(&wide(&head), &self.text_big, &rect(0.0, y0 - 60.0, cw, y0 - 8.0), br, D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
                for (i, c) in o.cards.iter().enumerate() {
                    let y = y0 + i as f32 * (cardh + 14.0);
                    let sel = i == o.sel;
                    let typ = match c {
                        sim::Card::New(id) => w.datos.mv(id).map(|m| m.typ.clone()),
                        sim::Card::Up(k, _) | sim::Card::Evo(k) => w.player.moves.get(*k).and_then(|om| w.datos.mv(&om.id)).map(|m| m.typ.clone()),
                        sim::Card::Fuse(k, _) => w.player.moves.get(*k).and_then(|om| w.datos.mv(&om.id)).map(|m| m.typ.clone()),
                        sim::Card::Stat(..) | sim::Card::Heal | sim::Card::Item(..) | sim::Card::Keep | sim::Card::Over | sim::Card::Enc(_) => None,
                        sim::Card::Mega(id) => w.datos.mega(*id).and_then(|m| m.mon.types.first().cloned()),
                        sim::Card::ZType(t) => Some(t.clone()),
                    }
                    .unwrap_or_default();
                    let (r, g, b) = tcol(&w.datos, &typ);
                    br.SetColor(&color(0.10, 0.12, 0.18, 0.95));
                    let box_ = D2D1_ROUNDED_RECT { rect: rect(x0, y, x0 + cardw, y + cardh), radiusX: 12.0, radiusY: 12.0 };
                    rt.FillRoundedRectangle(&box_, br);
                    br.SetColor(&color(r, g, b, 1.0));
                    rt.DrawRoundedRectangle(&box_, br, if sel { 5.0 } else { 2.0 }, None);
                    // Rareza (G.Rarity.TIERS): una franja de su color en el borde izquierdo y su nombre arriba a la derecha.
                    let rar = match c {
                        sim::Card::Up(_, r) | sim::Card::Stat(_, r, _) | sim::Card::Item(_, _, r) => *r,
                        sim::Card::Enc(e) => w.enc_card_rar(e),
                        _ => 0,
                    };
                    if rar > 0 {
                        let (rc, nes, nen) = [((0.35, 0.66, 1.0), "Raro", "Rare"), ((0.72, 0.48, 1.0), "Épico", "Epic"), ((1.0, 0.70, 0.25), "Legendario", "Legendary")][rar as usize - 1];
                        br.SetColor(&color(rc.0, rc.1, rc.2, 1.0));
                        rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rect(x0 + 4.0, y + 10.0, x0 + 10.0, y + cardh - 10.0), radiusX: 3.0, radiusY: 3.0 }, br);
                        let nm = wide(if self.en { nen } else { nes });
                        rt.DrawText(&nm, &self.text_small, &rect(x0 + cardw - 110.0, y + 12.0, x0 + cardw - 12.0, y + 34.0), br, D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
                    }
                    let (title, text) = w.card_text(c, self.en);
                    br.SetColor(&color(1.0, 1.0, 1.0, 1.0));
                    rt.DrawText(&wide(&title), &self.text, &rect(x0 + 18.0, y + 10.0, x0 + cardw - 115.0, y + 34.0), br, D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
                    br.SetColor(&color(0.85, 0.88, 0.95, 1.0));
                    rt.DrawText(&wide(&text), &self.text_small, &rect(x0 + 18.0, y + 38.0, x0 + cardw - 18.0, y + cardh - 6.0), br, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
                    // Descartando: las que se pueden descartar, tachadas en rojo al marcarlas; las otras, apagadas.
                    if w.discarding {
                        let ok = w.can_discard(c);
                        br.SetColor(&color(if ok { 1.0 } else { 0.0 }, if ok { 0.35 } else { 0.0 }, if ok { 0.3 } else { 0.0 }, if ok && sel { 0.35 } else if ok { 0.12 } else { 0.5 }));
                        rt.FillRoundedRectangle(&box_, br);
                    }
                }
                if o.lvl {
                    let (rl, dl) = (w.rerolls_left(), w.discards_left());
                    let t = match (w.discarding, self.en) {
                        (true, false) => "Elige la carta que no quieres volver a ver (X: cancelar)".to_string(),
                        (true, true) => "Choose the card you never want to see again (X: cancel)".to_string(),
                        (false, false) => format!("R / Y: cambiar las cartas ({rl}) · X: descartar ({dl})"),
                        (false, true) => format!("R / Y: reroll cards ({rl}) · X: discard ({dl})"),
                    };
                    let yb = y0 + o.cards.len() as f32 * (cardh + 14.0) + 4.0;
                    br.SetColor(&color(0.85, 0.88, 0.95, 1.0));
                    rt.DrawText(&wide(&t), &self.text_small, &rect(x0, yb, x0 + cardw, yb + 24.0), br, D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
                }
            }

            // La Sentencia por encima de todo: la animación (oscuro, títulos, destello) o el aviso de la pelea.
            if let Some(j) = &w.judge {
                let en = self.en;
                let gold = (1.0, 0.82, 0.37, 1.0);
                let t = j.ct;
                let cl = |x: f32| x.clamp(0.0, 1.0);
                if j.phase == sim::JPhase::Cine {
                    let dark = if t < sim::T_PORT + 0.1 { cl(t / 1.0) * 0.85 } else { 0.85 * cl((sim::T_PORT + 0.7 - t) / 0.6) };
                    br.SetColor(&color(0.0, 0.0, 0.0, dark));
                    rt.FillRectangle(&rect(0.0, 0.0, cw, ch), br);
                    let a = cl((t - sim::T_TITLE + 0.3) / 0.5) * cl((sim::T_FLASH + 0.2 - t) / 0.35);
                    if a > 0.0 {
                        if let Some(sp) = self.sprites.get(&sim::ARCEUS) {
                            if let Some(bmp) = &sp.bmp {
                                let an = sp.anim;
                                let z = (ch * 0.3 / an.h as f32).floor().max(1.0);
                                let (sw, sh) = (an.w as f32 * z, an.h as f32 * z);
                                let src = rect(0.0, 0.0, an.w as f32, an.h as f32);
                                rt.DrawBitmap(bmp, Some(&rect((cw - sw) / 2.0, ch * 0.34 - sh / 2.0, (cw + sw) / 2.0, ch * 0.34 + sh / 2.0)), a, D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR, Some(&src));
                            }
                        }
                        let ty = ch * 0.62;
                        self.txt(rt, br, if en { "THE JUDGMENT" } else { "LA SENTENCIA" }, &self.text_big, rect(0.0, ty, cw, ty + 44.0), (gold.0, gold.1, gold.2, a));
                        self.txt(rt, br, if en { "OF ARCEUS" } else { "DE ARCEUS" }, &self.text_big, rect(0.0, ty + 42.0, cw, ty + 86.0), (gold.0, gold.1, gold.2, a * cl((t - sim::T_TITLE - 0.75) / 0.4)));
                    }
                    let b = cl((t - sim::T_LAND - 0.15) / 0.3) * cl((sim::T_END - t) / 0.5);
                    if b > 0.0 {
                        self.txt(rt, br, if en { "ARCEUS HAS DESCENDED!" } else { "¡ARCEUS HA DESCENDIDO!" }, &self.text_big, rect(0.0, ch * 0.16, cw, ch * 0.16 + 46.0), (gold.0, gold.1, gold.2, b));
                        let sub = if en { "It's invincible: run and hold out as long as you can" } else { "Es invencible: huye y aguanta todo lo que puedas" };
                        let _ = self.text.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER);
                        self.txt(rt, br, sub, &self.text, rect(0.0, ch * 0.16 + 48.0, cw, ch * 0.16 + 74.0), (1.0, 0.95, 0.85, b));
                        let _ = self.text.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_LEADING);
                    }
                    if j.can_skip && t < 9.1 {
                        let _ = self.text_small.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER);
                        self.txt(rt, br, if en { "Enter / A: skip" } else { "Intro / A: saltar" }, &self.text_small, rect(0.0, ch - 40.0, cw, ch - 14.0), (0.8, 0.8, 0.8, 0.8));
                        let _ = self.text_small.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_LEADING);
                    }
                } else {
                    // Cielo rojizo por los bordes y el contador; flecha a Arceus si no se ve.
                    br.SetColor(&color(0.47, 0.16, 0.04, 0.12));
                    rt.FillRectangle(&rect(0.0, 0.0, cw, ch), br);
                    let s = j.arena_t as u32;
                    let pill = format!("{} · {:02}:{:02} · {} {}", if en { "JUDGMENT" } else { "SENTENCIA" }, s / 60, s % 60, if en { "BOSSES" } else { "JEFES" }, j.downs);
                    let _ = self.text.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER);
                    self.txt(rt, br, &pill, &self.text, rect(0.0, 110.0, cw, 136.0), gold);
                    if let Some(a) = &j.a {
                        let sp = to_screen(a.pos);
                        if sp.x < 0.0 || sp.x > cw || sp.y < 0.0 || sp.y > ch {
                            let (ex, ey) = (sp.x.clamp(60.0, cw - 60.0), sp.y.clamp(150.0, ch - 90.0));
                            let m = (a.pos.sub(w.player.pos).len() / 32.0).round();
                            br.SetColor(&color(1.0, 0.82, 0.37, 0.9));
                            ell(rt, br, ex, ey, 9.0, 9.0, 0.0);
                            self.txt(rt, br, &format!("ARCEUS · {m} m"), &self.text, rect(ex - 120.0, ey + 12.0, ex + 120.0, ey + 36.0), gold);
                        }
                    }
                    let _ = self.text.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_LEADING);
                }
                if j.flash > 0.0 {
                    br.SetColor(&color(1.0, 0.97, 0.85, j.flash));
                    rt.FillRectangle(&rect(0.0, 0.0, cw, ch), br);
                }
            }
            marks[1] = t0.elapsed().as_secs_f64();
            self.draw_menu(rt, br, game, cw, ch);
            marks[2] = t0.elapsed().as_secs_f64();

            let end = rt.EndDraw(None, None);
            marks[3] = t0.elapsed().as_secs_f64();
            if let Some(p) = self.perf.as_mut() {
                p[1] += marks[0] * 1e3;
                p[2] += (marks[1] - marks[0]) * 1e3;
                p[3] += (marks[2] - marks[1]) * 1e3;
                p[4] += (marks[3] - marks[2]) * 1e3;
                p[5] += 1.0;
            }
            if let Err(e) = end {
                if e.code() == D2DERR_RECREATE_TARGET {
                    self.gpu = None; // se rehace en el siguiente fotograma
                } else {
                    return Err(e);
                }
            }
        }
        Ok(())
    }
}

impl App {
    /// Texto en una caja, con color.
    #[allow(clippy::too_many_arguments)]
    fn txt(&self, rt: &ID2D1HwndRenderTarget, br: &ID2D1SolidColorBrush, s: &str, f: &IDWriteTextFormat, r: D2D_RECT_F, c: (f32, f32, f32, f32)) {
        unsafe {
            br.SetColor(&color(c.0, c.1, c.2, c.3));
            rt.DrawText(&wide(s), f, &r, br, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
        }
    }

    /// Filas de un menú (pausa, ajustes, resumen) centradas a partir de `y0`; la marcada, con borde.
    #[allow(clippy::too_many_arguments)]
    fn menu_rows(&self, rt: &ID2D1HwndRenderTarget, br: &ID2D1SolidColorBrush, rows: &[String], sel: usize, cw: f32, y0: f32, danger: Option<usize>) {
        let (rw, rh) = (420.0f32.min(cw - 40.0), 48.0);
        let x0 = (cw - rw) / 2.0;
        for (k, r) in rows.iter().enumerate() {
            let y = y0 + k as f32 * (rh + 10.0);
            let box_ = D2D1_ROUNDED_RECT { rect: rect(x0, y, x0 + rw, y + rh), radiusX: 10.0, radiusY: 10.0 };
            unsafe {
                br.SetColor(&color(0.10, 0.12, 0.18, 0.95));
                rt.FillRoundedRectangle(&box_, br);
                let c = if danger == Some(k) { (1.0, 0.45, 0.4) } else if k == sel { (1.0, 0.82, 0.25) } else { (0.45, 0.5, 0.6) };
                br.SetColor(&color(c.0, c.1, c.2, 1.0));
                rt.DrawRoundedRectangle(&box_, br, if k == sel { 4.0 } else { 1.5 }, None);
            }
            self.txt(rt, br, r, &self.text, rect(x0 + 20.0, y + 13.0, x0 + rw - 16.0, y + rh - 4.0), (1.0, 1.0, 1.0, 1.0));
        }
    }

    fn poke_name(&self, d: &Datos, dex: u32) -> String {
        let n = d.poke(dex).map(|p| p.name.clone()).unwrap_or_default();
        d.tr(&n, self.en).to_string()
    }

    /// La aldea en 2D (village.rs): casillas del bosque, caminos, chozas, decorados, Pokémon, bocadillos y el aviso de la puerta.
    fn draw_village(&mut self, game: &Game, v: &crate::village::Village) -> Result<()> {
        use crate::village::{Near, TS};
        let (cw, ch) = self.client_size();
        let (cw, ch) = (cw as f32, ch as f32);
        let d = &*game.datos;
        let en = self.en;
        let art = (ch / 360.0).round().max(1.0);
        let zoom = art / 2.0;
        // Cámara en tu Pokémon, sin salirse del plano.
        let (mw, mh) = (v.w as f32 * TS, v.h as f32 * TS);
        let (hw, hh) = (cw / 2.0 / zoom, ch / 2.0 / zoom);
        let cam = V2::new(if mw > hw * 2.0 { v.pos.x.clamp(hw, mw - hw) } else { mw / 2.0 }, if mh > hh * 2.0 { v.pos.y.clamp(hh, mh - hh) } else { mh / 2.0 });
        let to_screen = |p: V2| V2::new((p.x - cam.x) * zoom + cw / 2.0, (p.y - cam.y) * zoom + ch / 2.0);
        let bi = v.biome;
        if self.tiles.as_ref().is_none_or(|t| t.0 != bi) {
            if let (Some(g), Some(key)) = (self.gpu.as_ref(), d.tilesets.get(bi)) {
                let file = self.root.join(format!("assets/tiles-pmd/{key}/sheet.png"));
                self.tiles = load_png(&self.wic, &g.rt, &file).ok().map(|b| (bi, b));
            }
        }
        let g = self.gpu.as_ref().unwrap();
        let rt = &g.rt;
        let br = &g.brush;
        let tick = game.tick;
        let circ = |c: V2, rx: f32, ry: f32, col: D2D1_COLOR_F| unsafe {
            br.SetColor(&col);
            rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rect(c.x - rx, c.y - ry, c.x + rx, c.y + ry), radiusX: rx, radiusY: ry }, br);
        };
        unsafe {
            rt.BeginDraw();
            rt.Clear(Some(&color(0.05, 0.08, 0.07, 1.0)));
            let tile = TS * zoom;
            let (tx0, ty0) = map::Map::tile_of(cam.x - hw, cam.y - hh);
            let (tx1, ty1) = map::Map::tile_of(cam.x + hw, cam.y + hh);
            let at = |x: i32, y: i32| v.at(x, y);
            for ty in ty0..=ty1 {
                for tx in tx0..=tx1 {
                    let p = to_screen(V2::new(tx as f32 * TS, ty as f32 * TS));
                    let dst = rect(p.x.floor(), p.y.floor(), (p.x + tile).floor(), (p.y + tile).floor());
                    if let Some((_, sheet)) = &self.tiles {
                        let (c, r) = map::sheet_cell_by(&at, tx, ty);
                        let src = rect(c as f32 * 24.0, r as f32 * 24.0, (c + 1) as f32 * 24.0, (r + 1) as f32 * 24.0);
                        rt.DrawBitmap(sheet, Some(&dst), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR, Some(&src));
                    } else {
                        br.SetColor(&match v.at(tx, ty) {
                            1 => color(0.08, 0.2, 0.14, 1.0),
                            2 => color(0.15, 0.3, 0.5, 1.0),
                            _ => color(0.16, 0.26, 0.2, 1.0),
                        });
                        rt.FillRectangle(&dst, br);
                    }
                    // Caminos de tierra oscura, la plaza de piedra y la hierba alta.
                    if v.at(tx, ty) == 0 {
                        let pth = v.path_at(tx, ty);
                        if v.cell(&v.plaza, tx, ty) == 1 {
                            br.SetColor(&color(0.55, 0.52, 0.6, 0.35));
                            rt.FillRectangle(&dst, br);
                        } else if pth > 0.15 {
                            br.SetColor(&color(0.22, 0.15, 0.1, 0.55 * pth.min(1.0)));
                            rt.FillRectangle(&dst, br);
                        }
                        if v.cell(&v.grass, tx, ty) == 1 {
                            br.SetColor(&color(0.2, 0.55, 0.3, 0.55));
                            for k in 0..3 {
                                let gx = p.x + tile * (0.2 + 0.3 * k as f32);
                                rt.FillRectangle(&rect(gx, p.y + tile * 0.35, gx + 3.0 * zoom, p.y + tile * 0.8), br);
                            }
                        }
                    }
                }
            }
            // Plaza: el manantial y los decorados (con su luz).
            for o in &v.decor {
                let s = to_screen(o.pos);
                let (gr, gg, gb) = o.glow;
                let pulse = 0.75 + 0.25 * ((tick as f32 * 0.05) + o.pos.x * 0.01).sin();
                match o.k.as_str() {
                    "gtree" => {
                        circ(V2::new(s.x, s.y + o.r * zoom * 0.2), o.r * zoom * 1.1, o.r * zoom * 0.5, color(0.0, 0.0, 0.0, 0.3));
                        circ(V2::new(s.x, s.y - o.r * zoom * 0.6), o.r * zoom * 1.25, o.r * zoom * 1.1, color(0.07, 0.24, 0.18, 1.0));
                        circ(V2::new(s.x - o.r * zoom * 0.3, s.y - o.r * zoom * 0.9), o.r * zoom * 0.5, o.r * zoom * 0.45, color(0.12, 0.34, 0.25, 1.0));
                        circ(V2::new(s.x + o.r * zoom * 0.4, s.y - o.r * zoom * 0.3), 4.0 * zoom, 4.0 * zoom, color(gr, gg, gb, 0.8 * pulse));
                    }
                    "house" => {
                        let (w2, h2) = (TS * 0.9 * zoom, TS * 0.7 * zoom);
                        br.SetColor(&color(0.24, 0.18, 0.13, 1.0));
                        rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rect(s.x - w2, s.y - h2, s.x + w2, s.y + h2 * 0.6), radiusX: 8.0 * zoom, radiusY: 8.0 * zoom }, br);
                        let (r, g2, b) = o.col;
                        circ(V2::new(s.x, s.y - h2 * 0.7), w2 * 1.15, h2 * 0.75, color(r, g2, b, 1.0));
                        circ(V2::new(s.x, s.y + h2 * 0.25), 6.0 * zoom, 7.0 * zoom, color(gr, gg, gb, 0.85 * pulse));
                    }
                    "spring" | "well" => {
                        circ(s, o.r * zoom * 1.1, o.r * zoom * 0.8, color(0.3, 0.32, 0.38, 1.0));
                        circ(s, o.r * zoom * 0.85, o.r * zoom * 0.6, color(gr * 0.6, gg * 0.6, gb * 0.8, 0.95));
                        circ(s, o.r * zoom * 0.4 * pulse, o.r * zoom * 0.3 * pulse, color(gr, gg, gb, 0.7));
                    }
                    "cable" => {
                        if let Some(b) = o.b {
                            let e = to_screen(b);
                            for k in 0..=12 {
                                let f = k as f32 / 12.0;
                                let sag = (f * std::f32::consts::PI).sin() * 10.0 * zoom;
                                let p = V2::new(s.x + (e.x - s.x) * f, s.y + (e.y - s.y) * f - 60.0 * zoom + sag);
                                circ(p, 1.5 * zoom, 1.5 * zoom, color(gr, gg, gb, 0.5));
                            }
                        }
                    }
                    "fence" => {
                        if let Some(b) = o.b {
                            let e = to_screen(b);
                            for k in 0..=6 {
                                let f = k as f32 / 6.0;
                                circ(V2::new(s.x + (e.x - s.x) * f, s.y + (e.y - s.y) * f), 3.0 * zoom, 5.0 * zoom, color(0.3, 0.22, 0.15, 1.0));
                            }
                        }
                    }
                    "flowers" | "fern" | "reeds" => {
                        let c = if o.k == "fern" { (0.18, 0.5, 0.3) } else if o.k == "reeds" { (0.35, 0.5, 0.25) } else { (gr, gg, gb) };
                        for k in 0..5 {
                            let a = k as f32 * 1.26;
                            circ(V2::new(s.x + a.cos() * 9.0 * zoom, s.y + a.sin() * 5.0 * zoom), 3.0 * zoom, 3.0 * zoom, color(c.0, c.1, c.2, 0.9));
                        }
                    }
                    _ => {
                        // Setas, farol-flores, pilones, tótems, cajas, vainas, rocas y troncos: un cuerpo y su luz.
                        let r = (o.r * zoom).max(7.0 * zoom);
                        let body = match o.k.as_str() {
                            "rock" => (0.32, 0.34, 0.36),
                            "log" => (0.36, 0.24, 0.15),
                            "crate" => (0.4, 0.3, 0.2),
                            "pod" => (0.3, 0.45, 0.3),
                            "shroom" => (0.85, 0.82, 0.78),
                            _ => (0.22, 0.2, 0.26),
                        };
                        circ(V2::new(s.x, s.y + r * 0.3), r * 1.1, r * 0.45, color(0.0, 0.0, 0.0, 0.3));
                        circ(V2::new(s.x, s.y - r * 0.4), r * 0.55, r * 0.9, color(body.0, body.1, body.2, 1.0));
                        if !matches!(o.k.as_str(), "rock" | "log" | "crate") {
                            circ(V2::new(s.x, s.y - r * 1.2), r * 1.6 * pulse, r * 1.6 * pulse, color(gr, gg, gb, 0.18));
                            circ(V2::new(s.x, s.y - r * 1.2), r * 0.55, r * 0.55, color(gr, gg, gb, 0.95));
                        }
                    }
                }
            }
            // Las chozas: planta, tejado de su color, su luz y la puerta.
            for p in &v.places {
                let c = to_screen(V2::new(p.x * TS, p.y * TS));
                let (hw2, hh2) = (p.w * TS * 0.45 * zoom, p.h * TS * 0.45 * zoom);
                let (r, g2, b) = p.col;
                let (gr, gg, gb) = p.glow;
                let pulse = 0.75 + 0.25 * (tick as f32 * 0.04 + p.x).sin();
                circ(V2::new(c.x, c.y + hh2 * 0.9), hw2 * 1.05, hh2 * 0.35, color(0.0, 0.0, 0.0, 0.35));
                circ(c, hw2 * 1.4 * pulse, hh2 * 1.4 * pulse, color(gr, gg, gb, 0.10));
                match p.kind.as_str() {
                    "altar" => {
                        circ(c, hw2, hh2, color(0.3, 0.3, 0.36, 1.0));
                        circ(c, hw2 * 0.6, hh2 * 0.55, color(0.9, 0.45, 0.85, 0.9 * pulse));
                        circ(c, hw2 * 0.3, hh2 * 0.28, color(1.0, 0.9, 1.0, 0.9));
                    }
                    "pod" | "home" | "mush" => {
                        br.SetColor(&color(r * 0.6, g2 * 0.6, b * 0.6, 1.0));
                        rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rect(c.x - hw2 * 0.85, c.y - hh2 * 0.3, c.x + hw2 * 0.85, c.y + hh2), radiusX: 10.0 * zoom, radiusY: 10.0 * zoom }, br);
                        circ(V2::new(c.x, c.y - hh2 * 0.35), hw2, hh2 * 0.95, color(r, g2, b, 1.0));
                        circ(V2::new(c.x - hw2 * 0.3, c.y - hh2 * 0.6), hw2 * 0.25, hh2 * 0.2, color(1.0, 1.0, 1.0, 0.25));
                    }
                    _ => {
                        br.SetColor(&color(r * 0.7, g2 * 0.7, b * 0.7, 1.0));
                        rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rect(c.x - hw2, c.y - hh2, c.x + hw2, c.y + hh2), radiusX: 6.0 * zoom, radiusY: 6.0 * zoom }, br);
                        br.SetColor(&color(gr, gg, gb, 0.8));
                        rt.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rect(c.x - hw2, c.y - hh2, c.x + hw2, c.y + hh2), radiusX: 6.0 * zoom, radiusY: 6.0 * zoom }, br, 2.0 * zoom, None);
                    }
                }
                // La puerta (brilla si estás delante).
                let dsc = to_screen(p.door);
                let here = v.near == Some(Near::Place(v.places.iter().position(|q| q.id == p.id).unwrap_or(0)));
                circ(V2::new(dsc.x, dsc.y - 6.0 * zoom), 10.0 * zoom, 5.0 * zoom, color(gr, gg, gb, if here { 0.85 } else { 0.35 }));
            }
            // Pokémon (los de la aldea y tú), de arriba abajo.
            let me = game.cur_dex();
            let mut order: Vec<(f32, u32, V2, V2, bool, f32)> = v.npcs.iter().map(|n| (n.pos.y, n.dex, n.pos, n.face, n.moving, if n.fly { 10.0 } else { 0.0 })).collect();
            order.push((v.pos.y, me, v.pos, v.face, v.moving, 0.0));
            order.sort_by(|a, b| a.0.total_cmp(&b.0));
            let az = zoom * 2.0;
            for (_, dex, pos, face, moving, up) in order {
                let s = to_screen(pos);
                circ(s, 9.0 * az, 3.0 * az, color(0.0, 0.0, 0.0, 0.3));
                let Some(sp) = self.sprites.get(&dex) else { continue };
                let Some(bmp) = &sp.bmp else { continue };
                let a = sp.anim;
                let f = if moving { (tick / a.dur.max(1)) % a.frames } else { 0 };
                let r = meta::row_for(face.x, face.y).min(a.rows - 1);
                let src = rect((f * a.w) as f32, (r * a.h) as f32, ((f + 1) * a.w) as f32, ((r + 1) * a.h) as f32);
                let dx = s.x - a.ax * az;
                let dy = s.y - up * zoom - a.ay * az;
                rt.DrawBitmap(bmp, Some(&rect(dx, dy, dx + a.w as f32 * az, dy + a.h as f32 * az)), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR, Some(&src));
            }
            // Noche: un velo azul encima (las luces se vuelven a pintar después).
            br.SetColor(&color(0.03, 0.05, 0.18, 0.28));
            rt.FillRectangle(&rect(0.0, 0.0, cw, ch), br);
            // Nombres de las chozas.
            let _ = self.text_small.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER);
            for p in &v.places {
                let c = to_screen(V2::new(p.x * TS, p.y * TS - p.h * TS * 0.55));
                let nm = d.tr(&p.name, en).to_string();
                br.SetColor(&color(0.0, 0.0, 0.0, 0.5));
                let wd = 7.5 * nm.chars().count() as f32 + 16.0;
                rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rect(c.x - wd / 2.0, c.y - 24.0, c.x + wd / 2.0, c.y - 2.0), radiusX: 8.0, radiusY: 8.0 }, br);
                self.txt(rt, br, &nm, &self.text_small, rect(c.x - 160.0, c.y - 23.0, c.x + 160.0, c.y), (p.glow.0, p.glow.1, p.glow.2, 1.0));
            }
            // Bocadillos y símbolos.
            for n in &v.npcs {
                let s = to_screen(n.pos);
                if let Some((t, left)) = &n.bubble {
                    let txt = d.tr(t, en).to_string();
                    let wd = (7.5 * txt.chars().count() as f32 + 20.0).min(420.0);
                    let lines = ((7.5 * txt.chars().count() as f32 + 20.0) / 420.0).ceil().max(1.0);
                    let hgt = 22.0 * lines + 6.0;
                    let a = left.min(0.4) / 0.4;
                    let y = s.y - 60.0 * zoom - hgt;
                    br.SetColor(&color(1.0, 1.0, 1.0, 0.95 * a));
                    rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rect(s.x - wd / 2.0, y, s.x + wd / 2.0, y + hgt), radiusX: 10.0, radiusY: 10.0 }, br);
                    br.SetColor(&color(0.1, 0.1, 0.15, a));
                    rt.DrawText(&wide(&txt), &self.text_small, &rect(s.x - wd / 2.0 + 8.0, y + 3.0, s.x + wd / 2.0 - 8.0, y + hgt), br, D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
                } else if let Some((e, _)) = &n.emote {
                    self.txt(rt, br, e, &self.text, rect(s.x - 30.0, s.y - 70.0 * zoom, s.x + 30.0, s.y - 40.0 * zoom), (1.0, 0.9, 0.4, 1.0));
                }
            }
            // Lo que hay cerca: entrar o hablar.
            let prompt = match v.near {
                Some(Near::Place(k)) => {
                    let p = &v.places[k];
                    Some(format!("{}: {} · {} — {}", l_(en, "Intro / A", "Enter / A"), d.tr(&p.act, en), d.tr(&p.name, en), d.tr(&p.sub, en)))
                }
                Some(Near::Npc(k)) => Some(format!("{}: {} · {}", l_(en, "Intro / A", "Enter / A"), l_(en, "Hablar", "Talk"), self.poke_name(d, v.npcs[k].dex))),
                None => None,
            };
            if let Some(t) = prompt {
                br.SetColor(&color(0.0, 0.0, 0.0, 0.6));
                rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rect(cw / 2.0 - 360.0, ch - 96.0, cw / 2.0 + 360.0, ch - 58.0), radiusX: 12.0, radiusY: 12.0 }, br);
                self.txt(rt, br, &t, &self.text, rect(cw / 2.0 - 350.0, ch - 90.0, cw / 2.0 + 350.0, ch - 60.0), (1.0, 0.85, 0.3, 1.0));
            }
            if let Some((es, e, _)) = &game.vnote {
                self.txt(rt, br, if en { e } else { es }, &self.text, rect(0.0, 20.0, cw, 50.0), (1.0, 0.5, 0.45, 1.0));
            }
            self.txt(
                rt,
                br,
                &l_(en, "Flechas / stick: andar · Intro / A: entrar o hablar · Esc / B: elegir Pokémon · R gacha · X misiones · Q tienda · P / Start: ajustes", "Arrows / stick: walk · Enter / A: enter or talk · Esc / B: choose Pokémon · R gacha · X missions · Q shop · P / Start: settings"),
                &self.text_small,
                rect(0.0, ch - 40.0, cw, ch - 12.0),
                (0.75, 0.8, 0.88, 1.0),
            );
            let _ = self.text_small.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_LEADING);
            if game.scene == crate::menu::Scene::Settings {
                self.draw_menu(rt, br, game, cw, ch);
            }
            let end = rt.EndDraw(None, None);
            if let Err(e) = end {
                if e.code() == D2DERR_RECREATE_TARGET {
                    self.gpu = None;
                } else {
                    return Err(e);
                }
            }
        }
        Ok(())
    }

    /// Pantallas de menú encima de la partida (fase 4).
    fn draw_menu(&self, rt: &ID2D1HwndRenderTarget, br: &ID2D1SolidColorBrush, g: &Game, cw: f32, ch: f32) {
        use crate::menu::Scene;
        let en = self.en;
        let d = &*g.datos;
        let l = |es: &str, e: &str| -> String { if en { e.to_string() } else { es.to_string() } };
        if g.scene == Scene::Play {
            return;
        }
        unsafe {
            br.SetColor(&color(0.02, 0.03, 0.06, if matches!(g.scene, Scene::Pick | Scene::Ready | Scene::Upgrades | Scene::MovePick | Scene::Gacha | Scene::Goals | Scene::Shop | Scene::Choose) || (g.scene == Scene::Settings && g.set_from == Scene::Pick) { 0.9 } else { 0.7 }));
            rt.FillRectangle(&rect(0.0, 0.0, cw, ch), br);
        }
        let white = (1.0, 1.0, 1.0, 1.0);
        let soft = (0.8, 0.84, 0.92, 1.0);
        let hint = |s: String| self.txt(rt, br, &s, &self.text_small, rect(0.0, ch - 40.0, cw, ch - 12.0), (0.7, 0.74, 0.82, 1.0));
        let center = |f: &IDWriteTextFormat| unsafe {
            let _ = f.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER);
        };
        let left = |f: &IDWriteTextFormat| unsafe {
            let _ = f.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_LEADING);
        };
        match g.scene {
            Scene::Pick => {
                self.txt(rt, br, &l("Elige tu Pokémon", "Choose your Pokémon"), &self.text_big, rect(0.0, 24.0, cw, 70.0), white);
                let roster = g.roster();
                let n = roster.len();
                // (Con muchos, la rejilla se desplaza: como mucho 4 filas a la vista, la del marcado dentro.)
                let all_rows = n.div_ceil(menu::COLS);
                let rows = all_rows.min(4);
                let row0 = (g.pick / menu::COLS).saturating_sub(rows.saturating_sub(1).min(1)).min(all_rows - rows);
                let cell = ((cw - 80.0) / menu::COLS as f32).min((ch - 260.0) / rows as f32).min(130.0);
                let x0 = (cw - cell * menu::COLS as f32) / 2.0;
                let y0 = 90.0;
                center(&self.text_small);
                for (k, &dex) in roster.iter().enumerate() {
                    if k / menu::COLS < row0 || k / menu::COLS >= row0 + rows {
                        continue;
                    }
                    let (cx, cy) = (x0 + (k % menu::COLS) as f32 * cell, y0 + (k / menu::COLS - row0) as f32 * cell);
                    let sel = k == g.pick;
                    let box_ = D2D1_ROUNDED_RECT { rect: rect(cx + 4.0, cy + 4.0, cx + cell - 4.0, cy + cell - 4.0), radiusX: 10.0, radiusY: 10.0 };
                    let typ = d.poke(dex).and_then(|p| p.types.first().cloned()).unwrap_or_default();
                    let (r, gg, b) = tcol(d, &typ);
                    unsafe {
                        br.SetColor(&color(r * 0.25, gg * 0.25, b * 0.25, 0.95));
                        rt.FillRoundedRectangle(&box_, br);
                        br.SetColor(&color(if sel { 1.0 } else { r }, if sel { 0.82 } else { gg }, if sel { 0.25 } else { b }, 1.0));
                        rt.DrawRoundedRectangle(&box_, br, if sel { 4.0 } else { 1.5 }, None);
                    }
                    if let Some(sp) = self.sprites.get(&if g.save.wants_shiny(dex) { dex + SHINY } else { dex }) {
                        if let Some(bmp) = &sp.bmp {
                            let a = sp.anim;
                            let f = if sel { (g.tick / a.dur.max(1)) % a.frames } else { 0 };
                            let src = rect((f * a.w) as f32, 0.0, ((f + 1) * a.w) as f32, a.h as f32);
                            // Misma escala para todos (como la web): los grandes se ven grandes; sólo baja si no cabe.
                            let z = ((cell - 34.0) / 40.0).floor().max(1.0).min(((cell - 8.0) / a.h.max(a.w) as f32).floor().max(1.0));
                            let (sw, sh) = (a.w as f32 * z, a.h as f32 * z);
                            let (sx, sy) = (cx + (cell - sw) / 2.0, cy + 6.0 + (cell - 30.0 - sh) / 2.0);
                            unsafe { rt.DrawBitmap(bmp, Some(&rect(sx, sy, sx + sw, sy + sh)), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR, Some(&src)) };
                        }
                    }
                    self.txt(rt, br, &self.poke_name(d, dex), &self.text_small, rect(cx, cy + cell - 28.0, cx + cell, cy + cell - 6.0), white);
                }
                left(&self.text_small);
                // Ficha del marcado: tipos y su primer ataque.
                if let Some(&dex) = roster.get(g.pick) {
                    let p = d.poke(dex);
                    let types: Vec<String> = p.map(|p| p.types.iter().map(|t| sim::type_label(t, en)).collect()).unwrap_or_default();
                    let mv = g.save.start_move_of(d, dex).and_then(|id| d.mv(&id)).map(|m| d.tr(&m.name, en).to_string()).unwrap_or_default();
                    let y = y0 + rows as f32 * cell + 16.0;
                    center(&self.text);
                    let nat = g.save.nature_of(dex);
                    let info = format!("{} · {} · {} {} · {} {}", self.poke_name(d, dex), types.join(" / "), l("empieza con", "starts with"), mv, l("naturaleza", "nature"), nat.1[en as usize]);
                    self.txt(rt, br, &info, &self.text, rect(0.0, y, cw, y + 28.0), soft);
                    // Su habilidad y qué hace.
                    let ab = g.save.ability_of(d, dex, false);
                    let y = if ab.is_empty() {
                        y
                    } else {
                        let name = d.abil.get(&ab).map(|n| if en { n.1.clone() } else { n.0.clone() }).unwrap_or_else(|| ab.clone());
                        let desc = d.abil_d.get(&ab).map(|x| d.tr(&x.0, en).to_string()).unwrap_or_default();
                        center(&self.text_small);
                        self.txt(rt, br, &format!("{} {name}: {desc}", l("Habilidad", "Ability")), &self.text_small, rect(20.0, y + 30.0, cw - 20.0, y + 52.0), (0.75, 0.9, 1.0, 1.0));
                        y + 24.0
                    };
                    // Sus récords (save.prec) y tus monedas.
                    let r = g.save.prec(dex);
                    let rec = if r[0] > 0 {
                        format!("{} {:02}:{:02} · {} {} · {} KO · ", l("Récord", "Best"), r[0] / 60, r[0] % 60, l("Nv.", "Lv."), r[1], r[2])
                    } else {
                        String::new()
                    };
                    let rar = g.gacha.rarity(dex).map(|r| { let n = crate::gacha::RARITY_NAME[r as usize]; format!("{} {} · ", "★".repeat(r as usize), if en { n.1 } else { n.0 }) }).unwrap_or_default();
                    let info2 = format!("{rar}{rec}{} {}", g.save.coins(), l("monedas", "coins"));
                    center(&self.text_small);
                    self.txt(rt, br, &info2, &self.text_small, rect(0.0, y + 30.0, cw, y + 52.0), (1.0, 0.82, 0.25, 1.0));
                    left(&self.text);
                }
                center(&self.text_small);
                hint(format!("{}{}", l("Flechas / cruceta: elegir · Intro / A: jugar · R / Y: gacha · X: misiones · Q / LB: tienda · C: shiny · P / Start: ajustes", "Arrows / D-pad: choose · Enter / A: play · R / Y: gacha · X: missions · Q / LB: shop · C: shiny · P / Start: settings"), match crate::progreso::pending(&g.save) { 0 => String::new(), n => format!(" · {n} {}", l("premios por recoger", "rewards to claim")) }));
                left(&self.text_small);
            }
            Scene::Ready => {
                use crate::modos::{self, Mode};
                let day = (g.mode == Mode::Daily).then(|| modos::daily(&modos::today(), &d.starters));
                let dex = day.as_ref().map(|x| x.dex).unwrap_or_else(|| g.cur_dex());
                self.txt(rt, br, &format!("{} {}", l("Jugar con", "Play with"), self.poke_name(d, dex)), &self.text_big, rect(0.0, ch * 0.18, cw, ch * 0.18 + 46.0), white);
                // difficulty.js LV: nombre, qué hace y premios, con su color.
                const LV: [(&str, &str, &str, &str, &str, &str, (f32, f32, f32)); 3] = [
                    ("Fácil", "Easy", "Enemigos con menos vida y daño, y salen menos.", "Enemies with less HP and damage, and fewer of them.", "×0,6 monedas", "×0.6 coins", (0.37, 0.83, 0.42)),
                    ("Normal", "Normal", "El juego de siempre.", "The usual game.", "Monedas normales", "Normal coins", (1.0, 0.82, 0.25)),
                    ("Difícil", "Hard", "Enemigos con más vida y daño, y salen más.", "Enemies with more HP and damage, and more of them.", "×1,6 monedas · +10 % de experiencia", "×1.6 coins · +10% experience", (1.0, 0.35, 0.31)),
                ];
                // (El desafío del día, igual para todos: siempre normal.)
                let v = LV[if day.is_some() { 1 } else { g.set.diff.min(2) as usize }];
                let dname = if en { v.1 } else { v.0 };
                let (mn, md) = (g.mode.name(), g.mode.desc());
                let rows = [
                    if day.is_some() { format!("{}   {} ({})", l("Dificultad", "Difficulty"), dname, l("desafío", "challenge")) } else { format!("{}   ◀ {} ▶", l("Dificultad", "Difficulty"), dname) },
                    format!("{}   ◀ {} ▶", l("Modo", "Mode"), if en { mn.1 } else { mn.0 }),
                    l("¡Jugar!", "Play!"),
                    if day.is_some() { l("Mejoras (no en el desafío)", "Upgrades (not in the challenge)") } else { format!("{} · {} {}", l("Mejoras", "Upgrades"), g.save.coins(), l("monedas", "coins")) },
                ];
                self.menu_rows(rt, br, &rows, g.sel, cw, ch * 0.18 + 70.0, None);
                center(&self.text);
                let y = ch * 0.18 + 70.0 + 4.0 * 58.0 + 10.0;
                self.txt(rt, br, if en { v.3 } else { v.2 }, &self.text, rect(0.0, y, cw, y + 26.0), soft);
                self.txt(rt, br, if en { v.5 } else { v.4 }, &self.text, rect(0.0, y + 28.0, cw, y + 54.0), (v.6 .0, v.6 .1, v.6 .2, 1.0));
                self.txt(rt, br, if en { md.1 } else { md.0 }, &self.text, rect(0.0, y + 62.0, cw, y + 88.0), soft);
                let more = match (&day, g.mode) {
                    (Some(x), _) => {
                        let (t, n, paid) = g.save.daily_rec(&x.date);
                        let tw = format!("{}: {} ({})", l("Giro", "Twist"), if en { x.twist.name.1 } else { x.twist.name.0 }, if en { x.twist.desc.1 } else { x.twist.desc.0 });
                        let rec = if n == 0 { l("Aún no lo has jugado hoy", "Not played today yet") } else { format!("{} {:02}:{:02} · {} {}{}", l("Hoy: mejor", "Today: best"), t / 60, t % 60, n, l("intentos", "tries"), if paid { l(" · premio cobrado", " · prize claimed") } else { String::new() }) };
                        format!("{tw} · {rec}")
                    }
                    (None, Mode::Endless) => {
                        let b = g.save.endless_best();
                        format!("{} {:02}:{:02}", l("Tu récord en sin fin:", "Your endless record:"), b / 60, b % 60)
                    }
                    _ => String::new(),
                };
                self.txt(rt, br, &more, &self.text, rect(0.0, y + 90.0, cw, y + 116.0), (1.0, 0.82, 0.25, 1.0));
                left(&self.text);
                center(&self.text_small);
                hint(l("Arriba / abajo: fila · izquierda / derecha: cambiar · Intro / A: jugar · Esc / B: volver", "Up / down: row · left / right: change · Enter / A: play · Esc / B: back"));
                left(&self.text_small);
            }
            Scene::Pause => {
                let w = &g.world;
                let s = w.time as u32;
                self.txt(rt, br, &l("Pausa", "Paused"), &self.text_big, rect(0.0, ch * 0.18, cw, ch * 0.18 + 46.0), white);
                center(&self.text);
                let ab = d.abil.get(&w.ab.id).map(|n| format!(" · {}", if en { &n.1 } else { &n.0 })).unwrap_or_default();
                let info = format!("{} · {:02}:{:02} · {} {} · {} KO{ab}", self.poke_name(d, w.player.dex), s / 60, s % 60, l("Nv.", "Lv."), w.player.level, w.kills);
                self.txt(rt, br, &info, &self.text, rect(0.0, ch * 0.18 + 52.0, cw, ch * 0.18 + 80.0), soft);
                left(&self.text);
                let rows = [l("Continuar", "Resume"), l("Ajustes", "Settings"), l("Reiniciar run", "Restart run"), l("Abandonar run", "Quit run")];
                self.menu_rows(rt, br, &rows, g.sel, cw, ch * 0.18 + 100.0, Some(3));
                center(&self.text_small);
                hint(l("Intro / A: elegir · Esc / B / Start: seguir jugando", "Enter / A: select · Esc / B / Start: back to the game"));
                left(&self.text_small);
            }
            Scene::Settings => {
                self.txt(rt, br, &l("Ajustes", "Settings"), &self.text_big, rect(0.0, ch * 0.18, cw, ch * 0.18 + 46.0), white);
                let bar = |v: u8| format!("{}{} {} %", "■".repeat(v as usize), "□".repeat(10 - v as usize), v as u32 * 10);
                let s = g.set;
                let onoff = |b: bool| if b { l("sí", "on") } else { l("no", "off") };
                let rows = [
                    format!("{}   {}", l("Música", "Music"), bar(s.music)),
                    format!("{}   {}", l("Efectos", "Effects"), bar(s.sfx)),
                    format!("{}   {}", l("Silencio", "Mute"), onoff(s.muted)),
                    format!("{}   {}", l("Idioma", "Language"), if s.en { "English" } else { "Español" }),
                    l("Volver", "Back"),
                ];
                self.menu_rows(rt, br, &rows, g.sel, cw, ch * 0.18 + 70.0, None);
                center(&self.text_small);
                hint(l("Izquierda / derecha: cambiar · Esc / B: volver", "Left / right: change · Esc / B: back"));
                left(&self.text_small);
            }
            Scene::Summary => {
                let m = &g.sum;
                let title = match (m.quit, en) {
                    (true, false) => "Run abandonada",
                    (true, true) => "Run abandoned",
                    (false, false) => "Has caído…",
                    (false, true) => "You fainted…",
                };
                self.txt(rt, br, &l("Resumen de la partida", "Run summary"), &self.text, rect(0.0, ch * 0.12, cw, ch * 0.12 + 26.0), (1.0, 0.82, 0.25, 1.0));
                self.txt(rt, br, title, &self.text_big, rect(0.0, ch * 0.12 + 28.0, cw, ch * 0.12 + 74.0), white);
                if let Some(sp) = self.sprites.get(&m.dex) {
                    if let Some(bmp) = &sp.bmp {
                        let a = sp.anim;
                        let src = rect(0.0, 0.0, a.w as f32, a.h as f32);
                        let z = 3.0;
                        let (sw, sh) = (a.w as f32 * z, a.h as f32 * z);
                        let (sx, sy) = ((cw - sw) / 2.0, ch * 0.12 + 80.0);
                        unsafe { rt.DrawBitmap(bmp, Some(&rect(sx, sy, sx + sw, sy + sh)), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR, Some(&src)) };
                    }
                }
                let y = ch * 0.12 + 190.0;
                center(&self.text);
                let lines = [
                    format!("{} · {} {}", self.poke_name(d, m.dex), l("Nv.", "Lv."), m.level),
                    format!("{} {:02}:{:02}", l("Tiempo", "Time"), m.secs / 60, m.secs % 60),
                    format!("{} {} · {} {}", m.kills, l("derrotados", "defeated"), m.bosses, l("jefes", "bosses")),
                    format!("{} {:.0} · +{} {} ({} {}) · +{} {}", l("Daño hecho", "Damage dealt"), m.dmg, m.coins, l("monedas", "coins"), l("tienes", "you have"), m.total, m.tickets, l("tickets", "tickets")),
                    if m.missions.is_empty() && m.ach.is_empty() {
                        String::new()
                    } else {
                        let ach: Vec<String> = crate::progreso::achievements(d).into_iter().filter(|a| m.ach.contains(&a.id)).map(|a| if en { a.name.1 } else { a.name.0 }).collect();
                        format!("{} {} · {} {}", m.missions.len(), l("misiones completadas", "missions completed"), l("Logros:", "Achievements:"), if ach.is_empty() { "—".to_string() } else { ach.join(", ") })
                    },
                ];
                use crate::modos::Mode;
                if m.record {
                    let t = match m.mode {
                        Mode::Normal => l("¡Nuevo récord de tiempo!", "New time record!"),
                        Mode::Endless => l("¡Nuevo récord en sin fin!", "New endless record!"),
                        Mode::Daily => l("¡Tu mejor marca del desafío de hoy!", "Your best in today's challenge!"),
                    };
                    self.txt(rt, br, &t, &self.text, rect(0.0, y - 30.0, cw, y - 4.0), (1.0, 0.82, 0.25, 1.0));
                }
                let mut lines = lines.to_vec();
                if m.mode != Mode::Normal {
                    let (n, b) = (m.mode.name(), m.best);
                    lines.insert(0, format!("{} · {} {:02}:{:02}", if en { n.1 } else { n.0 }, l("mejor", "best"), b / 60, b % 60));
                }
                if m.bonus > 0 {
                    lines.push(format!("{} +{}", l("Premio del desafío", "Challenge prize"), m.bonus));
                }
                if let Some((jt, jb)) = m.judge {
                    let s = jt as u32;
                    lines.push(format!("{} {:02}:{:02} · {} {}", l("Ante Arceus", "Against Arceus"), s / 60, s % 60, jb, l("legendarios vencidos", "legendaries defeated")));
                }
                for (k, t) in lines.iter().enumerate() {
                    self.txt(rt, br, t, &self.text, rect(0.0, y + k as f32 * 28.0, cw, y + k as f32 * 28.0 + 26.0), soft);
                }
                left(&self.text);
                let rows = [l("Otra vez", "Play again"), l("Elegir otro Pokémon", "Choose another Pokémon")];
                self.menu_rows(rt, br, &rows, g.sel, cw, y + 20.0 + lines.len() as f32 * 28.0, None);
            }
            Scene::Upgrades => {
                let dex = g.cur_dex();
                self.txt(rt, br, &format!("{} · {}", l("Mejoras", "Upgrades"), self.poke_name(d, dex)), &self.text_big, rect(0.0, 24.0, cw, 70.0), white);
                center(&self.text);
                self.txt(rt, br, &format!("{} {}", g.save.coins(), l("monedas", "coins")), &self.text, rect(0.0, 74.0, cw, 100.0), (1.0, 0.82, 0.25, 1.0));
                left(&self.text);
                let list = &crate::mejoras::LIST;
                let n = list.len() + 1;
                let rh = 34.0f32;
                let fit = (((ch - 190.0) / rh) as usize).max(5).min(n);
                let first = g.sel.saturating_sub(fit / 2).min(n - fit);
                let (rw, x0) = (760.0f32.min(cw - 40.0), (cw - 760.0f32.min(cw - 40.0)) / 2.0);
                for (k, row) in (first..first + fit).enumerate() {
                    let y = 110.0 + k as f32 * rh;
                    let box_ = D2D1_ROUNDED_RECT { rect: rect(x0, y, x0 + rw, y + rh - 4.0), radiusX: 8.0, radiusY: 8.0 };
                    unsafe {
                        br.SetColor(&color(0.10, 0.12, 0.18, 0.95));
                        rt.FillRoundedRectangle(&box_, br);
                        let c = if row == g.sel { (1.0, 0.82, 0.25) } else { (0.3, 0.34, 0.42) };
                        br.SetColor(&color(c.0, c.1, c.2, 1.0));
                        rt.DrawRoundedRectangle(&box_, br, if row == g.sel { 3.0 } else { 1.0 }, None);
                    }
                    if row == n - 1 {
                        self.txt(rt, br, &l("Volver", "Back"), &self.text_small, rect(x0 + 14.0, y + 7.0, x0 + rw, y + rh), white);
                        continue;
                    }
                    let u = list[row];
                    let lv = g.save.up_lvl(dex, u.0).min(u.4);
                    let left_txt = format!("{}  {}/{}  · {}", d.tr(u.2, en), lv, u.4, d.tr(u.3, en));
                    self.txt(rt, br, &left_txt, &self.text_small, rect(x0 + 14.0, y + 7.0, x0 + rw - 160.0, y + rh), white);
                    let locked = crate::mejoras::needs(u.0).is_some_and(|n| g.save.up_lvl(dex, n) == 0);
                    let (price, col) = match g.save.up_cost(dex, u.0) {
                        _ if crate::mejoras::picks(u.0) && lv > 0 => (l("Elegir", "Choose"), (0.55, 0.8, 1.0, 1.0)),
                        _ if locked => (l("Falta Repertorio", "Needs Repertoire"), (0.6, 0.45, 0.45, 1.0)),
                        Some(c) if c <= g.save.coins() => (format!("{c}"), (1.0, 0.82, 0.25, 1.0)),
                        Some(c) => (format!("{c}"), (0.6, 0.45, 0.45, 1.0)),
                        None => (l("Máx.", "Max"), (0.37, 0.83, 0.42, 1.0)),
                    };
                    self.txt(rt, br, &price, &self.text_small, rect(x0 + rw - 150.0, y + 7.0, x0 + rw - 10.0, y + rh), col);
                }
                center(&self.text_small);
                hint(l("Arriba / abajo: elegir · Intro / A: comprar un nivel · Esc / B: volver", "Up / down: choose · Enter / A: buy a level · Esc / B: back"));
                left(&self.text_small);
            }
            Scene::Shop | Scene::Choose => {
                use crate::tienda as t;
                let dex = g.cur_dex();
                let title = if g.scene == Scene::Choose {
                    if g.mp == "nat" { l("Menta: elige naturaleza", "Mint: choose a nature") } else { l("Cápsula: elige habilidad", "Capsule: choose an ability") }
                } else if g.tab == 0 {
                    l("◀ Tienda Kecleon ▶", "◀ Kecleon Shop ▶")
                } else {
                    l("◀ Mochila ▶", "◀ Bag ▶")
                };
                self.txt(rt, br, &format!("{title} · {}", self.poke_name(d, dex)), &self.text_big, rect(0.0, 24.0, cw, 70.0), white);
                center(&self.text_small);
                let nat = g.save.nature_of(dex);
                let ab = g.save.ability_of(d, dex, false);
                let abn = d.abil.get(&ab).map(|n| if en { n.1.clone() } else { n.0.clone() }).unwrap_or_default();
                self.txt(rt, br, &format!("{} {} · {} {} · {} {abn}", g.save.coins(), l("monedas", "coins"), l("naturaleza", "nature"), nat.1[en as usize], l("habilidad", "ability")), &self.text_small, rect(20.0, 74.0, cw - 20.0, 96.0), (1.0, 0.82, 0.25, 1.0));
                if let Some(n) = &g.note {
                    center(&self.text_small);
                    self.txt(rt, br, if en { &n.1 } else { &n.0 }, &self.text_small, rect(20.0, ch - 70.0, cw - 20.0, ch - 48.0), (1.0, 0.45, 0.4, 1.0));
                }
                left(&self.text_small);
                let mut rows: Vec<(String, String)> = vec![];
                if g.scene == Scene::Choose {
                    for k in g.choose_rows() {
                        if g.mp == "nat" {
                            let n = &crate::mons::NATURES[k];
                            let st = |x: &str| match x { "pa" => l("Ataque", "Attack"), "sa" => l("At. Esp.", "Sp. Atk"), "df" => l("Defensa", "Defense"), "sd" => l("Def. Esp.", "Sp. Def"), "spd" => l("Velocidad", "Speed"), _ => String::new() };
                            let eff = if n.2.is_empty() { l("neutra", "neutral") } else { format!("+{} −{}", st(n.2), st(n.3)) };
                            rows.push((format!("{}{}", if n.0 == nat.0 { "✓ " } else { "" }, n.1[en as usize]), eff));
                        } else {
                            let id = d.dex_abil.get(&dex).map(|l| l[k].clone()).unwrap_or_default();
                            let name = d.abil.get(&id).map(|n| if en { n.1.clone() } else { n.0.clone() }).unwrap_or(id.clone());
                            let desc = d.abil_d.get(&id).map(|x| d.tr(&x.0, en).to_string()).unwrap_or_default();
                            rows.push((format!("{name}{}", if k == 2 { l(" (oculta)", " (hidden)") } else { String::new() }), desc));
                        }
                    }
                } else {
                    for r in g.shop_rows() {
                        if r == "wear" {
                            let w2 = t::wears(&g.save, d, dex);
                            rows.push((l("Lleva (cambiar)", "Holds (switch)"), if w2 == Some("z") { l("Pulsera Z", "Z-Ring") } else { l("Megapiedra", "Mega Stone") }));
                            continue;
                        }
                        if let Some(rest) = r.strip_prefix("zr:") {
                            let has = g.save.0["pz"][rest].is_number();
                            rows.push((l("Pulsera Z (este Pokémon)", "Z-Ring (this Pokémon)"), if has { l("✓ La lleva", "✓ Equipped") } else { format!("{} {}", t::RING_PRICE, l("monedas", "coins")) }));
                            continue;
                        }
                        if let Some(ty) = r.strip_prefix("z:") {
                            let nm = t::Z_NAME.iter().find(|z| z.0 == ty).map(|z| d.tr(z.1, en).to_string()).unwrap_or_default();
                            let right = if t::z_has(&g.save, ty) { l("✓ Lo tienes", "✓ Owned") } else { format!("{} {}", t::Z_PRICE, l("monedas", "coins")) };
                            rows.push((format!("{nm} · {}", sim::type_label(ty, en)), right));
                            continue;
                        }
                        if let Some(id) = r.strip_prefix("mg:").and_then(|x| x.parse::<u32>().ok()) {
                            let m = d.mega(id);
                            let stone = m.map(|m| if en { m.stone.1.clone() } else { m.stone.0.clone() }).unwrap_or_default();
                            let right = if t::stone_has(&g.save, id) {
                                l("✓ La tienes", "✓ Owned")
                            } else if !t::mega_open(&g.save, id) {
                                l("Sale en el gacha", "From the gacha")
                            } else if !t::aro_has(&g.save) {
                                l("Falta el Mega-Aro", "Needs the Mega Ring")
                            } else {
                                format!("{} {}", t::stone_price(d, id), l("monedas", "coins"))
                            };
                            rows.push((stone, right));
                            continue;
                        }
                        match r.strip_prefix("tm:") {
                            Some(id) => {
                                let m = d.mv(id);
                                let nm = m.map(|m| d.tr(&m.name, en).to_string()).unwrap_or_else(|| id.to_string());
                                let ty = m.map(|m| sim::type_label(&m.typ, en)).unwrap_or_default();
                                let can = t::learnable(&g.save, d, dex).iter().any(|x| x == id);
                                let right = if g.tab == 0 { format!("{} {} · {} {}", t::tm_price(d, id), l("monedas", "coins"), l("tienes", "have"), t::tm_count(&g.save, id)) } else { l("Enseñar", "Teach") };
                                rows.push((format!("MT {nm} · {ty}{}", if can { String::new() } else { l(" (no la aprende)", " (can't learn)") }), right));
                            }
                            None => {
                                let it = t::ITEMS.iter().find(|x| x.0 == r).unwrap();
                                let right = if g.tab == 0 { format!("{} {} · {} {}", it.2, l("monedas", "coins"), l("tienes", "have"), t::count(&g.save, it.0)) } else { format!("{} ×{}", l("Usar", "Use"), t::count(&g.save, it.0)) };
                                rows.push(((if en { it.1 .1 } else { it.1 .0 }).to_string(), right));
                            }
                        }
                    }
                    if g.tab == 1 && rows.is_empty() {
                        rows.push((l("La mochila está vacía (o nada sirve a este Pokémon)", "The bag is empty (or nothing fits this Pokémon)"), String::new()));
                    }
                }
                rows.push((l("Volver", "Back"), String::new()));
                let (rw, x0) = (820.0f32.min(cw - 40.0), (cw - 820.0f32.min(cw - 40.0)) / 2.0);
                let rh = 38.0f32;
                let n = rows.len();
                let fit = (((ch - 170.0) / rh) as usize).max(5).min(n);
                let first = g.sel.saturating_sub(fit / 2).min(n - fit);
                for (k, row) in (first..first + fit).enumerate() {
                    let y = 104.0 + k as f32 * rh;
                    let box_ = D2D1_ROUNDED_RECT { rect: rect(x0, y, x0 + rw, y + rh - 4.0), radiusX: 8.0, radiusY: 8.0 };
                    unsafe {
                        br.SetColor(&color(0.10, 0.12, 0.18, 0.95));
                        rt.FillRoundedRectangle(&box_, br);
                        let c = if row == g.sel { (1.0, 0.82, 0.25) } else { (0.3, 0.34, 0.42) };
                        br.SetColor(&color(c.0, c.1, c.2, 1.0));
                        rt.DrawRoundedRectangle(&box_, br, if row == g.sel { 3.0 } else { 1.0 }, None);
                    }
                    let (a, b) = &rows[row];
                    self.txt(rt, br, a, &self.text_small, rect(x0 + 14.0, y + 8.0, x0 + rw * 0.55, y + rh), white);
                    self.txt(rt, br, b, &self.text_small, rect(x0 + rw * 0.55, y + 8.0, x0 + rw - 10.0, y + rh), soft);
                }
                center(&self.text_small);
                hint(l("Izquierda / derecha: tienda o mochila · Intro / A: comprar o usar · Esc / B: volver", "Left / right: shop or bag · Enter / A: buy or use · Esc / B: back"));
                left(&self.text_small);
            }
            Scene::Goals => {
                use crate::progreso as pg;
                let title = if g.tab == 0 { l("◀ Misiones ▶", "◀ Missions ▶") } else { l("◀ Logros ▶", "◀ Achievements ▶") };
                self.txt(rt, br, &title, &self.text_big, rect(0.0, 24.0, cw, 70.0), white);
                let (rw, x0) = (820.0f32.min(cw - 40.0), (cw - 820.0f32.min(cw - 40.0)) / 2.0);
                let rh = 40.0f32;
                let reward = |r: pg::Reward| {
                    let mut p = vec![];
                    if r.1 > 0 {
                        p.push(format!("{} {}", r.1, l("ticket ×10", "×10 ticket")));
                    }
                    if r.0 > 0 {
                        p.push(format!("{} {}", r.0, l("tickets", "tickets")));
                    }
                    if r.2 > 0 {
                        p.push(format!("{} {}", r.2, l("monedas", "coins")));
                    }
                    p.join(" · ")
                };
                let mut rows: Vec<(String, String, (f32, f32, f32, f32))> = vec![];
                if g.tab == 0 {
                    for (weekly, list) in [(false, pg::list(&g.save, false)), (true, pg::list(&g.save, true))] {
                        for m in list {
                            let (es, en_t) = pg::text(&m.id, m.goal, &m.param, d);
                            let tag = if weekly { l("Semanal", "Weekly") } else { l("Diaria", "Daily") };
                            let st = if m.claimed { l("recogida", "claimed") } else if m.done() { l("¡Recoger!", "Claim!") } else { format!("{}/{}", m.prog.min(m.goal), m.goal) };
                            let col = if m.claimed { (0.55, 0.6, 0.65, 1.0) } else if m.done() { (0.37, 0.88, 0.54, 1.0) } else { white };
                            let r = pg::def(&m.id).map(|x| reward(x.3)).unwrap_or_default();
                            rows.push((format!("{tag} · {}", if en { en_t } else { es }), format!("{st} · {r}"), col));
                        }
                    }
                    rows.push((l("Volver", "Back"), String::new(), white));
                } else {
                    for a in pg::achievements(d) {
                        let have = !g.save.0["ach"][&a.id].is_null();
                        let v = pg::ach_value(&g.save, d, &a).min(a.goal);
                        let medal = ["", "🥉", "🥈", "🥇"][a.tier.min(3) as usize];
                        let name = if en { &a.name.1 } else { &a.name.0 };
                        let desc = if en { &a.desc.1 } else { &a.desc.0 };
                        let title = a.title.map(|t| format!(" ({} {})", l("título", "title"), if en { t.1 } else { t.0 })).unwrap_or_default();
                        rows.push((format!("{medal} {name}: {desc}{title}"), if have { l("✓ conseguido", "✓ unlocked") } else { format!("{v}/{} · {}", a.goal, reward(a.reward)) }, if have { (0.37, 0.88, 0.54, 1.0) } else { white }));
                    }
                    rows.push((l("Volver", "Back"), String::new(), white));
                }
                let n = rows.len();
                let fit = (((ch - 170.0) / rh) as usize).max(5).min(n);
                let first = g.sel.saturating_sub(fit / 2).min(n - fit);
                for (k, row) in (first..first + fit).enumerate() {
                    let y = 90.0 + k as f32 * rh;
                    let box_ = D2D1_ROUNDED_RECT { rect: rect(x0, y, x0 + rw, y + rh - 4.0), radiusX: 8.0, radiusY: 8.0 };
                    unsafe {
                        br.SetColor(&color(0.10, 0.12, 0.18, 0.95));
                        rt.FillRoundedRectangle(&box_, br);
                        let c = if row == g.sel { (1.0, 0.82, 0.25) } else { (0.3, 0.34, 0.42) };
                        br.SetColor(&color(c.0, c.1, c.2, 1.0));
                        rt.DrawRoundedRectangle(&box_, br, if row == g.sel { 3.0 } else { 1.0 }, None);
                    }
                    let (a, b, col) = &rows[row];
                    self.txt(rt, br, a, &self.text_small, rect(x0 + 14.0, y + 9.0, x0 + rw - 250.0, y + rh), *col);
                    self.txt(rt, br, b, &self.text_small, rect(x0 + rw - 240.0, y + 9.0, x0 + rw - 10.0, y + rh), *col);
                }
                center(&self.text_small);
                hint(l("Izquierda / derecha: misiones o logros · Intro / A: recoger · R / Y: cambiar una diaria (1 al día) · Esc / B: volver", "Left / right: missions or achievements · Enter / A: claim · R / Y: swap a daily (1 a day) · Esc / B: back"));
                left(&self.text_small);
            }
            Scene::Gacha => {
                use crate::gacha::{Gacha, BANNERS, RARITY_COLOR};
                let (gn, bname) = BANNERS[g.banner];
                self.txt(rt, br, &format!("◀ Gacha · {} ▶", d.tr(bname, en)), &self.text_big, rect(0.0, 24.0, cw, 70.0), white);
                center(&self.text_small);
                let (t1, t10) = g.save.tickets();
                let pity = g.save.0["pity"][gn.to_string()].as_u64().unwrap_or(0);
                let rates: Vec<String> = g.gacha.rates(gn).iter().map(|(r, p)| format!("{}★ {} %", r, if en { p.to_string() } else { p.to_string().replace('.', ",") })).collect();
                self.txt(rt, br, &format!("{t1} {} · {t10} {} · {} {} · {} {}/{}", l("tickets", "tickets"), l("tickets ×10", "×10 tickets"), g.save.coins(), l("monedas", "coins"), l("Legendaria segura en", "Guaranteed Legendary in"), crate::gacha::PITY_5 as u64 - pity.min(69), crate::gacha::PITY_5), &self.text_small, rect(20.0, 74.0, cw - 20.0, 96.0), (1.0, 0.82, 0.25, 1.0));
                self.txt(rt, br, &format!("{} · {}", rates.join(" · "), l("shiny 1 %", "shiny 1%")), &self.text_small, rect(20.0, 98.0, cw - 20.0, 120.0), soft);
                left(&self.text_small);
                let can = |n: u32, t: bool| Gacha::cost(&g.save, n, t).is_some();
                let rows = [
                    format!("{}{}", l("Tirar ×1 (1 ticket)", "Pull ×1 (1 ticket)"), if can(1, false) { "" } else { " ✕" }),
                    format!("{}{}", l("Tirar ×10 (10 tickets, un 4★ seguro)", "Pull ×10 (10 tickets, one 4★ guaranteed)"), if can(10, false) { "" } else { " ✕" }),
                    format!("{}{}", l("Tirar ×10 con un ticket ×10", "Pull ×10 with a ×10 ticket"), if can(10, true) { "" } else { " ✕" }),
                    l("Volver", "Back"),
                ];
                self.menu_rows(rt, br, &rows, g.sel, cw, 130.0, None);
                // Lo que ha salido: hasta 10 casillas con su sprite, rareza y si es nuevo.
                if !g.got.is_empty() {
                    let cell = ((cw - 60.0) / 5.0).min(150.0);
                    let x0 = (cw - cell * 5.0) / 2.0;
                    let y0 = 130.0 + 4.0 * 44.0 + 20.0;
                    center(&self.text_small);
                    for (k, r) in g.got.iter().enumerate() {
                        let (cx, cy) = (x0 + (k % 5) as f32 * cell, y0 + (k / 5) as f32 * (cell + 10.0));
                        let c = RARITY_COLOR[r.rarity as usize];
                        let box_ = D2D1_ROUNDED_RECT { rect: rect(cx + 4.0, cy + 4.0, cx + cell - 4.0, cy + cell - 4.0), radiusX: 10.0, radiusY: 10.0 };
                        unsafe {
                            br.SetColor(&color(c.0 * 0.22, c.1 * 0.22, c.2 * 0.22, 0.95));
                            rt.FillRoundedRectangle(&box_, br);
                            br.SetColor(&color(c.0, c.1, c.2, 1.0));
                            rt.DrawRoundedRectangle(&box_, br, if r.rarity >= 4 { 4.0 } else { 2.0 }, None);
                        }
                        if let Some(sp) = self.sprites.get(&if r.mega > 0 { r.mega } else { r.dex }) {
                            if let Some(bmp) = &sp.bmp {
                                let a = sp.anim;
                                let f = (g.tick / a.dur.max(1)) % a.frames;
                                let src = rect((f * a.w) as f32, 0.0, ((f + 1) * a.w) as f32, a.h as f32);
                                let z = ((cell - 60.0) / 40.0).floor().max(1.0).min(((cell - 8.0) / a.h.max(a.w) as f32).floor().max(1.0));
                                let (sw, sh) = (a.w as f32 * z, a.h as f32 * z);
                                let (sx, sy) = (cx + (cell - sw) / 2.0, cy + 22.0 + (cell - 70.0 - sh) / 2.0);
                                unsafe { rt.DrawBitmap(bmp, Some(&rect(sx, sy, sx + sw, sy + sh)), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR, Some(&src)) };
                            }
                        }
                        let top = if r.mega > 0 { "MEGA".to_string() } else { format!("{}{}", "★".repeat(r.rarity as usize), if r.shiny { " ✦" } else { "" }) };
                        self.txt(rt, br, &top, &self.text_small, rect(cx, cy + 6.0, cx + cell, cy + 26.0), (c.0, c.1, c.2, 1.0));
                        let name = match d.mega(r.mega) {
                            Some(m) if r.mega > 0 => (if en { &m.name.1 } else { &m.name.0 }).clone(),
                            _ => self.poke_name(d, r.dex),
                        };
                        self.txt(rt, br, &name, &self.text_small, rect(cx, cy + cell - 46.0, cx + cell, cy + cell - 26.0), white);
                        let tag = if r.new { l("¡Nuevo!", "New!") } else { format!("+{} {}", r.refund, l("monedas", "coins")) };
                        self.txt(rt, br, &tag, &self.text_small, rect(cx, cy + cell - 26.0, cx + cell, cy + cell - 6.0), if r.new { (0.37, 0.88, 0.54, 1.0) } else { (1.0, 0.82, 0.25, 1.0) });
                    }
                    left(&self.text_small);
                }
                center(&self.text_small);
                hint(l("Izquierda / derecha: banner · Intro / A: tirar · Esc / B: volver", "Left / right: banner · Enter / A: pull · Esc / B: back"));
                left(&self.text_small);
            }
            Scene::MovePick => {
                let dex = g.cur_dex();
                let (title, sub) = match g.mp {
                    "ban" => (l("Veto", "Ban"), format!("{} ({}/{})", l("Los vetados no salen en las cartas. El de inicio no se puede vetar.", "Banned moves never show up in your cards. The starting move can't be banned."), g.save.bans(dex).len(), g.save.up_lvl(dex, "ban").min(3))),
                    "start2" => (l("Segundo movimiento inicial", "Second starting move"), l("Elige el segundo ataque con el que empieza (lo puedes cambiar gratis).", "Choose the second move it starts with (free to change).")),
                    _ => (l("Movimiento inicial", "Starting move"), l("Elige con qué ataque empieza (lo puedes cambiar gratis).", "Choose which move it starts with (free to change).")),
                };
                self.txt(rt, br, &format!("{title} · {}", self.poke_name(d, dex)), &self.text_big, rect(0.0, 24.0, cw, 70.0), white);
                center(&self.text_small);
                self.txt(rt, br, &sub, &self.text_small, rect(20.0, 74.0, cw - 20.0, 100.0), soft);
                left(&self.text_small);
                let rows = g.mp_rows();
                let n = rows.len() + 1;
                let (cur, cur2, bans) = (g.save.start_move_of(d, dex), g.save.start2_of(d, dex), g.save.bans(dex));
                let rh = 34.0f32;
                let fit = (((ch - 190.0) / rh) as usize).max(5).min(n);
                let first = g.sel.saturating_sub(fit / 2).min(n - fit);
                let (rw, x0) = (560.0f32.min(cw - 40.0), (cw - 560.0f32.min(cw - 40.0)) / 2.0);
                for (k, row) in (first..first + fit).enumerate() {
                    let y = 110.0 + k as f32 * rh;
                    let box_ = D2D1_ROUNDED_RECT { rect: rect(x0, y, x0 + rw, y + rh - 4.0), radiusX: 8.0, radiusY: 8.0 };
                    let on = match rows.get(row) {
                        Some(Some(id)) => match g.mp {
                            "ban" => bans.contains(id),
                            "start2" => cur2.as_ref() == Some(id),
                            _ => cur.as_ref() == Some(id),
                        },
                        Some(None) => cur2.is_none(),
                        None => false,
                    };
                    unsafe {
                        let bg = if on { if g.mp == "ban" { (0.32, 0.1, 0.12) } else { (0.1, 0.26, 0.16) } } else { (0.10, 0.12, 0.18) };
                        br.SetColor(&color(bg.0, bg.1, bg.2, 0.95));
                        rt.FillRoundedRectangle(&box_, br);
                        let c = if row == g.sel { (1.0, 0.82, 0.25) } else { (0.3, 0.34, 0.42) };
                        br.SetColor(&color(c.0, c.1, c.2, 1.0));
                        rt.DrawRoundedRectangle(&box_, br, if row == g.sel { 3.0 } else { 1.0 }, None);
                    }
                    let txt = match rows.get(row) {
                        Some(Some(id)) => {
                            let m = d.mv(id);
                            let nm = m.map(|m| d.tr(&m.name, en).to_string()).unwrap_or_else(|| id.clone());
                            let ty = m.map(|m| sim::type_label(&m.typ, en)).unwrap_or_default();
                            let base = if g.mp == "start" && d.base_start(dex).as_ref() == Some(id) { l(" (de serie)", " (default)") } else { String::new() };
                            format!("{}{nm} · {ty}{base}", if on { if g.mp == "ban" { "✕ " } else { "✓ " } } else { "" })
                        }
                        Some(None) => format!("{}{}", if on { "✓ " } else { "" }, l("Al azar", "Random")),
                        None => l("Volver", "Back"),
                    };
                    self.txt(rt, br, &txt, &self.text_small, rect(x0 + 14.0, y + 7.0, x0 + rw, y + rh), white);
                }
                center(&self.text_small);
                hint(l("Arriba / abajo: elegir · Intro / A: marcar · Esc / B: volver", "Up / down: choose · Enter / A: select · Esc / B: back"));
                left(&self.text_small);
            }
            Scene::Play | Scene::Village | Scene::Account => {}
        }
    }
}

/// PNG → bitmap de Direct2D con alfa premultiplicado (WIC viene con Windows).
/// Colores de rareza (G.Rarity.TIERS).
const RAR_COL: [(f32, f32, f32); 4] = [(0.79, 0.82, 0.85), (0.35, 0.66, 1.0), (0.72, 0.48, 1.0), (1.0, 0.70, 0.25)];

fn load_png(wic: &IWICImagingFactory, rt: &ID2D1HwndRenderTarget, file: &Path) -> Result<ID2D1Bitmap> {
    unsafe {
        let dec = wic.CreateDecoderFromFilename(&HSTRING::from(file.as_os_str()), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?;
        let frame = dec.GetFrame(0)?;
        let conv = wic.CreateFormatConverter()?;
        conv.Initialize(&frame, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeMedianCut)?;
        rt.CreateBitmapFromWicBitmap(&conv, None)
    }
}

fn key(vk: u8) -> bool {
    unsafe { (GetAsyncKeyState(vk as i32) as u16 & 0x8000) != 0 }
}

/// Botones «mantenidos» de este fotograma; `Input` lleva sólo los recién pulsados.
#[derive(Clone, Copy, Default)]
struct Held {
    up: bool,
    down: bool,
    left: bool,
    right: bool,
    back: bool,
    pause: bool,
    confirm: bool,
    open: bool,
    slot: u8,
    prev: bool,
    next: bool,
    reroll: bool,
    discard: bool,
    mega: bool,
    shiny: bool,
}

/// Teclado (WASD y flechas) + mando XInput (stick izquierdo y cruceta), mezclados.
fn read_input(hwnd: HWND, prev: &mut Held) -> Input {
    let mut mv = V2::default();
    let mut h = Held::default();
    if unsafe { GetForegroundWindow() } == hwnd {
        if key(b'A') || key(VK_LEFT.0 as u8) {
            mv.x -= 1.0;
            h.left = true;
        }
        if key(b'D') || key(VK_RIGHT.0 as u8) {
            mv.x += 1.0;
            h.right = true;
        }
        if key(b'W') || key(VK_UP.0 as u8) {
            mv.y -= 1.0;
            h.up = true;
        }
        if key(b'S') || key(VK_DOWN.0 as u8) {
            mv.y += 1.0;
            h.down = true;
        }
        h.confirm |= key(VK_RETURN.0 as u8) || key(VK_SPACE.0 as u8);
        h.open |= key(b'F');
        h.back |= key(VK_ESCAPE.0 as u8) || key(VK_BACK.0 as u8);
        h.pause |= key(b'P');
        h.reroll |= key(b'R');
        h.discard |= key(b'X');
        h.mega |= key(b'Z');
        h.shiny |= key(b'C');
        for k in 0..4u8 {
            if key(b'1' + k) || key(VK_NUMPAD1.0 as u8 + k) {
                h.slot = k + 1;
            }
        }
        h.prev |= key(b'Q');
        h.next |= key(b'E') || key(VK_TAB.0 as u8);
    }
    for pad in 0..4 {
        let mut st = XINPUT_STATE::default();
        if unsafe { XInputGetState(pad, &mut st) } != 0 {
            continue;
        }
        let gp = st.Gamepad;
        let dz = |v: i16| {
            let f = v as f32 / 32767.0;
            if f.abs() < 0.24 { 0.0 } else { f }
        };
        mv.x += dz(gp.sThumbLX);
        mv.y -= dz(gp.sThumbLY);
        h.up |= gp.sThumbLY > 20000;
        h.down |= gp.sThumbLY < -20000;
        h.left |= gp.sThumbLX < -20000;
        h.right |= gp.sThumbLX > 20000;
        let b = gp.wButtons.0;
        if b & XINPUT_GAMEPAD_DPAD_LEFT.0 != 0 {
            mv.x -= 1.0;
            h.left = true;
        }
        if b & XINPUT_GAMEPAD_DPAD_RIGHT.0 != 0 {
            mv.x += 1.0;
            h.right = true;
        }
        if b & XINPUT_GAMEPAD_DPAD_UP.0 != 0 {
            mv.y -= 1.0;
            h.up = true;
        }
        if b & XINPUT_GAMEPAD_DPAD_DOWN.0 != 0 {
            mv.y += 1.0;
            h.down = true;
        }
        h.confirm |= b & XINPUT_GAMEPAD_A.0 != 0;
        h.pause |= b & XINPUT_GAMEPAD_START.0 != 0;
        h.back |= b & XINPUT_GAMEPAD_B.0 != 0;
        h.reroll |= b & XINPUT_GAMEPAD_Y.0 != 0;
        h.discard |= b & XINPUT_GAMEPAD_X.0 != 0;
        h.mega |= b & XINPUT_GAMEPAD_X.0 != 0;
        h.open |= b & (XINPUT_GAMEPAD_A.0 | XINPUT_GAMEPAD_X.0) != 0;
        // LB / RB (o LT / RT): ataque anterior / siguiente.
        h.prev |= b & XINPUT_GAMEPAD_LEFT_SHOULDER.0 != 0 || gp.bLeftTrigger > 120;
        h.next |= b & XINPUT_GAMEPAD_RIGHT_SHOULDER.0 != 0 || gp.bRightTrigger > 120;
    }
    let slot = if h.slot != prev.slot { h.slot } else { 0 };
    let cycle = (h.next && !prev.next) as i8 - (h.prev && !prev.prev) as i8;
    let input = Input { mv, up: h.up && !prev.up, down: h.down && !prev.down, confirm: h.confirm && !prev.confirm, open: h.open, slot, cycle, left: h.left && !prev.left, right: h.right && !prev.right, back: h.back && !prev.back, pause: h.pause && !prev.pause, reroll: h.reroll && !prev.reroll, discard: h.discard && !prev.discard, mega: h.mega && !prev.mega, shiny: h.shiny && !prev.shiny };
    *prev = h;
    input
}

pub fn run() -> Result<()> {
    let root = meta::find_root().ok_or_else(|| Error::new(E_FAIL, "No encuentro la carpeta del juego (assets/pokemon y js/data). Abre el .exe desde el repositorio."))?;
    let meta_src = std::fs::read_to_string(root.join("js/data/sprites-meta.js")).map_err(|e| Error::new(E_FAIL, e.to_string()))?;
    let datos = Datos::load(&root.join("nativo/datos/juego.json")).map_err(|e| Error::new(E_FAIL, e))?;

    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        // Píxeles reales (sin esto, con la pantalla al 125-150 % Windows estira la imagen y la ve borrosa).
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        // Ventana 16:9 que quepa en el escritorio (sin la barra de tareas), centrada: el 85 % del sitio libre.
        let mut work = RECT::default();
        let _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut work as *mut RECT as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
        let (ww, wh) = ((work.right - work.left).max(640), (work.bottom - work.top).max(360));
        let style = WS_OVERLAPPEDWINDOW | WS_VISIBLE;
        let mut ch = (wh as f32 * 0.85) as i32;
        let mut cw = ch * 16 / 9;
        if cw > (ww as f32 * 0.85) as i32 {
            cw = (ww as f32 * 0.85) as i32;
            ch = cw * 9 / 16;
        }
        let mut outer = RECT { left: 0, top: 0, right: cw, bottom: ch };
        let _ = AdjustWindowRectEx(&mut outer, style, false, WINDOW_EX_STYLE::default());
        let (ow, oh) = ((outer.right - outer.left).min(ww), (outer.bottom - outer.top).min(wh));
        let (ox, oy) = (work.left + (ww - ow) / 2, work.top + (wh - oh) / 2);
        let instance = GetModuleHandleW(None)?;
        let class = w!("PokeSurvivorNativo");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: instance.into(),
            lpszClassName: class,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 {
            return Err(Error::from_thread());
        }
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            class,
            w!("PokéSurvivor nativo (prototipo)"),
            style,
            ox,
            oy,
            ow,
            oh,
            None,
            None,
            Some(instance.into()),
            None,
        )?;

        let d2d: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
        let text = dw.CreateTextFormat(w!("Segoe UI"), None, DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, 16.0, w!("es-es"))?;
        let text_small = dw.CreateTextFormat(w!("Segoe UI"), None, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, 14.0, w!("es-es"))?;
        let text_big = dw.CreateTextFormat(w!("Segoe UI"), None, DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, 32.0, w!("es-es"))?;
        text_big.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;

        let en = std::env::args().any(|a| a == "--en") || (!std::env::args().any(|a| a == "--es") && GetUserDefaultUILanguage() & 0xff == 0x09);
        let mut app = App { hwnd, d2d, wic, text, text_big, text_small, en, gpu: None, tiles: None, sprites: HashMap::new(), root, meta_src, perf: std::env::args().any(|a| a == "--perf").then_some([0.0; 6]) };
        // Todas las hojas de la horda y los jefes, ya al empezar (cargarlas al salir cada uno daba tirones).
        app.make_gpu()?;
        // Tu línea entera (empiezas en la primera fase y evolucionas en partida).
        // Las líneas enteras de los que se pueden elegir (empiezas en la primera fase y evolucionas en partida).
        for &s in &datos.starters {
            for dex in datos.evo_family(s) {
                app.ensure_sprite(dex);
            }
        }
        for dex in datos.cast.iter().flat_map(|t| t.list.iter().flat_map(|f| [f.dex, f.minion]).filter(|&d| d > 0)).chain(datos.bosses.iter().map(|b| b.foe.dex)) {
            app.ensure_sprite(dex);
        }
        // Para probar: `--prueba` (no le entra daño), `--jefe`, `--grieta`, `--sentencia`, `--encuentro tipo`, `--ataques id1,id2` (hasta 4),
        // `--habilidad id` y `--pokemon N`. Con cualquiera de ellos se empieza a jugar ya (sin elegir), con Pikachu si no se dice otro.
        let args: Vec<String> = std::env::args().collect();
        let after = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1).cloned());
        let flags = menu::Flags {
            god: args.iter().any(|a| a == "--prueba"),
            boss_now: args.iter().any(|a| a == "--jefe"),
            rift: args.iter().any(|a| a == "--grieta"),
            enc: args.iter().any(|a| a == "--encuentro").then(|| after("--encuentro").unwrap_or_else(|| "tienda".into())),
            judge: args.iter().any(|a| a == "--sentencia"),
            moves: after("--ataques").map(|l| l.split(',').map(|x| x.trim().to_string()).collect()).unwrap_or_default(),
            ability: after("--habilidad"),
            mega: args.iter().any(|a| a == "--mega"),
            // Paul eligió sin aldea (12-12): se abre en elegir; la aldea 2D sólo con --aldea.
            village: args.iter().any(|a| a == "--aldea"),
        };
        let direct = flags.mega || flags.ability.is_some() || flags.judge || flags.god || flags.boss_now || flags.rift || flags.enc.is_some() || !flags.moves.is_empty();
        let start = after("--pokemon").and_then(|x| x.parse().ok()).or(direct.then_some(25));
        if let Some(d) = start {
            for dex in datos.evo_family(d) {
                app.ensure_sprite(dex);
            }
        }
        // Partida y ajustes en %APPDATA%\PokeSurvivor (la primera vez, el idioma de Windows).
        let dir = crate::guardado::dir();
        let first = !dir.join("ajustes.json").exists();
        let mut game = Game::new(Rc::new(datos), 1, flags, start, Some(dir));
        if first {
            game.set.en = app.en;
        }
        app.en = game.set.en;
        // Sonido (fase 3): si no hay salida de audio, se juega sin él.
        let audio = crate::audio_win::Audio::start(game.datos.music.clone());
        if let Some(au) = &audio {
            au.send(game.vol_cmd());
        }
        let mut track: Option<String> = None;
        let mut roll_seen = std::ptr::null::<Datos>();
        let mut held = Held::default();
        let mut acc = 0.0f32;
        let mut last = Instant::now();
        let (mut fps, mut fps_n, mut fps_t) = (0.0f32, 0u32, Instant::now());
        let mut msg = MSG::default();
        loop {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT {
                    return Ok(());
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            // Paso fijo de 1/60 s; como mucho 5 pasos por fotograma para no espiralizar.
            let now = Instant::now();
            acc = (acc + (now - last).as_secs_f32()).min(sim::DT * 5.0);
            last = now;
            // Lo recién pulsado vale para un solo paso (si no, una carta se elegiría dos veces).
            let mut input = read_input(hwnd, &mut held);
            let ts = Instant::now();
            while acc >= sim::DT {
                game.step(input);
                input.up = false;
                input.down = false;
                input.confirm = false;
                input.left = false;
                input.right = false;
                input.back = false;
                input.pause = false;
                input.slot = 0;
                input.cycle = 0;
                input.reroll = false;
                input.discard = false;
                input.mega = false;
                input.shiny = false;
                acc -= sim::DT;
            }
            if let Some(p) = app.perf.as_mut() {
                p[0] += ts.elapsed().as_secs_f64() * 1e3;
            }
            app.en = game.set.en;
            // Partida nueva: su elenco y sus jefes, ya cargados (si no, tirones al salir cada uno).
            let cur = Rc::as_ptr(&game.world.datos);
            if cur != roll_seen {
                roll_seen = cur;
                let d = game.world.datos.clone();
                for dex in d.cast.iter().flat_map(|t| t.list.iter().flat_map(|f| [f.dex, f.minion]).filter(|&x| x > 0)).chain(d.bosses.iter().map(|b| b.foe.dex)).chain(game.world.waves.swarm) {
                    app.ensure_sprite(dex);
                }
            }
            if let Some(au) = &audio {
                for c in game.cmds.drain(..) {
                    au.send(c);
                }
                for x in game.world.sounds.drain(..) {
                    au.send(crate::audio::Cmd::Sfx(x));
                }
                let want = game.music();
                if want != track {
                    track = want.clone();
                    au.send(crate::audio::Cmd::Music(want));
                }
            } else {
                game.cmds.clear();
                game.world.sounds.clear();
            }
            app.draw(&game, fps)?; // EndDraw espera al vsync
            fps_n += 1;
            let el = fps_t.elapsed().as_secs_f32();
            if el >= 0.5 {
                if let Some(p) = app.perf.as_mut() {
                    let n = p[5].max(1.0);
                    eprintln!("fps {:.0} · ms por fotograma: paso {:.2} suelo {:.2} mundo {:.2} menú {:.2} EndDraw {:.2} · enemigos {} · escena {:?}", fps_n as f32 / el, p[0] / n, p[1] / n, p[2] / n, p[3] / n, p[4] / n, game.world.enemies.len(), game.scene);
                    *p = [0.0; 6];
                }
                fps = fps_n as f32 / el;
                fps_n = 0;
                fps_t = Instant::now();
            }
        }
    }
}

/// Nombre, aviso y color de cada clima (weather.js KINDS).
fn wx_text(k: &str) -> (&'static str, &'static str, &'static str, &'static str, (f32, f32, f32)) {
    match k {
        "sun" => ("Sol abrasador", "Harsh sun", "el Fuego se potencia y el Agua se debilita", "Fire gets stronger and Water weaker", (1.0, 0.8, 0.24)),
        "rain" => ("Lluvia", "Rain", "el Agua se potencia y el Fuego se debilita", "Water gets stronger and Fire weaker", (0.5, 0.72, 1.0)),
        "sand" => ("Tormenta de arena", "Sandstorm", "Roca, Tierra y Acero se potencian; el resto sufre", "Rock, Ground and Steel get stronger; the rest suffer", (0.88, 0.75, 0.45)),
        "snow" => ("Nevada", "Snow", "el Hielo se potencia; el resto sufre y va más lento", "Ice gets stronger; the rest suffer and slow down", (0.85, 0.95, 1.0)),
        _ => ("Niebla", "Fog", "Fantasma, Hada y Psíquico se potencian", "Ghost, Fairy and Psychic get stronger", (0.79, 0.81, 0.86)),
    }
}
