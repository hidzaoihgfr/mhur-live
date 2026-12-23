//! Mises à jour : à chaque lancement, avant d'ouvrir la fenêtre, et sans rien afficher. Rien n'est envoyé.
//! Seule la fenêtre se met à jour ainsi : la partie qui a les droits d'administrateur ne change qu'avec l'accord de l'utilisateur.
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const FEED: &str = "https://github.com/hidzaoihgfr/mhur-live/releases/latest/download/version.json";
const PAGE: &str = "https://github.com/hidzaoihgfr/mhur-live/releases/download/";

#[derive(Deserialize, Clone, Debug, PartialEq)]
struct Latest {
    version: String,
    url: String,
    sha256: String,
}

/// Versions déjà essayées : jamais deux fois la même une fois en place, et trois échecs au plus.
#[derive(Serialize, Deserialize, Default, Clone, Debug)]
#[serde(default)]
pub struct Tried {
    done: String,
    failed: (String, u8),
}
impl Tried {
    fn wants(&self, v: &str) -> bool {
        self.done != v && !(self.failed.0 == v && self.failed.1 >= 3)
    }
    fn note(&mut self, v: &str, ok: bool) {
        if ok {
            self.done = v.into();
        } else if self.failed.0 == v {
            self.failed.1 += 1;
        } else {
            self.failed = (v.into(), 1);
        }
    }
}

/// « 1.10.0 » est plus récente que « 1.9.2 ».
pub fn newer(a: &str, b: &str) -> bool {
    let n = |s: &str| s.split('.').map(|x| x.trim().parse::<u32>().unwrap_or(0)).chain([0, 0, 0]).take(3).collect::<Vec<_>>();
    n(a) > n(b)
}

fn read(feed: &[u8], mine: &str) -> Result<Option<Latest>> {
    let l: Latest = serde_json::from_slice(feed).context("annonce illisible")?;
    if !newer(&l.version, mine) {
        return Ok(None);
    }
    // Une annonce trafiquée ne peut pas envoyer ailleurs que sur la page du projet.
    if !l.url.starts_with(PAGE) || l.sha256.len() != 64 {
        bail!("annonce inattendue");
    }
    Ok(Some(l))
}

fn check(data: &[u8], l: &Latest) -> Result<()> {
    if hex::encode(Sha256::digest(data)) != l.sha256.to_lowercase() || !data.starts_with(b"MZ") {
        bail!("le fichier reçu n'est pas celui annoncé");
    }
    Ok(())
}

#[cfg(windows)]
pub use self::real::*;

#[cfg(windows)]
mod real {
    use super::*;
    use crate::{etat, win};
    use windows::core::{w, PCWSTR};
    use windows::Win32::Networking::WinHttp::*;

    struct Handle(*mut core::ffi::c_void);
    impl Drop for Handle {
        fn drop(&mut self) {
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }
    fn open(h: *mut core::ffi::c_void) -> Result<Handle> {
        if h.is_null() {
            return Err(windows::core::Error::from_thread()).context("internet est injoignable");
        }
        Ok(Handle(h))
    }

    /// Lit une adresse en « https ». `wait` : patience, en millisecondes.
    fn get(url: &str, wait: i32) -> Result<Vec<u8>> {
        let (host, path) = url.strip_prefix("https://").and_then(|u| u.split_once('/')).context("adresse inattendue")?;
        let (host, path) = (win::wide(host), win::wide(&format!("/{path}")));
        unsafe {
            let s = open(WinHttpOpen(w!("MHUR Live"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0))?;
            WinHttpSetTimeouts(s.0, wait, wait, wait, wait)?;
            let c = open(WinHttpConnect(s.0, PCWSTR(host.as_ptr()), 443, 0))?;
            let r = open(WinHttpOpenRequest(c.0, w!("GET"), PCWSTR(path.as_ptr()), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), WINHTTP_FLAG_SECURE))?;
            WinHttpSendRequest(r.0, None, None, 0, 0, 0)?;
            WinHttpReceiveResponse(r.0, std::ptr::null_mut())?;
            let (mut code, mut n) = (0u32, 4u32);
            WinHttpQueryHeaders(r.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, PCWSTR::null(), Some(&mut code as *mut _ as *mut _), &mut n, std::ptr::null_mut())?;
            if code != 200 {
                bail!("réponse {code}");
            }
            let (mut out, mut b) = (vec![], vec![0u8; 64 * 1024]);
            loop {
                let mut got = 0u32;
                WinHttpReadData(r.0, b.as_mut_ptr() as *mut _, b.len() as u32, &mut got)?;
                if got == 0 {
                    return Ok(out);
                }
                out.extend_from_slice(&b[..got as usize]);
                if out.len() > 60 << 20 {
                    bail!("fichier trop gros");
                }
            }
        }
    }

    /// Essais : l'annonce et le programme viennent d'un dossier.
    fn fetch(url: &str, wait: i32) -> Result<Vec<u8>> {
        #[cfg(feature = "essai")]
        if let Some(d) = std::env::var_os("MHUR_ANNONCE") {
            return Ok(std::fs::read(std::path::PathBuf::from(d).join(url.rsplit('/').next().unwrap_or("")))?);
        }
        get(url, wait)
    }

    /// Prend la dernière version s'il y en a une. `true` : elle est en place, il n'y a plus qu'à la lancer.
    pub fn update() -> Result<bool> {
        // Hors ligne ou page lente : la fenêtre s'ouvre quand même, presque tout de suite.
        let Some(l) = read(&fetch(FEED, 2500)?, env!("CARGO_PKG_VERSION"))? else { return Ok(false) };
        let mut t: Tried = etat::read("versions.json");
        if !t.wants(&l.version) {
            return Ok(false);
        }
        let r = fetch(&l.url, 15_000).and_then(|b| check(&b, &l).map(|_| b)).and_then(|b| win::replace(&b));
        t.note(&l.version, r.is_ok());
        etat::write("versions.json", &t);
        r.map(|_| true)
    }

    #[cfg(test)]
    mod tests {
        #[test]
        fn reads_the_web() {
            assert!(super::get("https://github.com/hidzaoihgfr/pulse/releases/latest/download/latest.json", 15_000).unwrap().starts_with(b"{"));
            assert!(super::get("https://github.com/hidzaoihgfr/pulse/releases/latest/download/rien.json", 15_000).unwrap_err().to_string().contains("404"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trusts_only_its_own_page() {
        let sum = hex::encode(Sha256::digest(b"MZ programme"));
        let feed = |v: &str, url: &str| format!(r#"{{"version":"{v}","url":"{url}","sha256":"{sum}"}}"#).into_bytes();
        let ours = format!("{PAGE}v0.3.0/MHUR-Live.exe");
        assert_eq!(read(&feed("0.2.0", &ours), "0.2.0").unwrap(), None);
        let l = read(&feed("0.10.0", &ours), "0.9.0").unwrap().unwrap();
        assert!(check(b"MZ programme", &l).is_ok() && check(b"MZ autre", &l).is_err());
        for bad in ["http://github.com/hidzaoihgfr/mhur-live/releases/download/v1/a.exe", "https://github.com/quelqu-un/mhur-live/releases/download/v1/a.exe"] {
            assert!(read(&feed("0.3.0", bad), "0.2.0").is_err());
        }
        assert!(read(b"<html>", "0.2.0").is_err());
    }

    #[test]
    fn never_loops() {
        let mut t = Tried::default();
        for _ in 0..3 {
            assert!(t.wants("0.3.0"));
            t.note("0.3.0", false);
        }
        assert!(!t.wants("0.3.0") && t.wants("0.3.1"));
        t.note("0.3.1", true);
        assert!(!t.wants("0.3.1"));
    }
}
