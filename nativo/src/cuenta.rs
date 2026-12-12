//! Pantalla «Cuenta» (desde Ajustes) y cuándo se sincroniza con la nube (nube.rs).
//! - Al abrir el juego con la sesión guardada: baja, junta y sube.
//! - Al acabar cada partida: sube (como mucho cada 25 s: la nube no deja guardar dos veces en 20 s).
//! - Al cerrar el juego: sube y espera unos segundos.
//! La contraseña no se guarda nunca: sólo el token que da Firebase para renovar la sesión (nube.json).

use crate::guardado::{now_ms, Save};
use crate::menu::{Game, Scene};
use crate::nube::{self, Cloud, Done, Job, Sess};
use serde_json::Value;

/// Hueco mínimo entre subidas (las reglas piden 20 s).
const GAP: u64 = 25_000;

impl Game {
    /// Arranca la nube (win.rs, con la red de Windows). Sin clave no hace nada.
    pub fn cloud_init(&mut self, net: Box<dyn nube::Net>) {
        let Some(key) = nube::key() else { return };
        let dev_file = self.dir.as_ref().map(|d| d.join("aparato.txt"));
        let mut dev = dev_file.as_ref().and_then(|f| std::fs::read_to_string(f).ok()).map(|s| s.trim().to_string()).unwrap_or_default();
        if dev.len() < 6 || !dev.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()) {
            dev = nube::new_dev(now_ms() ^ (std::process::id() as u64) << 20);
            if let Some(f) = &dev_file {
                let _ = std::fs::write(f, &dev);
            }
        }
        self.dev = dev.clone();
        let mut c = Cloud::new(net, key, dev);
        c.sess = self.sess_file().and_then(|f| std::fs::read_to_string(f).ok()).and_then(|t| serde_json::from_str::<Value>(&t).ok()).and_then(|v| Sess::from_json(&v));
        self.cloud = Some(c);
        self.cloud_due = 1;
    }

    fn sess_file(&self) -> Option<std::path::PathBuf> {
        self.dir.as_ref().map(|d| d.join("nube.json"))
    }

    fn keep_sess(&self) {
        let (Some(f), Some(c)) = (self.sess_file(), &self.cloud) else { return };
        match &c.sess {
            Some(s) => {
                let _ = std::fs::write(f, s.to_json().to_string());
            }
            None => {
                let _ = std::fs::remove_file(f);
            }
        }
    }

    /// ¿Con sesión?
    pub fn signed_in(&self) -> Option<&str> {
        self.cloud.as_ref().and_then(|c| c.sess.as_ref()).map(|s| s.email.as_str())
    }

    /// Que suba en cuanto se pueda.
    pub fn cloud_soon(&mut self) {
        if self.signed_in().is_some() {
            self.cloud_due = now_ms();
        }
    }

    /// Recoge lo que haya acabado y lanza la subida que toque (cada medio segundo, desde step).
    pub fn cloud_tick(&mut self) {
        let Some(c) = self.cloud.as_mut() else { return };
        if let Some(d) = c.poll() {
            self.cloud_done(d);
        }
        let Some(c) = self.cloud.as_mut() else { return };
        let now = now_ms();
        // En partida no se sube (la partida se guarda al acabar).
        if self.cloud_due > 0 && now >= self.cloud_due && !c.busy && c.sess.is_some() && !matches!(self.scene, Scene::Play | Scene::Pause) {
            if now < c.last_ok + GAP {
                self.cloud_due = c.last_ok + GAP;
                return;
            }
            self.cloud_due = 0;
            c.send(Job::Sync(self.save.0.clone()));
        }
    }

    fn cloud_done(&mut self, d: Done) {
        let Some(c) = self.cloud.as_mut() else { return };
        match d {
            Done::Login(Ok(s)) => {
                c.sess = Some(s);
                c.msg = Some(("Dentro. Juntando con tu partida de la nube…".into(), "Signed in. Merging with your cloud save…".into(), false));
                self.acc_pass.clear();
                self.keep_sess();
                self.cloud_due = 1;
                if self.scene == Scene::Account {
                    self.sel = 0;
                }
            }
            Done::Login(Err(e)) => {
                let (es, en) = nube::err_text(&e);
                c.msg = Some((es, en, true));
            }
            Done::Sync(Ok(v), s) => {
                // Lo que haya cambiado aquí mientras tanto también cuenta (la libreta lo suma bien).
                let mut mine = self.save.0.clone();
                nube::fold(&mut mine, &self.dev);
                let mut r = nube::merge(Some(&mine), Some(&v)).unwrap_or(v);
                nube::fold(&mut r, &self.dev);
                self.save = Save::migrate(r);
                if let Some(d) = &self.dir {
                    let _ = self.save.store(&d.join("partida.json"));
                }
                c.sess = Some(s);
                c.last_ok = now_ms();
                c.msg = Some(("Partida sincronizada con la nube.".into(), "Save synced with the cloud.".into(), false));
                self.keep_sess();
            }
            Done::Sync(Err(e), s) => {
                let gone = e.starts_with("TOKEN_EXPIRED") || e.starts_with("INVALID_REFRESH_TOKEN") || e.starts_with("USER_NOT_FOUND") || e.starts_with("USER_DISABLED");
                if gone {
                    c.sess = None;
                } else {
                    c.sess = Some(s);
                    // Se reintenta en un minuto.
                    self.cloud_due = now_ms() + 60_000;
                }
                let (es, en) = nube::err_text(&e);
                c.msg = Some((es, en, true));
                self.keep_sess();
            }
        }
    }

    /// Al cerrar: subir y esperar un poco (como el flush de la web).
    pub fn cloud_quit(&mut self) {
        let Some(c) = self.cloud.as_mut() else { return };
        if let Some(d) = c.wait(8000) {
            self.cloud_done(d);
        }
        let Some(c) = self.cloud.as_mut() else { return };
        if c.sess.is_some() && c.send(Job::Sync(self.save.0.clone())) {
            if let Some(d) = c.wait(8000) {
                self.cloud_done(d);
            }
        }
    }

    /// ¿Se está escribiendo en un campo? (win.rs no lee entonces las letras como teclas del juego.)
    pub fn typing(&self) -> bool {
        self.scene == Scene::Account && self.signed_in().is_none() && self.cloud.is_some() && self.sel < 2
    }

    /// Letras escritas (WM_CHAR): al campo marcado. '\u{8}' borra.
    pub fn type_text(&mut self, cs: &[char]) {
        if !self.typing() {
            return;
        }
        let f = if self.sel == 0 { &mut self.acc_email } else { &mut self.acc_pass };
        for &ch in cs {
            if ch == '\u{8}' {
                f.pop();
            } else if !ch.is_control() && f.chars().count() < 80 {
                f.push(ch);
            }
        }
    }

    /// Filas de Cuenta: sin entrar, correo · contraseña · Entrar · Volver; dentro, Sincronizar · Salir · Volver.
    pub fn acc_rows(&self) -> usize {
        if self.cloud.is_none() {
            1
        } else if self.signed_in().is_some() {
            3
        } else {
            4
        }
    }

    pub(crate) fn acc_step(&mut self, i: crate::sim::Input) {
        let n = self.acc_rows();
        let leave = |g: &mut Game| {
            g.scene = Scene::Settings;
            g.sel = 4;
            g.sfx("back");
        };
        // Esc / B sale (escribiendo, Retroceso no cuenta como volver: borra, por type_text).
        if i.back || i.pause {
            leave(self);
            return;
        }
        let old = self.sel;
        if i.up {
            self.sel = (self.sel + n - 1) % n;
        }
        if i.down || (i.cycle > 0 && self.typing()) {
            self.sel = (self.sel + 1) % n;
        }
        if self.sel != old {
            self.sfx("hover");
        }
        if !i.confirm {
            return;
        }
        if self.sel + 1 == n {
            leave(self);
            return;
        }
        let signed = self.signed_in().is_some();
        let Some(c) = self.cloud.as_mut() else { return };
        if c.busy {
            return;
        }
        match (signed, self.sel) {
            (false, 0) => self.sel = 1,
            (false, 1) | (false, 2) => {
                let e = self.acc_email.trim().to_string();
                if !e.contains('@') || self.acc_pass.is_empty() {
                    c.msg = Some(("Escribe tu correo y tu contraseña.".into(), "Type your email and password.".into(), true));
                    return;
                }
                c.msg = Some(("Entrando…".into(), "Signing in…".into(), false));
                c.send(Job::Login(e, self.acc_pass.clone()));
                self.sfx("confirm");
            }
            (true, 0) => {
                c.last_ok = 0;
                c.msg = Some(("Sincronizando…".into(), "Syncing…".into(), false));
                self.cloud_due = 1;
                self.sfx("confirm");
                self.cloud_tick();
            }
            (true, 1) => {
                c.sess = None;
                c.msg = Some(("Has salido. La partida sigue en este PC.".into(), "Signed out. Your save stays on this PC.".into(), false));
                self.keep_sess();
                self.sel = 0;
                self.sfx("back");
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::Input;

    #[test]
    fn ajustes_lleva_a_cuenta_y_vuelve() {
        let d = std::rc::Rc::new(crate::datos::real());
        let mut g = Game::new(d, 1, Default::default(), None, None);
        g.scene = Scene::Settings;
        g.sel = 4;
        g.step(Input { confirm: true, ..Default::default() });
        assert_eq!(g.scene, Scene::Account);
        // Sin clave (las pruebas) sólo hay «Volver».
        assert_eq!(g.acc_rows(), 1);
        assert!(!g.typing());
        g.step(Input { confirm: true, ..Default::default() });
        assert_eq!(g.scene, Scene::Settings);
    }

    #[test]
    fn escribir_en_los_campos() {
        let d = std::rc::Rc::new(crate::datos::real());
        let mut g = Game::new(d, 1, Default::default(), None, None);
        struct No;
        impl nube::Net for No {
            fn req(&mut self, _: &str, _: &str, _: &[(&str, &str)], _: &str) -> Result<(u16, String), String> {
                Err("net".into())
            }
        }
        g.cloud = Some(Cloud::new(Box::new(No), "k", "wpc".into()));
        g.scene = Scene::Account;
        g.sel = 0;
        assert!(g.typing());
        g.type_text(&['a', '@', 'b', 'x', '\u{8}']);
        assert_eq!(g.acc_email, "a@b");
        g.sel = 1;
        g.type_text(&['p', 'w']);
        assert_eq!(g.acc_pass, "pw");
        assert_eq!(g.acc_rows(), 4);
    }
}
