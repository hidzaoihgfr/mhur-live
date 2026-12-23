# MHUR Live

Quitter un groupe de My Hero Ultra Rumble sans fermer le jeu.

Pendant 25 secondes, le pare-feu de Windows bloque internet pour le jeu seulement, et ses connexions en cours sont fermées. Le jeu croit à une coupure et revient à l'accueil. Le reste du PC reste en ligne. Rien n'est lu ni modifié dans le jeu.

- `src/ui.rs` : la petite fenêtre de verre, au premier plan. Le bouton, ou Ctrl + Alt + F9.
- `src/win.rs` : la coupure, faite par une tâche de Windows autorisée une seule fois.
- `src/jeu.rs` : où est le jeu, d'après les fichiers de Steam.
- `.github/essai.ps1` : tout le déroulé sur un vrai Windows, avec un faux jeu.

À ne pas utiliser en pleine partie : pour le jeu, c'est un départ.
