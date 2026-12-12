//! PokéSurvivor nativo para Windows — prototipo del bloque 10.
//! Sin navegador ni WebView2: ventana Win32, dibujo con Direct2D, mando con XInput.
//! La simulación (`sim`) y los datos (`meta`) no dependen de Windows.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

// Ataques, jefes, tipos y textos se leen ya; los usa la fase 2 (combate).
#[cfg_attr(not(windows), allow(dead_code))]
mod audio;
#[cfg(windows)]
mod audio_win;
#[allow(dead_code)] // (la nube aún no está conectada en win.rs)
mod cuenta;
#[allow(dead_code)]
mod datos;
mod director;
mod gacha;
mod guardado;
mod map;
mod menu;
mod mejoras;
mod meta;
mod modos;
mod mons;
#[allow(dead_code)]
mod nube;
#[cfg(windows)]
#[allow(dead_code)]
mod nube_win;
mod progreso;
mod tienda;
mod village;
mod sim;
#[cfg(windows)]
mod win;

#[cfg(windows)]
fn main() {
    if let Err(e) = win::run() {
        eprintln!("PokéSurvivor nativo: {e}");
        std::process::exit(1);
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("El prototipo nativo sólo abre ventana en Windows. Aquí: cargo test");
}
