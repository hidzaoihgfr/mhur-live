//! Ce que l'application demande à Windows. Le jeu n'est ni ouvert, ni lu, ni modifié : on ne regarde que la liste des programmes
//! et celle des connexions, comme le Gestionnaire des tâches.
use crate::etat::{self, Phase, State, SECONDS};
use crate::jeu;
use anyhow::{anyhow, bail, Context, Result};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};
use windows::core::{w, Interface, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::NetworkManagement::IpHelper::*;
use windows::Win32::Networking::WinSock::{AF_INET, AF_INET6};
use windows::Win32::System::Com::*;
use windows::Win32::System::Diagnostics::Debug::Beep;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, VK_F9};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const NAME: &str = "MHUR Live";
const RULE: &str = "MHUR Live (temporaire)";
const UNINSTALL: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\MHUR Live";
const HIDDEN: u32 = 0x0800_0000;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn run(program: &str, args: &[&str]) -> bool {
    Command::new(program).args(args).creation_flags(HIDDEN).output().map(|o| o.status.success()).unwrap_or(false)
}
fn registry(root: HKEY, key: &str, name: &str) -> Option<String> {
    let (k, n) = (wide(key), wide(name));
    let mut b = [0u16; 600];
    let mut len = std::mem::size_of_val(&b) as u32;
    unsafe { RegGetValueW(root, PCWSTR(k.as_ptr()), PCWSTR(n.as_ptr()), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as *mut _), Some(&mut len)) }.ok().ok()?;
    Some(String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)]))
}
fn put(name: &str, value: &str) {
    let (k, n, v) = (wide(UNINSTALL), wide(name), wide(value));
    unsafe {
        let _ = RegSetKeyValueW(HKEY_CURRENT_USER, PCWSTR(k.as_ptr()), PCWSTR(n.as_ptr()), REG_SZ.0, Some(v.as_ptr() as *const _), v.len() as u32 * 2);
    }
}

// ---------------- Le jeu et ses connexions ----------------

fn game() -> Vec<PathBuf> {
    [registry(HKEY_CURRENT_USER, "Software\\Valve\\Steam", "SteamPath"), registry(HKEY_LOCAL_MACHINE, "SOFTWARE\\WOW6432Node\\Valve\\Steam", "InstallPath")]
        .into_iter()
        .flatten()
        // Steam écrit « c:/program files… » : le pare-feu, lui, veut le chemin tel que Windows l'écrit.
        .map(|s| jeu::programs(Path::new(&s.replace('/', "\\"))))
        .find(|p| !p.is_empty())
        .unwrap_or_default()
}

/// Numéros des programmes qui portent l'un de ces noms, d'après la liste publique de Windows.
fn pids(names: &[String]) -> Vec<u32> {
    let mut out = vec![];
    unsafe {
        let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut ok = Process32FirstW(s, &mut e).is_ok();
        while ok {
            let n = String::from_utf16_lossy(&e.szExeFile[..e.szExeFile.iter().position(|c| *c == 0).unwrap_or(0)]);
            if names.iter().any(|x| x.eq_ignore_ascii_case(&n)) {
                out.push(e.th32ProcessID);
            }
            ok = Process32NextW(s, &mut e).is_ok();
        }
        let _ = CloseHandle(s);
    }
    out
}

/// Installé, et ouvert ?
pub fn seen() -> (bool, bool) {
    static GAME: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    let names = GAME.get_or_init(|| names(&game()));
    (!names.is_empty(), !pids(names).is_empty())
}
fn names(p: &[PathBuf]) -> Vec<String> {
    p.iter().filter_map(|p| p.file_name().map(|n| n.to_string_lossy().to_string())).collect()
}

fn table(family: u32) -> Vec<u8> {
    let mut size = 0u32;
    let mut b: Vec<u8> = vec![];
    for _ in 0..5 {
        let r = unsafe { GetExtendedTcpTable(if b.is_empty() { None } else { Some(b.as_mut_ptr() as *mut _) }, &mut size, false, family, TCP_TABLE_OWNER_PID_ALL, 0) };
        if r == 0 && !b.is_empty() {
            return b;
        }
        b = vec![0; size as usize + 4096];
        size = b.len() as u32;
    }
    vec![]
}

/// Ferme les connexions de ces programmes. Renvoie celles fermées, celles refusées, et celles en IPv6.
fn close(ids: &[u32]) -> (u32, u32, u32) {
    let (mut closed, mut refused, mut six) = (0, 0, 0);
    unsafe {
        let b = table(AF_INET.0 as u32);
        if b.len() >= 4 {
            let t = &*(b.as_ptr() as *const MIB_TCPTABLE_OWNER_PID);
            for i in 0..t.dwNumEntries as usize {
                let r = std::ptr::read_unaligned(t.table.as_ptr().add(i));
                // 2 : en attente d'appels ; 11 : déjà finie. Les adresses en 127 restent sur ce PC.
                if !ids.contains(&r.dwOwningPid) || matches!(r.dwState, 2 | 11) || r.dwRemoteAddr & 0xff == 127 || r.dwRemoteAddr == 0 {
                    continue;
                }
                let row = MIB_TCPROW_LH { Anonymous: MIB_TCPROW_LH_0 { dwState: 12 }, dwLocalAddr: r.dwLocalAddr, dwLocalPort: r.dwLocalPort, dwRemoteAddr: r.dwRemoteAddr, dwRemotePort: r.dwRemotePort };
                if SetTcpEntry(&row) == 0 { closed += 1 } else { refused += 1 }
            }
        }
        let b = table(AF_INET6.0 as u32);
        if b.len() >= 4 {
            let t = &*(b.as_ptr() as *const MIB_TCP6TABLE_OWNER_PID);
            for i in 0..t.dwNumEntries as usize {
                let r = std::ptr::read_unaligned(t.table.as_ptr().add(i));
                six += (ids.contains(&r.dwOwningPid) && r.dwState == 5 && r.ucRemoteAddr != [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1]) as u32;
            }
        }
    }
    (closed, refused, six)
}

fn unblock() {
    run("netsh", &["advfirewall", "firewall", "delete", "rule", &format!("name={RULE}")]);
}
fn block(p: &Path) -> bool {
    ["out", "in"].iter().all(|d| run("netsh", &["advfirewall", "firewall", "add", "rule", &format!("name={RULE}"), &format!("dir={d}"), "action=block", &format!("program={}", p.display()), "enable=yes", "profile=any"]))
}

/// La coupure elle-même, faite par la tâche de Windows, avec les droits donnés une fois.
pub fn cut() {
    let exes = game();
    let ids = pids(&names(&exes));
    let mut s = State { at: etat::now(), ..Default::default() };
    if ids.is_empty() {
        s.phase = Phase::Absent;
        return etat::save(&s);
    }
    s.phase = Phase::Cut;
    etat::save(&s);
    unblock();
    s.firewall = exes.iter().map(|p| block(p)).fold(true, |a, b| a && b);
    unsafe {
        let _ = Beep(500, 200);
    }
    let start = Instant::now();
    let mut refused = 0;
    while start.elapsed() < Duration::from_secs(SECONDS) {
        let (c, r, six) = close(&ids);
        s.closed += c;
        refused += r;
        s.held = s.held.max(six);
        etat::save(&s);
        std::thread::sleep(Duration::from_millis(250));
    }
    unblock();
    if s.closed == 0 && refused > 0 {
        (s.phase, s.error) = (Phase::Failed, "Windows a refusé de fermer les connexions".into());
    } else {
        s.phase = Phase::Done;
    }
    etat::save(&s);
    unsafe {
        let _ = (Beep(800, 120), Beep(1000, 160));
    }
}

// ---------------- Installation ----------------

fn home() -> PathBuf {
    std::env::var_os("ProgramFiles").map(PathBuf::from).unwrap_or_else(|| "C:\\Program Files".into()).join(NAME)
}
fn exe() -> PathBuf {
    home().join("MHUR Live.exe")
}
fn links() -> Vec<PathBuf> {
    let mut v = vec![];
    for id in [&FOLDERID_Desktop, &FOLDERID_Programs] {
        unsafe {
            if let Ok(p) = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None) {
                v.extend(p.to_string().ok().map(|s| PathBuf::from(s).join("MHUR Live.lnk")));
                CoTaskMemFree(Some(p.0 as *const _));
            }
        }
    }
    v
}

/// Cette version est en place, et la tâche existe.
pub fn is_ready() -> bool {
    let me = std::env::current_exe().ok().and_then(|p| std::fs::read(p).ok());
    me.is_some() && std::fs::read(exe()).ok() == me && run("schtasks", &["/query", "/tn", NAME])
}

/// En administrateur : le programme va dans Program Files, où lui seul peut être modifié par un administrateur, puis la tâche est créée.
pub fn install() -> Result<()> {
    if game().is_empty() {
        bail!("My Hero Ultra Rumble n'a pas été trouvé dans Steam sur ce PC.");
    }
    std::fs::create_dir_all(home())?;
    let me = std::env::current_exe()?;
    if me != exe() {
        std::fs::copy(&me, exe()).context("La version installée est encore ouverte : fermez-la, puis réessayez")?;
    }
    let what = format!("\"{}\" --couper", exe().display());
    if !run("schtasks", &["/create", "/f", "/tn", NAME, "/sc", "once", "/st", "00:00", "/rl", "highest", "/tr", &what]) {
        bail!("Windows a refusé de créer la tâche.");
    }
    Ok(())
}

pub fn remove() -> Result<()> {
    run("schtasks", &["/delete", "/f", "/tn", NAME]);
    unblock();
    let _ = Command::new("cmd").raw_arg(format!("/c ping -n 3 127.0.0.1 >nul & rmdir /s /q \"{}\"", home().display())).creation_flags(HIDDEN).current_dir(std::env::temp_dir()).spawn();
    Ok(())
}

/// Sans droits : raccourcis et fiche dans « Applications installées ».
pub fn declare() -> Result<()> {
    let (target, dir) = (wide(&exe().to_string_lossy()), wide(&home().to_string_lossy()));
    for at in links() {
        let (at, target, dir) = (wide(&at.to_string_lossy()), target.clone(), dir.clone());
        std::thread::spawn(move || -> Result<()> {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
                l.SetPath(PCWSTR(target.as_ptr()))?;
                l.SetWorkingDirectory(PCWSTR(dir.as_ptr()))?;
                l.cast::<IPersistFile>()?.Save(PCWSTR(at.as_ptr()), true)?;
            }
            Ok(())
        })
        .join()
        .map_err(|_| anyhow!("raccourci impossible"))??;
    }
    let e = exe().display().to_string();
    for (n, v) in [("DisplayName", NAME.to_string()), ("DisplayVersion", env!("CARGO_PKG_VERSION").into()), ("Publisher", NAME.into()), ("DisplayIcon", e.clone()), ("UninstallString", format!("\"{e}\" --desinstaller"))] {
        put(n, &v);
    }
    Ok(())
}
pub fn undeclare() {
    for l in links() {
        let _ = std::fs::remove_file(l);
    }
    let k = wide(UNINSTALL);
    unsafe {
        let _ = RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(k.as_ptr()));
    }
    etat::forget();
}

/// Relance ce programme en administrateur pour une tâche, et attend la fin.
pub fn as_admin(arg: &str) -> Result<()> {
    let (exe, arg) = (wide(&std::env::current_exe()?.to_string_lossy()), wide(arg));
    let mut i = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        lpVerb: w!("runas"),
        lpFile: PCWSTR(exe.as_ptr()),
        lpParameters: PCWSTR(arg.as_ptr()),
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    unsafe {
        ShellExecuteExW(&mut i).map_err(|_| anyhow!("Windows n'a pas reçu votre accord."))?;
        WaitForSingleObject(i.hProcess, INFINITE);
        let mut code = 1;
        let _ = GetExitCodeProcess(i.hProcess, &mut code);
        let _ = CloseHandle(i.hProcess);
        if code != 0 {
            bail!("{}", Some(etat::load().error).filter(|e| !e.is_empty()).unwrap_or_else(|| "L'installation s'est arrêtée.".into()));
        }
    }
    Ok(())
}

pub fn start_cut() -> Result<()> {
    if run("schtasks", &["/run", "/tn", NAME]) { Ok(()) } else { bail!("La tâche de Windows ne répond pas") }
}

// ---------------- Fenêtre ----------------

/// Une seule fenêtre à la fois. `false` : elle est déjà ouverte.
pub fn alone() -> bool {
    unsafe {
        let h = CreateMutexW(None, true, w!("Local\\MhurLive"));
        h.is_ok() && GetLastError() != ERROR_ALREADY_EXISTS
    }
}

/// Une fenêtre nue : sans le cadre, l'ombre et les coins que Windows 11 dessine autour, et qui ne prend pas le clavier au jeu.
/// À revoir régulièrement : ces réglages sont remis à zéro quand la fenêtre s'affiche.
pub fn dress() {
    unsafe {
        let Ok(h) = FindWindowW(None, w!("MHUR Live")) else { return };
        // Un dossier du même nom peut être ouvert dans l'Explorateur.
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        if pid != GetCurrentProcessId() {
            return;
        }
        let (s, x) = (GetWindowLongPtrW(h, GWL_STYLE), GetWindowLongPtrW(h, GWL_EXSTYLE));
        let frame = WS_CAPTION | WS_THICKFRAME | WS_SYSMENU | WS_MINIMIZEBOX | WS_MAXIMIZEBOX;
        let (bare, quiet) = ((s & !(frame.0 as isize)) | WS_POPUP.0 as isize, x | WS_EX_NOACTIVATE.0 as isize);
        if (s, x) == (bare, quiet) {
            return;
        }
        SetWindowLongPtrW(h, GWL_STYLE, bare);
        SetWindowLongPtrW(h, GWL_EXSTYLE, quiet);
        let _ = SetWindowPos(h, None, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        let (corner, none) = (DWMWCP_DONOTROUND, DWMWA_COLOR_NONE);
        let _ = DwmSetWindowAttribute(h, DWMWA_WINDOW_CORNER_PREFERENCE, &corner as *const _ as *const _, 4);
        let _ = DwmSetWindowAttribute(h, DWMWA_BORDER_COLOR, &none as *const _ as *const _, 4);
    }
}

/// Ctrl + Alt + F9, tant que l'application est ouverte.
pub fn hotkey(pressed: impl Fn() + Send + 'static) {
    std::thread::spawn(move || unsafe {
        if RegisterHotKey(None, 1, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, VK_F9.0 as u32).is_err() {
            return;
        }
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            if m.message == WM_HOTKEY {
                pressed();
            }
        }
    });
}

pub fn say(t: &str) {
    let t = wide(t);
    unsafe {
        MessageBoxW(None, PCWSTR(t.as_ptr()), w!("MHUR Live"), MB_OK | MB_ICONINFORMATION);
    }
}
