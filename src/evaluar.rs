//! Convierte lecturas y respuestas en hallazgos, un veredicto y cuánto baja el precio.
use crate::firmware::Lista;
use crate::lectura::{Lectura, imei_valido};
use crate::preguntas::{self, Respuestas};
use crate::tarifas::Tarifas;
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Estado { Bien, Info, Aviso, Falla, Bloqueo, SinDato }

#[derive(Debug, Clone, Serialize)]
pub struct Hallazgo {
    pub grupo: &'static str,
    pub titulo: String,
    pub estado: Estado,
    pub detalle: String,
    /// Leído del teléfono, o visto por ti.
    pub por_cable: bool,
    pub tarifa: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Veredicto { NoComprar, Incompleto, Negociar, Conforme }

#[derive(Debug, Clone, Serialize)]
pub struct Rebaja {
    pub motivo: String,
    pub minimo: f64,
    pub maximo: f64,
    pub base: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Peritaje {
    pub veredicto: Veredicto,
    pub hallazgos: Vec<Hallazgo>,
    pub rebajas: Vec<Rebaja>,
    /// Total en %, ya combinado.
    pub minimo: f64,
    pub maximo: f64,
    /// Lo imprescindible que quedó sin comprobar.
    pub pendientes: Vec<String>,
}

pub const GRUPOS: [&str; 8] = ["Identidad", "Bloqueos", "Firmware", "Batería", "Piezas", "Historial de fallos", "Estado físico", "Funciones"];

/// El orden de `preguntas::todas` para la capacidad máxima.
const SALUD: [(u64, u64); 4] = [(90, 100), (86, 89), (80, 85), (0, 79)];
const PIEZAS: [(&str, &str, &str); 9] = [
    ("Batería", "bateria.sin_serie", "pieza_bateria"),
    ("Pantalla", "pantalla.sin_serie", "pieza_pantalla"),
    ("Cristal de la pantalla", "", "pieza_pantalla"),
    ("Cámara principal", "trasera.camara_sin_serie", "pieza_trasera"),
    ("Cámara ultra gran angular", "trasera.camara_sin_serie", "pieza_trasera"),
    ("Cámara teleobjetivo", "trasera.camara_sin_serie", "pieza_trasera"),
    ("Cámara frontal", "frontal.camara_sin_serie", "pieza_frontal"),
    ("Cámara infrarroja (Face ID)", "", "pieza_frontal"),
    ("Proyector de puntos (Face ID)", "", "pieza_frontal"),
];

pub fn evaluar(l: &Lectura, r: &Respuestas, lista: &Lista, tarifas: &Tarifas) -> Peritaje {
    use Estado::*;
    let mut h: Vec<Hallazgo> = vec![];
    let mut poner = |grupo: &'static str, titulo: &str, estado, detalle: String, tarifa: &str| h.push(Hallazgo {
        grupo, titulo: titulo.into(), estado, detalle, por_cable: true, tarifa: (!tarifa.is_empty()).then(|| tarifa.into()),
    });
    let falta = || "El iPhone no lo dijo".to_string();

    // Identidad
    match (l.producto.as_deref(), l.placa_modelo.as_deref()) {
        (Some(p), b) if p == crate::MODELO && b.is_none_or(|b| b == "D84AP") => poner("Identidad", "Modelo", Bien, format!("{} ({p})", crate::NOMBRE_MODELO), ""),
        (Some(p), b) => poner("Identidad", "Modelo", Bloqueo, format!("No es un {}: dice {p} {}", crate::NOMBRE_MODELO, b.unwrap_or("")), ""),
        _ => poner("Identidad", "Modelo", SinDato, falta(), ""),
    }
    match l.modelo_venta.as_deref() {
        None => poner("Identidad", "Origen", SinDato, falta(), ""),
        Some(m) => {
            let full = format!("{m}{}", l.region.as_deref().unwrap_or(""));
            match m.chars().next() {
                Some('M') => poner("Identidad", "Origen", Bien, format!("{full}: vendido nuevo"), ""),
                Some('P') => poner("Identidad", "Origen", Bien, format!("{full}: vendido nuevo, con grabado"), ""),
                Some('F') => poner("Identidad", "Origen", Info, format!("{full}: reacondicionado por Apple"), "origen.reacondicionado"),
                Some('N') => poner("Identidad", "Origen", Info, format!("{full}: reemplazo entregado por Apple en garantía"), "origen.reacondicionado"),
                _ => poner("Identidad", "Origen", Aviso, format!("{full}: código poco común, compáralo con la caja"), ""),
            }
        }
    }
    if let Some(b) = l.capacidad {
        let gb = b as f64 / 1e9;
        match [256.0, 512.0, 1000.0].into_iter().find(|n| (gb / n - 1.0).abs() < 0.06) {
            Some(n) => poner("Identidad", "Capacidad", Bien, if n < 1000.0 { format!("{n} GB") } else { "1 TB".into() }, ""),
            None => poner("Identidad", "Capacidad", Aviso, format!("{gb:.0} GB: este modelo solo se vendió de 256 GB, 512 GB y 1 TB. Puede tener el chip de memoria cambiado"), ""),
        }
    }
    for (name, v) in [("Número de serie", &l.serie), ("Serie de la placa lógica", &l.serie_placa)] {
        match v {
            Some(v) => poner("Identidad", name, Info, v.clone(), ""),
            None => poner("Identidad", name, SinDato, falta(), ""),
        }
    }
    match &l.imei {
        None => poner("Identidad", "IMEI", SinDato, falta(), ""),
        Some(i) => for (name, i) in [("IMEI", Some(i)), ("IMEI 2", l.imei2.as_ref())] {
            let Some(i) = i else { continue };
            if imei_valido(i) { poner("Identidad", name, Bien, format!("{i} (bien formado; falta consultarlo)"), "") } else { poner("Identidad", name, Bloqueo, format!("{i}: no es un IMEI válido, puede estar alterado"), "") }
        },
    }

    // Bloqueos
    match l.rechazo.as_deref() {
        Some("empresa") => poner("Bloqueos", "Conexión", Bloqueo, "Una empresa prohíbe conectarlo a computadores: está gestionado".into(), ""),
        Some("buscar") => poner("Bloqueos", "Conexión", Bloqueo, "Rechaza la conexión por estar protegido con Buscar".into(), ""),
        _ => {}
    }
    match l.activacion.as_deref() {
        Some("Activated") => poner("Bloqueos", "Activación", Bien, "Activado".into(), ""),
        Some("Unactivated") => poner("Bloqueos", "Activación", SinDato, "Sin activar. Actívalo antes de pagar: si pide la cuenta de otra persona, está bloqueado".into(), ""),
        Some(a) => poner("Bloqueos", "Activación", Aviso, format!("Estado poco común: {a}"), ""),
        None => poner("Bloqueos", "Activación", SinDato, falta(), ""),
    }
    match l.buscar {
        Some(true) => poner("Bloqueos", "Buscar mi iPhone", Bloqueo, "Activado: el vendedor debe cerrar su cuenta de Apple. Si no, quedará bloqueado para ti".into(), ""),
        // Hay casos conocidos de iPhones bloqueados que contestan que no
        Some(false) => poner("Bloqueos", "Buscar mi iPhone", Info, "Dice desactivado, pero esta respuesta no es prueba: hay que verlo activarse sin cuenta".into(), ""),
        None => poner("Bloqueos", "Buscar mi iPhone", SinDato, falta(), ""),
    }
    match &l.gestion {
        None => poner("Bloqueos", "Gestión por una empresa", SinDato, falta(), ""),
        Some(g) => {
            let de = g.organizacion.as_ref().map(|o| format!(" por «{o}»")).unwrap_or_default();
            if g.supervisado == Some(true) || g.obligatorio == Some(true) || g.direccion.is_some() {
                poner("Bloqueos", "Gestión por una empresa", Bloqueo, format!("Gestionado{de}: pueden bloquearlo o borrarlo a distancia, y suele volver tras restaurarlo"), "");
            } else if g.supervisado.is_none() {
                poner("Bloqueos", "Gestión por una empresa", SinDato, falta(), "");
            } else {
                poner("Bloqueos", "Gestión por una empresa", Bien, "Sin supervisión en el teléfono. Si se borra, mira que al activarlo no aparezca «Gestión remota»".into(), "");
            }
            match &g.perfiles {
                Some(p) if p.is_empty() => poner("Bloqueos", "Perfiles instalados", Bien, "Ninguno".into(), ""),
                Some(p) => poner("Bloqueos", "Perfiles instalados", Aviso, format!("{}: pide quitarlos", p.join(", ")), ""),
                None => poner("Bloqueos", "Perfiles instalados", SinDato, falta(), ""),
            }
        }
    }
    if l.con_clave == Some(true) { poner("Bloqueos", "Código de desbloqueo", Aviso, "Tiene código: el vendedor debe quitarlo o borrar el iPhone".into(), "") }

    // Firmware
    match (&l.ios, &l.build) {
        (Some(v), Some(b)) => {
            let last = lista.versiones.first();
            match lista.versiones.iter().find(|x| &x.build == b) {
                Some(x) if &x.version != v => poner("Firmware", "iOS", Falla, format!("Dice iOS {v}, pero la compilación {b} es de iOS {}: el sistema está alterado", x.version), "software.jailbreak"),
                Some(_) if last.is_some_and(|x| &x.build == b) => poner("Firmware", "iOS", Bien, format!("{v} ({b}), oficial y al día"), ""),
                Some(_) => poner("Firmware", "iOS", Bien, format!("{v} ({b}), oficial. La última es {}", last.map_or("", |x| &x.version)), ""),
                None if b.ends_with(|c: char| c.is_ascii_lowercase()) => poner("Firmware", "iOS", Aviso, format!("{v} ({b}): versión beta"), "software.no_oficial"),
                None => poner("Firmware", "iOS", Aviso, format!("{v} ({b}) no está en la lista oficial ({}): puede ser muy nueva o no oficial", lista.actualizado), "software.no_oficial"),
            }
        }
        _ => poner("Firmware", "iOS", SinDato, falta(), ""),
    }
    match &l.modem {
        Some(m) => poner("Firmware", "Módem", Bien, format!("Responde, firmware {m}"), ""),
        None => poner("Firmware", "Módem", if l.rechazo.is_some() { SinDato } else { Aviso }, "No dice su firmware: comprueba bien la señal".into(), ""),
    }
    match (&l.apps_jailbreak, l.afc2) {
        (Some(a), _) if !a.is_empty() => poner("Firmware", "Jailbreak", Falla, format!("Encontrado: {}. Pide restaurarlo", a.join(", ")), "software.jailbreak"),
        (_, Some(true)) => poner("Firmware", "Jailbreak", Falla, "Da acceso a todo el sistema de archivos. Pide restaurarlo".into(), "software.jailbreak"),
        (Some(_), Some(false)) => poner("Firmware", "Jailbreak", Bien, "Sin rastros conocidos".into(), ""),
        _ => poner("Firmware", "Jailbreak", SinDato, falta(), ""),
    }

    // Batería
    let salud = l.bateria.as_ref().and_then(|b| b.salud());
    let vista = r.get("salud").copied();
    match (&l.bateria, salud) {
        (Some(b), Some(s)) => {
            // Si ya viste el número de iOS, ese es el que cuenta
            let tarifa = if vista.is_some() { "" } else { match s { 0..80 => "bateria.menos_80", 80..86 => "bateria.80_85", 86..90 => "bateria.86_89", _ => "" } };
            let estado = match s { 0..80 => Falla, 80..86 => Aviso, 86..90 => Info, _ => Bien };
            poner("Batería", "Salud por el cable", estado, format!("{s} % ({} de {} mAh)", b.maxima.unwrap_or(0), b.diseno.unwrap_or(0)), tarifa);
            if let Some((lo, hi)) = vista.and_then(|v| SALUD.get(v)) && (s + 8 < *lo || s > hi + 8) {
                poner("Batería", "Datos cruzados", Falla, format!("iOS muestra {lo}-{hi} % y el cable {s} %: posible batería manipulada"), "bateria.dudosa");
            }
            if b.diseno.is_some_and(|d| !(4200..=4650).contains(&d)) {
                poner("Batería", "Capacidad de fábrica", Aviso, format!("Declara {} mAh; la de este modelo ronda los 4422", b.diseno.unwrap_or(0)), "bateria.dudosa");
            }
        }
        _ => poner("Batería", "Salud por el cable", SinDato, falta(), ""),
    }
    match l.bateria.as_ref().and_then(|b| b.ciclos) {
        Some(c) if c < 30 => poner("Batería", "Ciclos de carga", Info, format!("{c}: muy pocos para un teléfono de 2023-2024. Batería cambiada o casi sin uso; compáralo con el historial de piezas"), ""),
        // Apple diseña las de este modelo para conservar el 80 % a los 1000 ciclos
        Some(c) => poner("Batería", "Ciclos de carga", if c > 1000 { Aviso } else { Bien }, format!("{c} de los 1000 para los que está hecha"), ""),
        None => poner("Batería", "Ciclos de carga", SinDato, falta(), ""),
    }

    // Piezas
    for (name, tarifa, question) in PIEZAS {
        match l.piezas.get(name) {
            Some(s) if !s.is_empty() => poner("Piezas", name, Info, format!("Serie {s} (presente; esto no prueba que sea la de fábrica)"), ""),
            Some(_) => {
                let dicho = r.contains_key(question);
                poner("Piezas", name, Aviso, "No da su número de serie: señal de pieza no original".into(), if dicho { "" } else { tarifa });
            }
            None => poner("Piezas", name, SinDato, falta(), ""),
        }
    }
    for (name, v, tarifa) in [("Validación de cámara trasera", &l.camara_trasera_valida, "trasera.camara_desconocida"), ("Validación de cámara frontal", &l.camara_frontal_valida, "frontal.camara_desconocida")] {
        match v.as_deref() {
            Some(v) if v.eq_ignore_ascii_case("pass") => poner("Piezas", name, Bien, "iOS la da por buena".into(), ""),
            Some(v) if v.to_lowercase().contains("fail") => poner("Piezas", name, Falla, format!("iOS la rechaza ({v})"), tarifa),
            Some(v) => poner("Piezas", name, Info, format!("iOS dice «{v}»"), ""),
            None => {}
        }
    }
    match l.faceid_prueba {
        Some(0) => poner("Piezas", "Autoprueba de Face ID", Bien, "Superada".into(), ""),
        Some(n) => poner("Piezas", "Autoprueba de Face ID", Aviso, format!("Código {n}: pruébalo con una cara"), ""),
        None => {}
    }
    if l.faceid_fabrica == Some(false) { poner("Piezas", "Datos de fábrica de Face ID", Aviso, "No validados: el módulo puede venir de otro iPhone".into(), "") }

    // Fallos
    match &l.panicos {
        None => poner("Historial de fallos", "Reinicios por fallo", SinDato, falta(), ""),
        Some(p) if p.is_empty() => poner("Historial de fallos", "Reinicios por fallo", Bien, "Ninguno guardado (si lo acaban de borrar, el historial empieza de cero)".into(), ""),
        Some(p) => {
            let pistas: std::collections::BTreeSet<&str> = p.iter().filter_map(|p| p.pista.as_deref()).collect();
            let grave = !pistas.is_empty() || p.len() >= 3;
            let mut d = format!("{} guardados; el último, {}", p.len(), p[0].archivo);
            if !pistas.is_empty() { d += &format!(". Pistas: {}", pistas.into_iter().collect::<Vec<_>>().join("; ")) }
            poner("Historial de fallos", "Reinicios por fallo", if grave { Falla } else { Aviso }, d, if grave { "placa.fallos" } else { "" });
        }
    }

    // Lo que viste tú
    let mut pendientes = vec![];
    for q in preguntas::todas() {
        let o = r.get(q.id).and_then(|i| q.opciones.get(*i));
        if q.critica && o.is_none_or(|o| o.estado == SinDato) { pendientes.push(q.titulo.to_string()) }
        h.push(Hallazgo {
            grupo: q.grupo, titulo: q.titulo.into(), por_cable: false,
            estado: o.map_or(SinDato, |o| o.estado),
            detalle: o.map_or("Sin comprobar", |o| o.texto).into(),
            tarifa: o.and_then(|o| o.tarifa).map(String::from),
        });
    }
    if l.activacion.as_deref() != Some("Activated") { pendientes.push("Activación".into()) }
    h.sort_by_key(|h| GRUPOS.iter().position(|g| *g == h.grupo));

    // Precio: de cada zona, solo lo peor; entre zonas, una rebaja sobre lo que queda de la anterior
    let mut rebajas: Vec<(String, Rebaja)> = vec![];
    for x in &h {
        let Some((k, (lo, hi, base))) = x.tarifa.as_ref().and_then(|t| tarifas.get_key_value(t)) else { continue };
        let zone = k.split('.').next().unwrap_or("").to_string();
        let new = Rebaja { motivo: x.titulo.clone(), minimo: *lo, maximo: *hi, base: base.clone() };
        match rebajas.iter_mut().find(|(z, _)| *z == zone) {
            Some((_, old)) => if (new.maximo, new.minimo) > (old.maximo, old.minimo) { *old = new },
            None => rebajas.push((zone, new)),
        }
    }
    let rebajas: Vec<Rebaja> = rebajas.into_iter().map(|(_, r)| r).collect();
    let total = |f: fn(&Rebaja) -> f64| 100.0 * (1.0 - rebajas.iter().map(|r| 1.0 - f(r) / 100.0).product::<f64>());
    let (minimo, maximo) = (total(|r| r.minimo), total(|r| r.maximo));
    let veredicto = if h.iter().any(|h| h.estado == Bloqueo) { Veredicto::NoComprar }
        else if !pendientes.is_empty() { Veredicto::Incompleto }
        else if maximo > 0.0 || h.iter().any(|h| matches!(h.estado, Aviso | Falla)) { Veredicto::Negociar }
        else { Veredicto::Conforme };
    Peritaje { veredicto, hallazgos: h, rebajas, minimo, maximo, pendientes }
}
