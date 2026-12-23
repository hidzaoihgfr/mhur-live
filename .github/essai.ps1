# MHUR Live sur un vrai Windows, avec un faux Steam et un faux jeu qui garde une connexion ouverte : installation, accord,
# coupure, fenêtre, mises à jour, retrait. Ces machines n'ont pas de carte graphique : la version d'essai dessine par le processeur.
$ErrorActionPreference = "Continue"
[Console]::OutputEncoding = [Text.Encoding]::UTF8
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type @"
using System; using System.Runtime.InteropServices;
public class F {
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
  [StructLayout(LayoutKind.Sequential)] public struct P { public int x, y; }
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindow(string c, string t);
  public static IntPtr Fenetre() { return FindWindow(null, "MHUR Live"); }
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr h, out R r);
  [DllImport("user32.dll")] static extern bool ClientToScreen(IntPtr h, ref P p);
  public static R Dehors() { R r; GetWindowRect(Fenetre(), out r); return r; }
  /// Zone que l'application dessine elle-même. Plus petite que la fenêtre, Windows remplit le reste : un trait, une bordure.
  public static R Dedans() { R r; IntPtr h = Fenetre(); GetClientRect(h, out r); P p = new P(); ClientToScreen(h, ref p); r.l += p.x; r.r += p.x; r.t += p.y; r.b += p.y; return r; }
  [DllImport("user32.dll")] public static extern int GetWindowLong(IntPtr h, int i);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, UIntPtr e);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
}
"@
$null = [F]::SetProcessDPIAware()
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
$ip = (Get-NetIPAddress -AddressFamily IPv4 | Where-Object { $_.IPAddress -notlike "127.*" -and $_.IPAddress -notlike "169.254.*" } | Select-Object -First 1).IPAddress
Copy-Item target\release\examples\faux_jeu.exe autre.exe; Copy-Item autre.exe serveur.exe
$srv = Start-Process .\serveur.exe "serveur ${ip}:47999" -PassThru -RedirectStandardOutput serveur.txt -WindowStyle Hidden; Start-Sleep 1
$autre = Start-Process .\autre.exe "${ip}:47999" -PassThru -RedirectStandardOutput autre.txt -WindowStyle Hidden; Start-Sleep 1
$jp = Start-Process "$jeu\HerovsGame-Win64-Shipping.exe" "${ip}:47999" -PassThru -RedirectStandardOutput jeu.txt -WindowStyle Hidden
Start-Sleep 5; schtasks /run /tn "MHUR Live" | Out-Null
verifier "coupure faite" (attendre 8 { (etat).phase -eq "Done" -and (etat).closed -eq 1 }) "$(Get-Content $etat -Raw)"
Start-Sleep 3; $dit = Get-Content jeu.txt; "jeu | $($dit -join ' ; ')"; $vu = Get-Content serveur.txt; "serveur | $($vu -join ' ; ')"; "autre | $((Get-Content autre.txt) -join ' ; ')"
$t = { param($l) [double]::Parse("$l".Split(' ')[0], [Globalization.CultureInfo]::InvariantCulture) }
$c = @($dit | Select-String "coupé"); $co = @($dit | Select-String "connecté")
verifier "le jeu perd sa connexion, une seule fois" ($c.Count -eq 1)
verifier "il peut revenir aussitôt" ($co.Count -eq 2 -and ((& $t $co[1]) - (& $t $c[0])) -lt 1 -and -not ($dit | Select-String "refusé"))
verifier "le serveur sait tout de suite qu'il est parti" (@($vu | Select-String "départ 1").Count -eq 1)
verifier "les autres programmes gardent leur connexion" (-not (Get-Content autre.txt | Select-String "coupé") -and -not ($vu | Select-String "départ 0"))
netsh advfirewall firewall show rule name="MHUR Live (temporaire)" | Out-Null; verifier "le pare-feu n'est pas touché" ($LASTEXITCODE -ne 0)
Get-Content "$env:APPDATA\MHUR Live\journal.txt" | ForEach-Object { "journal | $_" }

"---- La fenêtre"
$sans = $env:MHUR_SANS_FENETRE; Remove-Item Env:MHUR_SANS_FENETRE
$fond = New-Object Windows.Forms.Form; $fond.BackColor = [Drawing.Color]::FromArgb(70, 130, 180); $fond.FormBorderStyle = "None"; $fond.WindowState = "Maximized"; $fond.Show(); [Windows.Forms.Application]::DoEvents()
function image { $r = [F]::Dehors(); $script:x0 = $r.l - 24; $script:y0 = $r.t - 24; $b = New-Object Drawing.Bitmap ($r.r - $r.l + 48), ($r.b - $r.t + 48); $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen($x0, $y0, 0, 0, $b.Size); $g.Dispose(); $b }
function photo($nom) { $b = image; $m = New-Object IO.MemoryStream; $b.Save($m, [Drawing.Imaging.ImageFormat]::Jpeg); [Convert]::ToBase64String($m.ToArray()) -split '(.{300})' | Where-Object { $_ } | ForEach-Object { "$nom|$_" } }
$ui = Start-Process $chez -PassThru; $null = $ui.Handle
$vue = attendre 40 { [Windows.Forms.Application]::DoEvents(); [F]::Fenetre() -ne [IntPtr]::Zero }; for ($i = 0; $i -lt 40; $i++) { [Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 100 }
verifier "fenêtre ouverte" ($vue -and -not $ui.HasExited) "code $($ui.ExitCode)"
$o = [F]::Dehors(); $i = [F]::Dedans()
verifier "aucune bordure ni trait de Windows" ($o.l -eq $i.l -and $o.t -eq $i.t -and $o.r -eq $i.r -and $o.b -eq $i.b -and $o.r -gt $o.l) "fenêtre $($o.l),$($o.t),$($o.r),$($o.b) dessin $($i.l),$($i.t),$($i.r),$($i.b)"
$b = image; $autour = 2, 6, 12 | ForEach-Object { $b.GetPixel(24 - $_, [int]($b.Height / 2)); $b.GetPixel([int]($b.Width / 2), $b.Height - 25 + $_); $b.GetPixel([int]($b.Width / 2), 24 - $_) }
verifier "aucune ombre de Windows autour" (-not ($autour | Where-Object { [Math]::Abs($_.R - 70) + [Math]::Abs($_.G - 130) + [Math]::Abs($_.B - 180) -gt 6 })) (($autour | ForEach-Object { "$($_.R),$($_.G),$($_.B)" }) -join " ")
verifier "au premier plan, sans prendre le clavier" (([F]::GetWindowLong([F]::Fenetre(), -20) -band 0x08000008) -eq 0x08000008)
photo PHOTO1
function souris($x, $y) { $null = [F]::SetCursorPos($x, $y); Start-Sleep -Milliseconds 60 }
souris ($o.l + 120) ($o.t + 42); Start-Sleep -Milliseconds 300; [F]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 200
1..12 | ForEach-Object { souris ($o.l + 120 + 10 * $_) ($o.t + 42 + 6 * $_) }; Start-Sleep -Milliseconds 300; [F]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep 1
$n = [F]::Dehors(); verifier "se déplace à la souris" ([Math]::Abs($n.l - $o.l - 120) -le 3 -and [Math]::Abs($n.t - $o.t - 72) -le 3) "de $($n.l - $o.l), $($n.t - $o.t)"
verifier "garde sa taille" (($n.r - $n.l) -eq ($o.r - $o.l) -and ($n.b - $n.t) -eq ($o.b - $o.t))
souris ([int](($n.l + $n.r) / 2)) ([int]($n.t + ($n.b - $n.t) * 0.55)); Start-Sleep -Milliseconds 400; [F]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 120; [F]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero)
$depuis = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds() - 500
verifier "« Quitter le groupe » coupe vraiment" (attendre 8 { (etat).phase -eq "Done" -and (etat).at -ge $depuis -and (etat).closed -ge 1 }) "$(Get-Content $etat -Raw)"
Start-Sleep 1; photo PHOTO2
fermer; $fond.Close(); $env:MHUR_SANS_FENETRE = $sans
$jp, $autre, $srv | Stop-Process -Force -ErrorAction SilentlyContinue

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
