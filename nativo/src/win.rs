//! Capa de Windows: ventana Win32, Direct2D (dibujo por GPU), WIC (cargar PNG),
//! DirectWrite (texto) y XInput (mando). Todo del crate `windows`, que ya usa desktop-rust.

use crate::datos::Datos;
use crate::meta::{self, Anim};
use std::collections::HashMap;
use crate::sim::{self, Input, V2, World};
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
    gpu: Option<Gpu>,
    /// Por número de Pokédex; se cargan la primera vez que salen.
    sprites: HashMap<u32, Sprite>,
    root: PathBuf,
    meta_src: String,
}

fn color(r: f32, g: f32, b: f32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r, g, b, a }
}

fn rect(l: f32, t: f32, r: f32, b: f32) -> D2D_RECT_F {
    D2D_RECT_F { left: l, top: t, right: r, bottom: b }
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
            let brush = rt.CreateSolidColorBrush(&color(1.0, 1.0, 1.0, 1.0), None)?;
            for s in self.sprites.values_mut() {
                s.bmp = load_png(&self.wic, &rt, &s.file).ok();
            }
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
        let file = self.root.join(format!("assets/pokemon/{dex}/Walk.png"));
        let bmp = self.gpu.as_ref().and_then(|g| load_png(&self.wic, &g.rt, &file).ok());
        let anim = meta::parse_anim(&self.meta_src, dex, "Walk").unwrap_or(fallback);
        self.sprites.insert(dex, Sprite { file, anim, bmp });
    }

    fn draw(&mut self, w: &World, fps: f32) -> Result<()> {
        if self.gpu.is_none() {
            self.make_gpu()?;
        }
        if RESIZED.swap(false, Ordering::Relaxed) {
            let (cw, ch) = self.client_size();
            if let Some(g) = &self.gpu {
                unsafe { g.rt.Resize(&D2D_SIZE_U { width: cw, height: ch })? };
            }
        }
        self.ensure_sprite(w.player.dex);
        for e in &w.enemies {
            self.ensure_sprite(e.dex);
        }
        let (cw, ch) = self.client_size();
        let (cw, ch) = (cw as f32, ch as f32);
        // Zoom entero como la web: los píxeles del sprite se ven nítidos.
        let zoom = (ch / 300.0).floor().max(1.0);
        let cam = w.player.pos;
        let to_screen = |p: V2| V2::new((p.x - cam.x) * zoom + cw / 2.0, (p.y - cam.y) * zoom + ch / 2.0);

        let g = self.gpu.as_ref().unwrap();
        let rt = &g.rt;
        let br = &g.brush;
        let frame60 = (w.time * 60.0) as u32;
        unsafe {
            rt.BeginDraw();
            rt.Clear(Some(&color(0.33, 0.55, 0.30, 1.0)));

            // Suelo: cuadros de 32 px (en el juego real, los tilesets de PMD).
            let tile = 32.0 * zoom;
            let ox = (-(cam.x * zoom) + cw / 2.0).rem_euclid(tile * 2.0) - tile * 2.0;
            let oy = (-(cam.y * zoom) + ch / 2.0).rem_euclid(tile * 2.0) - tile * 2.0;
            br.SetColor(&color(0.30, 0.51, 0.27, 1.0));
            let mut y = oy;
            let mut row = 0;
            while y < ch {
                let mut x = ox + if row % 2 == 0 { 0.0 } else { tile };
                while x < cw {
                    rt.FillRectangle(&rect(x, y, x + tile, y + tile), br);
                    x += tile * 2.0;
                }
                y += tile;
                row += 1;
            }

            // Gemas.
            br.SetColor(&color(0.45, 0.85, 1.0, 1.0));
            for gm in &w.gems {
                let s = to_screen(gm.pos);
                let r = 3.0 * zoom;
                rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rect(s.x - r, s.y - r, s.x + r, s.y + r), radiusX: r * 0.4, radiusY: r * 0.4 }, br);
            }

            // Pokémon, de arriba abajo para que el de delante tape al de detrás.
            let mut order: Vec<(f32, u32, V2, V2, bool, f32)> = w
                .enemies
                .iter()
                .map(|e| (e.pos.y, e.dex, e.pos, e.face, true, e.flash))
                .collect();
            order.push((w.player.pos.y, w.player.dex, w.player.pos, w.player.face, w.player.moving, w.player.hurt));
            order.sort_by(|a, b| a.0.total_cmp(&b.0));
            for (_, si, pos, face, moving, flash) in order {
                let s = to_screen(pos);
                // Sombra.
                br.SetColor(&color(0.0, 0.0, 0.0, 0.25));
                rt.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT { rect: rect(s.x - 9.0 * zoom, s.y - 3.0 * zoom, s.x + 9.0 * zoom, s.y + 3.0 * zoom), radiusX: 9.0 * zoom, radiusY: 3.0 * zoom },
                    br,
                );
                let sp = &self.sprites[&si];
                let a = sp.anim;
                if let Some(bmp) = &sp.bmp {
                    let f = if moving { (frame60 / a.dur.max(1)) % a.frames } else { 0 };
                    let r = meta::row_for(face.x, face.y).min(a.rows - 1);
                    let src = rect((f * a.w) as f32, (r * a.h) as f32, ((f + 1) * a.w) as f32, ((r + 1) * a.h) as f32);
                    let dx = s.x - a.ax * zoom;
                    let dy = s.y - a.ay * zoom;
                    let dst = rect(dx, dy, dx + a.w as f32 * zoom, dy + a.h as f32 * zoom);
                    let op = if flash > 0.0 && (frame60 / 3) % 2 == 0 { 0.45 } else { 1.0 };
                    rt.DrawBitmap(bmp, Some(&dst), op, D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR, Some(&src));
                } else {
                    br.SetColor(&if si == w.player.dex { color(1.0, 0.85, 0.2, 1.0) } else { color(0.6, 0.4, 0.7, 1.0) });
                    let r = 10.0 * zoom;
                    rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rect(s.x - r, s.y - 2.0 * r, s.x + r, s.y), radiusX: r, radiusY: r }, br);
                }
            }

            // Disparos.
            br.SetColor(&color(1.0, 0.95, 0.4, 1.0));
            for sh in &w.shots {
                let s = to_screen(sh.pos);
                let r = sim::SHOT_R * zoom * 0.7;
                let lift = 12.0 * zoom;
                rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rect(s.x - r, s.y - lift - r, s.x + r, s.y - lift + r), radiusX: r, radiusY: r }, br);
            }

            // Interfaz: vida, experiencia, tiempo, FPS.
            let p = &w.player;
            br.SetColor(&color(0.0, 0.0, 0.0, 0.55));
            rt.FillRectangle(&rect(16.0, 16.0, 336.0, 70.0), br);
            br.SetColor(&color(0.85, 0.2, 0.25, 1.0));
            rt.FillRectangle(&rect(24.0, 24.0, 24.0 + 304.0 * (p.hp / p.hp_max), 38.0), br);
            br.SetColor(&color(0.35, 0.75, 1.0, 1.0));
            let xpk = p.xp / sim::xp_to_next(p.level);
            rt.FillRectangle(&rect(24.0, 42.0, 24.0 + 304.0 * xpk, 48.0), br);
            br.SetColor(&color(1.0, 1.0, 1.0, 1.0));
            let secs = w.time as u32;
            let hud = format!(
                "Nv {}   {:02}:{:02}   KO {}   Enemigos {}   {:.0} FPS",
                p.level,
                secs / 60,
                secs % 60,
                w.kills,
                w.enemies.len(),
                fps
            );
            rt.DrawText(&wide(&hud), &self.text, &rect(24.0, 50.0, 900.0, 76.0), br, D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
            if w.over {
                br.SetColor(&color(0.0, 0.0, 0.0, 0.6));
                rt.FillRectangle(&rect(0.0, 0.0, cw, ch), br);
                br.SetColor(&color(1.0, 1.0, 1.0, 1.0));
                let t = format!("Fin de la partida · {} KO en {:02}:{:02}\nIntro / Start para otra", w.kills, secs / 60, secs % 60);
                rt.DrawText(&wide(&t), &self.text_big, &rect(0.0, ch / 2.0 - 60.0, cw, ch / 2.0 + 60.0), br, D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
            }

            if let Err(e) = rt.EndDraw(None, None) {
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

/// PNG → bitmap de Direct2D con alfa premultiplicado (WIC viene con Windows).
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

/// Teclado (WASD y flechas) + mando XInput (stick izquierdo y cruceta), mezclados.
fn read_input(hwnd: HWND) -> Input {
    let mut mv = V2::default();
    let mut restart = false;
    if unsafe { GetForegroundWindow() } == hwnd {
        if key(b'A') || key(VK_LEFT.0 as u8) {
            mv.x -= 1.0;
        }
        if key(b'D') || key(VK_RIGHT.0 as u8) {
            mv.x += 1.0;
        }
        if key(b'W') || key(VK_UP.0 as u8) {
            mv.y -= 1.0;
        }
        if key(b'S') || key(VK_DOWN.0 as u8) {
            mv.y += 1.0;
        }
        restart |= key(VK_RETURN.0 as u8);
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
        let b = gp.wButtons.0;
        if b & XINPUT_GAMEPAD_DPAD_LEFT.0 != 0 {
            mv.x -= 1.0;
        }
        if b & XINPUT_GAMEPAD_DPAD_RIGHT.0 != 0 {
            mv.x += 1.0;
        }
        if b & XINPUT_GAMEPAD_DPAD_UP.0 != 0 {
            mv.y -= 1.0;
        }
        if b & XINPUT_GAMEPAD_DPAD_DOWN.0 != 0 {
            mv.y += 1.0;
        }
        restart |= b & (XINPUT_GAMEPAD_START.0 | XINPUT_GAMEPAD_A.0) != 0;
    }
    Input { mv, restart }
}

pub fn run() -> Result<()> {
    let root = meta::find_root().ok_or_else(|| Error::new(E_FAIL, "No encuentro la carpeta del juego (assets/pokemon y js/data). Abre el .exe desde el repositorio."))?;
    let meta_src = std::fs::read_to_string(root.join("js/data/sprites-meta.js")).map_err(|e| Error::new(E_FAIL, e.to_string()))?;
    let datos = Datos::load(&root.join("nativo/datos/juego.json")).map_err(|e| Error::new(E_FAIL, e))?;
    // Pikachu de momento; elegir Pokémon llega con los menús (fase 4).
    const START: u32 = 25;

    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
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
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            1280,
            720,
            None,
            None,
            Some(instance.into()),
            None,
        )?;

        let d2d: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
        let text = dw.CreateTextFormat(w!("Segoe UI"), None, DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, 16.0, w!("es-es"))?;
        let text_big = dw.CreateTextFormat(w!("Segoe UI"), None, DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, 32.0, w!("es-es"))?;
        text_big.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;

        let mut app = App { hwnd, d2d, wic, text, text_big, gpu: None, sprites: HashMap::new(), root, meta_src };
        let mut world = World::new(1, &datos, START);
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
            let input = read_input(hwnd);
            while acc >= sim::DT {
                world.step(input);
                acc -= sim::DT;
            }
            app.draw(&world, fps)?; // EndDraw espera al vsync
            fps_n += 1;
            let el = fps_t.elapsed().as_secs_f32();
            if el >= 0.5 {
                fps = fps_n as f32 / el;
                fps_n = 0;
                fps_t = Instant::now();
            }
        }
    }
}
