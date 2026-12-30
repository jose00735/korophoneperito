//! Los peritajes en el disco. Llevan IMEI y serie: solo su dueño los puede leer.
use crate::informe::Precio;
use crate::lectura::Lectura;
use crate::preguntas::Respuestas;
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Serialize, Deserialize)]
pub struct Guardado {
    pub fecha: String,
    pub lectura: Lectura,
    #[serde(default)]
    pub respuestas: Respuestas,
    pub precio: Option<f64>,
    pub pedido: Option<f64>,
    pub moneda: String,
}

impl Guardado {
    pub fn nuevo(lectura: Lectura) -> Guardado {
        Guardado { fecha: ahora("+%Y-%m-%d %H:%M"), lectura, respuestas: Respuestas::new(), precio: None, pedido: None, moneda: "COP".into() }
    }
    pub fn precios(&self) -> Precio {
        Precio { mercado: self.precio, pedido: self.pedido, moneda: self.moneda.clone() }
    }
    pub fn abrir(f: &Path) -> Result<Guardado, String> {
        let s = std::fs::read_to_string(f).map_err(|e| format!("{}: {e}", f.display()))?;
        serde_json::from_str(&s).map_err(|e| format!("{}: {e}", f.display()))
    }
    /// Sin extensión: el reporte y sus datos se llaman igual.
    pub fn nombre(&self) -> String {
        let serie: String = self.lectura.serie.iter().flat_map(|s| s.chars()).filter(char::is_ascii_alphanumeric).collect();
        format!("iPhone15ProMax-{}-{}", if serie.is_empty() { "sin-serie" } else { &serie }, ahora("+%Y%m%d-%H%M%S"))
    }
    pub fn guardar(&self, f: &Path) -> Result<(), String> {
        escribir(f, &serde_json::to_string_pretty(self).map_err(|e| e.to_string())?)
    }
}

fn salida(args: &[&str]) -> Option<String> {
    let o = Command::new(args[0]).args(&args[1..]).output().ok().filter(|o| o.status.success())?;
    Some(String::from_utf8_lossy(&o.stdout).trim().to_string()).filter(|s| !s.is_empty())
}
pub fn ahora(format: &str) -> String {
    salida(&["date", format]).unwrap_or_default()
}
pub fn carpeta() -> PathBuf {
    salida(&["xdg-user-dir", "DOCUMENTS"]).map(|d| PathBuf::from(d).join("korophoneperito")).unwrap_or_else(|| "korophoneperito".into())
}

/// Primero al lado y luego en su sitio: si algo falla a la mitad, queda lo anterior.
pub fn escribir(f: &Path, text: &str) -> Result<(), String> {
    let e = |e: std::io::Error| format!("{}: {e}", f.display());
    if let Some(d) = f.parent() { std::fs::create_dir_all(d).map_err(e)? }
    let mut name = f.file_name().unwrap_or_default().to_os_string();
    name.push(".parte");
    let part = f.with_file_name(name);
    let _ = std::fs::remove_file(&part);
    std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&part).and_then(|mut o| o.write_all(text.as_bytes())).map_err(e)?;
    std::fs::rename(&part, f).map_err(e)
}

/// Los guardados, del más nuevo al más viejo.
pub fn lista(dir: &Path) -> Vec<(PathBuf, Guardado)> {
    let mut out: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|f| f.path()).filter(|f| f.extension().is_some_and(|e| e == "json"))
        .filter_map(|f| Guardado::abrir(&f).ok().map(|g| (f, g))).collect();
    out.sort_by(|a, b| (&b.1.fecha, &b.0).cmp(&(&a.1.fecha, &a.0)));
    out
}

/// «2.800.000», «2800000» y «$2,800,000» son lo mismo. Sin centavos.
pub fn leer_precio(s: &str) -> Option<f64> {
    let s = s.trim().trim_start_matches('$').trim();
    if s.is_empty() || !s.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | ' ')) { return None }
    // Un separador que no va seguido de tres cifras sería de centavos: mejor preguntar que cobrar mil veces más
    if s.split(['.', ',', ' ']).skip(1).any(|g| g.len() != 3) { return None }
    s.chars().filter(char::is_ascii_digit).collect::<String>().parse().ok().filter(|n| *n > 0.0)
}
