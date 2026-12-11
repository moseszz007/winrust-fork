//! Playback devices for the Quick Settings panel: what Windows calls the default output, and switching it.
//!
//! The list comes from MMDeviceEnumerator (the same one Windows' own sound settings shows). Switching the default is not
//! in the documented API: it goes through IPolicyConfig, the interface the Settings app itself uses, called by vtable index.
use std::sync::Mutex;
use windows::{
    core::{Interface, GUID, PWSTR},
    Win32::{
        Foundation::PROPERTYKEY,
        Media::Audio::{
            eConsole, eRender, AudioSessionStateExpired, IAudioSessionControl2, IAudioSessionManager2,
            IMMDeviceEnumerator, ISimpleAudioVolume, MMDeviceEnumerator, DEVICE_STATE_ACTIVE,
        },
        System::Com::{CoCreateInstance, CoTaskMemFree, StructuredStorage::PropVariantToStringAlloc, CLSCTX_ALL, STGM_READ},
    },
};

#[derive(Clone)]
pub struct Dev {
    pub id: String,
    pub name: String,
}

/// One application on the default output. Several WASAPI sessions of the same process are one row.
#[derive(Clone)]
pub struct AppSession {
    pub pid: u32,
    pub exe: String,
    pub name: String,
    pub volume: f32, // 0..1
    pub muted: bool,
}

thread_local! {
    static SESS: std::cell::RefCell<Vec<(u32, ISimpleAudioVolume)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The full path of a process, "" when it cannot be opened.
fn process_exe(pid: u32) -> String {
    use windows_sys::Win32::{
        Foundation::CloseHandle,
        System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION},
    };
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return String::new();
        }
        let mut buf = vec![0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut len);
        CloseHandle(h);
        if ok == 0 { String::new() } else { String::from_utf16_lossy(&buf[..len as usize]) }
    }
}

/// Active sessions of the default output, one row per process, sorted by name.
/// Also refreshes the per-process controls used by `set_app_volume` / `set_app_mute`.
pub fn sessions() -> Vec<AppSession> {
    let mut out: std::collections::HashMap<u32, AppSession> = std::collections::HashMap::new();
    let mut cache: Vec<(u32, ISimpleAudioVolume)> = Vec::new();
    unsafe {
        let Ok(en) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) else {
            SESS.with_borrow_mut(|c| *c = cache);
            return Vec::new();
        };
        let Ok(dev) = en.GetDefaultAudioEndpoint(eRender, eConsole) else {
            SESS.with_borrow_mut(|c| *c = cache);
            return Vec::new();
        };
        let Ok(mgr) = dev.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else {
            SESS.with_borrow_mut(|c| *c = cache);
            return Vec::new();
        };
        let Ok(list) = mgr.GetSessionEnumerator() else {
            SESS.with_borrow_mut(|c| *c = cache);
            return Vec::new();
        };
        let Ok(n) = list.GetCount() else {
            SESS.with_borrow_mut(|c| *c = cache);
            return Vec::new();
        };
        for i in 0..n {
            let Ok(ctrl) = list.GetSession(i) else { continue };
            if let Ok(state) = ctrl.GetState() {
                if state == AudioSessionStateExpired {
                    continue;
                }
            }
            let Ok(c2) = ctrl.cast::<IAudioSessionControl2>() else { continue };
            let pid = c2.GetProcessId().unwrap_or(0);
            if pid == 0 {
                continue; // system sounds have no process: not a mixer row
            }
            let Ok(vol) = ctrl.cast::<ISimpleAudioVolume>() else { continue };
            let volume = vol.GetMasterVolume().unwrap_or(1.0);
            let muted = vol.GetMute().map(|b| b.as_bool()).unwrap_or(false);
            cache.push((pid, vol));
            out.entry(pid).or_insert_with(|| {
                let exe = process_exe(pid);
                let name = std::path::Path::new(&exe).file_stem().map(|s| s.to_string_lossy().to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| format!("PID {pid}"));
                AppSession { pid, exe, name, volume, muted }
            });
        }
    }
    SESS.with_borrow_mut(|c| *c = cache);
    let mut v: Vec<AppSession> = out.into_values().collect();
    v.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    v
}

/// Sets the volume (0..1) of every session of `pid`.
pub fn set_app_volume(pid: u32, v: f32) {
    let v = v.clamp(0.0, 1.0);
    SESS.with_borrow(|c| {
        for (p, vol) in c {
            if *p == pid {
                let _ = unsafe { vol.SetMasterVolume(v, std::ptr::null()) };
            }
        }
    });
}

/// Mutes or unmutes every session of `pid`.
pub fn set_app_mute(pid: u32, muted: bool) {
    SESS.with_borrow(|c| {
        for (p, vol) in c {
            if *p == pid {
                let _ = unsafe { vol.SetMute(muted, std::ptr::null()) };
            }
        }
    });
}

static DEVICES: Mutex<Vec<Dev>> = Mutex::new(Vec::new());
static CURRENT: Mutex<String> = Mutex::new(String::new());

const PKEY_FRIENDLY_NAME: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0), pid: 14 };

pub fn devices() -> Vec<Dev> {
    DEVICES.lock().unwrap().clone()
}

pub fn current() -> String {
    CURRENT.lock().unwrap().clone()
}

/// The friendly name of the default output, "" when the list has not been read yet.
pub fn current_name() -> String {
    let cur = current();
    devices().into_iter().find(|d| d.id == cur).map(|d| d.name).unwrap_or_default()
}

/// Re-reads the active playback devices and the current default.
pub fn refresh() {
    let mut list: Vec<Dev> = Vec::new();
    let mut cur = String::new();
    unsafe {
        if let Ok(en) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) {
            if let Ok(col) = en.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) {
                if let Ok(n) = col.GetCount() {
                    for i in 0..n {
                        let Ok(dev) = col.Item(i) else { continue };
                        let Ok(idp) = dev.GetId() else { continue };
                        let id = pwstr(idp);
                        let mut name = String::new();
                        if let Ok(store) = dev.OpenPropertyStore(STGM_READ) {
                            if let Ok(v) = store.GetValue(&PKEY_FRIENDLY_NAME) {
                                if let Ok(s) = PropVariantToStringAlloc(&v) {
                                    name = pwstr(s);
                                    CoTaskMemFree(Some(s.0 as *const _));
                                }
                            }
                        }
                        if name.is_empty() {
                            name = id.clone();
                        }
                        list.push(Dev { id, name });
                    }
                }
            }
            if let Ok(dev) = en.GetDefaultAudioEndpoint(eRender, eConsole) {
                if let Ok(idp) = dev.GetId() {
                    cur = pwstr(idp);
                }
            }
        }
    }
    *DEVICES.lock().unwrap() = list;
    *CURRENT.lock().unwrap() = cur;
}

fn pwstr(p: PWSTR) -> String {
    unsafe { p.to_string() }.unwrap_or_default()
}

/// Makes `id` the default output for the console, multimedia and communications roles. True when Windows accepted it.
pub fn set_default(id: &str) -> bool {
    // CLSID_CPolicyConfigClient / IID_IPolicyConfig: the interface behind Settings → Sound → Output
    const CLSID_POLICY: windows_sys::core::GUID = windows_sys::core::GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
    const IID_POLICY: windows_sys::core::GUID = windows_sys::core::GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);
    unsafe {
        let mut p: *mut core::ffi::c_void = std::ptr::null_mut();
        let hr = windows_sys::Win32::System::Com::CoCreateInstance(&CLSID_POLICY, std::ptr::null_mut(), windows_sys::Win32::System::Com::CLSCTX_ALL, &IID_POLICY, &mut p);
        if hr != 0 || p.is_null() {
            return false;
        }
        let vt = *(p as *mut *mut *const usize);
        // IUnknown (0-2), GetMixFormat, GetDeviceFormat, ResetDeviceFormat, SetDeviceFormat, GetProcessingPeriod,
        // SetProcessingPeriod, GetShareMode, SetShareMode, GetPropertyValue, SetPropertyValue, then SetDefaultEndpoint.
        let set: extern "system" fn(*mut core::ffi::c_void, *const u16, u32) -> i32 = std::mem::transmute(*vt.add(13));
        let rel: extern "system" fn(*mut core::ffi::c_void) -> u32 = std::mem::transmute(*vt.add(2));
        let w: Vec<u16> = id.encode_utf16().chain([0]).collect();
        let mut ok = true;
        for role in 0..3 {
            ok &= set(p, w.as_ptr(), role) == 0;
        }
        rel(p);
        ok
    }
}
