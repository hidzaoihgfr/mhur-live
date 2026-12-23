# MHUR Live sur un vrai Windows, avec un faux Steam et un faux jeu qui garde une connexion ouverte.
$ErrorActionPreference = "Continue"
[Console]::OutputEncoding = [Text.Encoding]::UTF8
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type @"
using System; using System.Runtime.InteropServices;
public class F {
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string c, string t);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] public static extern int GetWindowLong(IntPtr h, int i);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, UIntPtr e);
}
"@
$echecs = 0
function verifier($quoi, $ok, $note = "") { if ($ok) { "ok | $quoi $note" } else { "ÉCHEC | $quoi $note"; $script:echecs++ } }
function photo($nom) {
  $r = New-Object F+R; $null = [F]::GetWindowRect([F]::FindWindow([NullString]::Value, "MHUR Live"), [ref]$r)
  $b = New-Object Drawing.Bitmap ($r.r - $r.l), ($r.b - $r.t); $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen($r.l, $r.t, 0, 0, $b.Size); $g.Dispose()
  $m = New-Object IO.MemoryStream; $b.Save($m, [Drawing.Imaging.ImageFormat]::Jpeg)
  [Convert]::ToBase64String($m.ToArray()) -split '(.{300})' | Where-Object { $_ } | ForEach-Object { "$nom|$_" }
}
$exe = "$pwd\target\release\mhur-live.exe"; $place = "$env:ProgramFiles\MHUR Live\MHUR Live.exe"; $etat = "$env:APPDATA\MHUR Live\etat.json"
Set-NetFirewallProfile -All -Enabled True
# Steam écrit son dossier avec des barres obliques.
$steam = "C:\Faux Steam"; $jeu = "$steam\steamapps\common\MHUR d'essai\HerovsGame\Binaries\Win64"
New-Item -ItemType Directory -Force $jeu | Out-Null
"`"libraryfolders`"`n{`n`t`"path`"`t`t`"C:\\Ailleurs`"`n}" | Set-Content "$steam\steamapps\libraryfolders.vdf"
"`"AppState`"`n{`n`t`"installdir`"`t`t`"MHUR d'essai`"`n}" | Set-Content "$steam\steamapps\appmanifest_1607250.acf"
Copy-Item target\release\examples\faux_jeu.exe "$jeu\HerovsGame-Win64-Shipping.exe"
New-Item -Force "HKCU:\Software\Valve\Steam" | Out-Null; Set-ItemProperty "HKCU:\Software\Valve\Steam" SteamPath "c:/faux steam"

$p = Start-Process $exe "--installer" -Wait -PassThru
verifier "installation" ($p.ExitCode -eq 0) "code $($p.ExitCode)"; if (Test-Path $etat) { Get-Content $etat }
verifier "programme en place" (Test-Path $place)
schtasks /query /tn "MHUR Live" 2>&1 | Out-Null; verifier "tâche créée" ($LASTEXITCODE -eq 0)

# Jeu fermé : rien n'est bloqué.
schtasks /run /tn "MHUR Live" | Out-Null; Start-Sleep 4
verifier "jeu fermé : signalé" ((Get-Content $etat -Raw | ConvertFrom-Json).phase -eq "Absent")

# ---- La coupure elle-même
function etat { Get-Content $etat -Raw | ConvertFrom-Json }
$jp = Start-Process "$jeu\HerovsGame-Win64-Shipping.exe" "github.com:443" -PassThru -RedirectStandardOutput jeu.txt -WindowStyle Hidden
Start-Sleep 5
function attendre($secondes, $quoi) { for ($i = 0; $i -lt $secondes * 10; $i++) { if (& $quoi) { return $true }; Start-Sleep -Milliseconds 100 }; $false }
schtasks /run /tn "MHUR Live" | Out-Null
verifier "coupure en cours" (attendre 8 { (etat).phase -eq "Cut" -and (etat).closed -ge 1 }) "$(Get-Content $etat -Raw)"
curl.exe -s -o NUL -m 10 https://github.com; verifier "le reste du PC reste en ligne" ($LASTEXITCODE -eq 0)
verifier "coupure finie" (attendre 8 { (etat).phase -eq "Done" -and (etat).firewall }) "$(Get-Content $etat -Raw)"
netsh advfirewall firewall show rule name="MHUR Live (temporaire)" | Out-Null; verifier "blocage retiré" ($LASTEXITCODE -ne 0)
Start-Sleep 5; $dit = Get-Content jeu.txt; $dit | ForEach-Object { "jeu | $_" }
$c = @($dit | Select-String "coupé")[0]; $refus = @($dit | Select-String "refusé"); $co = @($dit | Select-String "connecté")
verifier "le jeu a perdu sa connexion" ($null -ne $c)
$t = { param($l) [double]::Parse("$l".Split(' ')[0], [Globalization.CultureInfo]::InvariantCulture) }
if ($c -and $co.Count -ge 2) { $duree = (& $t $co[1]) - (& $t $c); verifier "il ne peut pas revenir pendant la coupure" ($duree -gt 2 -and $duree -lt 9 -and $refus.Count -gt 2) "$duree s, $($refus.Count) refus" } else { verifier "il ne peut pas revenir pendant la coupure" $false "connexions : $($co.Count)" }

# ---- La fenêtre. Cette machine n'a pas de carte graphique : un OpenGL logiciel la remplace, pour l'essai seulement.
Copy-Item mesa\x64\*.dll (Split-Path $place) -Force
$f = New-Object Windows.Forms.Form; $f.BackColor = "SteelBlue"; $f.WindowState = "Maximized"; $f.FormBorderStyle = "None"; $f.Show(); [Windows.Forms.Application]::DoEvents()
$ui = Start-Process $place -PassThru; $null = $ui.Handle
$vue = attendre 40 { [Windows.Forms.Application]::DoEvents(); [F]::FindWindow([NullString]::Value, "MHUR Live") -ne [IntPtr]::Zero }; Start-Sleep 4; [Windows.Forms.Application]::DoEvents()
$h = [F]::FindWindow([NullString]::Value, "MHUR Live"); verifier "fenêtre ouverte" $vue "fini : $($ui.HasExited), code $($ui.ExitCode)"
$s2 = [F]::GetWindowLong($h, -16); verifier "sans cadre de Windows" (-not ($s2 -band 0x00C40000)) ("0x{0:x}" -f $s2)
$style = [F]::GetWindowLong($h, -20); verifier "au premier plan, sans prendre le clavier" (($style -band 8) -and ($style -band 0x08000000)) ("0x{0:x}" -f $style)
photo PHOTO1
function cliquer {
  $r = New-Object F+R; $null = [F]::GetWindowRect($h, [ref]$r); $null = [F]::SetCursorPos([int](($r.l + $r.r) / 2), [int]($r.t + ($r.b - $r.t) * 0.56)); Start-Sleep -Milliseconds 500
  [F]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 120; [F]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero)
}
cliquer; $vu = attendre 6 { (etat).phase -eq "Cut" -and ([DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds() - (etat).at) -lt 6000 }; photo PHOTO2
verifier "le bouton lance la coupure" $vu "$(Get-Content $etat -Raw)"
$null = attendre 8 { (etat).phase -eq "Done" }; Start-Sleep 1; photo PHOTO3
$jp, (Get-Process | Where-Object { $_.Path -eq $place }) | ForEach-Object { $_ } | Stop-Process -Force -ErrorAction SilentlyContinue; Start-Sleep 1
Start-Process $place "--retirer" -Wait; Start-Sleep 5
verifier "retrait" (-not (Test-Path $place)); schtasks /query /tn "MHUR Live" 2>&1 | Out-Null; verifier "tâche retirée" ($LASTEXITCODE -ne 0)
"échecs : $echecs"; exit $echecs
