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

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Headset,
    Mouse,
    Keyboard,
    Other,
}

#[derive(Clone)]
pub struct Dev {
    pub name: String,
    pub kind: Kind,
    pub pct: i32,
    pub charging: bool,
}

static CACHE: Mutex<Option<(u64, Vec<Dev>)>> = Mutex::new(None);
static HEADSET: Mutex<Option<(u64, String)>> = Mutex::new(None);
static TYPES: Mutex<Vec<(String, Kind, String)>> = Mutex::new(Vec::new()); // id → kind and model name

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
        if let Some((_, list)) = c.as_ref().filter(|(at, _)| t.saturating_sub(*at) < 5) {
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
        .map(|(id, (_, pct, charging))| {
            let (kind, name) = kind_of(&id);
            Dev { name, kind, pct, charging }
        })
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

/// The kind and the display name of a device: a headsetcontrol id is a headset; anything else is looked up among the
/// present Windows devices by its VID/PID (Mouse, Keyboard, MEDIA…), otherwise the vendor part names it.
fn kind_of(id: &str) -> (Kind, String) {
    if let Some(hit) = TYPES.lock().unwrap().iter().find(|(k, _, _)| k == id) {
        return (hit.1, hit.2.clone());
    }
    let parts: Vec<&str> = id.split(':').collect();
    let (kind, name) = if parts.first().is_some_and(|v| v.eq_ignore_ascii_case("hsc")) {
        (Kind::Headset, headset_name(id).unwrap_or_else(|| "Headset".into()))
    } else if parts.len() >= 3 {
        let (vid, pid) = (parts[1], parts[2]);
        match pnp_info(vid, pid) {
            Some((class, friendly)) => {
                let kind = match class.to_lowercase().as_str() {
                    "mouse" => Kind::Mouse,
                    "keyboard" => Kind::Keyboard,
                    "media" | "audioendpoint" => Kind::Headset,
                    _ if friendly.to_lowercase().contains("mouse") || friendly.contains("мышь") => Kind::Mouse,
                    _ if friendly.to_lowercase().contains("keyboard") || friendly.contains("клавиатур") => Kind::Keyboard,
                    _ => Kind::Other,
                };
                (kind, vendor_name(parts[0], &friendly))
            }
            None => (Kind::Other, vendor_name(parts[0], "")),
        }
    } else {
        (Kind::Other, id.to_string())
    };
    TYPES.lock().unwrap().push((id.to_string(), kind, name.clone()));
    (kind, name)
}

fn vendor_name(vendor: &str, friendly: &str) -> String {
    let v = {
        let mut c = vendor.chars();
        match c.next() {
            Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
            None => String::new(),
        }
    };
    if v.is_empty() {
        friendly.to_string()
    } else {
        v
    }
}

/// Class and friendly name of the present device with this VID/PID, through SetupAPI.
fn pnp_info(vid: &str, pid: &str) -> Option<(String, String)> {
    use windows_sys::Win32::Devices::DeviceAndDriverInstallation::*;
    let needle = format!("vid_{}&pid_{}", vid.to_lowercase(), pid.to_lowercase());
    unsafe {
        let set = SetupDiGetClassDevsW(std::ptr::null(), std::ptr::null(), std::ptr::null_mut(), DIGCF_PRESENT | DIGCF_ALLCLASSES);
        if set == -1 {
            return None;
        }
        let mut i = 0u32;
        let mut info: SP_DEVINFO_DATA = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<SP_DEVINFO_DATA>() as u32;
        while SetupDiEnumDeviceInfo(set, i, &mut info) != 0 {
            if let Some(hw) = prop_multi(set, &info, SPDRP_HARDWAREID) {
                if hw.iter().any(|h| h.to_lowercase().contains(&needle)) {
                    let class = prop_str(set, &info, SPDRP_CLASS).unwrap_or_default();
                    let friendly = prop_str(set, &info, SPDRP_FRIENDLYNAME).unwrap_or_default();
                    SetupDiDestroyDeviceInfoList(set);
                    return Some((class, friendly));
                }
            }
            i += 1;
        }
        SetupDiDestroyDeviceInfoList(set);
    }
    None
}

unsafe fn prop_bytes(set: isize, info: &windows_sys::Win32::Devices::DeviceAndDriverInstallation::SP_DEVINFO_DATA, prop: u32) -> Option<Vec<u8>> {
    use windows_sys::Win32::Devices::DeviceAndDriverInstallation::*;
    let mut buf = vec![0u8; 2048];
    let mut ty = 0u32;
    let ok = SetupDiGetDeviceRegistryPropertyW(set, info, prop, &mut ty, buf.as_mut_ptr(), buf.len() as u32, std::ptr::null_mut());
    if ok == 0 {
        return None;
    }
    Some(buf)
}

fn prop_multi(set: isize, info: &windows_sys::Win32::Devices::DeviceAndDriverInstallation::SP_DEVINFO_DATA, prop: u32) -> Option<Vec<String>> {
    let b = unsafe { prop_bytes(set, info, prop)? };
    let w: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    let mut out = Vec::new();
    let mut start = 0;
    for i in 0..w.len() {
        if w[i] == 0 {
            if i > start {
                out.push(String::from_utf16_lossy(&w[start..i]));
            }
            start = i + 1;
            if start < w.len() && w[start] == 0 {
                break;
            }
        }
    }
    Some(out)
}

fn prop_str(set: isize, info: &windows_sys::Win32::Devices::DeviceAndDriverInstallation::SP_DEVINFO_DATA, prop: u32) -> Option<String> {
    let b = unsafe { prop_bytes(set, info, prop)? };
    let w: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&c| c != 0).collect();
    Some(String::from_utf16_lossy(&w))
}

/// The model name headsetcontrol reports for `hsc:<vid>:<pid>`, cached for ten minutes; None when it cannot tell.
fn headset_name(id: &str) -> Option<String> {
    let t = now();
    {
        let h = HEADSET.lock().unwrap();
        if let Some((_, name)) = h.as_ref().filter(|(at, _)| t.saturating_sub(*at) < 600) {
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

/// How wide one device chip is at this scale, the device glyph and the percentage included.
pub(crate) unsafe fn chip_w(dc: HDC, pct: &str, f_small: HFONT) -> i32 {
    icon_sc(14) + sc(4) + text_size(dc, f_small, pct).0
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
