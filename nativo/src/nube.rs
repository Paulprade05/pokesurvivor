//! Guardado en la nube (modo «cloud» de `core/db.js`): la misma partida que la web, en Firestore
//! (`saves/{uid}` del proyecto pokesurvivor-paul), con correo y contraseña (REST de Firebase Auth).
//!
//! - Al juntar dos copias (`merge`) se hace lo mismo que la web: gana la más reciente, pero lo
//!   conseguido nunca se pierde (uniones, máximos) y las monedas, tickets, mochila y MT van por la
//!   libreta de cada aparato (`led`), así que lo ganado o gastado en el PC y en el móvil se suma.
//! - La clave web de la nube sólo vale en paulprade05.github.io: el .exe usa otra
//!   (`FIREBASE_NATIVO_KEY`, un secreto de GitHub que el workflow mete al compilar). Sin ella, la
//!   nube no aparece.
//! - La red va en un hilo aparte (`Cloud`), con un `Net` (WinHTTP en Windows, uno falso en las pruebas).

use serde_json::{json, Map, Value};
use std::sync::mpsc::{channel, Receiver, Sender};

pub const PROJECT: &str = "pokesurvivor-paul";

/// La clave de la nube metida al compilar (vacía o sin poner: no hay nube).
pub fn key() -> Option<&'static str> {
    option_env!("FIREBASE_NATIVO_KEY").filter(|k| k.len() > 10)
}

// ------------------------------------------------------------------ libreta de cada aparato

fn f(v: &Value) -> f64 {
    match v {
        Value::Number(n) => n.as_f64().unwrap_or(0.0),
        Value::String(s) => s.trim().parse().unwrap_or(0.0),
        Value::Bool(b) => *b as i32 as f64,
        _ => 0.0,
    }
}

/// `num` de db.js: entero ≥ 0 (lo raro, 0).
fn num(v: &Value) -> i64 {
    let x = f(v);
    if x.is_finite() && x > 0.0 { x.floor() as i64 } else { 0 }
}

/// Un número como lo guardaría JS: entero si no tiene decimales.
fn n(x: f64) -> Value {
    if x.fract() == 0.0 && x.abs() < 9.0e15 { json!(x as i64) } else { json!(x) }
}

fn is_obj(v: &Value) -> bool {
    v.is_object()
}

fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|x| x != 0.0 && !x.is_nan()),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

fn is_cur_key(k: &str) -> bool {
    let ok = |s: &str, max: usize, dash: bool| {
        !s.is_empty() && s.len() <= max && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || (dash && b == b'-'))
    };
    matches!(k, "c" | "t1" | "t10") || k.strip_prefix("b:").is_some_and(|s| ok(s, 12, false)) || k.strip_prefix("m:").is_some_and(|s| ok(s, 40, true))
}

fn cur_get(s: &Value, k: &str) -> Value {
    match k {
        "c" => s["coins"].clone(),
        "t1" => s["tickets"]["t1"].clone(),
        "t10" => s["tickets"]["t10"].clone(),
        _ => {
            let sub = if k.starts_with("b:") { "bag" } else { "tms" };
            s[sub][&k[2..]].clone()
        }
    }
}

fn cur_set(s: &mut Value, k: &str, v: i64) {
    match k {
        "c" => s["coins"] = json!(v),
        "t1" | "t10" => {
            if !s["tickets"].is_object() {
                s["tickets"] = json!({});
            }
            s["tickets"][k] = json!(v);
        }
        _ => {
            let sub = if k.starts_with("b:") { "bag" } else { "tms" };
            if !s[sub].is_object() {
                s[sub] = json!({});
            }
            let o = s[sub].as_object_mut().unwrap();
            if v > 0 {
                o.insert(k[2..].to_string(), json!(v.min(999)));
            } else {
                o.remove(&k[2..]);
            }
        }
    }
}

/// Todas las cosas con saldo de una partida (y de su libreta).
fn cur_keys(s: &Value, led: &Value) -> Vec<String> {
    let mut ks: Vec<String> = ["c", "t1", "t10"].iter().map(|s| s.to_string()).collect();
    let mut add = |k: String| {
        if !ks.contains(&k) {
            ks.push(k);
        }
    };
    for (sub, p) in [("bag", "b:"), ("tms", "m:")] {
        if let Some(o) = s[sub].as_object() {
            for id in o.keys() {
                add(format!("{p}{id}"));
            }
        }
    }
    if let Some(l) = led.as_object() {
        for e in l.values() {
            if let Some(e) = e.as_object() {
                for k in e.keys() {
                    if is_cur_key(k) {
                        add(k.clone());
                    }
                }
            }
        }
    }
    ks
}

fn led_sum(led: &Value, k: &str) -> i64 {
    let mut t = 0;
    if let Some(l) = led.as_object() {
        for e in l.values() {
            let p = &e[k];
            if p.is_array() {
                t += num(&p[0]) - num(&p[1]);
            }
        }
    }
    t
}

fn add_to(led: &mut Value, dev: &str, k: &str, d: i64) {
    if d == 0 {
        return;
    }
    if !led[dev].is_object() {
        led[dev] = json!({});
    }
    if !led[dev][k].is_array() {
        led[dev][k] = json!([0, 0]);
    }
    let p = &mut led[dev][k];
    if d > 0 {
        p[0] = json!(num(&p[0]) + d);
    } else {
        p[1] = json!(num(&p[1]) - d);
    }
}

/// La libreta de una partida (sin tocarla); lo que no cuadre, a `dev`.
pub fn led_of(s: &Value, dev: &str) -> Value {
    if !is_obj(&s["led"]) {
        let mut base = Map::new();
        for k in cur_keys(s, &Value::Null) {
            base.insert(k.clone(), json!([num(&cur_get(s, &k)), 0]));
        }
        return json!({ "base": base });
    }
    let mut led = s["led"].clone();
    for k in cur_keys(s, &led) {
        let b = num(&cur_get(s, &k));
        let d = b - led_sum(&led, &k).max(0);
        add_to(&mut led, dev, &k, d);
    }
    led
}

/// Apunta en la libreta de este aparato lo que ha cambiado desde la última vez.
pub fn fold(s: &mut Value, dev: &str) {
    if s.is_object() {
        s["led"] = led_of(s, dev);
    }
}

// ------------------------------------------------------------------ juntar dos partidas

fn obj_mut<'a>(r: &'a mut Value, k: &str) -> &'a mut Map<String, Value> {
    if !r[k].is_object() {
        r[k] = json!({});
    }
    r[k].as_object_mut().unwrap()
}

fn obj<'a>(v: &'a Value, k: &str) -> Option<&'a Map<String, Value>> {
    v.get(k).and_then(Value::as_object)
}

/// `merge` de db.js (con los de modes.js y home.js): la más reciente manda; lo demás, uniones y máximos.
pub fn merge(a: Option<&Value>, b: Option<&Value>) -> Option<Value> {
    let (a, b) = match (a, b) {
        (None, b) => return b.cloned(),
        (a, None) => return a.cloned(),
        (Some(a), Some(b)) => (a, b),
    };
    let (newer, older) = if f(&a["updated"]) >= f(&b["updated"]) { (a, b) } else { (b, a) };
    let mut r = newer.clone();
    // Monedas y tickets: el mayor de cada apunte de cada aparato, y el saldo es la suma.
    let (la, lb) = (led_of(a, "old"), led_of(b, "old"));
    let mut led = json!({});
    for src in [&la, &lb] {
        for (dev, e) in src.as_object().into_iter().flatten() {
            for (k, q) in e.as_object().into_iter().flatten() {
                if !led[dev.as_str()].is_object() {
                    led[dev.as_str()] = json!({});
                }
                let p = &mut led[dev.as_str()][k.as_str()];
                if !p.is_array() {
                    *p = json!([0, 0]);
                }
                p[0] = json!(num(&p[0]).max(num(&q[0])));
                p[1] = json!(num(&p[1]).max(num(&q[1])));
            }
        }
    }
    if !is_obj(&r["tickets"]) {
        r["tickets"] = json!({ "t1": 0, "t10": 0 });
    }
    r["bag"] = json!({});
    r["tms"] = json!({});
    for k in cur_keys(&json!({ "bag": {}, "tms": {} }), &led) {
        cur_set(&mut r, &k, led_sum(&led, &k).max(0));
    }
    r["led"] = led;
    // MT aprendidas: unión. Naturaleza y habilidad: la elegida más tarde.
    {
        let o = older.clone();
        let ptm = obj_mut(&mut r, "ptm");
        for (d, l) in obj(&o, "ptm").into_iter().flatten() {
            let mut all: Vec<Value> = ptm.get(d).and_then(Value::as_array).cloned().unwrap_or_default();
            for x in l.as_array().into_iter().flatten() {
                if !all.contains(x) {
                    all.push(x.clone());
                }
            }
            ptm.insert(d.clone(), Value::Array(all));
        }
        for k in ["pnat", "pabil"] {
            let m = obj_mut(&mut r, k);
            for (d, v) in obj(&o, k).into_iter().flatten() {
                if !m.get(d).is_some_and(truthy) || f(&v[1]) > f(&m[d][1]) {
                    m.insert(d.clone(), v.clone());
                }
            }
        }
        for coll in ["owned", "shiny"] {
            let m = obj_mut(&mut r, coll);
            for (k, v) in obj(&o, coll).into_iter().flatten() {
                if !m.get(k).is_some_and(truthy) || f(&v["at"]) < f(&m[k]["at"]) {
                    m.insert(k.clone(), v.clone());
                }
            }
        }
        let m = obj_mut(&mut r, "upgrades");
        for (k, v) in obj(&o, "upgrades").into_iter().flatten() {
            let x = f(v).max(m.get(k).map(f).unwrap_or(0.0));
            m.insert(k.clone(), n(x));
        }
        let m = obj_mut(&mut r, "pupg");
        for (d, ups) in obj(&o, "pupg").into_iter().flatten() {
            let mine = m.entry(d.clone()).or_insert_with(|| json!({}));
            if !mine.is_object() {
                *mine = json!({});
            }
            for (k, v) in ups.as_object().into_iter().flatten() {
                let x = f(v).max(mine.get(k).map(f).unwrap_or(0.0));
                mine[k.as_str()] = n(x);
            }
        }
        if !truthy(&r["pupgDone"]) {
            r["pupgDone"] = o["pupgDone"].clone();
        }
        let m = obj_mut(&mut r, "dfav");
        for (d, v) in obj(&o, "dfav").into_iter().flatten() {
            if f(v).abs() > m.get(d).map(f).unwrap_or(0.0).abs() {
                m.insert(d.clone(), v.clone());
            }
        }
        let m = obj_mut(&mut r, "pused");
        for (d, v) in obj(&o, "pused").into_iter().flatten() {
            let x = f(v).max(m.get(d).map(f).unwrap_or(0.0));
            m.insert(d.clone(), n(x));
        }
        merge_modes(&mut r, &o);
        let m = obj_mut(&mut r, "prec");
        for (d, y) in obj(&o, "prec").into_iter().flatten() {
            let x = m.get(d).cloned().unwrap_or(Value::Null);
            let at = |v: &Value, i: usize| if v.is_array() { f(&v[i]) } else { 0.0 };
            m.insert(d.clone(), Value::Array([0, 1, 2, 3].iter().map(|&i| n(at(&x, i).max(at(y, i)))).collect()));
        }
        for k in ["pstart", "pstart2", "pzt"] {
            let m = obj_mut(&mut r, k);
            for (d, v) in obj(&o, k).into_iter().flatten() {
                m.entry(d.clone()).or_insert_with(|| v.clone());
            }
        }
        let m = obj_mut(&mut r, "pbuild");
        for (d, ov) in obj(&o, "pbuild").into_iter().flatten() {
            if ov.is_object() && (!m.get(d).is_some_and(Value::is_object) || f(&ov["at"]) > f(&m[d]["at"])) {
                m.insert(d.clone(), ov.clone());
            }
        }
        for coll in ["legends", "lseen", "arenas", "itemsFound", "evoMoves", "ach", "pjudg", "zc", "pz", "mst", "mop"] {
            let m = obj_mut(&mut r, coll);
            for (k, v) in obj(&o, coll).into_iter().flatten() {
                if !m.get(k).is_some_and(truthy) {
                    m.insert(k.clone(), v.clone());
                }
            }
        }
        // Choza (home.js): piezas, unión; lo puesto y lo de dentro, lo último que se cambió.
        let mut hown = obj(&o, "hown").cloned().unwrap_or_default();
        for (k, v) in obj(&r, "hown").into_iter().flatten() {
            hown.insert(k.clone(), v.clone());
        }
        r["hown"] = Value::Object(hown);
        if f(&o["hset"]["at"]) > f(&r["hset"]["at"]) {
            r["hset"] = o["hset"].clone();
        } else if !r["hset"].is_object() {
            r["hset"] = json!({});
        }
        if o["hin"].is_object() && (!r["hin"].is_object() || f(&o["hin"]["at"]) > f(&r["hin"]["at"])) {
            r["hin"] = o["hin"].clone();
        }
        let m = obj_mut(&mut r, "pmg");
        for (d, v) in obj(&o, "pmg").into_iter().flatten() {
            if !m.get(d).is_some_and(truthy) || f(&v[1]) > f(&m[d][1]) {
                m.insert(d.clone(), v.clone());
            }
        }
        r["pzDone"] = json!(truthy(&r["pzDone"]) || truthy(&o["pzDone"]));
        // Misiones del mismo día/semana: el mayor progreso y lo ya recogido.
        let mo = if o["missions"].is_object() { o["missions"].clone() } else { json!({}) };
        if !r["missions"].is_object() {
            r["missions"] = json!({});
        }
        for (per, list) in [("day", "daily"), ("week", "weekly")] {
            let mr = &mut r["missions"];
            if mr[per] != mo[per] || !truthy(&mr[list]) || !truthy(&mo[list]) {
                continue;
            }
            if let Some(l) = mr[list].as_array_mut() {
                for (i, m) in l.iter_mut().enumerate() {
                    let ov = &mo[list][i];
                    if !ov.is_object() || ov["id"] != m["id"] {
                        continue;
                    }
                    m["prog"] = n(f(&m["prog"]).max(f(&ov["prog"])));
                    m["claimed"] = json!(truthy(&m["claimed"]) || truthy(&ov["claimed"]));
                    m["told"] = json!(truthy(&m["told"]) || truthy(&ov["told"]));
                }
            }
        }
        let st = obj_mut(&mut r, "stats");
        for (k, v) in obj(&o, "stats").into_iter().flatten() {
            let x = f(v).max(st.get(k).map(f).unwrap_or(0.0));
            st.insert(k.clone(), n(x));
        }
        if r["starter"].is_null() {
            r["starter"] = o["starter"].clone();
        }
        if r["personality"].is_null() {
            r["personality"] = o["personality"].clone();
        }
        let pk = match &r["partner"] {
            Value::Number(n) => Some(n.to_string()),
            Value::String(s) => Some(s.clone()),
            _ => None,
        };
        if pk.is_none_or(|k| !r["owned"].get(&k).is_some_and(truthy)) {
            r["partner"] = o["partner"].clone();
            r["partnerShiny"] = o["partnerShiny"].clone();
        }
    }
    let now = crate::guardado::now_ms() as f64;
    let c = |v: &Value| if truthy(&v["created"]) { f(&v["created"]) } else { now };
    r["created"] = json!(c(a).min(c(b)) as u64);
    r["updated"] = json!(f(&a["updated"]).max(f(&b["updated"])) as u64);
    Some(r)
}

/// `merge` de modes.js: Sin fin, el mejor; desafío del día, el del día más reciente.
fn merge_modes(r: &mut Value, older: &Value) {
    let a = if r["modes"].is_object() { r["modes"].clone() } else { json!({}) };
    let b = if older["modes"].is_object() { older["modes"].clone() } else { json!({}) };
    let o = |v: &Value| if v.is_object() { v.clone() } else { json!({}) };
    let (ea, eb) = (o(&a["endless"]), o(&b["endless"]));
    let endless = if f(&eb["t"]) > f(&ea["t"]) { eb } else { ea };
    let (da, db) = (o(&a["daily"]), o(&b["daily"]));
    let s = |v: &Value| v.as_str().unwrap_or("").to_string();
    let daily = if truthy(&da["d"]) && truthy(&db["d"]) && da["d"] == db["d"] {
        let mut x = if f(&db["t"]) > f(&da["t"]) { db.clone() } else { da.clone() };
        x["paid"] = json!(truthy(&da["paid"]) || truthy(&db["paid"]));
        x["n"] = n(f(&da["n"]).max(f(&db["n"])));
        x
    } else if s(&db["d"]) > s(&da["d"]) {
        db
    } else {
        da
    };
    r["modes"] = json!({ "endless": endless, "daily": daily });
}

// ------------------------------------------------------------------ formato de Firestore

/// JSON → valor de Firestore (como el SDK: los números enteros, integerValue).
pub fn to_fs(v: &Value) -> Value {
    match v {
        Value::Null => json!({ "nullValue": null }),
        Value::Bool(b) => json!({ "booleanValue": b }),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                json!({ "integerValue": i.to_string() })
            } else {
                let x = n.as_f64().unwrap_or(0.0);
                if x.fract() == 0.0 && x.abs() < 9.007e15 {
                    json!({ "integerValue": (x as i64).to_string() })
                } else {
                    json!({ "doubleValue": x })
                }
            }
        }
        Value::String(s) => json!({ "stringValue": s }),
        Value::Array(a) => json!({ "arrayValue": { "values": a.iter().map(to_fs).collect::<Vec<_>>() } }),
        Value::Object(o) => {
            let m: Map<String, Value> = o.iter().map(|(k, v)| (k.clone(), to_fs(v))).collect();
            json!({ "mapValue": { "fields": m } })
        }
    }
}

/// Valor de Firestore → JSON.
pub fn from_fs(v: &Value) -> Value {
    let Some(o) = v.as_object() else { return Value::Null };
    if let Some(x) = o.get("integerValue") {
        return x.as_str().and_then(|s| s.parse::<i64>().ok()).map(|i| json!(i)).unwrap_or_else(|| json!(f(x)));
    }
    if let Some(x) = o.get("doubleValue") {
        return json!(f(x));
    }
    if let Some(x) = o.get("booleanValue") {
        return json!(x.as_bool().unwrap_or(false));
    }
    if let Some(x) = o.get("stringValue") {
        return x.clone();
    }
    if let Some(x) = o.get("timestampValue") {
        return x.clone();
    }
    if let Some(x) = o.get("arrayValue") {
        return Value::Array(x["values"].as_array().map(|a| a.iter().map(from_fs).collect()).unwrap_or_default());
    }
    if let Some(x) = o.get("mapValue") {
        let m: Map<String, Value> = x["fields"].as_object().map(|m| m.iter().map(|(k, v)| (k.clone(), from_fs(v))).collect()).unwrap_or_default();
        return Value::Object(m);
    }
    Value::Null
}

// ------------------------------------------------------------------ la red

/// Una petición HTTPS: (método, url, cabeceras, cuerpo) → (código, cuerpo).
pub trait Net: Send {
    fn req(&mut self, method: &str, url: &str, headers: &[(&str, &str)], body: &str) -> Result<(u16, String), String>;
}

/// Sesión de la cuenta (se guarda en `nube.json` sin la contraseña: sólo el token para renovar).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sess {
    pub uid: String,
    pub email: String,
    pub refresh: String,
    pub token: String,
    /// Hasta cuándo vale `token` (ms).
    pub exp: u64,
}

impl Sess {
    pub fn to_json(&self) -> Value {
        json!({ "uid": self.uid, "email": self.email, "refresh": self.refresh })
    }
    pub fn from_json(v: &Value) -> Option<Sess> {
        let s = |k: &str| v[k].as_str().map(str::to_string);
        Some(Sess { uid: s("uid")?, email: s("email").unwrap_or_default(), refresh: s("refresh")?, token: String::new(), exp: 0 })
    }
}

/// Texto de un fallo de Firebase (es, en).
pub fn err_text(code: &str) -> (String, String) {
    let (es, en) = match code {
        c if c.starts_with("INVALID_LOGIN_CREDENTIALS") || c.starts_with("INVALID_PASSWORD") || c.starts_with("EMAIL_NOT_FOUND") => {
            ("Correo o contraseña incorrectos.", "Wrong email or password.")
        }
        c if c.starts_with("INVALID_EMAIL") => ("Ese correo no es válido.", "That email isn't valid."),
        c if c.starts_with("USER_DISABLED") => ("Esta cuenta está desactivada.", "This account is disabled."),
        c if c.starts_with("TOO_MANY_ATTEMPTS") => ("Demasiados intentos. Prueba en un rato.", "Too many attempts. Try again later."),
        c if c.starts_with("TOKEN_EXPIRED") || c.starts_with("INVALID_REFRESH_TOKEN") || c.starts_with("USER_NOT_FOUND") => {
            ("La sesión ha caducado. Vuelve a entrar.", "Session expired. Sign in again.")
        }
        c if c.starts_with("API_KEY") || c.contains("referer") || c.contains("PERMISSION_DENIED: API") => {
            ("La clave de la nube no vale. Avisa a Paul.", "The cloud key isn't valid.")
        }
        "net" => ("Sin conexión con la nube.", "Can't reach the cloud."),
        "busy" => ("La nube está ocupada; se reintenta luego.", "Cloud busy; will retry later."),
        _ => ("No se pudo hablar con la nube.", "Couldn't talk to the cloud."),
    };
    (es.to_string(), format!("{en}{}", if code.is_empty() || code == "net" || code == "busy" { String::new() } else { format!(" ({code})") }))
}

fn fb_err(body: &str) -> String {
    serde_json::from_str::<Value>(body).ok().and_then(|v| v["error"]["message"].as_str().map(str::to_string)).unwrap_or_else(|| "net".into())
}

fn doc_url(uid: &str) -> String {
    format!("https://firestore.googleapis.com/v1/projects/{PROJECT}/databases/(default)/documents/saves/{uid}")
}

/// Entra con correo y contraseña.
pub fn login(net: &mut dyn Net, key: &str, email: &str, pass: &str) -> Result<Sess, String> {
    let url = format!("https://identitytoolkit.googleapis.com/v1/accounts:signInWithPassword?key={key}");
    let body = json!({ "email": email, "password": pass, "returnSecureToken": true }).to_string();
    let (code, txt) = net.req("POST", &url, &[("Content-Type", "application/json")], &body)?;
    if code != 200 {
        return Err(fb_err(&txt));
    }
    let v: Value = serde_json::from_str(&txt).map_err(|_| "net".to_string())?;
    let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
    Ok(Sess { uid: s("localId"), email: s("email"), refresh: s("refreshToken"), token: s("idToken"), exp: crate::guardado::now_ms() + (f(&v["expiresIn"]) as u64).saturating_sub(120) * 1000 })
}

/// Renueva el token si ha caducado (dura 1 h).
pub fn fresh(net: &mut dyn Net, key: &str, s: &mut Sess) -> Result<(), String> {
    if !s.token.is_empty() && crate::guardado::now_ms() < s.exp {
        return Ok(());
    }
    let url = format!("https://securetoken.googleapis.com/v1/token?key={key}");
    let body = format!("grant_type=refresh_token&refresh_token={}", s.refresh);
    let (code, txt) = net.req("POST", &url, &[("Content-Type", "application/x-www-form-urlencoded")], &body)?;
    if code != 200 {
        return Err(fb_err(&txt));
    }
    let v: Value = serde_json::from_str(&txt).map_err(|_| "net".to_string())?;
    s.token = v["id_token"].as_str().unwrap_or("").to_string();
    if let Some(r) = v["refresh_token"].as_str() {
        s.refresh = r.to_string();
    }
    s.exp = crate::guardado::now_ms() + (f(&v["expires_in"]) as u64).saturating_sub(120) * 1000;
    Ok(())
}

/// La partida de la nube y su versión (`rev`); sin documento, None.
pub fn pull(net: &mut dyn Net, s: &Sess) -> Result<Option<(Value, i64, bool)>, String> {
    let auth = format!("Bearer {}", s.token);
    let (code, txt) = net.req("GET", &doc_url(&s.uid), &[("Authorization", &auth)], "")?;
    if code == 404 {
        return Ok(None);
    }
    if code != 200 {
        return Err(fb_err(&txt));
    }
    let v: Value = serde_json::from_str(&txt).map_err(|_| "net".to_string())?;
    let fields = &v["fields"];
    let save = from_fs(&fields["save"]);
    let rev = num(&from_fs(&fields["rev"]));
    let ban = from_fs(&fields["ban"]).as_bool().unwrap_or(false);
    Ok(Some((save, rev, ban)))
}

/// Sube la partida (como pushNow: save, v y rev; updatedAt, la hora del servidor; el resto se queda).
pub fn push(net: &mut dyn Net, s: &Sess, save: &Value, rev: i64) -> Result<(), String> {
    let name = format!("projects/{PROJECT}/databases/(default)/documents/saves/{}", s.uid);
    let body = json!({ "writes": [{
        "update": { "name": name, "fields": { "save": to_fs(save), "v": to_fs(&json!(crate::guardado::VERSION)), "rev": to_fs(&json!(rev)) } },
        "updateMask": { "fieldPaths": ["save", "v", "rev"] },
        "updateTransforms": [{ "fieldPath": "updatedAt", "setToServerValue": "REQUEST_TIME" }]
    }] })
    .to_string();
    let url = format!("https://firestore.googleapis.com/v1/projects/{PROJECT}/databases/(default)/documents:commit");
    let auth = format!("Bearer {}", s.token);
    let (code, txt) = net.req("POST", &url, &[("Authorization", &auth), ("Content-Type", "application/json")], &body)?;
    if code == 200 {
        Ok(())
    } else if code == 403 && txt.contains("PERMISSION_DENIED") && !txt.contains("API") {
        // Otro aparato subió entre medias (rev) o aún no han pasado 20 s.
        Err("busy".into())
    } else {
        Err(fb_err(&txt))
    }
}

/// Una vuelta entera: baja, junta con la de aquí y sube. Devuelve la partida juntada.
pub fn sync(net: &mut dyn Net, key: &str, s: &mut Sess, local: &Value, dev: &str) -> Result<Value, String> {
    fresh(net, key, s)?;
    let mut mine = local.clone();
    fold(&mut mine, dev);
    let mut last = String::new();
    for _ in 0..2 {
        let remote = pull(net, s)?;
        let (rev, merged) = match &remote {
            Some((r, rev, _)) => (*rev, merge(Some(&mine), Some(&crate::guardado::Save::migrate(r.clone()).0)).unwrap()),
            None => (-1, mine.clone()),
        };
        let mut up = merged.clone();
        fold(&mut up, dev);
        match push(net, s, &up, rev + 1) {
            Ok(()) => return Ok(up),
            Err(e) if e == "busy" => last = e,
            Err(e) => return Err(e),
        }
    }
    Err(last)
}

// ------------------------------------------------------------------ el hilo de la nube

pub enum Job {
    Login(String, String),
    Sync(Value),
}

pub enum Done {
    Login(Result<Sess, String>),
    /// La partida juntada (y la sesión, con el token renovado).
    Sync(Result<Value, String>, Sess),
}

/// La nube en segundo plano: se le mandan trabajos y se recogen en `poll` (un trabajo cada vez).
pub struct Cloud {
    tx: Sender<(Job, Option<Sess>)>,
    rx: Receiver<Done>,
    pub busy: bool,
    pub sess: Option<Sess>,
    /// Último aviso (es, en) y si fue un fallo.
    pub msg: Option<(String, String, bool)>,
    /// Cuándo fue la última vuelta buena (ms).
    pub last_ok: u64,
}

impl Cloud {
    pub fn new(mut net: Box<dyn Net>, key: &'static str, dev: String) -> Cloud {
        let (tx, jrx) = channel::<(Job, Option<Sess>)>();
        let (dtx, rx) = channel::<Done>();
        std::thread::spawn(move || {
            while let Ok((job, sess)) = jrx.recv() {
                let d = match job {
                    Job::Login(e, p) => Done::Login(login(net.as_mut(), key, &e, &p)),
                    Job::Sync(local) => {
                        let mut s = sess.unwrap_or_default();
                        let r = sync(net.as_mut(), key, &mut s, &local, &dev);
                        Done::Sync(r, s)
                    }
                };
                if dtx.send(d).is_err() {
                    break;
                }
            }
        });
        Cloud { tx, rx, busy: false, sess: None, msg: None, last_ok: 0 }
    }

    pub fn send(&mut self, j: Job) -> bool {
        if self.busy || (matches!(j, Job::Sync(_)) && self.sess.is_none()) {
            return false;
        }
        self.busy = self.tx.send((j, self.sess.clone())).is_ok();
        self.busy
    }

    /// Lo que haya acabado (sin esperar).
    pub fn poll(&mut self) -> Option<Done> {
        let d = self.rx.try_recv().ok()?;
        self.busy = false;
        Some(d)
    }

    /// Espera a que acabe lo que esté en marcha (al cerrar el juego), como mucho `ms`.
    pub fn wait(&mut self, ms: u64) -> Option<Done> {
        if !self.busy {
            return None;
        }
        let d = self.rx.recv_timeout(std::time::Duration::from_millis(ms)).ok()?;
        self.busy = false;
        Some(d)
    }
}

/// Nombre de este aparato para la libreta (`ps.dev` de la web): «d» y 8 letras o cifras.
pub fn new_dev(seed: u64) -> String {
    let mut x = seed ^ 0x9e37_79b9_7f4a_7c15;
    let mut s = String::from("w");
    for _ in 0..8 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        let c = (x % 36) as u8;
        s.push(if c < 10 { (b'0' + c) as char } else { (b'a' + c - 10) as char });
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    #[test]
    fn libreta_suma_lo_de_los_dos_aparatos() {
        // Partida en común con 100 monedas; el PC gana 50 y el móvil gasta 30.
        let mut base = json!({ "coins": 100, "tickets": { "t1": 0, "t10": 0 }, "bag": {}, "tms": {}, "updated": 1 });
        fold(&mut base, "pc");
        let mut pc = base.clone();
        pc["coins"] = json!(150);
        pc["updated"] = json!(5);
        fold(&mut pc, "pc");
        let mut movil = base.clone();
        movil["coins"] = json!(70);
        movil["updated"] = json!(9);
        fold(&mut movil, "movil");
        let r = merge(Some(&pc), Some(&movil)).unwrap();
        assert_eq!(r["coins"], json!(120));
        // Y juntar otra vez lo mismo no cambia nada.
        let r2 = merge(Some(&r), Some(&movil)).unwrap();
        assert_eq!(r2["coins"], json!(120));
    }

    #[test]
    fn sin_libreta_cuenta_como_base() {
        let a = json!({ "coins": 40, "tickets": { "t1": 2, "t10": 0 }, "bag": { "menta": 1 }, "updated": 1 });
        let l = led_of(&a, "x");
        assert_eq!(l["base"]["c"], json!([40, 0]));
        assert_eq!(l["base"]["b:menta"], json!([1, 0]));
    }

    #[test]
    fn lo_conseguido_no_se_pierde() {
        let a = json!({ "updated": 10, "owned": { "25": { "at": 5 } }, "stats": { "runs": 3, "bestTime": 100 }, "legends": {}, "upgrades": { "hp": 1 }, "prec": { "25": [10, 2, 0, 0] } });
        let b = json!({ "updated": 2, "owned": { "1": { "at": 1 }, "25": { "at": 2 } }, "stats": { "runs": 1, "bestTime": 300 }, "legends": { "150": true }, "upgrades": { "hp": 3 }, "prec": { "25": [5, 7, 0, 1] } });
        let r = merge(Some(&a), Some(&b)).unwrap();
        assert!(r["owned"]["1"].is_object());
        assert_eq!(r["owned"]["25"]["at"], json!(2));
        assert_eq!(f(&r["stats"]["runs"]), 3.0);
        assert_eq!(f(&r["stats"]["bestTime"]), 300.0);
        assert_eq!(r["legends"]["150"], json!(true));
        assert_eq!(f(&r["upgrades"]["hp"]), 3.0);
        assert_eq!(r["prec"]["25"], json!([10, 7, 0, 1]));
        assert_eq!(r["updated"], json!(10));
    }

    #[test]
    fn modos_y_misiones() {
        let a = json!({ "updated": 9, "modes": { "endless": { "t": 100 }, "daily": { "d": "2026-12-12", "t": 50, "n": 1 } },
            "missions": { "day": "x", "daily": [{ "id": "k", "prog": 2 }] } });
        let b = json!({ "updated": 1, "modes": { "endless": { "t": 300 }, "daily": { "d": "2026-12-12", "t": 80, "paid": true, "n": 2 } },
            "missions": { "day": "x", "daily": [{ "id": "k", "prog": 5, "claimed": true }] } });
        let r = merge(Some(&a), Some(&b)).unwrap();
        assert_eq!(f(&r["modes"]["endless"]["t"]), 300.0);
        assert_eq!(f(&r["modes"]["daily"]["t"]), 80.0);
        assert_eq!(r["modes"]["daily"]["paid"], json!(true));
        assert_eq!(f(&r["missions"]["daily"][0]["prog"]), 5.0);
        assert_eq!(r["missions"]["daily"][0]["claimed"], json!(true));
    }

    #[test]
    fn firestore_ida_y_vuelta() {
        let v = json!({ "a": 1, "b": 2.5, "c": "x", "d": [true, null, { "e": -3 }], "f": {} });
        let fs = to_fs(&v);
        assert_eq!(fs["mapValue"]["fields"]["a"], json!({ "integerValue": "1" }));
        assert_eq!(fs["mapValue"]["fields"]["b"], json!({ "doubleValue": 2.5 }));
        assert_eq!(from_fs(&fs), v);
        // 3.0 de un f64 va como entero (como el SDK con 3).
        assert_eq!(to_fs(&json!(3.0)), json!({ "integerValue": "3" }));
    }

    /// Red falsa: respuestas en cola y lo que se pidió.
    struct Fake {
        out: VecDeque<(u16, String)>,
        log: std::sync::Arc<std::sync::Mutex<Vec<(String, String, String)>>>,
    }
    impl Net for Fake {
        fn req(&mut self, m: &str, url: &str, _h: &[(&str, &str)], body: &str) -> Result<(u16, String), String> {
            self.log.lock().unwrap().push((m.into(), url.into(), body.into()));
            self.out.pop_front().ok_or_else(|| "net".to_string())
        }
    }

    #[test]
    fn vuelta_baja_junta_y_sube_con_rev_mas_uno() {
        let remote = json!({ "fields": { "save": to_fs(&json!({ "coins": 900, "updated": 50, "owned": { "4": { "at": 1 } } })), "rev": { "integerValue": "7" } } });
        let log = std::sync::Arc::new(std::sync::Mutex::new(vec![]));
        let mut net = Fake { out: VecDeque::from(vec![(200, remote.to_string()), (200, "{}".into())]), log: log.clone() };
        let mut s = Sess { uid: "u1".into(), token: "t".into(), exp: u64::MAX, ..Default::default() };
        let local = crate::guardado::Save::new("yo").0;
        let r = sync(&mut net, "k", &mut s, &local, "pc").unwrap();
        assert!(r["owned"]["4"].is_object());
        let l = log.lock().unwrap();
        assert_eq!(l.len(), 2);
        assert!(l[0].1.ends_with("/saves/u1"));
        let body: Value = serde_json::from_str(&l[1].2).unwrap();
        assert_eq!(body["writes"][0]["update"]["fields"]["rev"], json!({ "integerValue": "8" }));
        assert_eq!(body["writes"][0]["updateTransforms"][0]["fieldPath"], json!("updatedAt"));
        // Las monedas: las 900 de la nube cuentan (base) más lo de aquí, sin duplicar.
        assert!(f(&r["coins"]) >= 900.0);
    }

    #[test]
    fn partida_nueva_en_la_nube_va_con_rev_cero() {
        let log = std::sync::Arc::new(std::sync::Mutex::new(vec![]));
        let mut net = Fake { out: VecDeque::from(vec![(404, "{}".into()), (200, "{}".into())]), log: log.clone() };
        let mut s = Sess { uid: "u1".into(), token: "t".into(), exp: u64::MAX, ..Default::default() };
        sync(&mut net, "k", &mut s, &crate::guardado::Save::new("yo").0, "pc").unwrap();
        let body: Value = serde_json::from_str(&log.lock().unwrap()[1].2).unwrap();
        assert_eq!(body["writes"][0]["update"]["fields"]["rev"], json!({ "integerValue": "0" }));
    }

    #[test]
    fn errores_de_entrada_en_castellano() {
        let mut net = Fake { out: VecDeque::from(vec![(400, r#"{"error":{"message":"INVALID_LOGIN_CREDENTIALS"}}"#.into())]), log: Default::default() };
        let e = login(&mut net, "k", "a@b.c", "x").unwrap_err();
        assert_eq!(err_text(&e).0, "Correo o contraseña incorrectos.");
    }

    #[test]
    fn nombre_de_aparato() {
        let d = new_dev(42);
        assert_eq!(d.len(), 9);
        assert!(d.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()));
    }
}
