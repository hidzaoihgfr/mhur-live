//! MHUR Live : quitter un groupe de My Hero Ultra Rumble sans fermer le jeu.
//!
//! Pendant quelques secondes, le pare-feu de Windows bloque internet pour le jeu seulement, et ses connexions en cours sont
//! fermées. Le jeu croit à une coupure et revient à l'accueil. Rien n'est lu ni modifié dans le jeu.
#![cfg_attr(windows, windows_subsystem = "windows")]
#[cfg_attr(not(windows), allow(dead_code))]
mod etat;
#[cfg_attr(not(windows), allow(dead_code))]
mod jeu;
#[cfg_attr(not(windows), allow(dead_code))]
mod maj;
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
                        if std::env::args().nth(2).is_none() {
                            win::say("MHUR Live a été retiré de ce PC.");
                        }
                    }
                    Err(e) => win::say(&format!("MHUR Live n'a pas pu être retiré.\n\n{e:#}")),
                };
            }
            _ => {}
        }
        // Une panne se dit, plutôt que de fermer la fenêtre sans un mot.
        std::panic::set_hook(Box::new(|i| win::say(&format!("MHUR Live s'est arrêté.\n\n{i}"))));
        match win::settle() {
            Ok(true) => return,
            Ok(false) => win::label(),
            // Mieux vaut fonctionner depuis les téléchargements que pas du tout.
            Err(_) => {}
        }
        // Relancé juste après une mise à jour : la version précédente finit de se fermer.
        let after = std::env::args().any(|a| a == "--apres");
        if !win::alone(std::time::Duration::from_secs(if after { 10 } else { 0 })) {
            return;
        }
        // Sans rien afficher : au pire, la fenêtre s'ouvre dans sa version actuelle.
        if !after && maj::update().unwrap_or(false) && win::launch(&["--apres"]).is_ok() {
            return;
        }
        win::tidy();
    }
    ui::run();
}
