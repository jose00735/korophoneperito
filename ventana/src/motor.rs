//! Lo que pasa detrás de la ventana: vigila el cable, lee el iPhone y guarda cada respuesta en cuanto se da.
use korophoneperito::conexion::{self, Paso};
use korophoneperito::evaluar::{Peritaje, evaluar};
use korophoneperito::firmware::{self, Lista};
use korophoneperito::guardado::{self, Guardado, ahora};
use korophoneperito::lectura::{self, Lectura};
use korophoneperito::tarifas::{self, Tarifas};
use korophoneperito::{NOMBRE_MODELO, cable, informe, preguntas};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

struct Estado {
    /// Sube con cada cambio, para que la interfaz sepa si hay algo nuevo.
    v: u64,
    fase: &'static str,
    texto: String,
    /// De 0 a 1 mientras lee.
    avance: f64,
    /// El iPhone conectado que ya se leyó, y dónde quedó.
    leido: Option<(String, PathBuf)>,
    abierto: Option<(PathBuf, Guardado)>,
    releer: bool,
    versiones: Lista,
    tarifas: Tarifas,
    aviso: Option<String>,
}

#[derive(Clone)]
pub struct Motor {
    e: Arc<Mutex<Estado>>,
    dir: PathBuf,
}

impl Motor {
    pub fn nuevo() -> Motor {
        let (tarifas, aviso) = match tarifas::cargar() {
            Ok(t) => (t, None),
            Err(e) => (tarifas::incluidas(), Some(format!("No usé tus rebajas. {e}"))),
        };
        let e = Estado { v: 1, fase: "nada", texto: String::new(), avance: 0.0, leido: None, abierto: None, releer: false, versiones: firmware::incluida(), tarifas, aviso };
        let m = Motor { e: Arc::new(Mutex::new(e)), dir: guardado::carpeta() };
        let (a, b) = (m.clone(), m.clone());
        std::thread::spawn(move || a.vigilar());
        if std::env::var_os("KOROPERITO_SIN_RED").is_none() {
            std::thread::spawn(move || if let Some(l) = firmware::de_hoy() { b.cambiar(|e| e.versiones = l) });
        }
        m
    }
    fn mirar(&self) -> MutexGuard<'_, Estado> {
        self.e.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn cambiar<T>(&self, f: impl FnOnce(&mut Estado) -> T) -> T {
        let mut e = self.mirar();
        e.v += 1;
        f(&mut e)
    }
    fn fase(&self, fase: &'static str, texto: &str) {
        let same = { let e = self.mirar(); e.fase == fase && e.texto == texto };
        if !same { self.cambiar(|e| { e.fase = fase; e.texto = texto.into(); }) }
    }

    fn vigilar(&self) {
        let mut desde = Instant::now();
        let mut fallos = 0;
        // Tras un «No confiar» no se insiste: cada intento haría saltar la pregunta en el teléfono
        let mut quieto = false;
        loop {
            std::thread::sleep(Duration::from_millis(900));
            let list = cable::conectados();
            let (releer, leido) = { let e = self.mirar(); (e.releer, e.leido.clone()) };
            if list.is_empty() {
                (quieto, fallos) = (false, 0);
                if leido.is_some() || releer { self.cambiar(|e| { e.leido = None; e.releer = false; }); desde = Instant::now() }
                self.fase("nada", if desde.elapsed() > Duration::from_secs(20) { "cable" } else { "" });
                continue;
            }
            if releer { (quieto, fallos) = (false, 0) }
            if quieto { continue }
            if !releer && leido.as_ref().is_some_and(|(u, _)| list == [u.clone()]) {
                self.fase("listo", "");
                continue;
            }
            match conexion::intentar() {
                Paso::Nada => {}
                Paso::Varios => self.fase("varios", ""),
                Paso::OtroModelo(m) => self.fase("otro", &m),
                Paso::Clave => self.fase("clave", ""),
                Paso::Confiar => self.fase("confiar", ""),
                Paso::NoConfio => { quieto = true; self.fase("noconfio", ""); self.cambiar(|e| e.releer = false) }
                Paso::Rechazado(udid, why) => { let l = lectura::rechazado(&udid, why); self.recibir(udid, l) }
                Paso::Listo(udid, t) => {
                    let mut n = 0.0;
                    let l = conexion::leer(&udid, &t, &mut |s| { self.cambiar(|e| { e.fase = "leyendo"; e.texto = s.into(); e.avance = n / 5.0; }); n += 1.0; });
                    if let Some(l) = l { self.recibir(udid, l) }
                }
                Paso::Error(c) => {
                    fallos += 1;
                    if fallos > 5 { quieto = true; self.fase("error", &c.to_string()); self.cambiar(|e| e.releer = false) }
                }
            }
        }
    }

    fn recibir(&self, udid: String, l: Lectura) {
        let hoy = ahora("+%Y-%m-%d");
        let antes = self.mirar().leido.clone().filter(|(u, _)| *u == udid).map(|(_, f)| f);
        // El mismo teléfono, el mismo día: se conserva lo que ya respondiste. Otro día se empieza de nuevo, porque pudo cambiar
        let seguir = guardado::lista(&self.dir).into_iter().find(|(f, g)| Some(f) == antes.as_ref() || (l.serie.is_some() && g.lectura.serie == l.serie && g.fecha.starts_with(&hoy) && !hoy.is_empty()));
        let (f, g) = match seguir {
            Some((f, g)) => (f, Guardado { fecha: ahora("+%Y-%m-%d %H:%M"), lectura: l, ..g }),
            None => { let g = Guardado::nuevo(l); (self.dir.join(format!("{}.json", g.nombre())), g) }
        };
        let saved = g.guardar(&f);
        self.cambiar(|e| {
            e.leido = Some((udid, f.clone()));
            e.abierto = Some((f, g));
            (e.releer, e.fase, e.texto) = (false, "listo", String::new());
            e.aviso = saved.err();
        });
    }

    /// Cambia el peritaje abierto y lo guarda.
    fn editar(&self, f: impl FnOnce(&mut Guardado) -> Result<(), String>) -> Result<(), String> {
        self.cambiar(|e| {
            let (path, g) = e.abierto.as_mut().ok_or("No hay ningún peritaje abierto")?;
            let mut new = g.clone();
            f(&mut new)?;
            new.guardar(path)?;
            *g = new;
            Ok(())
        })
    }

    fn todo(&self) -> Value {
        // Los archivos se leen sin tener el estado agarrado
        let list = guardado::lista(&self.dir);
        let e = self.mirar();
        let mirar = |g: &Guardado| evaluar(&g.lectura, &g.respuestas, &e.versiones, &e.tarifas);
        let nombre = |f: &Path| f.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let list: Vec<Value> = list.iter().map(|(f, g)| json!({
            "id": nombre(f), "nombre": g.lectura.nombre.as_deref().unwrap_or("iPhone"), "fecha": g.fecha, "serie": g.lectura.serie, "veredicto": mirar(g).veredicto,
        })).collect();
        let actual = e.abierto.as_ref().map(|(f, g)| {
            let p: Peritaje = mirar(g);
            let (titular, motivo) = informe::titular(p.veredicto);
            json!({
                "id": nombre(f), "fecha": g.fecha, "lectura": g.lectura, "conectado": e.leido.as_ref().is_some_and(|(_, x)| x == f), "respuestas": g.respuestas,
                "precio": g.precio, "pedido": g.pedido, "moneda": g.moneda, "titular": titular, "motivo": motivo, "cuentas": informe::cuentas(&p, &g.precios()), "peritaje": p,
                "salud": g.lectura.bateria.as_ref().and_then(|b| b.salud()),
                "preguntas": preguntas::todas().iter().map(|q| json!({
                    "id": q.id, "grupo": q.grupo, "titulo": q.titulo, "como": q.como, "critica": q.critica, "pista": preguntas::pista(q.id, &g.lectura),
                    "opciones": q.opciones.iter().map(|o| json!({ "texto": o.texto, "estado": o.estado })).collect::<Vec<_>>(),
                })).collect::<Vec<_>>(),
            })
        });
        json!({ "v": e.v, "fase": e.fase, "texto": e.texto, "avance": e.avance, "modelo": NOMBRE_MODELO, "aviso": e.aviso, "lista": list, "actual": actual, "notas": informe::NOTAS, "version": env!("CARGO_PKG_VERSION") })
    }

    /// Lo único que la interfaz puede pedir.
    pub fn contestar(&self, what: &str, q: &HashMap<String, String>) -> Result<Value, String> {
        let dato = |k: &str| q.get(k).map(String::as_str).unwrap_or("");
        match what {
            "estado" => if dato("v") == self.mirar().v.to_string() { return Ok(json!({})) },
            "releer" => self.cambiar(|e| e.releer = true),
            "abrir" => {
                let (f, g) = guardado::lista(&self.dir).into_iter().find(|(f, _)| f.file_stem().is_some_and(|n| n == dato("id"))).ok_or("Ese peritaje ya no está")?;
                self.cambiar(|e| e.abierto = Some((f, g)));
            }
            "responder" => {
                let all = preguntas::todas();
                let p = all.iter().find(|p| p.id == dato("id")).ok_or("?")?;
                let n = dato("n").parse::<usize>().ok().filter(|n| *n < p.opciones.len());
                self.editar(|g| { match n { Some(n) => g.respuestas.insert(p.id.into(), n), None => g.respuestas.remove(p.id) }; Ok(()) })?;
            }
            "precio" => {
                let leer = |k: &str| if dato(k).trim().is_empty() { Ok(None) } else { guardado::leer_precio(dato(k)).map(Some).ok_or(format!("No entiendo «{}»: escribe solo el número, sin centavos", dato(k))) };
                let (precio, pedido) = (leer("mercado")?, leer("pedido")?);
                let moneda: String = dato("moneda").chars().filter(|c| c.is_alphabetic()).take(4).collect::<String>().to_uppercase();
                self.editar(|g| { (g.precio, g.pedido) = (precio, pedido); if !moneda.is_empty() { g.moneda = moneda } Ok(()) })?;
            }
            "reporte" => {
                let (f, html) = {
                    let e = self.mirar();
                    let (f, g) = e.abierto.as_ref().ok_or("No hay ningún peritaje abierto")?;
                    let p = evaluar(&g.lectura, &g.respuestas, &e.versiones, &e.tarifas);
                    (f.with_extension("html"), informe::html(&p, &g.lectura, &g.precios(), &g.fecha))
                };
                guardado::escribir(&f, &html)?;
                abrir_fuera(&f.to_string_lossy())?;
                return Ok(json!({ "archivo": f }));
            }
            "carpeta" => { abrir_fuera(&self.dir.to_string_lossy())?; return Ok(json!({})) }
            "enlace" => {
                abrir_fuera(match dato("q") {
                    "imei" => "https://www.imeicolombia.com.co",
                    "garantia" => "https://checkcoverage.apple.com",
                    _ => return Err("?".into()),
                })?;
                return Ok(json!({}));
            }
            "copiar" => {
                let l = self.mirar().abierto.as_ref().map(|(_, g)| g.lectura.clone()).unwrap_or_default();
                let text = match dato("q") { "imei" => l.imei, "imei2" => l.imei2, "serie" => l.serie, _ => None }.ok_or("El iPhone no lo dijo")?;
                let ok = Command::new("busctl").args(["--user", "call", "org.kde.klipper", "/klipper", "org.kde.klipper.klipper", "setClipboardContents", "s", &text]).output().is_ok_and(|o| o.status.success());
                return if ok { Ok(json!({})) } else { Err("No pude copiarlo al portapapeles".into()) };
            }
            _ => return Err("?".into()),
        }
        Ok(self.todo())
    }
}

fn abrir_fuera(what: &str) -> Result<(), String> {
    let mut c = Command::new("xdg-open").arg(what).stdin(std::process::Stdio::null()).spawn().map_err(|e| format!("xdg-open: {e}"))?;
    std::thread::spawn(move || c.wait());
    Ok(())
}
