//! Où en est la coupure : un petit fichier que la tâche écrit et que la fenêtre lit.
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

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
    /// Connexions que Windows ne sait pas fermer (IPv6).
    pub held: u32,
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
/// Journal des dernières coupures, sur ce PC seulement.
pub fn note(line: &str) {
    let f = folder().join("journal.txt");
    let old = std::fs::read_to_string(&f).unwrap_or_default();
    let kept: Vec<&str> = old.lines().rev().take(40).collect::<Vec<_>>().into_iter().rev().collect();
    let _ = std::fs::create_dir_all(folder());
    let _ = std::fs::write(f, format!("{}{}{} {line}\n", kept.join("\n"), if kept.is_empty() { "" } else { "\n" }, now() / 1000));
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
