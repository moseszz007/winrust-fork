//! pecofence: the PecoFence desktop fences app (Apache-2.0, https://github.com/DayuanJiang/PecoFence),
//! a whole folder of files copied into Program Files\PecoFence with a Start menu shortcut.
use crate::*;

pub(crate) fn pc_dir() -> PathBuf {
    program_files().join("PecoFence")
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
        for exe in ["pecofence.exe", "pecofence-shell.exe", "pecofence-watchdog.exe"] {
            let _ = run("taskkill", &["/f", "/im", exe]);
        }
        fs::create_dir_all(pc_dir()).map_err(|e| e.to_string())?;
        for n in PC_FILES {
            put(&d.join(n), &pc_dir().join(n))?;
        }
        soft(&tf!("ярлык «PecoFence» в меню Пуск не создан, поиск его не увидит", "Start menu shortcut 'PecoFence' was not created, search will not find it", ja: "スタート メニューのショートカット 'PecoFence' を作成できませんでした。検索で見つかりません", pt: "O atalho 'PecoFence' do menu Iniciar não foi criado; a pesquisa não o encontrará", zh: "开始菜单快捷方式「PecoFence」未创建，搜索将找不到它"), shortcut(&start_lnk("PecoFence"), &pc_dir().join("pecofence.exe"), ""));
        Ok(())
    })
}

pub(crate) fn pc_uninstall() -> Result<(), String> {
    let _ = fs::remove_file(start_lnk("PecoFence"));
    for exe in ["pecofence.exe", "pecofence-shell.exe", "pecofence-watchdog.exe"] {
        let _ = run("taskkill", &["/f", "/im", exe]);
    }
    // the watchdog puts the Windows desktop icons back once the app is gone; the user's PecoFence layout in %APPDATA% stays
    let _ = fs::remove_dir_all(pc_dir());
    Ok(())
}
