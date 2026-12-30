//! Un intento de llegar al iPhone. Quien llama decide cuándo volver a intentar y cómo contarlo.
use crate::cable::{self, Negado, Telefono};
use crate::lectura::{self, Lectura};
use crate::{MODELO, limpio};

pub enum Paso {
    Nada,
    Varios,
    OtroModelo(String),
    Clave,
    Confiar,
    NoConfio,
    Listo(String, Telefono),
    /// No deja entrar, y eso ya dice algo malo de él.
    Rechazado(String, Negado),
    Error(i32),
}

pub fn intentar() -> Paso {
    let list = cable::conectados();
    let udid = match list.as_slice() {
        [] => return Paso::Nada,
        [one] => one.clone(),
        _ => return Paso::Varios,
    };
    // Se puede saber el modelo antes de que confíe
    let modelo = Telefono::abrir(&udid, false).ok().and_then(|t| t.valor(None, Some("ProductType"))).and_then(|v| v.into_string());
    if let Some(m) = modelo && m != MODELO { return Paso::OtroModelo(limpio(&m)) }
    match Telefono::abrir(&udid, true) {
        Ok(t) => Paso::Listo(udid, t),
        Err(Negado::EsperaConfiar) => Paso::Confiar,
        Err(Negado::ConClave) => Paso::Clave,
        Err(Negado::NoConfio) => Paso::NoConfio,
        Err(e @ (Negado::Empresa | Negado::Buscar)) => Paso::Rechazado(udid, e),
        Err(Negado::Otro(e)) => Paso::Error(e),
    }
}

/// Lee todo. `None` si lo desconectaron a la mitad: una lectura a medias parecería un iPhone que no contesta.
pub fn leer(udid: &str, t: &Telefono, avisar: &mut dyn FnMut(&str)) -> Option<Lectura> {
    let l = lectura::leer(t, avisar);
    cable::conectados().iter().any(|u| u == udid).then_some(l)
}
