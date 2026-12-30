//! Lo mínimo de libimobiledevice para hablar con el iPhone. Solo se lee: aquí no hay ninguna orden que cambie el teléfono.
use plist::{Dictionary, Value};
use std::ffi::{CStr, CString, c_char, c_int, c_uint, c_void};
use std::ptr::null_mut;

type P = *mut c_void;

unsafe extern "C" {
    fn idevice_get_device_list(list: *mut *mut *mut c_char, count: *mut c_int) -> c_int;
    fn idevice_device_list_free(list: *mut *mut c_char) -> c_int;
    fn idevice_new(device: *mut P, udid: *const c_char) -> c_int;
    fn idevice_free(device: P) -> c_int;
    fn lockdownd_client_new(device: P, client: *mut P, label: *const c_char) -> c_int;
    fn lockdownd_client_new_with_handshake(device: P, client: *mut P, label: *const c_char) -> c_int;
    fn lockdownd_client_free(client: P) -> c_int;
    fn lockdownd_get_value(client: P, domain: *const c_char, key: *const c_char, value: *mut P) -> c_int;
    fn lockdownd_start_service(client: P, name: *const c_char, service: *mut P) -> c_int;
    fn lockdownd_service_descriptor_free(service: P) -> c_int;
    fn property_list_service_client_new(device: P, service: P, client: *mut P) -> c_int;
    fn property_list_service_client_free(client: P) -> c_int;
    fn property_list_service_send_xml_plist(client: P, plist: P) -> c_int;
    fn property_list_service_receive_plist_with_timeout(client: P, plist: *mut P, ms: c_uint) -> c_int;
    fn service_client_new(device: P, service: P, client: *mut P) -> c_int;
    fn service_client_free(client: P) -> c_int;
    fn service_receive_with_timeout(client: P, data: *mut c_char, size: u32, got: *mut u32, ms: c_uint) -> c_int;
    fn afc_client_new(device: P, service: P, client: *mut P) -> c_int;
    fn afc_client_free(client: P) -> c_int;
    fn afc_read_directory(client: P, path: *const c_char, list: *mut *mut *mut c_char) -> c_int;
    fn afc_dictionary_free(list: *mut *mut c_char) -> c_int;
    fn afc_file_open(client: P, path: *const c_char, mode: c_int, handle: *mut u64) -> c_int;
    fn afc_file_close(client: P, handle: u64) -> c_int;
    fn afc_file_read(client: P, handle: u64, data: *mut c_char, size: u32, got: *mut u32) -> c_int;
    fn plist_to_xml(plist: P, xml: *mut *mut c_char, size: *mut u32) -> c_int;
    fn plist_from_memory(data: *const c_char, size: u32, plist: *mut P, format: *mut c_int) -> c_int;
    fn plist_free(plist: P);
    fn plist_mem_free(memory: P);
}

/// Por qué el iPhone no dejó entrar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Negado {
    ConClave,
    EsperaConfiar,
    NoConfio,
    /// Una empresa prohíbe conectarlo a computadores.
    Empresa,
    /// Protegido por Buscar.
    Buscar,
    Otro(i32),
}

fn c(s: &str) -> CString {
    CString::new(s.replace('\0', "")).unwrap_or_default()
}

/// Toma el plist de la biblioteca, lo pasa a Rust y lo libera.
fn tomar(p: P) -> Option<Value> {
    if p.is_null() { return None }
    let (mut xml, mut size) = (null_mut(), 0u32);
    unsafe {
        plist_to_xml(p, &mut xml, &mut size);
        plist_free(p);
        if xml.is_null() { return None }
        let v = Value::from_reader_xml(std::slice::from_raw_parts(xml as *const u8, size as usize)).ok();
        plist_mem_free(xml as P);
        v
    }
}

unsafe fn textos(list: *mut *mut c_char) -> Vec<String> {
    let (mut out, mut i) = (vec![], 0);
    unsafe {
        while !list.is_null() && !(*list.add(i)).is_null() {
            out.push(CStr::from_ptr(*list.add(i)).to_string_lossy().into_owned());
            i += 1;
        }
    }
    out
}

pub fn conectados() -> Vec<String> {
    let (mut list, mut n) = (null_mut(), 0);
    unsafe {
        if idevice_get_device_list(&mut list, &mut n) != 0 { return vec![] }
        let out = textos(list);
        idevice_device_list_free(list);
        out
    }
}

pub struct Telefono {
    device: P,
    lockdown: P,
    /// Con la confianza dada; sin ella solo contesta lo más básico.
    pub confiado: bool,
}

impl Telefono {
    pub fn abrir(udid: &str, confiar: bool) -> Result<Telefono, Negado> {
        let (mut device, mut lockdown) = (null_mut(), null_mut());
        let label = c("korophoneperito");
        unsafe {
            let e = idevice_new(&mut device, c(udid).as_ptr());
            if e != 0 { return Err(Negado::Otro(e)) }
            let e = if confiar { lockdownd_client_new_with_handshake(device, &mut lockdown, label.as_ptr()) } else { lockdownd_client_new(device, &mut lockdown, label.as_ptr()) };
            if e != 0 {
                idevice_free(device);
                return Err(match e {
                    -17 => Negado::ConClave,
                    -18 => Negado::NoConfio,
                    -19 => Negado::EsperaConfiar,
                    -37 => Negado::Buscar,
                    -38 | -39 => Negado::Empresa,
                    e => Negado::Otro(e),
                });
            }
        }
        Ok(Telefono { device, lockdown, confiado: confiar })
    }
    pub fn valor(&self, domain: Option<&str>, key: Option<&str>) -> Option<Value> {
        let (domain, key) = (domain.map(c), key.map(c));
        let mut v = null_mut();
        let ptr = |s: &Option<CString>| s.as_ref().map_or(std::ptr::null(), |s| s.as_ptr());
        let e = unsafe { lockdownd_get_value(self.lockdown, ptr(&domain), ptr(&key), &mut v) };
        if e == 0 { tomar(v) } else { None }
    }
    fn servicio<T>(&self, name: &str, open: impl FnOnce(P, P) -> Option<T>) -> Option<T> {
        let mut s = null_mut();
        unsafe {
            if lockdownd_start_service(self.lockdown, c(name).as_ptr(), &mut s) != 0 || s.is_null() { return None }
            let out = open(self.device, s);
            lockdownd_service_descriptor_free(s);
            out
        }
    }
    pub fn existe(&self, name: &str) -> bool {
        self.servicio(name, |_, _| Some(())).is_some()
    }
    pub fn dialogo(&self, name: &str) -> Option<Dialogo> {
        self.servicio(name, |d, s| {
            let mut p = null_mut();
            (unsafe { property_list_service_client_new(d, s, &mut p) } == 0).then_some(Dialogo(p))
        })
    }
    pub fn archivos(&self, name: &str) -> Option<Archivos> {
        self.servicio(name, |d, s| {
            let mut p = null_mut();
            (unsafe { afc_client_new(d, s, &mut p) } == 0).then_some(Archivos(p))
        })
    }
    /// Pide a iOS que junte sus registros de fallos donde se puedan leer, y espera su «ping».
    pub fn juntar_fallos(&self) -> bool {
        self.servicio("com.apple.crashreportmover", |d, s| unsafe {
            let mut p = null_mut();
            if service_client_new(d, s, &mut p) != 0 { return None }
            let (mut b, mut got) = ([0u8; 4], 0);
            for _ in 0..10 {
                service_receive_with_timeout(p, b.as_mut_ptr() as *mut c_char, 4, &mut got, 2000);
                if got > 0 { break }
            }
            service_client_free(p);
            (&b == b"ping").then_some(())
        }).is_some()
    }
}

impl Drop for Telefono {
    fn drop(&mut self) {
        unsafe {
            lockdownd_client_free(self.lockdown);
            idevice_free(self.device);
        }
    }
}

/// Un servicio que conversa con listas de propiedades.
pub struct Dialogo(P);

impl Dialogo {
    pub fn enviar(&self, request: Dictionary) -> bool {
        let mut xml = vec![];
        if Value::Dictionary(request).to_writer_xml(&mut xml).is_err() { return false }
        let mut p = null_mut();
        unsafe {
            if plist_from_memory(xml.as_ptr() as *const c_char, xml.len() as u32, &mut p, null_mut()) != 0 || p.is_null() { return false }
            let e = property_list_service_send_xml_plist(self.0, p);
            plist_free(p);
            e == 0
        }
    }
    pub fn recibir(&self) -> Option<Dictionary> {
        let mut p = null_mut();
        let e = unsafe { property_list_service_receive_plist_with_timeout(self.0, &mut p, 15_000) };
        if e != 0 { return None }
        tomar(p)?.into_dictionary()
    }
    pub fn pedir(&self, request: &[(&str, &str)]) -> Option<Dictionary> {
        let d = request.iter().map(|(k, v)| (k.to_string(), Value::from(*v))).collect();
        if self.enviar(d) { self.recibir() } else { None }
    }
}
impl Drop for Dialogo {
    fn drop(&mut self) {
        unsafe { property_list_service_client_free(self.0) };
    }
}

pub struct Archivos(P);

impl Archivos {
    pub fn lista(&self, path: &str) -> Option<Vec<String>> {
        let mut list = null_mut();
        unsafe {
            if afc_read_directory(self.0, c(path).as_ptr(), &mut list) != 0 { return None }
            let out = textos(list);
            afc_dictionary_free(list);
            Some(out.into_iter().filter(|n| n != "." && n != "..").collect())
        }
    }
    pub fn leer(&self, path: &str, max: usize) -> Option<Vec<u8>> {
        let (mut h, mut out) = (0u64, vec![]);
        unsafe {
            // 1: solo lectura
            if afc_file_open(self.0, c(path).as_ptr(), 1, &mut h) != 0 { return None }
            let mut part = vec![0u8; 64 * 1024];
            while out.len() < max {
                let mut got = 0;
                if afc_file_read(self.0, h, part.as_mut_ptr() as *mut c_char, part.len() as u32, &mut got) != 0 || got == 0 { break }
                out.extend_from_slice(&part[..got as usize]);
            }
            afc_file_close(self.0, h);
        }
        Some(out)
    }
}
impl Drop for Archivos {
    fn drop(&mut self) {
        unsafe { afc_client_free(self.0) };
    }
}
