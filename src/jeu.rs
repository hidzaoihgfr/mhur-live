//! Où est le jeu ? D'après les fichiers de Steam seulement : le jeu lui-même n'est jamais lu.
use std::path::{Path, PathBuf};

/// Numéro de My Hero Ultra Rumble chez Steam.
const APP: &str = "1607250";

/// Valeurs d'une clé dans un fichier de Steam : `"path"   "D:\\Jeux"`.
fn values(text: &str, key: &str) -> Vec<String> {
    text.lines()
        .filter_map(|l| {
            let p: Vec<&str> = l.trim().split('"').collect();
            (p.len() >= 4 && p[1] == key).then(|| p[3].replace("\\\\", "\\"))
        })
        .collect()
}

/// L'anti-triche et les installateurs sont laissés tranquilles.
fn is_game(name: &str) -> bool {
    let n = name.to_lowercase();
    n.ends_with(".exe") && !["anticheat", "start_protected", "crash", "redist", "setup", "unins"].iter().any(|x| n.contains(x))
}

fn walk(dir: &Path, depth: u32, out: &mut Vec<PathBuf>) {
    for f in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = f.path();
        if p.is_dir() {
            if depth > 0 {
                walk(&p, depth - 1, out);
            }
        } else if p.file_name().map(|n| is_game(&n.to_string_lossy())).unwrap_or(false) {
            out.push(p);
        }
    }
}

/// Programmes du jeu, d'après le dossier de Steam.
pub fn programs(steam: &Path) -> Vec<PathBuf> {
    let list = std::fs::read_to_string(steam.join("steamapps").join("libraryfolders.vdf")).unwrap_or_default();
    for lib in std::iter::once(steam.to_path_buf()).chain(values(&list, "path").into_iter().map(PathBuf::from)) {
        let Ok(card) = std::fs::read_to_string(lib.join("steamapps").join(format!("appmanifest_{APP}.acf"))) else { continue };
        let Some(dir) = values(&card, "installdir").pop() else { continue };
        let mut all = vec![];
        walk(&lib.join("steamapps").join("common").join(dir), 6, &mut all);
        let real: Vec<PathBuf> = all.iter().filter(|p| p.components().any(|c| c.as_os_str().eq_ignore_ascii_case("Win64"))).cloned().collect();
        let found = if real.is_empty() { all } else { real };
        if !found.is_empty() {
            return found;
        }
    }
    vec![]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_game_and_only_it() {
        let d = std::env::temp_dir().join(format!("mhur-{}", std::process::id()));
        let (steam, lib) = (d.join("steam"), d.join("jeux"));
        let game = lib.join("steamapps/common/MHUR/HerovsGame/Binaries/Win64");
        for x in [&steam.join("steamapps"), &game, &lib.join("steamapps/common/MHUR/EasyAntiCheat")] {
            std::fs::create_dir_all(x).unwrap();
        }
        assert!(programs(&steam).is_empty());
        std::fs::write(steam.join("steamapps/libraryfolders.vdf"), format!("\"libraryfolders\"\n{{\n\t\"0\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n}}", lib.display())).unwrap();
        std::fs::write(lib.join("steamapps/appmanifest_1607250.acf"), "\"AppState\"\n{\n\t\"installdir\"\t\t\"MHUR\"\n}").unwrap();
        for f in ["HerovsGame/Binaries/Win64/HerovsGame-Win64-Shipping.exe", "start_protected_game.exe", "EasyAntiCheat/EasyAntiCheat_EOS_Setup.exe", "HerovsGame.exe"] {
            std::fs::write(lib.join("steamapps/common/MHUR").join(f), "x").unwrap();
        }
        assert_eq!(programs(&steam), [game.join("HerovsGame-Win64-Shipping.exe")]);
        assert_eq!(values("\t\"path\"\t\t\"D:\\\\Jeux Steam\"", "path"), ["D:\\Jeux Steam"]);
        let _ = std::fs::remove_dir_all(d);
    }
}
