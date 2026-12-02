// Actualizar sólo lo que cambia (28-11-2026). Pedido del dueño: «que en la aplicación de Windows se pueda
// autoactualizar el juego sin tener que ir a GitHub y volver a instalar todo desde cero».
//
// Cada release (workflow «Versión para Windows», manifiesto.cjs) trae PokeSurvivor-Archivos.json: todos los
// archivos de la app (PokeSurvivor.exe y www/…) con su SHA-256 y su tamaño, y el commit del que sale el juego.
// La app:
//   1. baja esa lista de la release oficial y comprueba su SHA-256 con el que da GitHub (`digest`);
//   2. mira, en segundo plano, qué archivos suyos son distintos (unos 7-9 MB por versión, no 80);
//   3. si el jugador dice que sí, baja sólo esos: el programa, de la release (PokeSurvivor.exe), y el juego,
//      del repositorio oficial en ese commit (raw.githubusercontent.com), y comprueba tamaño y SHA-256 de cada uno;
//   4. al cerrarse los pone en su sitio (los viejos se apartan para dar marcha atrás si algo falla), apunta la
//      versión en «Aplicaciones instaladas» y se vuelve a abrir (main.rs).
// Si no se puede (carpeta sin permiso de escritura, p. ej. instalada para todos; demasiados cambios; otro SDK de
// Firebase), se usa el instalador entero como antes. La partida (%APPDATA%\PokeSurvivor\) no se toca nunca.
// Sin crates nuevos: el SHA-256 y la descarga son los de src/actualizar.rs; el registro, del crate `windows`.
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

use serde_json::Value;
use windows::{
    Win32::System::Registry::*,
    core::{HSTRING, PWSTR, w},
};

use crate::actualizar::{self, EXE, Fuente, MANIFIESTO, Nueva, Sha256};

/// Con más cambios que esto, mejor el instalador (una sola descarga, comprimida).
const MAX_ARCHIVOS: usize = 800;
const MAX_BYTES: u64 = 60 << 20;
/// Carpetas de trabajo junto al programa (en el mismo disco: poner cada archivo en su sitio es renombrarlo).
pub const NUEVOS: &str = ".actualizacion";
pub const VIEJOS: &str = ".anterior";

#[derive(Clone, Debug, PartialEq)]
pub struct Archivo {
    pub ruta: String,
    pub sha256: String,
    pub bytes: u64,
}

#[derive(Clone, Debug)]
pub struct Plan {
    pub etiqueta: String,
    pub version: String,
    pub commit: String,
    /// Lo que hay que bajar (distinto o que falta) y lo que sobra en www/.
    pub bajar: Vec<Archivo>,
    pub borrar: Vec<String>,
    pub bytes: u64,
}

/// Rutas de la lista: el programa o algo dentro de www/, sin salirse (ni .., ni unidades, ni caracteres raros).
pub fn ruta_valida(r: &str) -> bool {
    if r == EXE {
        return true;
    }
    let Some(resto) = r.strip_prefix("www/") else { return false };
    !resto.is_empty()
        && resto.len() < 400
        && resto.split('/').all(|p| {
            !p.is_empty() && p != "." && p != ".." && !p.ends_with(['.', ' ']) && !p.chars().any(|c| c.is_control() || "\\:*?\"<>|".contains(c))
        })
}

fn en(dir: &Path, ruta: &str) -> PathBuf {
    ruta.split('/').fold(dir.to_path_buf(), |p, s| p.join(s))
}

fn hex(d: &[u8]) -> Option<String> {
    let mut s = Sha256::new().ok()?;
    s.update(d);
    Some(s.hex())
}

/// ¿Es el mismo archivo? Las instalaciones hasta la 1.2.0 llevan los textos con fin de línea de Windows (CRLF) y
/// la lista los da como están en git (LF): para esos, el mismo texto cuenta como igual y no se vuelve a bajar.
fn igual(d: &[u8], sha256: &str) -> bool {
    if hex(d).as_deref() == Some(sha256) {
        return true;
    }
    if !d.contains(&b'\r') {
        return false;
    }
    let mut lf = Vec::with_capacity(d.len());
    for (i, &b) in d.iter().enumerate() {
        if !(b == b'\r' && d.get(i + 1) == Some(&b'\n')) {
            lf.push(b);
        }
    }
    hex(&lf).as_deref() == Some(sha256)
}

/// La lista de la release: (commit, archivos). Tiene que ser de esa versión y traer el mismo programa.
pub fn leer_manifiesto(datos: &[u8], n: &Nueva) -> Result<(String, Vec<Archivo>), String> {
    let v: Value = serde_json::from_slice(datos).map_err(|e| format!("lista de archivos: {e}"))?;
    if v["version"].as_str() != Some(n.version.as_str()) {
        return Err("la lista de archivos es de otra versión".into());
    }
    let commit = v["commit"]
        .as_str()
        .filter(|c| c.len() == 40 && c.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
        .ok_or("lista de archivos sin commit")?
        .to_owned();
    let mut vistas = HashSet::new();
    let mut archivos = Vec::new();
    for e in v["archivos"].as_array().ok_or("lista de archivos vacía")? {
        let (Some(ruta), Some(sha), Some(bytes)) = (e[0].as_str(), e[1].as_str(), e[2].as_u64()) else {
            return Err("lista de archivos mal hecha".into());
        };
        if !ruta_valida(ruta) || sha.len() != 64 || !sha.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) {
            return Err(format!("lista de archivos: ruta o huella no válida ({ruta})"));
        }
        if !vistas.insert(ruta.to_ascii_lowercase()) {
            return Err(format!("lista de archivos: {ruta} repetido"));
        }
        archivos.push(Archivo { ruta: ruta.to_owned(), sha256: sha.to_owned(), bytes });
    }
    let exe = archivos.iter().find(|a| a.ruta == EXE).ok_or("la lista no trae el programa")?;
    if n.exe.as_ref().map(|(s, b)| (s.as_str(), *b)) != Some((exe.sha256.as_str(), exe.bytes)) {
        return Err("el programa de la lista no es el de la release".into());
    }
    if !vistas.contains("www/index.html") {
        return Err("la lista no trae el juego".into());
    }
    Ok((commit, archivos))
}

fn recorrer(dir: &Path, rel: &str, f: &mut impl FnMut(String)) {
    let Ok(l) = std::fs::read_dir(dir) else { return };
    for e in l.flatten() {
        let (Ok(t), Some(nombre)) = (e.file_type(), e.file_name().to_str().map(str::to_owned)) else { continue };
        let r = format!("{rel}/{nombre}");
        if t.is_dir() {
            recorrer(&e.path(), &r, f);
        } else {
            f(r);
        }
    }
}

/// Qué hay que bajar y qué sobra, comparando con lo que hay en `dir` (la carpeta del programa).
pub fn planear(dir: &Path, n: &Nueva, commit: String, archivos: Vec<Archivo>) -> Plan {
    let mut bajar = Vec::new();
    for a in &archivos {
        if !std::fs::read(en(dir, &a.ruta)).is_ok_and(|d| igual(&d, &a.sha256)) {
            bajar.push(a.clone());
        }
    }
    let quedan: HashSet<String> = archivos.iter().map(|a| a.ruta.to_ascii_lowercase()).collect();
    let mut borrar = Vec::new();
    recorrer(&dir.join("www"), "www", &mut |r| {
        if !quedan.contains(&r.to_ascii_lowercase()) {
            borrar.push(r);
        }
    });
    let bytes = bajar.iter().map(|a| a.bytes).sum();
    Plan { etiqueta: n.etiqueta.clone(), version: n.version.clone(), commit, bajar, borrar, bytes }
}

/// ¿Se puede escribir en la carpeta del programa? (Instalada para todos, en Archivos de programa, no: instalador.)
pub fn escribible(dir: &Path) -> bool {
    let p = dir.join(".ps-escritura");
    let ok = std::fs::write(&p, b"").is_ok();
    let _ = std::fs::remove_file(&p);
    ok
}

/// Pasos 1 y 2: baja la lista de la release y mira qué cambia. Err si hay que usar el instalador.
pub fn preparar(f: &Fuente, n: &Nueva, dir: &Path) -> Result<Plan, String> {
    let (sha, bytes) = n.manifiesto.clone().ok_or("la release no trae la lista de archivos")?;
    if n.exe.is_none() {
        return Err("la release no trae el programa suelto".into());
    }
    if !escribible(dir) {
        return Err("no se puede escribir en la carpeta del juego".into());
    }
    let mut datos = Vec::new();
    let mut s = Sha256::new()?;
    actualizar::pedir(&f.url_descarga(&n.etiqueta, MANIFIESTO), "application/octet-stream", |t, _| {
        datos.extend_from_slice(t);
        s.update(t);
        if datos.len() as u64 > bytes { Err("lista de archivos más grande de lo que dice la release".into()) } else { Ok(()) }
    })?;
    if datos.len() as u64 != bytes || s.hex() != sha {
        return Err("la huella de la lista de archivos no coincide".into());
    }
    let (commit, archivos) = leer_manifiesto(&datos, n)?;
    let plan = planear(dir, n, commit, archivos);
    if plan.bajar.iter().any(|a| a.ruta.starts_with("www/firebasejs/")) {
        return Err("cambia el SDK de Firebase".into());
    }
    if plan.bajar.len() > MAX_ARCHIVOS || plan.bytes > MAX_BYTES {
        return Err(format!("cambian demasiados archivos ({}, {} MB)", plan.bajar.len(), plan.bytes >> 20));
    }
    Ok(plan)
}

/// Paso 3: baja lo que cambia a `dir`/.actualizacion/ y comprueba cada archivo. `progreso(bajado, total)`.
pub fn bajar(f: &Fuente, plan: &Plan, dir: &Path, mut progreso: impl FnMut(u64, u64)) -> Result<(), String> {
    let nuevos = dir.join(NUEVOS);
    let _ = std::fs::remove_dir_all(&nuevos);
    let mut hecho = 0u64;
    for a in &plan.bajar {
        let url = if a.ruta == EXE { f.url_descarga(&plan.etiqueta, EXE) } else { f.url_archivo(&plan.commit, &a.ruta["www/".len()..]) };
        let base = hecho;
        if let Err(e) = actualizar::bajar_verificado(&url, &en(&nuevos, &a.ruta), &a.sha256, a.bytes, |b, _| progreso(base + b, plan.bytes)) {
            let _ = std::fs::remove_dir_all(&nuevos);
            return Err(format!("{}: {e}", a.ruta));
        }
        hecho += a.bytes;
    }
    progreso(plan.bytes, plan.bytes);
    Ok(())
}

/// Aparta `sitio` a `copia` (si existe) para poder dar marcha atrás.
fn apartar(sitio: &Path, copia: &Path) -> Result<Option<PathBuf>, String> {
    if !sitio.exists() {
        return Ok(None);
    }
    if let Some(d) = copia.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    std::fs::rename(sitio, copia).map_err(|e| format!("{}: {e}", sitio.display()))?;
    Ok(Some(copia.to_path_buf()))
}

/// Paso 4 (al cerrar la app): cada archivo nuevo a su sitio y fuera lo que sobra. El programa que está abierto se
/// puede renombrar (no borrar): se aparta a .anterior/ y lo borra la próxima vez que se abra (limpiar).
/// Si algo falla, todo vuelve a como estaba.
pub fn aplicar(dir: &Path, plan: &Plan) -> Result<(), String> {
    let (nuevos, viejos) = (dir.join(NUEVOS), dir.join(VIEJOS));
    let _ = std::fs::remove_dir_all(&viejos);
    // (sitio, copia del viejo, de dónde vino el nuevo si ya está puesto)
    let mut hechos: Vec<(PathBuf, Option<PathBuf>, Option<PathBuf>)> = Vec::new();
    let r = (|| -> Result<(), String> {
        for a in &plan.bajar {
            let (sitio, nuevo) = (en(dir, &a.ruta), en(&nuevos, &a.ruta));
            if !nuevo.is_file() {
                return Err(format!("falta {}", a.ruta));
            }
            hechos.push((sitio.clone(), apartar(&sitio, &en(&viejos, &a.ruta))?, None));
            if let Some(d) = sitio.parent() {
                std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
            }
            std::fs::rename(&nuevo, &sitio).map_err(|e| format!("{}: {e}", a.ruta))?;
            if let Some(h) = hechos.last_mut() {
                h.2 = Some(nuevo);
            }
        }
        for r in &plan.borrar {
            let sitio = en(dir, r);
            hechos.push((sitio.clone(), apartar(&sitio, &en(&viejos, r))?, None));
        }
        Ok(())
    })();
    if let Err(e) = r {
        for (sitio, copia, puesto) in hechos.into_iter().rev() {
            if let Some(n) = puesto {
                let _ = std::fs::rename(&sitio, &n); // el nuevo, otra vez a .actualizacion/
            }
            if let Some(c) = copia {
                let _ = std::fs::rename(&c, &sitio);
            }
        }
        return Err(e);
    }
    let _ = std::fs::remove_dir_all(&nuevos);
    Ok(())
}

/// Al abrir: fuera lo de la actualización anterior. El programa viejo puede tardar un poco en cerrarse del todo.
pub fn limpiar(dir: &Path) {
    let _ = std::fs::remove_dir_all(dir.join(NUEVOS));
    let viejos = dir.join(VIEJOS);
    for _ in 0..30 {
        if !viejos.exists() || std::fs::remove_dir_all(&viejos).is_ok() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
}

fn normal(p: &str) -> String {
    p.trim_end_matches(['\\', '/']).to_lowercase()
}

/// La versión nueva en «Aplicaciones instaladas» (la entrada del instalador de esta carpeta, sólo para el usuario).
pub fn apuntar_version(dir: &Path, version: &str) {
    let quiero = normal(&dir.to_string_lossy());
    let v: Vec<u16> = version.encode_utf16().chain([0]).collect();
    unsafe {
        let mut k = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, w!("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall"), None, KEY_READ | KEY_SET_VALUE, &mut k).is_err() {
            return;
        }
        for i in 0.. {
            let mut nombre = [0u16; 256];
            let mut n = nombre.len() as u32;
            if RegEnumKeyExW(k, i, Some(PWSTR(nombre.as_mut_ptr())), &mut n, None, None, None, None).is_err() {
                break;
            }
            let sub = String::from_utf16_lossy(&nombre[..n as usize]);
            if !sub.ends_with("_is1") {
                continue;
            }
            let hsub = HSTRING::from(sub);
            let mut buf = [0u16; 1024];
            let mut tam = (buf.len() * 2) as u32;
            if RegGetValueW(k, &hsub, w!("InstallLocation"), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as *mut _), Some(&mut tam)).is_err() {
                continue;
            }
            let lugar = String::from_utf16_lossy(&buf[..(tam as usize / 2).saturating_sub(1)]);
            if normal(&lugar) == quiero {
                let _ = RegSetKeyValueW(k, &hsub, w!("DisplayVersion"), REG_SZ.0, Some(v.as_ptr() as *const _), (v.len() * 2) as u32);
            }
        }
        let _ = RegCloseKey(k);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use serde_json::json;

    fn sha(d: &[u8]) -> String {
        hex(d).unwrap()
    }

    fn nueva(exe: &[u8]) -> Nueva {
        Nueva {
            etiqueta: "win-v1.3.0".into(),
            version: "1.3.0".into(),
            sha256: None,
            bytes: 0,
            manifiesto: Some(("00".repeat(32), 1)),
            exe: Some((sha(exe), exe.len() as u64)),
        }
    }

    const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";

    fn lista(archivos: &[(&str, &[u8])]) -> Vec<u8> {
        let a: Vec<Value> = archivos.iter().map(|(r, d)| json!([r, sha(d), d.len()])).collect();
        serde_json::to_vec(&json!({ "version": "1.3.0", "commit": COMMIT, "archivos": a })).unwrap()
    }

    fn carpeta(nombre: &str) -> PathBuf {
        let d = std::env::temp_dir().join(nombre);
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn poner(dir: &Path, ruta: &str, d: &[u8]) {
        let p = en(dir, ruta);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, d).unwrap();
    }

    #[test]
    fn rutas() {
        assert!(ruta_valida("PokeSurvivor.exe"));
        assert!(ruta_valida("www/index.html"));
        assert!(ruta_valida("www/assets/sprites/1.png"));
        for r in ["www/", "www/../x", "www/a/../../x", "www/a\\b", "www/C:/x", "x/index.html", "www//a", "www/a.", "../PokeSurvivor.exe", "unins000.exe", "www/a?b"] {
            assert!(!ruta_valida(r), "{r}");
        }
    }

    #[test]
    fn lista_de_la_release() {
        let n = nueva(b"exe");
        let (c, a) = leer_manifiesto(&lista(&[("PokeSurvivor.exe", b"exe"), ("www/index.html", b"<p>")]), &n).unwrap();
        assert_eq!((c.as_str(), a.len()), (COMMIT, 2));
        // Otro programa, sin juego, ruta mala, repetida, otra versión: nada.
        assert!(leer_manifiesto(&lista(&[("PokeSurvivor.exe", b"otro"), ("www/index.html", b"<p>")]), &n).is_err());
        assert!(leer_manifiesto(&lista(&[("PokeSurvivor.exe", b"exe")]), &n).is_err());
        assert!(leer_manifiesto(&lista(&[("PokeSurvivor.exe", b"exe"), ("www/index.html", b"<p>"), ("www/../x", b"")]), &n).is_err());
        assert!(leer_manifiesto(&lista(&[("PokeSurvivor.exe", b"exe"), ("www/index.html", b"<p>"), ("www/INDEX.html", b"")]), &n).is_err());
        let mut v: Value = serde_json::from_slice(&lista(&[("PokeSurvivor.exe", b"exe"), ("www/index.html", b"<p>")])).unwrap();
        v["version"] = json!("1.2.9");
        assert!(leer_manifiesto(&serde_json::to_vec(&v).unwrap(), &n).is_err());
        v["version"] = json!("1.3.0");
        v["commit"] = json!("main");
        assert!(leer_manifiesto(&serde_json::to_vec(&v).unwrap(), &n).is_err());
    }

    #[test]
    fn sólo_lo_que_cambia_y_marcha_atrás() {
        let dir = carpeta("ps-parche-prueba");
        poner(&dir, "PokeSurvivor.exe", b"exe viejo");
        poner(&dir, "www/index.html", b"<p>\r\nhola\r\n"); // como lo deja el instalador hasta la 1.2.0 (CRLF)
        poner(&dir, "www/js/app.min.js", b"viejo");
        poner(&dir, "www/js/sobra.js", b"ya no va");
        poner(&dir, "unins000.exe", b"no se toca");
        let n = nueva(b"exe nuevo");
        let datos = lista(&[("PokeSurvivor.exe", b"exe nuevo"), ("www/index.html", b"<p>\nhola\n"), ("www/js/app.min.js", b"nuevo"), ("www/js/nuevo.js", b"1")]);
        let (c, a) = leer_manifiesto(&datos, &n).unwrap();
        let plan = planear(&dir, &n, c, a);
        let rutas: Vec<&str> = plan.bajar.iter().map(|a| a.ruta.as_str()).collect();
        assert_eq!(rutas, ["PokeSurvivor.exe", "www/js/app.min.js", "www/js/nuevo.js"], "index.html es el mismo texto");
        assert_eq!(plan.borrar, ["www/js/sobra.js"]);
        assert_eq!(plan.bytes, 9 + 5 + 1);
        // Falta un archivo bajado: no se cambia nada.
        poner(&dir, ".actualizacion/PokeSurvivor.exe", b"exe nuevo");
        poner(&dir, ".actualizacion/www/js/app.min.js", b"nuevo");
        assert!(aplicar(&dir, &plan).is_err());
        assert_eq!(std::fs::read(dir.join("PokeSurvivor.exe")).unwrap(), b"exe viejo");
        assert_eq!(std::fs::read(en(&dir, "www/js/app.min.js")).unwrap(), b"viejo");
        assert!(en(&dir, "www/js/sobra.js").is_file());
        // Con todo: cada uno a su sitio, fuera lo que sobra, lo demás igual.
        poner(&dir, ".actualizacion/www/js/nuevo.js", b"1");
        aplicar(&dir, &plan).unwrap();
        assert_eq!(std::fs::read(dir.join("PokeSurvivor.exe")).unwrap(), b"exe nuevo");
        assert_eq!(std::fs::read(en(&dir, "www/js/app.min.js")).unwrap(), b"nuevo");
        assert_eq!(std::fs::read(en(&dir, "www/js/nuevo.js")).unwrap(), b"1");
        assert!(!en(&dir, "www/js/sobra.js").exists());
        assert_eq!(std::fs::read(dir.join("unins000.exe")).unwrap(), b"no se toca");
        assert!(!dir.join(NUEVOS).exists());
        assert_eq!(std::fs::read(en(&dir, ".anterior/PokeSurvivor.exe")).unwrap(), b"exe viejo");
        limpiar(&dir);
        assert!(!dir.join(VIEJOS).exists());
        let (c, a) = leer_manifiesto(&datos, &n).unwrap();
        let plan = planear(&dir, &n, c, a);
        assert!(plan.bajar.is_empty() && plan.borrar.is_empty(), "ya está al día");
        assert!(escribible(&dir));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
