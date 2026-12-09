//! Battery levels of wireless devices, read from BatteryHub's history file (%LOCALAPPDATA%\WirelessBattery\battery_history.tsv: unix time, device id as UTF-32LE hex, percent, charging).
//!
//! BatteryHub keeps one line per poll; the last line of each device is its current level. Names come from the id:
//! `hsc:<vid>:<pid>` is a headsetcontrol device (the model is read from headsetcontrol once in a while), anything else is
//! named by its vendor part ("kysona:373B:1085" → "Kysona").
use super::*;
use std::{
    sync::Mutex,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

#[derive(Clone)]
pub struct Dev {
    pub id: String,
    pub name: String,
    pub pct: i32,
    pub charging: bool,
}

static CACHE: Mutex<Option<(u64, Vec<Dev>)>> = Mutex::new(None);
static HEADSET: Mutex<Option<(u64, String)>> = Mutex::new(None);

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn history() -> Option<std::path::PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|p| std::path::PathBuf::from(p).join(r"WirelessBattery\battery_history.tsv"))
}

/// How long a device that stopped reporting is still shown (it was switched off, not 0 %).
const STALE: u64 = 3 * 3600;

pub fn devices() -> Vec<Dev> {
    if cfg!(test) {
        return Vec::new(); // unit tests must not depend on the machine's BatteryHub history
    }
    let t = now();
    {
        let c = CACHE.lock().unwrap();
        if let Some((at, list)) = c.as_ref().filter(|(at, _)| t.saturating_sub(*at) < 5) {
            return list.clone();
        }
    }
    let list = read(t);
    *CACHE.lock().unwrap() = Some((t, list.clone()));
    list
}

fn read(t: u64) -> Vec<Dev> {
    let Some(path) = history() else { return vec![] };
    let Ok(text) = std::fs::read_to_string(path) else { return vec![] };
    let mut last: std::collections::HashMap<String, (u64, i32, bool)> = std::collections::HashMap::new();
    for line in text.lines() {
        let mut f = line.split('\t');
        let (Some(ts), Some(hex), Some(pct), Some(charge)) = (f.next(), f.next(), f.next(), f.next()) else { continue };
        let (Ok(ts), Ok(pct)) = (ts.trim().parse::<u64>(), pct.trim().parse::<i32>()) else { continue };
        let id = decode(hex);
        if id.is_empty() {
            continue;
        }
        last.insert(id, (ts, pct.clamp(0, 100), charge.trim() != "0"));
    }
    let mut v: Vec<Dev> = last
        .into_iter()
        .filter(|(_, (ts, _, _))| t.saturating_sub(*ts) < STALE)
        .map(|(id, (_, pct, charging))| Dev { name: name_of(&id), id, pct, charging })
        .collect();
    v.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    v
}

/// The device id is stored as UTF-32LE code points, each written as 8 hex digits: "kysona:373B:1085".
fn decode(hex: &str) -> String {
    let h = hex.trim();
    let mut s = String::new();
    for chunk in h.as_bytes().chunks(8) {
        if chunk.len() != 8 {
            break;
        }
        let Ok(txt) = std::str::from_utf8(chunk) else { break };
        let Ok(cp) = u32::from_str_radix(txt, 16) else { break };
        if let Some(c) = char::from_u32(cp) {
            s.push(c);
        }
    }
    s
}

fn name_of(id: &str) -> String {
    let mut parts = id.split(':');
    let vendor = parts.next().unwrap_or("");
    if vendor.eq_ignore_ascii_case("hsc") {
        return headset_name(id).unwrap_or_else(|| "Headset".into());
    }
    if vendor.is_empty() {
        return id.to_string();
    }
    let mut c = vendor.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => id.to_string(),
    }
}

/// The model name headsetcontrol reports for `hsc:<vid>:<pid>`, cached for ten minutes; None when it cannot tell.
fn headset_name(id: &str) -> Option<String> {
    let t = now();
    {
        let h = HEADSET.lock().unwrap();
        if let Some((at, name)) = h.as_ref().filter(|(at, _)| t.saturating_sub(*at) < 600) {
            return (!name.is_empty()).then(|| name.clone());
        }
    }
    let exe = std::env::var_os("ProgramFiles").map(|p| std::path::PathBuf::from(p).join(r"Wireless Battery\headsetcontrol.exe"));
    let out = exe.filter(|p| p.is_file()).and_then(|p| std::process::Command::new(p).arg("-b").output().ok()).map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
    // " MCHOSE V9 Pro Wireless (MCHOSE V9 PRO) [0x291d:0x385d]"
    let name = out
        .lines()
        .find(|line| {
            let line = line.to_lowercase();
            let idl = id.to_lowercase();
            let vid = idl.splitn(3, ':').nth(1).unwrap_or("");
            !vid.is_empty() && line.contains(&format!("0x{vid}:"))
        })
        .or_else(|| out.lines().find(|l| l.contains("[0x")))
        .map(|l| {
            let name = l.trim().split(" [0x").next().unwrap_or("").trim().to_string();
            // "MCHOSE V9 Pro Wireless (MCHOSE V9 PRO)" → the model in the brackets
            match (name.rfind('('), name.ends_with(')')) {
                (Some(open), true) => name[open + 1..name.len() - 1].trim().to_string(),
                _ => name,
            }
        })
        .filter(|s| !s.is_empty());
    *HEADSET.lock().unwrap() = Some((t, name.clone().unwrap_or_default()));
    name
}

/// One line for the bar's tooltip: "Kysona 70% · MCHOSE V9 PRO 100%".
pub fn tooltip() -> String {
    devices().iter().map(|d| format!("{} {}%", d.name, d.pct)).collect::<Vec<_>>().join(" · ")
}

/// How wide one device chip is at this scale, text included.
pub(crate) unsafe fn chip_w(dc: HDC, name_pct: &str, f_small: HFONT) -> i32 {
    sc(6) + icon_sc(10) + sc(3) + text_size(dc, f_small, name_pct).0 + sc(8)
}

/// Re-reads the history on the next `devices()` call.
pub fn forget() {
    *CACHE.lock().unwrap() = None;
}

/// Seconds since the newest record (for the flyout's "updated" line).
pub fn age_secs() -> u64 {
    let Some(path) = history() else { return 0 };
    std::fs::metadata(path).ok().and_then(|m| m.modified().ok()).and_then(|m| m.elapsed().ok()).map_or(0, |d: Duration| d.as_secs())
}
