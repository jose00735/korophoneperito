//! Cuánto baja el precio cada hallazgo, en % (mínimo, máximo, por qué). El nombre antes del punto es la zona:
//! dentro de una zona solo cuenta lo peor, porque una misma reparación lo arregla.
use std::collections::BTreeMap;
use std::path::PathBuf;

pub type Tarifas = BTreeMap<String, (f64, f64, String)>;
pub const INCLUIDAS: &str = include_str!("../datos/tarifas.json");

pub fn archivo() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".config")))?;
    Some(base.join("korophoneperito/tarifas.json"))
}

pub fn incluidas() -> Tarifas {
    serde_json::from_str(INCLUIDAS).expect("datos/tarifas.json")
}

/// Las del programa, con las tuyas encima si guardaste un archivo propio.
pub fn cargar() -> Result<Tarifas, String> {
    let mut t = incluidas();
    let Some(f) = archivo().filter(|f| f.exists()) else { return Ok(t) };
    let own = std::fs::read_to_string(&f).map_err(|e| format!("{}: {e}", f.display()))?;
    let own: Tarifas = serde_json::from_str(&own).map_err(|e| format!("{}: {e}", f.display()))?;
    for (k, v) in own {
        if !t.contains_key(&k) { return Err(format!("{}: no existe «{k}»", f.display())) }
        if !(0.0 <= v.0 && v.0 <= v.1 && v.1 <= 100.0) { return Err(format!("{}: en «{k}» debe ser 0 ≤ mínimo ≤ máximo ≤ 100", f.display())) }
        t.insert(k, v);
    }
    Ok(t)
}
