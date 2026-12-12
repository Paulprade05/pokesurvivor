//! Naturaleza de cada Pokémon (mons.js + natures.js): +10 % a un stat y −10 % a otro.
//!
//! Lo que le TOCÓ no se guarda: sale fijo para cada partida guardada y Pokémon (semilla: fecha de
//! creación de la partida + nº de la Pokédex), igual que en la web. Lo cambiado con Menta va en
//! save.pnat. En el desafío del día, todos con «Fuerte» (neutra).

/// (id, [es, en], sube, baja). Stats: pa Ataque · sa Ataque Especial · df Defensa · sd Defensa Especial · spd Velocidad.
pub type Nature = (&'static str, [&'static str; 2], &'static str, &'static str);

pub const NATURES: [Nature; 25] = [
    ("hardy", ["Fuerte", "Hardy"], "", ""),
    ("bold", ["Osada", "Bold"], "df", "pa"),
    ("modest", ["Modesta", "Modest"], "sa", "pa"),
    ("calm", ["Serena", "Calm"], "sd", "pa"),
    ("timid", ["Miedosa", "Timid"], "spd", "pa"),
    ("lonely", ["Huraña", "Lonely"], "pa", "df"),
    ("docile", ["Dócil", "Docile"], "", ""),
    ("mild", ["Afable", "Mild"], "sa", "df"),
    ("gentle", ["Amable", "Gentle"], "sd", "df"),
    ("hasty", ["Activa", "Hasty"], "spd", "df"),
    ("adamant", ["Firme", "Adamant"], "pa", "sa"),
    ("impish", ["Agitada", "Impish"], "df", "sa"),
    ("bashful", ["Tímida", "Bashful"], "", ""),
    ("careful", ["Cauta", "Careful"], "sd", "sa"),
    ("rash", ["Alocada", "Rash"], "sa", "sd"),
    ("jolly", ["Alegre", "Jolly"], "spd", "sa"),
    ("naughty", ["Pícara", "Naughty"], "pa", "sd"),
    ("lax", ["Floja", "Lax"], "df", "sd"),
    ("quirky", ["Rara", "Quirky"], "", ""),
    ("naive", ["Ingenua", "Naive"], "spd", "sd"),
    ("brave", ["Audaz", "Brave"], "pa", "spd"),
    ("relaxed", ["Plácida", "Relaxed"], "df", "spd"),
    ("quiet", ["Mansa", "Quiet"], "sa", "spd"),
    ("sassy", ["Grosera", "Sassy"], "sd", "spd"),
    ("serious", ["Seria", "Serious"], "", ""),
];

pub fn nature_by(id: &str) -> Option<&'static Nature> {
    NATURES.iter().find(|n| n.0 == id)
}

/// hash de mons.js: FNV-1a y un remate, entre 0 y 1.
pub fn hash01(s: &str) -> f64 {
    let mut h: u32 = 2166136261;
    for c in s.encode_utf16() {
        h ^= c as u32;
        h = h.wrapping_mul(16777619);
    }
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1_e995);
    h ^= h >> 15;
    h as f64 / 4294967296.0
}

/// Un número de JavaScript pasado a texto (las fechas de creación son enteros).
pub(crate) fn js_num(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1e21 { format!("{}", v as i64) } else { format!("{v}") }
}

/// Número fijo para (partida, Pokémon, sal) (mons.js roll).
pub fn roll(created: f64, dex: u32, salt: &str) -> f64 {
    hash01(&format!("{}:{}:{}", js_num(created), dex, salt))
}

/// Hueco de habilidad que le tocó (rolledSlot): la oculta 1 de cada 20 si tiene; si no, 0 o 1.
pub fn rolled_slot(l: &[String; 3], dex: u32, created: f64) -> usize {
    if !l[2].is_empty() && roll(created, dex, "hid") < 1.0 / 20.0 {
        return 2;
    }
    if !l[1].is_empty() && roll(created, dex, "abil") < 0.5 {
        1
    } else {
        0
    }
}

/// La naturaleza que le tocó (sin Menta).
pub fn rolled_nature(dex: u32, created: f64) -> &'static Nature {
    &NATURES[(roll(created, dex, "nat") * NATURES.len() as f64) as usize]
}

/// ×1,1 al que sube y ×0,9 al que baja (formFor).
pub fn nat_k(n: &Nature, stat: &str) -> f32 {
    if n.2 == stat {
        1.1
    } else if n.3 == stat {
        0.9
    } else {
        1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_misma_naturaleza_que_la_web() {
        // Sacado con mons.js (hash y roll) en node.
        assert_eq!(rolled_nature(25, 1_765_500_000_000.0).0, "quiet");
        assert_eq!(rolled_nature(1, 0.0).0, "serious");
        assert_eq!(nat_k(nature_by("adamant").unwrap(), "pa"), 1.1);
        assert_eq!(nat_k(nature_by("adamant").unwrap(), "sa"), 0.9);
    }
}
