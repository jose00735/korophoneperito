//! Los iOS oficiales del iPhone 15 Pro Max. Trae una lista; con red pide la de hoy (solo dice el modelo, nada del teléfono).
use serde::{Deserialize, Serialize};
use std::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Version {
    pub version: String,
    pub build: String,
    pub firmado: bool,
    pub fecha: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Lista {
    pub actualizado: String,
    pub versiones: Vec<Version>,
}

pub fn incluida() -> Lista {
    serde_json::from_str(include_str!("../datos/firmware.json")).expect("datos/firmware.json")
}

pub fn de_hoy() -> Option<Lista> {
    let url = format!("https://api.ipsw.me/v4/device/{}?type=ipsw", crate::MODELO);
    let out = Command::new("curl").args(["-sf", "--proto", "=https", "-m", "12", &url]).output().ok().filter(|o| o.status.success())?;
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
    let versiones: Vec<Version> = v["firmwares"].as_array()?.iter().filter_map(|f| Some(Version {
        version: f["version"].as_str()?.into(),
        build: f["buildid"].as_str()?.into(),
        firmado: f["signed"].as_bool()?,
        fecha: f["releasedate"].as_str()?.chars().take(10).collect(),
    })).collect();
    (!versiones.is_empty()).then(|| Lista { actualizado: "hoy".into(), versiones })
}
