//! Lee los datos de sprites de la web (`js/data/sprites-meta.js`) sin copiarlos:
//! el juego nativo y la web comparten `assets/` y `js/data/`.

use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Anim {
    pub w: u32,
    pub h: u32,
    pub frames: u32,
    pub rows: u32,
    /// Duración de cada fotograma en 1/60 s (la primera; basta para el prototipo).
    pub dur: u32,
    pub ax: f32,
    pub ay: f32,
}

/// Busca la carpeta del repositorio (la que tiene `assets/pokemon` y `js/data`)
/// desde la carpeta actual y la del .exe, subiendo como mucho 5 niveles.
pub fn find_root() -> Option<PathBuf> {
    let mut starts = vec![];
    if let Ok(c) = std::env::current_dir() {
        starts.push(c);
    }
    if let Ok(e) = std::env::current_exe() {
        if let Some(d) = e.parent() {
            starts.push(d.to_path_buf());
        }
    }
    for s in starts {
        let mut d: Option<&Path> = Some(&s);
        for _ in 0..6 {
            let Some(dir) = d else { break };
            if dir.join("assets/pokemon").is_dir() && dir.join("js/data/sprites-meta.js").is_file() {
                return Some(dir.to_path_buf());
            }
            d = dir.parent();
        }
    }
    None
}

/// Saca la animación `anim` del Pokémon `id` del texto de sprites-meta.js.
pub fn parse_anim(src: &str, id: u32, anim: &str) -> Option<Anim> {
    let head = format!("  {id}: ");
    let line = src.lines().find(|l| l.starts_with(&head))?;
    let json = line[head.len()..].trim_end().trim_end_matches(',');
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let a = v.get("a")?.get(anim)?;
    let n = |k: &str| a.get(k).and_then(|x| x.as_f64());
    Some(Anim {
        w: n("w")? as u32,
        h: n("h")? as u32,
        frames: n("n")? as u32,
        rows: n("r")? as u32,
        dur: a.get("d").and_then(|d| d.get(0)).and_then(|x| x.as_u64()).unwrap_or(8) as u32,
        ax: n("ax")? as f32,
        ay: n("ay")? as f32,
    })
}

/// Fila del sprite según hacia dónde mira (0 abajo, 2 derecha, 4 arriba, 6 izquierda...).
pub fn row_for(dx: f32, dy: f32) -> u32 {
    if dx.abs() < 1e-4 && dy.abs() < 1e-4 {
        return 0;
    }
    // Ángulo con 0 = abajo y girando hacia la derecha (como las filas de SpriteCollab).
    let a = dx.atan2(dy); // abajo = 0, derecha = +90°
    let oct = ((a / (std::f32::consts::PI / 4.0)).round() as i32).rem_euclid(8);
    // oct: 0 abajo, 1 abajo-dcha, 2 dcha, 3 arriba-dcha, 4 arriba, -3→5 arriba-izq, -2→6 izq, -1→7 abajo-izq
    oct as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lee_pikachu_del_repo() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let src = std::fs::read_to_string(root.join("js/data/sprites-meta.js")).unwrap();
        let a = parse_anim(&src, 25, "Walk").unwrap();
        assert_eq!((a.w, a.h, a.frames, a.rows), (32, 40, 4, 8));
        assert!(root.join("assets/pokemon/25/Walk.png").is_file());
        assert!(parse_anim(&src, 19, "Walk").is_some());
        assert!(parse_anim(&src, 16, "Walk").is_some());
    }

    #[test]
    fn filas_por_direccion() {
        assert_eq!(row_for(0.0, 1.0), 0);
        assert_eq!(row_for(1.0, 0.0), 2);
        assert_eq!(row_for(0.0, -1.0), 4);
        assert_eq!(row_for(-1.0, 0.0), 6);
        assert_eq!(row_for(-1.0, 1.0), 7);
        assert_eq!(row_for(1.0, 1.0), 1);
    }
}
