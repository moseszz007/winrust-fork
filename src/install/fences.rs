//! pecofence: the PecoFence desktop fences app (Apache-2.0, https://github.com/DayuanJiang/PecoFence),
//! a whole folder of files copied into Program Files\PecoFence with a Start menu shortcut.
use crate::*;

pub(crate) fn pc_dir() -> PathBuf {
    program_files().join("PecoFence")
}

// PecoFence returns the Windows desktop icons to the desktop when it exits on its own; /f skips that, so ask first and
// only force what is still there. `pc_running` tells whether the app was up, so a caller can say what it did.
pub(crate) fn pc_running() -> bool {
    out("tasklist", &["/fi", "imagename eq pecofence.exe", "/nh"]).unwrap_or_default().to_lowercase().contains("pecofence.exe")
}

/// Puts PecoFence down the polite way: the app itself restores the Windows desktop icons when it exits on its own, so it
/// gets a close request first. The watchdog may bring the app back (it restarts it after a crash), so it goes next; /f is
/// only the last resort for whatever ignored the request, and it is applied to the watchdog before the app.
pub(crate) fn pc_stop() {
    let close = |n: &str| { let _ = run("taskkill", &["/im", n]); };
    let kill = |n: &str| { let _ = run("taskkill", &["/f", "/im", n]); };
    for n in ["pecofence.exe", "pecofence-shell.exe"] {
        close(n);
    }
    for _ in 0..16 {
        if !pc_running() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    close("pecofence-watchdog.exe");
    std::thread::sleep(std::time::Duration::from_millis(400));
    if pc_running() {
        kill("pecofence-watchdog.exe");
        for n in ["pecofence.exe", "pecofence-shell.exe"] {
            kill(n);
        }
    }
}

pub(crate) const PC_FILES: [&str; 7] = [
    "pecofence.exe",
    "pecofence-shell.exe",
    "pecofence-watchdog.exe",
    "pecofence-cli.exe",
    "WebView2Loader.dll",
    "PecoFence-LICENSE.txt",
    "PecoFence-THIRD-PARTY-LICENSES.txt",
];

pub(crate) fn pc_install() -> Result<(), String> {
    with_payload(&PC_FILES, |d| {
        pc_stop();
        fs::create_dir_all(pc_dir()).map_err(|e| e.to_string())?;
        for n in PC_FILES {
            put(&d.join(n), &pc_dir().join(n))?;
        }
        soft(&tf!("ярлык «PecoFence» в меню Пуск не создан, поиск его не увидит", "Start menu shortcut 'PecoFence' was not created, search will not find it", ja: "スタート メニューのショートカット 'PecoFence' を作成できませんでした。検索で見つかりません", pt: "O atalho 'PecoFence' do menu Iniciar não foi criado; a pesquisa não o encontrará", zh: "开始菜单快捷方式「PecoFence」未创建，搜索将找不到它"), shortcut(&start_lnk("PecoFence"), &pc_dir().join("pecofence.exe"), ""));
        // if PecoFence was running it is stopped by pc_stop() and started again by the user from the shortcut: an
        // elevated installer cannot put a window into the user's session, and the next sign-in starts it by itself.
        Ok(())
    })
}

pub(crate) fn pc_uninstall() -> Result<(), String> {
    let _ = fs::remove_file(start_lnk("PecoFence"));
    pc_stop();
    // pc_stop() asks PecoFence/shell to exit so icons are restored on a clean exit; the watchdog is stopped after that (force only if needed).
    // The user's layout in %APPDATA%\PecoFence is left alone.
    let _ = fs::remove_dir_all(pc_dir());
    Ok(())
}
