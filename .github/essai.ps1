# MHUR Live sur un vrai Windows, avec un faux Steam et un faux jeu qui garde une connexion ouverte : installation, accord,
# coupure, mises à jour, retrait. La fenêtre n'est pas affichée : ces machines n'ont pas de carte graphique.
$ErrorActionPreference = "Continue"
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$echecs = 0
function verifier($quoi, $ok, $note = "") { if ($ok) { "ok | $quoi $note" } else { "ÉCHEC | $quoi $note"; $script:echecs++ } }
function attendre($secondes, $quoi) { for ($i = 0; $i -lt $secondes * 10; $i++) { if (& $quoi) { return $true }; Start-Sleep -Milliseconds 100 }; $false }
$maison = "$env:LOCALAPPDATA\Programs\MHUR Live"; $chez = "$maison\MHUR Live.exe"
$coffre = "$env:ProgramFiles\MHUR Live\MHUR Live.exe"; $etat = "$env:APPDATA\MHUR Live\etat.json"
$fiche = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\MHUR Live"
$raccourcis = "$([Environment]::GetFolderPath('Desktop'))\MHUR Live.lnk", "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\MHUR Live.lnk"
function etat { Get-Content $etat -Raw | ConvertFrom-Json }
function tourne { @(Get-Process | Where-Object { $_.Path -eq $chez }) }
function fermer { tourne | Stop-Process -Force; Start-Sleep 1 }
function empreinte($f) { (Get-FileHash $f -ErrorAction SilentlyContinue).Hash }
$env:MHUR_SANS_FENETRE = 1; $env:MHUR_ANNONCE = "$pwd\annonce"; New-Item -ItemType Directory -Force $env:MHUR_ANNONCE, telechargements | Out-Null
Set-NetFirewallProfile -All -Enabled True
# Steam écrit son dossier avec des barres obliques.
$steam = "C:\Faux Steam"; $jeu = "$steam\steamapps\common\MHUR d'essai\HerovsGame\Binaries\Win64"
New-Item -ItemType Directory -Force $jeu | Out-Null
"`"libraryfolders`"`n{`n`t`"path`"`t`t`"C:\\Ailleurs`"`n}" | Set-Content "$steam\steamapps\libraryfolders.vdf"
"`"AppState`"`n{`n`t`"installdir`"`t`t`"MHUR d'essai`"`n}" | Set-Content "$steam\steamapps\appmanifest_1607250.acf"
Copy-Item target\release\examples\faux_jeu.exe "$jeu\HerovsGame-Win64-Shipping.exe"
New-Item -Force "HKCU:\Software\Valve\Steam" | Out-Null; Set-ItemProperty "HKCU:\Software\Valve\Steam" SteamPath "c:/faux steam"

"---- Ouvert depuis les téléchargements"
Copy-Item target\release\mhur-live.exe telechargements\MHUR-Live.exe
Start-Process "$pwd\telechargements\MHUR-Live.exe"
verifier "installé pour ce compte, et lancé" (attendre 15 { (Test-Path $chez) -and (tourne).Count -eq 1 })
Start-Sleep 1; verifier "raccourcis" (-not ($raccourcis | Where-Object { -not (Test-Path $_) }))
verifier "dans les applications installées" ((Get-ItemProperty $fiche -ErrorAction SilentlyContinue).DisplayName -eq "MHUR Live") (Get-ItemProperty $fiche -ErrorAction SilentlyContinue).DisplayVersion
Start-Process $chez; Start-Sleep 3; verifier "une seule à la fois" ((tourne).Count -eq 1)
fermer

"---- L'accord, une fois"
$p = Start-Process $chez "--installer" -Wait -PassThru; verifier "accord" ($p.ExitCode -eq 0) "code $($p.ExitCode)"
verifier "coupure en place" (Test-Path $coffre); schtasks /query /tn "MHUR Live" 2>&1 | Out-Null; verifier "tâche créée" ($LASTEXITCODE -eq 0)
schtasks /run /tn "MHUR Live" | Out-Null; verifier "jeu fermé : signalé" (attendre 8 { (Test-Path $etat) -and (etat).phase -eq "Absent" })

"---- La coupure"
$jp = Start-Process "$jeu\HerovsGame-Win64-Shipping.exe" "github.com:443" -PassThru -RedirectStandardOutput jeu.txt -WindowStyle Hidden
Start-Sleep 5; schtasks /run /tn "MHUR Live" | Out-Null
verifier "coupure en cours" (attendre 8 { (etat).phase -eq "Cut" -and (etat).closed -ge 1 }) "$(Get-Content $etat -Raw)"
curl.exe -s -o NUL -m 10 https://github.com; verifier "le reste du PC reste en ligne" ($LASTEXITCODE -eq 0)
verifier "coupure finie" (attendre 8 { (etat).phase -eq "Done" -and (etat).firewall }) "$(Get-Content $etat -Raw)"
netsh advfirewall firewall show rule name="MHUR Live (temporaire)" | Out-Null; verifier "blocage retiré" ($LASTEXITCODE -ne 0)
Start-Sleep 5; $dit = Get-Content jeu.txt; $dit | ForEach-Object { "jeu | $_" }
$c = @($dit | Select-String "coupé")[0]; $refus = @($dit | Select-String "refusé"); $co = @($dit | Select-String "connecté")
$t = { param($l) [double]::Parse("$l".Split(' ')[0], [Globalization.CultureInfo]::InvariantCulture) }
$duree = if ($c -and $co.Count -ge 2) { (& $t $co[1]) - (& $t $c) } else { 0 }
verifier "le jeu perd sa connexion, puis peut revenir" ($duree -gt 2 -and $duree -lt 9 -and $refus.Count -gt 2) "$duree s, $($refus.Count) refus"
Stop-Process $jp -Force -ErrorAction SilentlyContinue

"---- Mises à jour, à chaque lancement"
function annoncer($version, $somme = "") {
  [IO.File]::WriteAllBytes("$env:MHUR_ANNONCE\MHUR-Live.exe", [IO.File]::ReadAllBytes("$pwd\target\release\mhur-live.exe") + [Text.Encoding]::ASCII.GetBytes("version $version"))
  $h = empreinte "$env:MHUR_ANNONCE\MHUR-Live.exe"
  @{ version = $version; url = "https://github.com/hidzaoihgfr/mhur-live/releases/download/v$version/MHUR-Live.exe"; sha256 = $(if ($somme) { $somme } else { $h }) } | ConvertTo-Json | Set-Content "$env:MHUR_ANNONCE\version.json" -Encoding utf8NoBOM
  $h
}
$admin = empreinte $coffre
$neuf = annoncer "9.9.9"; Start-Process $chez
verifier "nouvelle version prise et lancée" (attendre 20 { (empreinte $chez) -eq $neuf -and (tourne).Count -eq 1 })
verifier "ancienne version effacée" (attendre 12 { -not (Test-Path "$maison\MHUR Live.ancien.exe") -and -not (Test-Path "$maison\MHUR Live.nouveau.exe") })
verifier "la partie administrateur n'a pas bougé" ((empreinte $coffre) -eq $admin)
fermer; $quand = (Get-Item $chez).LastWriteTimeUtc; Start-Process $chez; Start-Sleep 4
verifier "jamais deux fois la même" ((Get-Item $chez).LastWriteTimeUtc -eq $quand -and (tourne).Count -eq 1)
fermer; $null = annoncer "9.9.10" ("0" * 64); Start-Process $chez; Start-Sleep 4
verifier "fichier trafiqué refusé, l'application s'ouvre quand même" ((empreinte $chez) -eq $neuf -and (tourne).Count -eq 1)
fermer; Remove-Item Env:MHUR_ANNONCE; $m = Measure-Command { Start-Process $chez; $script:vu = attendre 15 { (tourne).Count -eq 1 } }
verifier "s'ouvre aussi avec la vraie page" $vu

"---- Retrait"
fermer; Start-Process $chez "--desinstaller --discret" -Wait; Start-Sleep 8
verifier "programmes retirés" (-not (Test-Path $maison) -and -not (Test-Path (Split-Path $coffre)))
schtasks /query /tn "MHUR Live" 2>&1 | Out-Null; verifier "tâche retirée" ($LASTEXITCODE -ne 0)
verifier "raccourcis, fiche et réglages retirés" (-not ($raccourcis | Where-Object { Test-Path $_ }) -and -not (Test-Path $fiche) -and -not (Test-Path (Split-Path $etat)))
"échecs : $echecs"; exit $echecs
