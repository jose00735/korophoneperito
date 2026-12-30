use korophoneperito::evaluar::{Estado, Veredicto, evaluar};
use korophoneperito::informe::{self, Precio};
use korophoneperito::lectura::{Bateria, Gestion, Lectura, causa, imei_valido};
use korophoneperito::preguntas::{self, Respuestas};
use korophoneperito::{firmware, tarifas};
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

/// Corre el programa de verdad contra el iPhone de mentira.
fn correr(caso: &str, args: &[&str], stdin: &str) -> (bool, String, Option<String>, Option<serde_json::Value>) {
    let dir = std::env::temp_dir().join(format!("korophoneperito-{}-{caso}-{}", std::process::id(), args.len()));
    std::fs::create_dir_all(&dir).unwrap();
    let sock = dir.join("mux");
    let mut phone = Command::new("python3").arg("-I").arg(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/iphone_falso.py")).arg(&sock).arg(caso).stdout(Stdio::piped()).spawn().unwrap();
    BufReader::new(phone.stdout.take().unwrap()).read_line(&mut String::new()).unwrap();
    let mut p = Command::new(env!("CARGO_BIN_EXE_korophoneperito")).args(["--sin-red", "--salida"]).arg(dir.join("out")).args(args)
        .env("USBMUXD_SOCKET_ADDRESS", format!("UNIX:{}", sock.display())).env("XDG_CONFIG_HOME", &dir)
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    let _ = p.stdin.take().unwrap().write_all(stdin.as_bytes());
    let out = p.wait_with_output().unwrap();
    phone.kill().unwrap();
    phone.wait().unwrap();
    let find = |ext: &str| std::fs::read_dir(dir.join("out")).ok()?.flatten().map(|f| f.path()).find(|f| f.extension().is_some_and(|e| e == ext)).and_then(|f| std::fs::read_to_string(f).ok());
    let (html, json) = (find("html"), find("json").map(|j| serde_json::from_str(&j).unwrap()));
    std::fs::remove_dir_all(&dir).unwrap();
    (out.status.success(), format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)), html, json)
}

fn todo_bien() -> Respuestas {
    preguntas::todas().iter().map(|q| (q.id.to_string(), 0)).collect()
}

#[test]
fn iphone_bueno() {
    let (ok, out, html, json) = correr("bueno", &["--precio", "2.800.000"], &"1\n".repeat(preguntas::todas().len()));
    assert!(ok && out.contains(" CONFORME "), "{out}");
    let l = &json.unwrap()["lectura"];
    assert_eq!(l["bateria"]["ciclos"], 310);
    assert_eq!(l["piezas"]["Pantalla"], "G9NPANEL");
    assert_eq!(l["piezas"]["Cámara teleobjetivo"], "CAMT");
    assert_eq!(l["gestion"]["supervisado"], false);
    assert_eq!(l["panicos"], serde_json::json!([]));
    // El nombre del teléfono lo pone otro: ni caracteres que voltean el texto ni HTML
    assert!(!out.contains('\u{202e}') && html.unwrap().contains("Prueba &lt;b&gt;"));
}

#[test]
fn iphone_malo() {
    let (ok, out, _, json) = correr("malo", &["--sin-preguntas"], "");
    assert!(ok && out.contains("NO LO COMPRES"), "{out}");
    for s in ["Empresa Ficticia", "no es un IMEI válido", "com.opa334.TrollStore", "puerto de carga", "76 %", "Buscar mi iPhone: Activado", "reemplazo entregado", "iOS la rechaza"] {
        assert!(out.contains(s), "falta «{s}» en {out}");
    }
    // Las demás apps del dueño no se guardan
    let j = json.unwrap();
    assert!(!j.to_string().contains("com.privada.app"));
    assert_eq!(j["lectura"]["piezas"]["Pantalla"], "");
}

#[test]
fn sin_preguntas_nunca_da_el_visto_bueno() {
    let (ok, out, ..) = correr("bueno", &["--sin-preguntas"], "");
    assert!(ok && out.contains("INCOMPLETO"), "{out}");
}

#[test]
fn no_contesta_nada() {
    let (ok, out, ..) = correr("mudo", &["--sin-preguntas"], "");
    assert!(ok && out.contains("INCOMPLETO") && out.contains("Jailbreak: El iPhone no lo dijo"), "{out}");
}

#[test]
fn gestionado_que_rechaza_la_conexion() {
    let (ok, out, ..) = correr("empresa", &["--sin-preguntas"], "");
    assert!(ok && out.contains("NO LO COMPRES") && out.contains("Una empresa prohíbe"), "{out}");
}

#[test]
fn espera_a_que_lo_desbloqueen() {
    let (ok, out, ..) = correr("confiar", &["--sin-preguntas"], "");
    assert!(ok && out.contains("Desbloquea el iPhone"), "{out}");
}

#[test]
fn otro_modelo() {
    let (ok, out, html, _) = correr("otro", &[], "");
    assert!(!ok && out.contains("iPhone14,5") && html.is_none(), "{out}");
}

fn sano() -> Lectura {
    let v = firmware::incluida().versiones.remove(0);
    Lectura {
        producto: Some("iPhone16,2".into()), activacion: Some("Activated".into()), ios: Some(v.version), build: Some(v.build), modem: Some("1".into()),
        gestion: Some(Gestion { supervisado: Some(false), perfiles: Some(vec![]), ..Default::default() }),
        bateria: Some(Bateria { ciclos: Some(300), diseno: Some(4422), maxima: Some(4100) }), ..Default::default()
    }
}

#[test]
fn rebajas() {
    let (lista, t) = (firmware::incluida(), tarifas::cargar().unwrap());
    let mut r = todo_bien();
    let p = evaluar(&sano(), &r, &lista, &t);
    assert_eq!(p.maximo, 0.0);
    // Dos males de la pantalla son una sola reparación
    r.insert("cristal".into(), 2);
    r.insert("imagen".into(), 1);
    let p = evaluar(&sano(), &r, &lista, &t);
    assert_eq!((p.rebajas.len(), p.veredicto), (1, Veredicto::Negociar));
    assert!((p.minimo - 35.0).abs() < 1e-9 && (p.maximo - 55.0).abs() < 1e-9);
    // Otra zona rebaja sobre lo que queda, nunca más del 100 %
    r.insert("trasera".into(), 1);
    let p = evaluar(&sano(), &r, &lista, &t);
    assert!((p.minimo - (100.0 - 65.0 * 0.88)).abs() < 1e-9);
    let c = informe::cuentas(&p, &Precio { mercado: Some(2_800_000.0), pedido: Some(2_500_000.0), moneda: "COP".into() });
    assert_eq!(c[2].1, "$ 980.000 COP a $ 1.600.000 COP");
    assert!(c[3].1.contains("$ 900.000 COP por encima"));
}

#[test]
fn buscar_apagado_no_es_prueba() {
    let (lista, t) = (firmware::incluida(), tarifas::cargar().unwrap());
    let l = Lectura { buscar: Some(false), ..sano() };
    let mut r = todo_bien();
    r.insert("icloud".into(), 1);
    assert_eq!(evaluar(&l, &r, &lista, &t).veredicto, Veredicto::Incompleto);
    r.insert("icloud".into(), 3);
    assert_eq!(evaluar(&l, &r, &lista, &t).veredicto, Veredicto::NoComprar);
}

#[test]
fn bateria_que_no_cuadra() {
    let (lista, t) = (firmware::incluida(), tarifas::cargar().unwrap());
    let l = Lectura { bateria: Some(Bateria { ciclos: Some(900), diseno: Some(4422), maxima: Some(3300) }), ..sano() };
    let p = evaluar(&l, &todo_bien(), &lista, &t);
    assert!(p.hallazgos.iter().any(|h| h.titulo == "Datos cruzados" && h.estado == Estado::Falla));
}

#[test]
fn todas_las_tarifas_existen() {
    let t = tarifas::cargar().unwrap();
    for q in preguntas::todas() { for o in q.opciones { if let Some(k) = o.tarifa { assert!(t.contains_key(k), "{k}") } } }
    let code = include_str!("../src/evaluar.rs");
    for k in t.keys() { assert!(code.contains(&format!("\"{k}\"")) || include_str!("../src/preguntas.rs").contains(&format!("\"{k}\"")), "sin usar: {k}") }
}

#[test]
fn sueltos() {
    assert!(imei_valido("490154203237518") && !imei_valido("490154203237519") && !imei_valido("49015420323751"));
    assert_eq!(causa("{}\n{\"panicString\":\"ANS2 Recoverable Panic\"}").1.as_deref(), Some("fallo del almacenamiento"));
    assert_eq!(causa("roto").1, None);
}
