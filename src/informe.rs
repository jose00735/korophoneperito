//! El reporte, en texto para la terminal y en una página que se puede imprimir.
use crate::evaluar::{Estado, GRUPOS, Peritaje, Veredicto};
use crate::lectura::Lectura;
use std::fmt::Write;

pub struct Precio {
    pub mercado: Option<f64>,
    pub pedido: Option<f64>,
    pub moneda: String,
}

pub fn dinero(n: f64, moneda: &str) -> String {
    let digits = format!("{:.0}", n.max(0.0));
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 { out.push('.') }
        out.push(c);
    }
    format!("$ {out} {moneda}")
}

pub fn titular(v: Veredicto) -> (&'static str, &'static str) {
    match v {
        Veredicto::NoComprar => ("NO LO COMPRES ASÍ", "Hay al menos un bloqueo. No pagues hasta que el vendedor lo resuelva delante de ti."),
        Veredicto::Incompleto => ("PERITAJE INCOMPLETO", "No apareció ningún bloqueo, pero falta comprobar cosas imprescindibles."),
        Veredicto::Negociar => ("SIN BLOQUEOS: NEGOCIA EL PRECIO", "Se puede comprar, con las rebajas que justifica su estado."),
        Veredicto::Conforme => ("CONFORME", "Pasó todas las comprobaciones imprescindibles y no hay motivos para rebajarlo."),
    }
}

/// Las líneas sobre el dinero, iguales en los dos formatos.
pub fn cuentas(p: &Peritaje, precio: &Precio) -> Vec<(String, String)> {
    let mut out = vec![("Devaluación estimada".to_string(), if p.maximo < 0.5 { "0 %".into() } else { format!("{:.0} % a {:.0} %", p.minimo, p.maximo) })];
    if let Some(m) = precio.mercado {
        let redondo = |n: f64| if m >= 100_000.0 { (n / 10_000.0).round() * 10_000.0 } else { n.round() };
        let (lo, hi) = (redondo(m * (1.0 - p.maximo / 100.0)), redondo(m * (1.0 - p.minimo / 100.0)));
        out.push(("Precio de uno igual en buen estado".into(), dinero(m, &precio.moneda)));
        let name = if p.veredicto == Veredicto::NoComprar { "Valor solo si se quita el bloqueo" } else { "Valor justo estimado" };
        out.push((name.into(), if lo == hi { dinero(hi, &precio.moneda) } else { format!("{} a {}", dinero(lo, &precio.moneda), dinero(hi, &precio.moneda)) }));
        if let Some(a) = precio.pedido {
            out.push(("Pide el vendedor".into(), format!("{}{}", dinero(a, &precio.moneda),
                if a > hi { format!(" ({} por encima)", dinero(a - hi, &precio.moneda)) } else if a < m * 0.6 { " (sospechosamente barato)".into() } else { " (dentro o por debajo de lo justo)".into() })));
        }
    }
    out
}

pub const NOTAS: [&str; 4] = [
    "Los porcentajes son una estimación propia, no una tarifa oficial: se basan en costos de reparación y retoma publicados. Se pueden cambiar.",
    "Un número de serie leído por el cable dice que la pieza está, no que sea la de fábrica. Eso solo lo dice el «Historial de piezas y servicio» de iOS.",
    "Un IMEI limpio hoy puede ser reportado mañana. Pide factura, copia del documento del vendedor y un recibo firmado con el IMEI.",
    "Este peritaje no abre el teléfono: no ve soldaduras, humedad oculta ni reparaciones que no dejen rastro.",
];

fn marca(e: Estado) -> (&'static str, &'static str, &'static str) {
    match e {
        Estado::Bien => ("✓", "32", "bien"),
        Estado::Info => ("•", "36", "info"),
        Estado::Aviso => ("!", "33", "aviso"),
        Estado::Falla => ("✗", "31", "falla"),
        Estado::Bloqueo => ("⛔", "1;31", "bloqueo"),
        Estado::SinDato => ("?", "2", "sindato"),
    }
}

pub fn terminal(p: &Peritaje, precio: &Precio, color: bool) -> String {
    let c = |code: &str, s: &str| if color { format!("\x1b[{code}m{s}\x1b[0m") } else { s.to_string() };
    let mut o = String::new();
    for g in GRUPOS {
        let _ = writeln!(o, "\n{}", c("1", g));
        for h in p.hallazgos.iter().filter(|h| h.grupo == g) {
            let (m, code, _) = marca(h.estado);
            let _ = writeln!(o, "  {} {}: {}{}", c(code, m), h.titulo, h.detalle, if h.por_cable || h.estado == Estado::SinDato { "" } else { " [visto por ti]" });
        }
    }
    let (t, why) = titular(p.veredicto);
    let code = match p.veredicto { Veredicto::NoComprar => "1;97;41", Veredicto::Conforme => "1;30;42", _ => "1;30;43" };
    let _ = writeln!(o, "\n{}\n{why}", c(code, &format!(" {t} ")));
    if !p.pendientes.is_empty() { let _ = writeln!(o, "Falta: {}", p.pendientes.join(", ")); }
    let _ = writeln!(o);
    for (k, v) in cuentas(p, precio) { let _ = writeln!(o, "{k}: {}", c("1", &v)); }
    for r in &p.rebajas { let _ = writeln!(o, "  −{:.0} a {:.0} %  {}: {}", r.minimo, r.maximo, r.motivo, r.base); }
    o
}

fn e(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&#39;")
}

pub fn html(p: &Peritaje, l: &Lectura, precio: &Precio, fecha: &str) -> String {
    let (t, why) = titular(p.veredicto);
    let class = match p.veredicto { Veredicto::NoComprar => "mal", Veredicto::Conforme => "bien", _ => "medio" };
    let mut o = format!("<!doctype html><html lang=es><meta charset=utf-8><meta name=viewport content='width=device-width'><title>Peritaje iPhone 15 Pro Max {}</title><style>{}</style><main><header><h1>Peritaje de {}</h1><p>{} · {}</p></header>",
        e(l.serie.as_deref().unwrap_or("")), ESTILO, crate::NOMBRE_MODELO, e(l.nombre.as_deref().unwrap_or("iPhone")), e(fecha));
    let _ = write!(o, "<section class='v {class}'><h2>{t}</h2><p>{why}</p>");
    if !p.pendientes.is_empty() { let _ = write!(o, "<p>Falta: {}</p>", e(&p.pendientes.join(", "))); }
    o += "</section><section><h2>Precio</h2><table>";
    for (k, v) in cuentas(p, precio) { let _ = write!(o, "<tr><th>{}<td><b>{}</b>", e(&k), e(&v)); }
    o += "</table>";
    if !p.rebajas.is_empty() {
        o += "<table><tr><th>Motivo<th>Rebaja<th>Por qué";
        for r in &p.rebajas { let _ = write!(o, "<tr><td>{}<td class=n>{:.0} a {:.0} %<td>{}", e(&r.motivo), r.minimo, r.maximo, e(&r.base)); }
        o += "</table>";
    }
    o += "</section>";
    for g in GRUPOS {
        let _ = write!(o, "<section><h2>{g}</h2><table>");
        for h in p.hallazgos.iter().filter(|h| h.grupo == g) {
            let (m, _, class) = marca(h.estado);
            let _ = write!(o, "<tr><td class='m {class}'>{m}<th>{}<td>{}<td class=o>{}", e(&h.titulo), e(&h.detalle), if h.por_cable { "cable" } else if h.estado == Estado::SinDato { "" } else { "a la vista" });
        }
        o += "</table></section>";
    }
    o += "<section><h2>Lo que hay que saber</h2><ul>";
    for n in NOTAS { let _ = write!(o, "<li>{}", e(n)); }
    let _ = write!(o, "</ul></section><footer>korophoneperito {}. ✓ bien · • dato · ! atención · ✗ falla · ⛔ bloqueo · ? sin comprobar</footer></main></html>", env!("CARGO_PKG_VERSION"));
    o
}

const ESTILO: &str = "body{margin:0;background:#eceef1;color:#1c1e21;font:15px/1.45 Inter,'Helvetica Neue',Arial,sans-serif}main{max-width:820px;margin:0 auto;padding:28px 20px}h1{font-size:26px;margin:0}header p,footer{color:#5b6068}section{background:#fff;border:1px solid #d5d8dd;border-radius:8px;padding:14px 18px;margin:14px 0;break-inside:avoid}h2{font-size:17px;margin:0 0 8px}table{width:100%;border-collapse:collapse;margin:6px 0}td,th{text-align:left;vertical-align:top;padding:6px 8px 6px 0;border-top:1px solid #eceef1;font-weight:400;overflow-wrap:anywhere}th{width:30%;color:#454a52}tr:first-child>*{border-top:0}.n{white-space:nowrap}.o{color:#6b7078;font-size:12px;white-space:nowrap;text-align:right;padding-right:0}.m{width:22px;font-weight:700}.m.bien{color:#1a7f37}.m.info{color:#2f6fb3}.m.aviso{color:#a35a00}.m.falla,.m.bloqueo{color:#c4231c}.v{border-width:2px}.v p{margin:4px 0}.v.mal{background:#fdecea;border-color:#c4231c}.v.medio{background:#fff6e0;border-color:#c98a00}.v.bien{background:#e8f6ec;border-color:#1a7f37}@media print{body{background:#fff}main{padding:0;max-width:none}}";
