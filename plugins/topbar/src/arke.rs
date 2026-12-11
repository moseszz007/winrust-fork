//! Arke as WinRust's file manager: where it is, how it starts (the Home page, never the user's folder unless asked),
//! and the upstream update from github.com/Koimsurai/Arke. A new portable exe is downloaded in the background and the
//! installed one is swapped the next time Arke is not running.
use super::*;

/// The installed Arke: the all-users install first, then the per-user one.
pub(crate) fn exe() -> Option<PathBuf> {
    let mut c = Vec::new();
    if let Some(pf) = std::env::var_os("ProgramFiles") {
        c.push(PathBuf::from(pf).join(r"Arke\arke.exe"));
    }
    if let Some(la) = std::env::var_os("LOCALAPPDATA") {
        c.push(PathBuf::from(la).join(r"Programs\Arke\arke.exe"));
    }
    c.into_iter().find(|p| p.is_file())
}

pub(crate) fn running() -> bool {
    !winrust_common::proc::pids("arke.exe").is_empty()
}

fn data(name: &str) -> PathBuf {
    PathBuf::from(std::env::var_os("ProgramData").unwrap_or_default()).join("WinRust").join(name)
}

fn pending() -> PathBuf {
    data("arke-pending.exe")
}

/// Starts Arke, at its Home page when no folder is given. A downloaded update is put in place first when Arke is not
/// running (a running exe cannot be replaced), so the new version is the one that starts.
pub(crate) unsafe fn launch(folder: Option<&str>) {
    swap_pending();
    if let Some(a) = exe() {
        let mut c = Command::new(a);
        if let Some(f) = folder {
            c.arg(f);
        }
        if c.spawn().is_ok() {
            return;
        }
    }
    // no Arke: the old behaviour
    match folder {
        Some(f) => open(&wide(f)),
        None => open(&wide(r"shell:MyComputerFolder")),
    }
}

/// Puts a downloaded exe in place when the installed one is not in use.
fn swap_pending() {
    let p = pending();
    let (Some(a), true) = (exe(), p.is_file()) else { return };
    if running() {
        return; // tried again next time
    }
    let old = a.with_file_name("arke.old.exe");
    let _ = std::fs::remove_file(&old);
    if std::fs::rename(&a, &old).is_err() {
        return;
    }
    if std::fs::rename(&p, &a).is_err() {
        let _ = std::fs::rename(&old, &a); // put the old one back, better than no exe at all
        return;
    }
    log("installed the downloaded update");
}

fn log(s: &str) {
    let p = data("arke-update.log");
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = std::fs::OpenOptions::new().create(true).append(true).open(&p).and_then(|mut f| {
        use std::io::Write;
        writeln!(f, "{} {}", unsafe { now_ms() } / 1000, s)
    });
}

fn curl(args: &[&str]) -> Option<String> {
    let out = Command::new("curl.exe").args(args).creation_flags(0x0800_0000).output().ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).to_string())
}

fn str_val(s: &str, key: &str) -> Option<String> {
    let pat = format!("\"{key}\":");
    let i = s.find(&pat)? + pat.len();
    let rest = s[i..].trim_start().strip_prefix('"')?;
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

fn version(s: &str) -> Option<(u32, u32, u32)> {
    let mut it = s.trim().trim_start_matches('v').split('.');
    Some((it.next()?.trim().parse().ok()?, it.next()?.trim().parse().ok()?, it.next().unwrap_or("0").trim().parse().ok()?))
}

/// The version Arke itself recorded in its settings.
fn installed_version() -> Option<(u32, u32, u32)> {
    let s = std::fs::read_to_string(std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join(r"Arke\settings.json"))?).ok()?;
    version(&str_val(&s, "whats_new_seen")?)
}

fn latest() -> Option<((u32, u32, u32), String)> {
    let s = curl(&["-s", "-L", "--max-time", "12", "https://api.github.com/repos/Koimsurai/Arke/releases/latest"])?;
    let tag = str_val(&s, "tag_name")?;
    Some((version(&tag)?, tag))
}

/// Checks upstream once a day (or now with `force`), downloads the portable exe and swaps it in when possible.
pub(crate) fn check_update(force: bool) {
    if std::env::var_os("ProgramFiles")
        .map(|p| PathBuf::from(p).join(r"Arke\files-brand.txt"))
        .is_some_and(|p| p.is_file())
    {
        return; // our branded build: the upstream exe would bring its own icon and name back
    }
    std::thread::spawn(move || {
        let day = data("arke-check.txt");
        let today = day_of_today();
        if !force {
            if let Ok(d) = std::fs::read_to_string(&day) {
                if d.trim() == today {
                    return;
                }
            }
        }
        if let Some(d) = day.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let _ = std::fs::write(&day, &today);
        let Some((latest, tag)) = latest() else { return };
        let Some(now) = installed_version() else { return };
        if latest <= now {
            return;
        }
        log(&format!("updating {now:?} -> {tag}"));
        let p = pending();
        let Some(d) = p.parent() else { return };
        let _ = std::fs::create_dir_all(d);
        let _ = std::fs::remove_file(&p);
        if curl(&["-s", "-L", "--max-time", "180", "-o", &p.to_string_lossy(), "https://github.com/Koimsurai/Arke/releases/latest/download/arke.exe"]).is_none() {
            log("download failed");
            let _ = std::fs::remove_file(&p);
            return;
        }
        let ok = std::fs::metadata(&p).map(|m| m.len() > 20_000_000).unwrap_or(false)
            && std::fs::read(&p).map(|b| b.len() > 2 && b[0] == b'M' && b[1] == b'Z').unwrap_or(false);
        if !ok {
            log("downloaded file is not an exe");
            let _ = std::fs::remove_file(&p);
            return;
        }
        log("downloaded; it goes in place when Arke is next started");
        swap_pending();
    });
}

/// YYYY-MM-DD of today, for the once-a-day guard.
fn day_of_today() -> String {
    let mut t: SYSTEMTIME = unsafe { zeroed() };
    unsafe { GetLocalTime(&mut t) };
    format!("{:04}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay)
}
