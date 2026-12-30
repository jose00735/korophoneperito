//! Contesta a la interfaz. Todo va en la dirección, porque Servo no pasa el cuerpo de las peticiones.
use crate::motor::Motor;
use crate::{Event, HOME};
use http::{HeaderMap, HeaderValue, StatusCode, header::CONTENT_TYPE};
use servo::{WebResourceLoad, WebResourceResponse};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use winit::event_loop::EventLoopProxy;

pub struct Reply {
    status: StatusCode,
    kind: &'static str,
    body: Vec<u8>,
}

fn send(load: WebResourceLoad, reply: Reply) {
    let mut headers = HeaderMap::new();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static(reply.kind));
    let url = load.request().url.clone().into_url();
    let mut i = load.intercept(WebResourceResponse::new(url).headers(headers).status_code(reply.status));
    i.send_body_data(reply.body);
    i.finish();
}

pub struct Api {
    proxy: EventLoopProxy<Event>,
    motor: Motor,
    waiting: RefCell<HashMap<u64, WebResourceLoad>>,
    next: Cell<u64>,
}

impl Api {
    pub fn new(proxy: EventLoopProxy<Event>) -> Api {
        Api { proxy, motor: Motor::nuevo(), waiting: RefCell::default(), next: Cell::default() }
    }
    pub fn handle(&self, load: WebResourceLoad) {
        let url = load.request().url.clone().into_url();
        if matches!(url.scheme(), "data" | "blob") { return }
        if !url.as_str().starts_with(HOME) {
            // La interfaz no tiene nada que hacer en la red
            return send(load, Reply { status: StatusCode::FORBIDDEN, kind: "text/plain", body: vec![] });
        }
        let path = url.path().trim_start_matches('/').to_string();
        let own: Option<(&'static str, &'static [u8])> = match path.as_str() {
            "" => Some(("text/html; charset=utf-8", include_bytes!("../ui/index.html"))),
            "estilo.css" => Some(("text/css; charset=utf-8", include_bytes!("../ui/estilo.css"))),
            "app.js" => Some(("text/javascript; charset=utf-8", include_bytes!("../ui/app.js"))),
            "iphone.svg" => Some(("image/svg+xml", include_bytes!("../ui/iphone.svg"))),
            "cable.svg" => Some(("image/svg+xml", include_bytes!("../ui/cable.svg"))),
            _ => None,
        };
        if let Some((kind, body)) = own {
            return send(load, Reply { status: StatusCode::OK, kind, body: body.into() });
        }
        if let Some(name) = path.strip_prefix("arte/") {
            let (kind, body) = arte(name);
            return send(load, Reply { status: StatusCode::OK, kind, body });
        }
        let query: HashMap<String, String> = url.query_pairs().into_owned().collect();
        let id = self.next.replace(self.next.get() + 1);
        self.waiting.borrow_mut().insert(id, load);
        let (proxy, motor) = (self.proxy.clone(), self.motor.clone());
        std::thread::spawn(move || {
            let reply = match motor.contestar(&path, &query) {
                Ok(v) => Reply { status: StatusCode::OK, kind: "application/json; charset=utf-8", body: v.to_string().into_bytes() },
                Err(e) => Reply { status: StatusCode::INTERNAL_SERVER_ERROR, kind: "text/plain; charset=utf-8", body: e.into_bytes() },
            };
            let _ = proxy.send_event(Event::Reply(id, reply));
        });
    }
    pub fn finish(&self, id: u64, reply: Reply) {
        if let Some(load) = self.waiting.borrow_mut().remove(&id) { send(load, reply) }
    }
}

/// El icono de Mavericks, si se trajo a este computador (herramientas/traer-mavericks.sh); si no, el propio.
fn arte(name: &str) -> (&'static str, Vec<u8>) {
    let (file, own): (_, &[u8]) = match name {
        "carpeta" => ("carpeta.icns", include_bytes!("../ui/arte/carpeta.svg")),
        "engrane" => ("engrane.icns", include_bytes!("../ui/arte/engrane.svg")),
        _ => ("documento.icns", include_bytes!("../ui/arte/documento.svg")),
    };
    let data = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/share")));
    let png = data.and_then(|d| std::fs::read(d.join("korophoneperito/mavericks").join(file)).ok()).and_then(|d| png(&d));
    png.map_or(("image/svg+xml", own.to_vec()), |p| ("image/png", p))
}

/// El dibujo de 128 puntos de un .icns: trozos con nombre, tamaño y contenido.
fn png(icns: &[u8]) -> Option<Vec<u8>> {
    let mut rest = icns.strip_prefix(b"icns")?.get(4..)?;
    loop {
        let size = u32::from_be_bytes(rest.get(4..8)?.try_into().ok()?) as usize;
        let body = rest.get(8..size)?;
        if &rest[..4] == b"ic07" && body.starts_with(b"\x89PNG") { return Some(body.to_vec()) }
        rest = &rest[size..];
    }
}

#[cfg(test)]
mod tests {
    use super::png;
    #[test]
    fn iconos() {
        let icns = |size: u32| [b"icns\0\0\0\0".as_slice(), b"TOC \0\0\0\x09x", b"ic07", &size.to_be_bytes(), b"\x89PNGzz"].concat();
        assert_eq!(png(&icns(14)).as_deref(), Some(b"\x89PNGzz".as_slice()));
        // Tamaños imposibles: ni se cae ni da vueltas para siempre
        for bad in [0, 7, 15, u32::MAX] { assert_eq!(png(&icns(bad)), None) }
        assert_eq!(png(b"otra cosa"), None);
    }
}
