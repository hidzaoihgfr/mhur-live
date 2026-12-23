# MHUR Live

Quitter un groupe de My Hero Ultra Rumble sans fermer le jeu.

Windows ferme d'un coup les connexions en cours du jeu, et de lui seul. Le jeu croit à une coupure et revient à l'accueil, d'où l'on peut repartir aussitôt. Le reste du PC reste en ligne, et rien n'est bloqué. Rien n'est lu ni modifié dans le jeu.

## Installer

1. Téléchargez `MHUR-Live.exe` depuis la [dernière version](https://github.com/hidzaoihgfr/mhur-live/releases/latest) et ouvrez-le. Si Windows affiche « Windows a protégé votre ordinateur » : « Informations complémentaires », puis « Exécuter quand même ».
2. Cliquez sur « Autoriser ». Windows ne demande votre accord qu'une fois.
3. Dans le groupe à quitter : le bouton, ou Ctrl + Alt + F9.

À ne pas utiliser en pleine partie : pour le jeu, c'est un départ, et l'éditeur peut le sanctionner.

## Comment ça marche

- `src/ui.rs` : la petite fenêtre de verre, au premier plan.
- `src/win.rs` : la coupure, faite par une tâche de Windows, et l'installation.
- `src/maj.rs` : à chaque lancement, prend la dernière version et vérifie son empreinte. Seule la fenêtre se met à jour ainsi : la partie qui a les droits d'administrateur ne change qu'avec votre accord.
- `src/jeu.rs` : où est le jeu, d'après les fichiers de Steam.
- `.github/essai.ps1` : tout le déroulé sur un vrai Windows, avec un faux jeu.

Outil personnel, sans lien avec Bandai Namco.
