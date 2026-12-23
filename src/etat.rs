//! Où en est la coupure : un petit fichier que la tâche écrit et que la fenêtre lit.
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

/// Durée d'une coupure. Le jeu s'en rend compte dès que ses connexions se ferment.
pub const SECONDS: u64 = 3;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq)]
pub enum Phase {
    #[default]
    Ready,
    Cut,
    Done,
    /// Le jeu n'est pas ouvert.
    Absent,
    Failed,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct State {
    pub phase: Phase,
    /// Début, en millisecondes.
    pub at: u64,
    pub closed: u32,
    /// Connexions que Windows ne sait pas fermer (IPv6) : le pare-feu les bloque quand même.
    pub held: u32,
    pub firewall: bool,
    pub error: String,
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}
fn folder() -> PathBuf {
    std::env::var_os("APPDATA").or_else(|| std::env::var_os("HOME")).map(PathBuf::from).unwrap_or_default().join("MHUR Live")
}
pub fn save(s: &State) {
    let _ = std::fs::create_dir_all(folder());
    let tmp = folder().join("etat.tmp");
    if std::fs::write(&tmp, serde_json::to_vec(s).unwrap_or_default()).is_ok() {
        let _ = std::fs::rename(tmp, folder().join("etat.json"));
    }
}
pub fn load() -> State {
    std::fs::read(folder().join("etat.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}
/// Autres petites notes gardées à côté.
pub fn read<T: serde::de::DeserializeOwned + Default>(name: &str) -> T {
    std::fs::read(folder().join(name)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}
pub fn write(name: &str, v: &impl Serialize) {
    let _ = std::fs::create_dir_all(folder());
    let _ = std::fs::write(folder().join(name), serde_json::to_vec(v).unwrap_or_default());
}
pub fn forget() {
    let _ = std::fs::remove_dir_all(folder());
}
