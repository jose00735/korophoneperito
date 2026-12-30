//! Lo que el iPhone dice de sí mismo por el cable. Lo que no contesta queda en `None`: no saber nunca cuenta como bueno.
use crate::cable::{Archivos, Dialogo, Negado, Telefono};
use crate::limpio;
use plist::{Dictionary, Value};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Lectura {
    /// "empresa" o "buscar" si el teléfono rechazó la conexión por eso.
    pub rechazo: Option<String>,
    pub producto: Option<String>,
    pub placa_modelo: Option<String>,
    pub nombre: Option<String>,
    pub modelo_venta: Option<String>,
    pub region: Option<String>,
    pub serie: Option<String>,
    pub serie_placa: Option<String>,
    pub imei: Option<String>,
    pub imei2: Option<String>,
    pub ios: Option<String>,
    pub build: Option<String>,
    pub modem: Option<String>,
    pub capacidad: Option<u64>,
    pub activacion: Option<String>,
    pub con_clave: Option<bool>,
    pub buscar: Option<bool>,
    pub gestion: Option<Gestion>,
    pub bateria: Option<Bateria>,
    /// Pieza → número de serie; vacío si la pieza está pero no da su número.
    pub piezas: BTreeMap<String, String>,
    pub camara_trasera_valida: Option<String>,
    pub camara_frontal_valida: Option<String>,
    pub faceid_prueba: Option<u64>,
    pub faceid_fabrica: Option<bool>,
    /// `None` si no se pudieron mirar las apps.
    pub apps_jailbreak: Option<Vec<String>>,
    pub afc2: Option<bool>,
    pub panicos: Option<Vec<Panico>>,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Gestion {
    pub supervisado: Option<bool>,
    pub obligatorio: Option<bool>,
    pub organizacion: Option<String>,
    pub direccion: Option<String>,
    /// `None` si no se pudo leer la lista.
    pub perfiles: Option<Vec<String>>,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Bateria {
    pub ciclos: Option<u64>,
    pub diseno: Option<u64>,
    pub maxima: Option<u64>,
}
impl Bateria {
    pub fn salud(&self) -> Option<u64> {
        let (m, d) = (self.maxima?, self.diseno?);
        (d > 0 && m > 0).then(|| (m * 100 / d).min(100))
    }
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct Panico {
    pub archivo: String,
    pub causa: String,
    pub pista: Option<String>,
}

fn texto(v: Option<&Value>) -> Option<String> {
    let s = match v? {
        Value::String(s) => limpio(s),
        Value::Data(d) => {
            let d = d.split(|b| *b == 0).next().unwrap_or_default();
            if d.iter().all(|b| (32..127).contains(b)) { String::from_utf8_lossy(d).into_owned() } else { String::new() }
        }
        Value::Integer(i) => i.to_string(),
        _ => return None,
    };
    Some(s.trim().to_string())
}
fn lleno(v: Option<&Value>) -> Option<String> {
    texto(v).filter(|s| !s.is_empty())
}
fn numero(v: Option<&Value>) -> Option<u64> {
    v.and_then(Value::as_unsigned_integer)
}
fn si_no(v: Option<&Value>) -> Option<bool> {
    let v = v?;
    v.as_boolean().or_else(|| v.as_unsigned_integer().map(|n| n != 0))
}

/// Una pieza que contesta con todo ceros o todo 0xFF no dice su número.
fn serie_pieza(v: Option<&Value>) -> Option<String> {
    let s = texto(v)?;
    // Algunas juntan varios códigos con «+»: el primero es el de la pieza
    let s = s.split('+').next().unwrap_or_default().trim().to_string();
    Some(if s.chars().all(|c| c == '0') { String::new() } else { s })
}

fn registro(d: &Dialogo, by: &str, name: &str) -> Option<Dictionary> {
    let mut r = d.pedir(&[("Request", "IORegistry"), (by, name)])?;
    if r.get("Status")?.as_string()? != "Success" { return None }
    r.remove("Diagnostics")?.into_dictionary()?.remove("IORegistry")?.into_dictionary().filter(|d| !d.is_empty())
}

/// Todo lo que se puede leer. `avisar` cuenta por dónde va.
pub fn leer(t: &Telefono, avisar: &mut dyn FnMut(&str)) -> Lectura {
    let mut l = Lectura::default();
    avisar("Identidad y bloqueos");
    let todo = t.valor(None, None).and_then(Value::into_dictionary).unwrap_or_default();
    // Sin permiso para verlo todo junto, a veces sí contesta de a uno
    let v = |k: &str| todo.get(k).cloned().or_else(|| t.valor(None, Some(k)));
    let s = |k: &str| lleno(v(k).as_ref());
    l.producto = s("ProductType");
    l.placa_modelo = s("HardwareModel");
    l.nombre = s("DeviceName");
    l.modelo_venta = s("ModelNumber");
    l.region = s("RegionInfo");
    l.serie = s("SerialNumber");
    l.serie_placa = s("MLBSerialNumber");
    l.imei = s("InternationalMobileEquipmentIdentity");
    l.imei2 = s("InternationalMobileEquipmentIdentity2");
    l.ios = s("ProductVersion");
    l.build = s("BuildVersion");
    l.modem = s("BasebandVersion");
    l.activacion = s("ActivationState");
    l.con_clave = si_no(v("PasswordProtected").as_ref());
    if !t.confiado { return l }
    l.capacidad = numero(t.valor(Some("com.apple.disk_usage"), Some("TotalDiskCapacity")).as_ref());
    l.buscar = si_no(t.valor(Some("com.apple.fmip"), Some("IsAssociated")).as_ref());
    avisar("Gestión por una empresa");
    l.gestion = gestion(t);
    avisar("Batería y piezas");
    if let Some(d) = t.dialogo("com.apple.mobile.diagnostics_relay") {
        piezas(&d, &mut l);
        d.pedir(&[("Request", "Goodbye")]);
    }
    avisar("Jailbreak");
    l.apps_jailbreak = apps(t);
    l.afc2 = Some(t.existe("com.apple.afc2"));
    avisar("Historial de fallos (puede tardar un poco)");
    t.juntar_fallos();
    l.panicos = t.archivos("com.apple.crashreportcopymobile").and_then(|a| panicos(&a));
    l
}

pub fn rechazado(udid: &str, why: Negado) -> Lectura {
    let mut l = Telefono::abrir(udid, false).map(|t| leer(&t, &mut |_| ())).unwrap_or_default();
    l.rechazo = match why {
        Negado::Empresa => Some("empresa".into()),
        Negado::Buscar => Some("buscar".into()),
        _ => None,
    };
    l
}

fn gestion(t: &Telefono) -> Option<Gestion> {
    let mut g = Gestion { supervisado: si_no(t.valor(Some("com.apple.mobile.chaperone"), Some("DeviceIsChaperoned")).as_ref()), ..Default::default() };
    let d = t.dialogo("com.apple.mobile.MCInstall");
    if let Some(d) = &d {
        let bien = |r: &Dictionary| r.get("Status").and_then(Value::as_string) == Some("Acknowledged");
        if let Some(r) = d.pedir(&[("RequestType", "GetCloudConfiguration")]).filter(bien) {
            let nada = Dictionary::new();
            let c = r.get("CloudConfiguration").and_then(Value::as_dictionary).unwrap_or(&nada);
            g.supervisado = Some(g.supervisado == Some(true) || si_no(c.get("IsSupervised")) == Some(true));
            g.obligatorio = Some(["IsMandatory", "IsMDMUnremovable"].iter().any(|k| si_no(c.get(k)) == Some(true)));
            g.organizacion = lleno(c.get("OrganizationName"));
            g.direccion = lleno(c.get("ConfigurationURL"));
        }
        if let Some(r) = d.pedir(&[("RequestType", "GetProfileList")]).filter(bien) {
            let datos = r.get("ProfileMetadata").and_then(Value::as_dictionary);
            g.perfiles = Some(datos.into_iter().flatten().map(|(id, p)| {
                let p = p.as_dictionary();
                lleno(p.and_then(|p| p.get("PayloadDisplayName"))).unwrap_or_else(|| limpio(id))
            }).collect());
        }
    }
    (g.supervisado.is_some() || g.perfiles.is_some()).then_some(g)
}

fn piezas(d: &Dialogo, l: &mut Lectura) {
    let mut poner = |k: &str, v: Option<String>| if let Some(v) = v { l.piezas.insert(k.into(), v); };
    if let Some(b) = registro(d, "EntryClass", "AppleSmartBattery").or_else(|| registro(d, "EntryClass", "IOPMPowerSource")) {
        // Los modelos nuevos guardan parte de los datos un nivel más adentro
        let dentro = b.get("BatteryData").and_then(Value::as_dictionary);
        let n = |k: &str| numero(b.get(k)).filter(|n| *n > 0).or_else(|| numero(dentro?.get(k)));
        l.bateria = Some(Bateria { ciclos: n("CycleCount"), diseno: n("DesignCapacity"), maxima: n("NominalChargeCapacity").or_else(|| n("AppleRawMaxCapacity")) });
        poner("Batería", serie_pieza(b.get("Serial").or_else(|| dentro?.get("Serial"))));
    }
    // El nombre del controlador cambia con cada generación de chip
    for class in ["AppleH16CamIn", "AppleH13CamIn", "AppleH17CamIn", "AppleH15CamIn", "AppleH14CamIn", "AppleH10CamIn"] {
        let Some(c) = registro(d, "EntryClass", class) else { continue };
        for (name, key) in [
            ("Cámara principal", "BackCameraModuleSerialNumString"),
            ("Cámara ultra gran angular", "BackSuperWideCameraModuleSerialNumString"),
            ("Cámara teleobjetivo", "BackTeleCameraModuleSerialNumString"),
            ("Cámara frontal", "FrontCameraModuleSerialNumString"),
            ("Cámara infrarroja (Face ID)", "FrontIRCameraModuleSerialNumString"),
            ("Proyector de puntos (Face ID)", "FrontIRStructuredLightProjectorSerialNumString"),
        ] {
            poner(name, serie_pieza(c.get(key)));
        }
        l.camara_trasera_valida = lleno(c.get("CmClValidationStatus"));
        l.camara_frontal_valida = lleno(c.get("FCClValidationStatus"));
        break;
    }
    if let Some(f) = registro(d, "EntryClass", "ApplePearlSEPDriver") {
        l.faceid_prueba = numero(f.get("PearlSelfTestResult"));
        l.faceid_fabrica = si_no(f.get("FDRValidated"));
    }
    let product = registro(d, "EntryName", "product").unwrap_or_default();
    let panel = registro(d, "EntryClass", "AppleCLCD2").and_then(|p| serie_pieza(p.get("Panel_ID"))).filter(|s| !s.is_empty());
    poner("Pantalla", panel.or_else(|| serie_pieza(product.get("raw-panel-serial-number"))));
    poner("Cristal de la pantalla", serie_pieza(product.get("coverglass-serial-number")));
}

const JAILBREAK: [&str; 12] = ["com.saurik.cydia", "org.coolstar.sileo", "xyz.willy.zebra", "me.apptapp.installer", "com.opa334.trollstore", "com.opa334.dopamine",
    "com.tigisoftware.filza", "org.coolstar.electra", "science.xnu.undecimus", "com.electrateam.chimera", "com.odysseyteam", "com.roothide"];

/// Mira la lista de apps, pero solo se queda con las de jailbreak: las demás son asunto del dueño.
fn apps(t: &Telefono) -> Option<Vec<String>> {
    let d = t.dialogo("com.apple.mobile.installation_proxy")?;
    let options: Dictionary = [("ReturnAttributes".to_string(), Value::Array(vec!["CFBundleIdentifier".into()]))].into_iter().collect();
    if !d.enviar([("Command".to_string(), Value::from("Browse")), ("ClientOptions".into(), options.into())].into_iter().collect()) { return None }
    let mut out = vec![];
    loop {
        let r = d.recibir()?;
        if r.contains_key("Error") { return None }
        for a in r.get("CurrentList").and_then(Value::as_array).into_iter().flatten() {
            let id = lleno(a.as_dictionary().and_then(|a| a.get("CFBundleIdentifier"))).unwrap_or_default();
            if JAILBREAK.iter().any(|j| id.to_lowercase().starts_with(j)) { out.push(id) }
        }
        if r.get("Status").and_then(Value::as_string) == Some("Complete") { return Some(out) }
    }
}

fn panicos(a: &Archivos) -> Option<Vec<Panico>> {
    let mut found = vec![];
    for dir in ["", "Panics", "Retired"] {
        let Some(names) = a.lista(&format!("/{dir}")) else { if dir.is_empty() { return None } else { continue } };
        found.extend(names.into_iter().filter(|n| n.starts_with("panic-full")).map(|n| (n.clone(), format!("/{dir}/{n}").replace("//", "/"))));
    }
    // El nombre lleva la fecha: los más nuevos primero
    found.sort();
    found.dedup_by(|a, b| a.0 == b.0);
    found.reverse();
    Some(found.into_iter().take(40).map(|(name, path)| {
        let data = a.leer(&path, 2 << 20).unwrap_or_default();
        let (causa, pista) = causa(&String::from_utf8_lossy(&data));
        Panico { archivo: limpio(&name), causa, pista }
    }).collect())
}

/// Qué dice un registro de fallo del sistema. Las pistas salen de la guía de iFixit: orientan, no prueban.
pub fn causa(file: &str) -> (String, Option<String>) {
    let body = file.split_once('\n').map_or("", |(_, b)| b);
    let panic = serde_json::from_str::<serde_json::Value>(body).ok().and_then(|v| v["panicString"].as_str().map(String::from)).unwrap_or_else(|| file.into());
    let low = panic.to_lowercase();
    let first = limpio(panic.lines().find(|l| !l.trim().is_empty()).unwrap_or("sin detalle")).chars().take(140).collect();
    let pista = if let Some(i) = low.find("missing sensor") {
        let s = low[i..].lines().next().unwrap_or("");
        let has = |names: &[&str]| names.iter().any(|n| s.contains(n));
        Some(if has(&["tg0b", "tg0v"]) { "falta un sensor de la batería" }
            else if has(&["prs0", "mic1"]) { "falta un sensor del módulo del puerto de carga" }
            else if has(&["mic2"]) { "falta un sensor del cable del botón de encendido o del flash" }
            else { "falta un sensor interno" })
    } else if low.contains("ans2") { Some("fallo del almacenamiento") }
    else if low.contains("applesochot") { Some("sobrecalentamiento o fallo de la placa") }
    else if low.contains("aop") && low.contains("nmi") { Some("posible cable de encendido o módulo frontal") }
    else if low.contains("aop") && low.contains("bosch") { Some("posible módulo del puerto de carga (audio)") }
    else { None };
    (first, pista.map(String::from))
}

pub fn imei_valido(imei: &str) -> bool {
    imei.len() == 15 && imei.bytes().all(|b| b.is_ascii_digit())
        && imei.bytes().rev().enumerate().map(|(i, b)| { let n = (b - b'0') as u32 * (1 + i as u32 % 2); n / 10 + n % 10 }).sum::<u32>() % 10 == 0
}
