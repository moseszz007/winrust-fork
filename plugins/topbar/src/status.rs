//! topbar: status (split out of main.rs; shares its items through `super::*`).
use super::*;
use windows_sys::Win32::NetworkManagement::IpHelper::IP_ADAPTER_ADDRESSES_LH;

/// The endpoint in use now, asked of Windows every time (like rust-settings): after a switch to another output (a
/// Bluetooth headset, a USB DAC, our own audio picker) the old endpoint is still there and still answers, so a held one
/// takes the writes and reports back the value it was just given — the slider moves and the sound does not follow
/// (#344, #360, #361). One lookup is about a millisecond.
pub(crate) unsafe fn endpoint() -> Option<IAudioEndpointVolume> {
    (|| -> windows::core::Result<IAudioEndpointVolume> {
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        en.GetDefaultAudioEndpoint(eRender, eConsole)?.Activate(CLSCTX_ALL, None)
    })()
    .ok()
}

unsafe fn read_vol(e: &IAudioEndpointVolume) -> Option<(i32, bool)> {
    Some(((e.GetMasterVolumeLevelScalar().ok()? * 100.0).round() as i32, e.GetMute().ok()?.as_bool()))
}

/// What a slider value means: the scalar to set, and whether it also mutes. 0 mutes, because some drivers keep
/// playing sound at 0; anything above 0 unmutes.
fn vol_target(v: i32) -> (f32, bool) {
    let v = v.clamp(0, 100);
    (v as f32 / 100.0, v == 0)
}

/// Writes `v` to `e` and takes back what the device reports, so a step looks the endpoint up once.
unsafe fn write_vol(e: &IAudioEndpointVolume, v: i32) {
    let (scalar, mute) = vol_target(v);
    let _ = e.SetMasterVolumeLevelScalar(scalar, null());
    let _ = e.SetMute(mute, null());
    VOL.set(read_vol(e).unwrap_or((-1, false)));
}

pub(crate) unsafe fn read_volume() {
    VOL.set(endpoint().and_then(|e| read_vol(&e)).unwrap_or((-1, false)));
}

pub(crate) unsafe fn set_volume(v: i32) {
    if let Some(e) = endpoint() {
        write_vol(&e, v);
    }
}

thread_local! {
    static DRAG_E: std::cell::RefCell<Option<IAudioEndpointVolume>> = const { std::cell::RefCell::new(None) };
}

/// Starts a slider drag: the endpoint is looked up once, not on every mouse move.
pub(crate) unsafe fn begin_volume_drag() {
    DRAG_E.with_borrow_mut(|e| *e = endpoint());
}

/// Writes the slider's scalar directly (0..1): no percent rounding, so the knob and the sound move smoothly.
pub(crate) unsafe fn drag_volume(f: f32) {
    let f = f.clamp(0.0, 1.0);
    let mut e = DRAG_E.with_borrow(|e| e.clone());
    if e.is_none() {
        e = endpoint();
        if let Some(e2) = &e {
            DRAG_E.with_borrow_mut(|s| *s = Some(e2.clone()));
        }
    }
    let Some(e) = e else { return };
    let _ = e.SetMasterVolumeLevelScalar(f, null());
    let _ = e.SetMute(f <= 0.0, null());
    VOL.set(((f * 100.0).round() as i32, f <= 0.0));
}

pub(crate) unsafe fn end_volume_drag() {
    DRAG_E.with_borrow_mut(|e| *e = None);
}

/// The master volume and mute state of the default output.
pub(crate) unsafe fn master() -> Option<(i32, bool)> {
    let e = endpoint()?;
    read_vol(&e)
}

/// Mutes or unmutes the default output.
pub(crate) unsafe fn set_mute(m: bool) {
    if let Some(e) = endpoint() {
        let _ = e.SetMute(m, std::ptr::null());
    }
}

pub(crate) unsafe fn add_volume(delta: i32) {
    if let Some(e) = endpoint() {
        let from = read_vol(&e).map_or(VOL.get().0, |v| v.0); // this device's own level, not the last poll's
        write_vol(&e, from.max(0) + delta);
    }
}

pub(crate) unsafe fn toggle_mute() {
    if let Some(e) = endpoint() {
        if let Some((pct, muted)) = read_vol(&e) {
            let _ = e.SetMute(!muted, null());
            VOL.set((pct, !muted));
        }
    }
}

#[cfg(test)]
mod vol_tests {
    use super::vol_target;

    #[test]
    fn a_slider_value_sets_the_scalar_and_mutes_at_zero() {
        assert_eq!(vol_target(0), (0.0, true));
        assert_eq!(vol_target(73), (0.73, false));
        assert_eq!(vol_target(100), (1.0, false));
        assert_eq!(vol_target(-4), (0.0, true));
        assert_eq!(vol_target(140), (1.0, false));
    }
}

thread_local! {
    static WLAN: Cell<usize> = const { Cell::new(0) }; // WLAN client handle, opened once (opening it talks to wlansvc every time)
}

pub(crate) unsafe fn read_wifi() {
    let mut h: HANDLE = WLAN.get() as HANDLE;
    let mut q = -1;
    if h.is_null() {
        let mut ver = 0u32;
        if WlanOpenHandle(2, null(), &mut ver, &mut h) != 0 {
            h = null_mut();
        }
        WLAN.set(h as usize);
    }
    if !h.is_null() {
        let mut list: *mut WLAN_INTERFACE_INFO_LIST = null_mut();
        if WlanEnumInterfaces(h, null(), &mut list) != 0 {
            WlanCloseHandle(h, null()); // stale handle (service restarted): reopen next time
            WLAN.set(0);
        } else {
            let l = &*list;
            for i in 0..l.dwNumberOfItems as usize {
                let ifc = &*l.InterfaceInfo.as_ptr().add(i);
                let (mut size, mut data) = (0u32, null_mut());
                if ifc.isState != wlan_interface_state_connected {
                    continue;
                }
                if WlanQueryInterface(h, &ifc.InterfaceGuid, wlan_intf_opcode_current_connection, null(), &mut size, &mut data, null_mut()) == 0 {
                    q = (*(data as *const WLAN_CONNECTION_ATTRIBUTES)).wlanAssociationAttributes.wlanSignalQuality as i32;
                    WlanFreeMemory(data);
                } else {
                    // the details need the location permission (Windows 11 24H2): still Wi-Fi, never "cable" (#174)
                    q = q.max(100);
                }
            }
            WlanFreeMemory(list as *const _);
        }
    }
    WIFI.set(q);
    // Windows' own verdict (the same one its tray icon shows): a connection without internet is not "online"
    use windows_sys::Win32::{Foundation::FARPROC, Networking::WinSock::{NL_NETWORK_CONNECTIVITY_HINT, NetworkConnectivityLevelHintConstrainedInternetAccess, NetworkConnectivityLevelHintInternetAccess}};
    type Hint = unsafe extern "system" fn(*mut NL_NETWORK_CONNECTIVITY_HINT) -> u32;
    // looked up at run time: before Windows 10 2004 a static import stops the whole bar from loading (#318)
    static HINT: std::sync::OnceLock<FARPROC> = std::sync::OnceLock::new();
    let get = *HINT.get_or_init(|| GetProcAddress(LoadLibraryW(wide("iphlpapi.dll").as_ptr()), c"GetNetworkConnectivityHint".as_ptr().cast()));
    let mut hint: NL_NETWORK_CONNECTIVITY_HINT = zeroed();
    // a failed call (old Windows) counts as online: never show "no internet" on a guess
    INET.set(get.is_none_or(|f| std::mem::transmute::<_, Hint>(f)(&mut hint) != 0) || {
        let lvl = hint.ConnectivityLevel;
        lvl == NetworkConnectivityLevelHintInternetAccess || lvl == NetworkConnectivityLevelHintConstrainedInternetAccess
    });
    WIRED.set(wired_up());
}

/// An Ethernet adapter with the cable in: Windows' own tray then shows the Ethernet icon even while Wi-Fi is connected.
unsafe fn wired_up() -> bool {
    use windows_sys::Win32::{
        NetworkManagement::{
            IpHelper::{GetAdaptersAddresses, IP_ADAPTER_ADDRESSES_LH, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER, GAA_FLAG_SKIP_MULTICAST},
            Ndis::IfOperStatusUp,
        },
        Networking::WinSock::AF_UNSPEC,
    };
    let flags = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
    let mut size = 0u32;
    GetAdaptersAddresses(AF_UNSPEC as u32, flags, null(), null_mut(), &mut size);
    if size == 0 {
        return false;
    }
    let mut buf = vec![0u8; size as usize];
    let aa = buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH;
    if GetAdaptersAddresses(AF_UNSPEC as u32, flags, null(), aa, &mut size) != 0 {
        return false;
    }
    let mut p = aa;
    while !p.is_null() {
        let a = &*p;
        if a.IfType == 6 && a.OperStatus == IfOperStatusUp { // IF_TYPE_ETHERNET_CSMACD
            return true;
        }
        p = a.Next;
    }
    false
}

/// A wired connection's details: the adapter, its link speed in Mbit/s and its IPv4 address.
pub(crate) struct Wired {
    pub name: String,
    pub mbps: u64,
    pub ip: String,
}

/// Calls `f` for every adapter; stops when `f` says so.
unsafe fn each_adapter(mut f: impl FnMut(&IP_ADAPTER_ADDRESSES_LH) -> bool) {
    use windows_sys::Win32::NetworkManagement::IpHelper::{GetAdaptersAddresses, IP_ADAPTER_ADDRESSES_LH, GAA_FLAG_INCLUDE_GATEWAYS, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER, GAA_FLAG_SKIP_MULTICAST};
    use windows_sys::Win32::Networking::WinSock::AF_UNSPEC;
    let flags = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER | GAA_FLAG_INCLUDE_GATEWAYS;
    let mut size = 0u32;
    GetAdaptersAddresses(AF_UNSPEC as u32, flags, null(), null_mut(), &mut size);
    if size == 0 {
        return;
    }
    let mut buf = vec![0u8; size as usize];
    let aa = buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH;
    if GetAdaptersAddresses(AF_UNSPEC as u32, flags, null(), aa, &mut size) != 0 {
        return;
    }
    let mut p = aa;
    while !p.is_null() {
        if f(&*p) {
            return;
        }
        p = (*p).Next;
    }
}

/// True when the machine has a Wi-Fi adapter at all (whatever its state): then the network panel shows Wi-Fi.
pub(crate) fn wifi_adapter() -> bool {
    let mut found = false;
    unsafe {
        each_adapter(|a| {
            if a.IfType == 71 {
                found = true; // IF_TYPE_IEEE80211
            }
            found
        })
    }
    found
}

/// The adapter carrying the cable, its link speed and IPv4, when one is up. An adapter with a default gateway wins over
/// a virtual one (VPN clients add their own Ethernet-like adapters); otherwise the fastest.
pub(crate) fn wired_info() -> Option<Wired> {
    use windows_sys::Win32::NetworkManagement::Ndis::IfOperStatusUp;
    let mut best: Option<(bool, u64, Wired)> = None;
    unsafe {
        each_adapter(|a| {
            if a.IfType == 6 && a.OperStatus == IfOperStatusUp {
                // IF_TYPE_ETHERNET_CSMACD
                let gw = !a.FirstGatewayAddress.is_null();
                let w = Wired { name: pwstr(a.FriendlyName), mbps: a.TransmitLinkSpeed / 1_000_000, ip: first_ipv4(a) };
                let better = match &best {
                    None => true,
                    Some((bgw, bspeed, _)) => (gw && !bgw) || (gw == *bgw && w.mbps > *bspeed),
                };
                if better {
                    best = Some((gw, w.mbps, w));
                }
            }
            false
        })
    }
    best.map(|(_, _, w)| w)
}

unsafe fn pwstr(p: *const u16) -> String {
    if p.is_null() {
        return String::new();
    }
    let mut n = 0usize;
    while *p.add(n) != 0 {
        n += 1;
    }
    String::from_utf16_lossy(std::slice::from_raw_parts(p, n))
}

unsafe fn first_ipv4(a: &IP_ADAPTER_ADDRESSES_LH) -> String {
    use windows_sys::Win32::Networking::WinSock::{AF_INET, SOCKADDR_IN};
    let mut ua = a.FirstUnicastAddress;
    while !ua.is_null() {
        let sa = (*ua).Address.lpSockaddr;
        if !sa.is_null() && (*sa).sa_family == AF_INET as u16 {
            let sin = sa as *const SOCKADDR_IN;
            let b = (*sin).sin_addr.S_un.S_addr.to_ne_bytes();
            return format!("{}.{}.{}.{}", b[0], b[1], b[2], b[3]);
        }
        ua = (*ua).Next;
    }
    String::new()
}

/// What the network icon shows.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Link {
    Wifi(i32),      // on wifi with internet, signal 0..100
    NoInternet(i32), // on wifi, but no way out
    Cable,          // internet over ethernet
    CableNoInternet, // cable in, but no way out
    Offline,        // no connection at all
}

pub(crate) fn net() -> Link {
    match (WIRED.get(), WIFI.get(), INET.get()) {
        (true, _, true) => Link::Cable, // a cable beats Wi-Fi, as in Windows' own tray
        (true, _, false) => Link::CableNoInternet,
        (false, q, true) if q >= 0 => Link::Wifi(q),
        (false, q, false) if q >= 0 => Link::NoInternet(q),
        (_, _, true) => Link::Cable,
        _ => Link::Offline,
    }
}

/// Wi-Fi arcs lit for a signal of `q` percent: 1..3.
pub(crate) fn arcs_lit(q: i32) -> i32 {
    if q >= 67 { 3 } else if q >= 34 { 2 } else { 1 }
}

/// The Wi-Fi symbol drawn with anti-aliased arcs: `lit` of the 3 arcs in `on`, the rest in `off`, centered on (cx, cy),
/// `s` px tall. `mark`: 0 none, 1 a cross (not connected), 2 an exclamation mark (connected, no internet).
pub(crate) unsafe fn wifi_glyph(dc: HDC, cx: i32, cy: i32, s: i32, lit: i32, on: u32, off: u32, mark: u8) {
    let mut g: *mut GpGraphics = null_mut();
    if GdipCreateFromHDC(dc, &mut g) != 0 || g.is_null() {
        return;
    }
    GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
    let argb = |c: u32| 0xFF00_0000 | (c & 255) << 16 | (c & 0xFF00) | (c >> 16 & 255);
    let pen = |c: u32, w: f32| {
        let mut p: *mut GpPen = null_mut();
        GdipCreatePen1(argb(c), w, UnitPixel, &mut p);
        GdipSetPenStartCap(p, LineCapRound);
        GdipSetPenEndCap(p, LineCapRound);
        p
    };
    let (sf, w) = (s as f32, (s as f32 * 0.12).max(1.6));
    let (bx, by) = (cx as f32, cy as f32 + sf * 0.36); // the point the arcs radiate from
    for i in 0..3 {
        let r = sf * (0.30 + 0.25 * i as f32);
        let p = pen(if i < lit { on } else { off }, w);
        GdipDrawArc(g, p, bx - r, by - r, 2.0 * r, 2.0 * r, 225.0, 90.0);
        GdipDeletePen(p);
    }
    let mut br: *mut GpSolidFill = null_mut();
    GdipCreateSolidFill(argb(if lit > 0 { on } else { off }), &mut br);
    GdipFillEllipse(g, br as *mut GpBrush, bx - w * 0.9, by - w * 0.9, w * 1.8, w * 1.8);
    GdipDeleteBrush(br as *mut GpBrush);
    // the mark sits at the lower right, on a cut-out of the background so it stays readable over the arcs
    let (mx, my, mr) = (bx + sf * 0.42, by - sf * 0.08, sf * 0.26);
    if mark > 0 {
        let mut bg: *mut GpSolidFill = null_mut();
        GdipCreateSolidFill(argb(pal().bg), &mut bg);
        GdipFillEllipse(g, bg as *mut GpBrush, mx - mr, my - mr, 2.0 * mr, 2.0 * mr);
        GdipDeleteBrush(bg as *mut GpBrush);
        let c = if mark == 1 { on } else { WARN };
        let p = pen(c, (w * 0.8).max(1.4));
        let d = mr * 0.5;
        if mark == 1 {
            GdipDrawLine(g, p, mx - d, my - d, mx + d, my + d);
            GdipDrawLine(g, p, mx + d, my - d, mx - d, my + d);
        } else {
            GdipDrawLine(g, p, mx, my - d * 1.2, mx, my + d * 0.2);
            GdipDrawLine(g, p, mx, my + d * 0.95, mx, my + d * 1.0);
        }
        GdipDeletePen(p);
    }
    GdipDeleteGraphics(g);
}

/// Hover key of the tray chevron's turn.
pub(crate) const TF_KEY: i32 = -13;

/// A chevron of half-width `s` around (cx, cy), drawn with round line ends; `deg` 0 points up, 180 down.
pub(crate) unsafe fn chevron(dc: HDC, cx: i32, cy: i32, s: i32, deg: f32, c: u32) {
    let mut g: *mut GpGraphics = null_mut();
    if GdipCreateFromHDC(dc, &mut g) != 0 || g.is_null() {
        return;
    }
    GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
    let mut p: *mut GpPen = null_mut();
    GdipCreatePen1(0xFF00_0000 | (c & 255) << 16 | (c & 0xFF00) | (c >> 16 & 255), (s as f32 * 0.32).max(1.4), UnitPixel, &mut p);
    GdipSetPenStartCap(p, LineCapRound);
    GdipSetPenEndCap(p, LineCapRound);
    let (sn, cs) = deg.to_radians().sin_cos();
    let pt = |x: f32, y: f32| (cx as f32 + x * cs - y * sn, cy as f32 + x * sn + y * cs);
    let (sf, h) = (s as f32, s as f32 * 0.5);
    let (a, b, d) = (pt(-sf, h), pt(0.0, -h), pt(sf, h));
    GdipDrawLine(g, p, a.0, a.1, b.0, b.1);
    GdipDrawLine(g, p, b.0, b.1, d.0, d.1);
    GdipDeletePen(p);
    GdipDeleteGraphics(g);
}

/// The network icon of the bar and the panels, for the current state.
pub(crate) unsafe fn net_icon(dc: HDC, cx: i32, cy: i32, s: i32, f_glyph: HFONT) {
    let (on, off) = (pal().text, mix(pal().dim, pal().bg, 0.45));
    match net() {
        Link::Wifi(q) => wifi_glyph(dc, cx, cy, s, arcs_lit(q), on, off, 0),
        Link::NoInternet(q) => wifi_glyph(dc, cx, cy, s, arcs_lit(q), mix(on, pal().bg, 0.3), off, 2),
        Link::Offline => wifi_glyph(dc, cx, cy, s, 0, on, mix(pal().dim, pal().bg, 0.2), 1),
        Link::Cable => {
            SelectObject(dc, f_glyph);
            text(dc, "\u{E839}", RECT { left: cx - s, top: cy - s, right: cx + s, bottom: cy + s }, on, DT_CENTER);
        }
        Link::CableNoInternet => {
            SelectObject(dc, f_glyph);
            text(dc, "\u{E839}", RECT { left: cx - s, top: cy - s, right: cx + s, bottom: cy + s }, mix(on, pal().bg, 0.3), DT_CENTER);
        }
    }
}
