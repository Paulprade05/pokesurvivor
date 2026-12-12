//! Salida del sonido en Windows (fase 3): XAudio2, que viene con Windows (xaudio2_8.dll, nada que instalar).
//! Un hilo propio lleva el mezclador (`audio::Mixer`) y le pasa a XAudio2 trozos de ~21 ms.
//! El juego sólo manda órdenes (`audio::Cmd`) por un canal; si no hay tarjeta de sonido, no suena y ya.

use crate::audio::{Cmd, Mixer, SR};
use serde_json::Value;
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::time::Duration;
use windows::core::PCWSTR;
use windows::Win32::Media::Audio::XAudio2::*;
use windows::Win32::Media::Audio::{AudioCategory_GameEffects, WAVEFORMATEX};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

/// Cuadros por trozo (1024 a 48 kHz ≈ 21 ms) y trozos en cola (≈ 64 ms por delante: aguanta un Sleep de Windows de 16 ms).
const FRAMES: usize = 1024;
const QUEUED: u32 = 3;
const RING: usize = QUEUED as usize + 2;

pub struct Audio {
    tx: Sender<Cmd>,
}

impl Audio {
    /// Arranca el hilo del sonido. `None` si Windows no tiene salida de audio.
    pub fn start(music: Value) -> Option<Audio> {
        let (tx, rx) = channel();
        let (ok_tx, ok_rx) = channel();
        std::thread::Builder::new()
            .name("sonido".into())
            .spawn(move || {
                // XAudio2 y sus voces viven en este hilo.
                let out = unsafe { open() };
                let _ = ok_tx.send(out.is_ok());
                if let Ok((x, src)) = out {
                    pump(&x, &src, Mixer::new(&music), rx);
                }
            })
            .ok()?;
        ok_rx.recv().ok()?.then_some(Audio { tx })
    }

    pub fn send(&self, c: Cmd) {
        let _ = self.tx.send(c);
    }
}

unsafe fn open() -> windows::core::Result<(IXAudio2, IXAudio2SourceVoice)> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let mut x: Option<IXAudio2> = None;
        XAudio2CreateWithVersionInfo(&mut x, 0, XAUDIO2_DEFAULT_PROCESSOR, 0x0A00_0000)?; // NTDDI_WIN10
        let x = x.ok_or_else(windows::core::Error::empty)?;
        let mut master: Option<IXAudio2MasteringVoice> = None;
        x.CreateMasteringVoice(&mut master, 2, SR, 0, PCWSTR::null(), None, AudioCategory_GameEffects)?;
        // La voz maestra tiene que seguir viva: XAudio2 la guarda; la soltamos sin destruirla.
        std::mem::forget(master);
        let fmt = WAVEFORMATEX {
            wFormatTag: 3, // WAVE_FORMAT_IEEE_FLOAT
            nChannels: 2,
            nSamplesPerSec: SR,
            nAvgBytesPerSec: SR * 8,
            nBlockAlign: 8,
            wBitsPerSample: 32,
            cbSize: 0,
        };
        let mut src: Option<IXAudio2SourceVoice> = None;
        x.CreateSourceVoice(&mut src, &fmt, 0, 2.0, None, None, None)?;
        let src = src.ok_or_else(windows::core::Error::empty)?;
        src.Start(0, 0)?;
        Ok((x, src))
    }
}

/// Bucle del hilo: atiende órdenes y mantiene la cola llena.
fn pump(_x: &IXAudio2, src: &IXAudio2SourceVoice, mut mix: Mixer, rx: Receiver<Cmd>) {
    let mut ring = vec![vec![0f32; FRAMES * 2]; RING];
    let mut k = 0;
    loop {
        loop {
            match rx.try_recv() {
                Ok(c) => mix.cmd(c),
                Err(TryRecvError::Empty) => break,
                // Se cerró la ventana.
                Err(TryRecvError::Disconnected) => return,
            }
        }
        let mut st = XAUDIO2_VOICE_STATE::default();
        unsafe { src.GetState(&mut st, 0) };
        if st.BuffersQueued >= QUEUED {
            std::thread::sleep(Duration::from_millis(4));
            continue;
        }
        let buf = &mut ring[k];
        mix.render(buf);
        let xb = XAUDIO2_BUFFER { AudioBytes: (buf.len() * 4) as u32, pAudioData: buf.as_ptr() as *const u8, ..Default::default() };
        if unsafe { src.SubmitSourceBuffer(&xb, None) }.is_err() {
            return;
        }
        k = (k + 1) % RING;
    }
}
