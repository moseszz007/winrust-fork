//! The red circle with the number of unread notifications on an app button.
//!
//! Windows has no API that reads another app's taskbar badge (a UWP app's badge, or a Win32 overlay icon), so the count
//! comes from the notifications the app still has in Action Center, read with UserNotificationListener. That is what the
//! user sees under the clock, matched to the button by its AppUserModelID. Reading needs the user's permission, granted
//! once in Windows (Settings → Privacy → Notifications); without it the counters are simply off.
use std::{
    collections::HashMap,
    sync::{Mutex, OnceLock},
    time::Duration,
};
use windows::UI::Notifications::{Management::UserNotificationListener, NotificationKinds};

static COUNTS: OnceLock<Mutex<HashMap<String, u32>>> = OnceLock::new();

fn counts() -> &'static Mutex<HashMap<String, u32>> {
    COUNTS.get_or_init(|| Mutex::new(HashMap::new()))
}

/// How many notifications the app behind `aumid` (lower-case) still has in Action Center. None = no circle.
///
/// When the window has no AppUserModelID (most unpackaged Win32 apps), the notifications of the app still carry one,
/// often just its name ("Telegram", "Discord"): those are matched by the exe's file name.
pub(crate) fn count(aumid: &str, exe: &str) -> Option<u32> {
    let c = counts().lock().ok()?;
    if !aumid.is_empty() {
        let n = *c.get(aumid)?;
        return (n > 0).then_some(n);
    }
    let stem = std::path::Path::new(exe).file_stem().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
    if stem.len() < 4 {
        return None;
    }
    let mut n = 0u32;
    for (k, &v) in c.iter() {
        if k == &stem || k.contains(&stem) {
            n += v;
        }
    }
    (n > 0).then_some(n)
}

/// Starts the worker that refreshes the counts every few seconds; a no-op once started.
pub(crate) fn start() {
    std::thread::spawn(|| {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        }
        loop {
            if crate::opt(crate::Opt::NoBadges) != 0 {
                reset();
            } else {
                poll();
            }
            std::thread::sleep(Duration::from_secs(4));
        }
    });
}

fn reset() {
    let mut c = counts().lock().unwrap();
    if !c.is_empty() {
        c.clear();
        crate::invalidate_bar();
    }
}

fn poll() {
    let Ok(listener) = UserNotificationListener::Current() else { return };
    // 1 = Allowed (0 = the user was never asked, 2 = denied): without it GetNotificationsAsync fails, keep the bar quiet
    if listener.GetAccessStatus().map(|s| s.0).unwrap_or(0) != 1 {
        return;
    }
    let Ok(op) = listener.GetNotificationsAsync(NotificationKinds::Toast) else { return };
    let Ok(list) = pollster::block_on(op) else { return };
    let mut fresh: HashMap<String, u32> = HashMap::new();
    for n in list {
        let Ok(app) = n.AppInfo() else { continue };
        let Ok(id) = app.AppUserModelId() else { continue };
        let id = id.to_string_lossy().trim().to_lowercase();
        if !id.is_empty() {
            *fresh.entry(id).or_insert(0) += 1;
        }
    }
    let changed = {
        let mut c = counts().lock().unwrap();
        if *c != fresh {
            *c = fresh;
            true
        } else {
            false
        }
    };
    if changed {
        crate::invalidate_bar();
    }
}
