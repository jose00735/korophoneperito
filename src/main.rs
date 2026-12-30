//! korophoneperito en la terminal.
use korophoneperito::conexion::{self, Paso};
use korophoneperito::guardado::{Guardado, ahora, carpeta, escribir, leer_precio as precio};
use korophoneperito::lectura::Lectura;
use korophoneperito::preguntas::{self, Respuestas};
use korophoneperito::{NOMBRE_MODELO, evaluar, firmware, informe, lectura, tarifas};
use std::io::{BufRead, IsTerminal, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{Duration, Instant};

const AYUDA: &str = "korophoneperito: revisa un iPhone 15 Pro Max usado antes de comprarlo.

Conéctalo por USB, desbloquéalo, toca «Confiar» y ejecuta:
  korophoneperito [opciones]

  --precio N        lo que vale uno igual (misma capacidad) en buen estado
  --pedido N        lo que pide el vendedor
  --moneda XXX      moneda de esos precios (COP)
  --sin-preguntas   solo lo que se lee por el cable; nunca da el visto bueno
  --sin-red         no pide la lista de iOS de hoy
  --salida CARPETA  dónde guardar el reporte (Documentos/korophoneperito)
  --desde ARCHIVO   rehace el reporte de un peritaje guardado (.json)
  --tarifas         muestra las rebajas y dónde cambiarlas
  --version, --help

Solo lee el iPhone: no le cambia nada. Los IMEI y el número de serie no salen de este computador.";

#[derive(Default)]
struct Opciones {
    precio: Option<f64>,
    pedido: Option<f64>,
    moneda: Option<String>,
    sin_preguntas: bool,
    sin_red: bool,
    salida: Option<PathBuf>,
    desde: Option<PathBuf>,
}

fn linea(pregunta: &str) -> Option<String> {
    print!("{pregunta}");
    let _ = std::io::stdout().flush();
    let mut s = String::new();
    match std::io::stdin().lock().read_line(&mut s) {
        Ok(n) if n > 0 => Some(s.trim().to_string()),
        _ => None,
    }
}

fn pedir_precio(pregunta: &str) -> Option<f64> {
    loop {
        let s = linea(pregunta)?;
        if s.is_empty() { return None }
        if let Some(n) = precio(&s) { return Some(n) }
        println!("  Escribe solo el número, sin centavos.");
    }
}

fn conectar() -> Result<Lectura, String> {
    let start = Instant::now();
    let mut dicho = "";
    let mut decir = |s: &'static str| if dicho != s { eprintln!("{s}"); dicho = s; };
    let mut intento_no = 0;
    loop {
        if start.elapsed() > Duration::from_secs(180) { return Err("Se acabó la espera. Prueba con otro cable o puerto (algunos cables solo cargan).".into()) }
        match conexion::intentar() {
            Paso::Nada => {
                decir(if start.elapsed() < Duration::from_secs(20) { "Conecta el iPhone por USB y desbloquéalo…" } else { "Sigo sin verlo. Muchos cables solo cargan: prueba con otro cable, y en un puerto de la parte trasera del computador…" });
            }
            Paso::Varios => return Err("Hay varios dispositivos conectados: deja solo el iPhone que vas a comprar.".into()),
            Paso::OtroModelo(m) => return Err(format!("Este es un {m}, y esta versión solo sabe peritar el {NOMBRE_MODELO}. Si te lo venden como {NOMBRE_MODELO}, no lo compres.")),
            Paso::Listo(udid, t) => match conexion::leer(&udid, &t, &mut |s| eprintln!("  {s}…")) {
                Some(l) => return Ok(l),
                None => decir("Se desconectó a la mitad. Conéctalo otra vez…"),
            },
            Paso::Confiar => decir("En el iPhone, toca «Confiar» y pon el código…"),
            Paso::Clave => decir("Desbloquea el iPhone con su código…"),
            Paso::Rechazado(udid, e) => return Ok(lectura::rechazado(&udid, e)),
            Paso::NoConfio => return Err("En el iPhone tocaron «No confiar». Desconéctalo, conéctalo de nuevo y toca «Confiar».".into()),
            Paso::Error(e) => {
                intento_no += 1;
                if intento_no > 5 { return Err(format!("El iPhone no deja conectarse (código {e}). Desconéctalo y vuelve a conectarlo.")) }
            }
        }
        std::thread::sleep(Duration::from_secs(2));
    }
}

fn preguntar(l: &Lectura) -> Respuestas {
    let mut r = Respuestas::new();
    let all = preguntas::todas();
    println!("\nAhora lo que no se puede leer por el cable: {} preguntas.\nEscribe el número y Intro. Intro solo: saltar. «a»: volver a la anterior. «fin»: terminar aquí.", all.len());
    let mut i = 0;
    while let Some(q) = all.get(i) {
        println!("\n[{}/{}] {} · {}{}", i + 1, all.len(), q.grupo, q.titulo, if q.critica { " (imprescindible)" } else { "" });
        println!("  {}", q.como);
        if let Some(p) = preguntas::pista(q.id, l) { println!("  {p}"); }
        for (n, o) in q.opciones.iter().enumerate() { println!("    {}. {}", n + 1, o.texto); }
        let Some(s) = linea("  > ") else { break };
        match s.to_lowercase().as_str() {
            "" => { r.remove(q.id); i += 1 }
            "a" => i = i.saturating_sub(1),
            "fin" => break,
            s => match s.parse::<usize>() {
                Ok(n) if (1..=q.opciones.len()).contains(&n) => { r.insert(q.id.into(), n - 1); i += 1 }
                _ => println!("  Escribe un número del 1 al {}.", q.opciones.len()),
            },
        }
    }
    r
}

fn opciones() -> Result<Option<Opciones>, String> {
    let mut o = Opciones::default();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut valor = || args.next().ok_or(format!("{a} necesita un valor"));
        match a.as_str() {
            "--precio" => { let v = valor()?; o.precio = Some(precio(&v).ok_or(format!("No entiendo el precio «{v}»"))?) }
            "--pedido" => { let v = valor()?; o.pedido = Some(precio(&v).ok_or(format!("No entiendo el precio «{v}»"))?) }
            "--moneda" => o.moneda = Some(valor()?),
            "--sin-preguntas" => o.sin_preguntas = true,
            "--sin-red" => o.sin_red = true,
            "--salida" => o.salida = Some(valor()?.into()),
            "--desde" => o.desde = Some(valor()?.into()),
            "--version" => { println!("korophoneperito {}", env!("CARGO_PKG_VERSION")); return Ok(None) }
            "--help" | "-h" => { println!("{AYUDA}"); return Ok(None) }
            "--tarifas" => {
                for (k, (lo, hi, why)) in tarifas::cargar()? { println!("{k:<30} {lo:>3} a {hi:>3} %  {why}") }
                if let Some(f) = tarifas::archivo() { println!("\nPara cambiar alguna, crea {} así:\n{{ \"pantalla.rota\": [30, 45, \"mi taller\"] }}", f.display()) }
                return Ok(None);
            }
            _ => return Err(format!("No conozco «{a}». Mira korophoneperito --help")),
        }
    }
    Ok(Some(o))
}

fn todo() -> Result<(), String> {
    let Some(o) = opciones()? else { return Ok(()) };
    let tarifas = tarifas::cargar()?;
    let mut g = match &o.desde {
        Some(f) => Guardado::abrir(f)?,
        None => {
            let lectura = conectar()?;
            let mut g = Guardado::nuevo(lectura);
            if !o.sin_preguntas {
                g.respuestas = preguntar(&g.lectura);
                println!();
                if o.precio.is_none() { g.precio = pedir_precio("¿Cuánto vale uno igual, de la misma capacidad y en buen estado? (Intro: no sé) ") }
                if o.pedido.is_none() { g.pedido = pedir_precio("¿Cuánto pide el vendedor? (Intro: saltar) ") }
            }
            g.fecha = ahora("+%Y-%m-%d %H:%M");
            g
        }
    };
    g.precio = o.precio.or(g.precio);
    g.pedido = o.pedido.or(g.pedido);
    if let Some(m) = o.moneda { g.moneda = korophoneperito::limpio(&m) }
    let lista = if o.sin_red { None } else { firmware::de_hoy() }.unwrap_or_else(firmware::incluida);
    let p = evaluar::evaluar(&g.lectura, &g.respuestas, &lista, &tarifas);
    let precio = g.precios();
    print!("{}", informe::terminal(&p, &precio, std::io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none()));

    let dir = o.salida.unwrap_or_else(carpeta);
    let name = g.nombre();
    let page = dir.join(format!("{name}.html"));
    escribir(&page, &informe::html(&p, &g.lectura, &precio, &g.fecha))?;
    g.guardar(&dir.join(format!("{name}.json")))?;
    println!("\nReporte: {}\nPara imprimirlo o pasarlo a PDF, ábrelo en el navegador. Lleva el IMEI y la serie: cuidado con quién lo compartes.", page.display());
    Ok(())
}

fn main() -> ExitCode {
    match todo() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("korophoneperito: {e}");
            ExitCode::FAILURE
        }
    }
}
