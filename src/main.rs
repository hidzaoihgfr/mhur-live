//! MHUR Live : quitter un groupe de My Hero Ultra Rumble sans fermer le jeu.
//!
//! Pendant quelques secondes, le pare-feu de Windows bloque internet pour le jeu seulement, et ses connexions en cours sont
//! fermées. Le jeu croit à une coupure et revient à l'accueil. Rien n'est lu ni modifié dans le jeu.
#![cfg_attr(windows, windows_subsystem = "windows")]
#[cfg_attr(not(windows), allow(dead_code))]
mod etat;
#[cfg_attr(not(windows), allow(dead_code))]
mod jeu;
mod ui;
#[cfg(windows)]
mod win;

fn main() {
    #[cfg(windows)]
    {
        let code = |r: anyhow::Result<()>| {
            if let Err(e) = &r {
                etat::save(&etat::State { phase: etat::Phase::Failed, error: format!("{e:#}"), at: etat::now(), ..Default::default() });
            }
            std::process::exit(r.is_err() as i32)
        };
        match std::env::args().nth(1).as_deref() {
            Some("--couper") => return win::cut(),
            Some("--installer") => code(win::install()),
            Some("--retirer") => code(win::remove()),
            Some("--desinstaller") => {
                return match win::as_admin("--retirer") {
                    Ok(()) => {
                        win::undeclare();
                        win::say("MHUR Live a été retiré de ce PC.");
                    }
                    Err(e) => win::say(&format!("MHUR Live n'a pas pu être retiré.\n\n{e:#}")),
                };
            }
            _ => {}
        }
        // Une panne se dit, plutôt que de fermer la fenêtre sans un mot.
        std::panic::set_hook(Box::new(|i| win::say(&format!("MHUR Live s'est arrêté.\n\n{i}"))));
        if !win::alone() {
            return win::say("MHUR Live est déjà ouvert. Fermez-le d'abord pour installer une nouvelle version.");
        }
    }
    ui::run();
}
