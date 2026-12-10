//! White outline buttons in Start's footer: file manager, system folders and settings the user adds with the + button
//! (%ProgramData%\WinRust\start-buttons.txt, one place key per line).
use super::*;

/// The places the + menu offers: key, a Segoe Fluent glyph, and the shell target ("" = handled in `run`).
const PLACES: [(&str, &str, &str); 10] = [
    ("explorer", "\u{E838}", ""),
    ("computer", "\u{E7F4}", ""),
    ("docs", "\u{E8A5}", r"shell:Personal"),
    ("downloads", "\u{E896}", r"shell:Downloads"),
    ("pictures", "\u{E91B}", r"shell:My Pictures"),
    ("music", "\u{E8D6}", r"shell:My Music"),
    ("videos", "\u{E714}", r"shell:My Video"),
    ("control", "\u{E9E9}", ""),
    ("winsettings", "\u{EA86}", ""),
    ("recycle", "\u{E74D}", r"shell:RecycleBinFolder"),
];

/// Windows Settings' package id: activating it opens the real Settings app, not WinRust's own pages.
const WIN_SETTINGS: &str = "windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel";

fn file() -> PathBuf {
    PathBuf::from(std::env::var_os("ProgramData").unwrap_or_default()).join(r"WinRust\start-buttons.txt")
}

/// The added places in order; a missing file means just the file manager.
pub fn list() -> Vec<&'static str> {
    let p = file();
    if !p.is_file() {
        return vec!["explorer"];
    }
    let mut v: Vec<&'static str> = std::fs::read_to_string(p)
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter_map(|l| PLACES.iter().find(|(k, _, _)| k.eq_ignore_ascii_case(l)).map(|(k, _, _)| *k))
        .collect();
    if v.is_empty() {
        v.push("explorer");
    }
    v
}

pub fn count() -> usize {
    list().len()
}

fn save(keys: &[&'static str]) {
    let p = file();
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = std::fs::write(p, keys.join("\n") + "\n");
}

pub fn add(key: &str) {
    let mut v = list();
    if v.len() >= 6 {
        return; // the footer has room for six places and the +
    }
    if !v.iter().any(|k| k.eq_ignore_ascii_case(key)) {
        if let Some((k, _, _)) = PLACES.iter().find(|(k, _, _)| k.eq_ignore_ascii_case(key)) {
            v.push(k);
        }
        save(&v);
    }
}

pub fn remove(i: usize) {
    let mut v = list();
    if i < v.len() {
        v.remove(i);
        save(&v);
    }
}

/// The i-th button's glyph.
pub fn glyph(i: usize) -> &'static str {
    list().get(i).and_then(|k| PLACES.iter().find(|(p, _, _)| p == k)).map_or("\u{E8B7}", |(_, g, _)| *g)
}

fn label_of(key: &str) -> &'static str {
    match key {
        "explorer" => t!("Файлы", "Files", ja: "ファイル", pt: "Arquivos", zh: "文件"),
        "computer" => t!("Этот компьютер", "This PC", ja: "PC", pt: "Este Computador", zh: "此电脑"),
        "docs" => t!("Документы", "Documents", ja: "ドキュメント", pt: "Documentos", zh: "文档"),
        "downloads" => t!("Загрузки", "Downloads", ja: "ダウンロード", pt: "Downloads", zh: "下载"),
        "pictures" => t!("Изображения", "Pictures", ja: "ピクチャ", pt: "Imagens", zh: "图片"),
        "music" => t!("Музыка", "Music", ja: "ミュージック", pt: "Música", zh: "音乐"),
        "videos" => t!("Видео", "Videos", ja: "ビデオ", pt: "Vídeos", zh: "视频"),
        "control" => t!("Панель управления", "Control Panel", ja: "コントロール パネル", pt: "Painel de Controle", zh: "控制面板"),
        "winsettings" => t!("Параметры Windows", "Windows Settings", ja: "Windows の設定", pt: "Configurações do Windows", zh: "Windows 设置"),
        "recycle" => t!("Корзина", "Recycle Bin", ja: "ごみ箱", pt: "Lixeira", zh: "回收站"),
        _ => "",
    }
}

/// Arke where the installer puts it (all users, then the per-user install).
fn arke() -> Option<PathBuf> {
    crate::arke::exe()
}

/// Starts Arke (the file manager): no folder means its Home page with drives and favorites — never the user's folder.
unsafe fn file_manager(folder: Option<&str>) {
    AllowSetForegroundWindow(u32::MAX); // Arke runs as its own process: it may take the click's foreground right
    if arke().is_some() {
        crate::arke::launch(folder);
        return;
    }
    match folder {
        Some(f) => open(&wide(f)),
        None => open(&wide(r"shell:MyComputerFolder")),
    }
}

/// The user folder of a place, for opening it in Arke.
fn place_dir(key: &str) -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("USERPROFILE")?);
    let sub = match key {
        "docs" => "Documents",
        "downloads" => "Downloads",
        "pictures" => "Pictures",
        "music" => "Music",
        "videos" => "Videos",
        _ => return None,
    };
    Some(home.join(sub)).filter(|p| p.is_dir())
}

/// Runs the i-th button: a system place, Windows' own settings, or a shell folder.
pub unsafe fn run(i: usize) {
    let Some(key) = list().get(i).copied() else { return };
    AllowSetForegroundWindow(u32::MAX); // whatever starts here may take the click's foreground right
    match key {
        "explorer" => {
            file_manager(None); // the Home page, not C:\Users\...
            return;
        }
        "computer" => {
            file_manager(None);
            return;
        }
        "control" => {
            let _ = Command::new("control.exe").spawn();
            return;
        }
        "winsettings" => {
            // the real Settings app: WinRust's own pages would answer an ms-settings: address
            if !activate_app(WIN_SETTINGS) {
                let _ = Command::new(r"C:\Windows\explorer.exe").arg("ms-settings:").spawn();
            }
            return;
        }
        _ => {}
    }
    // the usual folders open in Arke; shell-only places (the recycle bin) keep the shell handler
    if let Some(dir) = place_dir(key) {
        if arke().is_some() {
            crate::arke::launch(Some(&dir.to_string_lossy()));
            return;
        }
    }
    if let Some((_, _, target)) = PLACES.iter().find(|(k, _, _)| *k == key) {
        if !target.is_empty() {
            open(&wide(target));
        }
    }
}

/// The + menu: every place not on the bar yet.
pub unsafe fn add_menu(owner: HWND) {
    if list().len() >= 6 {
        return;
    }
    let have = list();
    let m = CreatePopupMenu();
    if m.is_null() {
        return;
    }
    let mut ids: Vec<(&'static str, usize)> = Vec::new();
    for (i, (key, _, _)) in PLACES.iter().enumerate() {
        if have.iter().any(|k| k == key) {
            continue;
        }
        let id = 100 + i;
        AppendMenuW(m, 0, id, wide(label_of(key)).as_ptr());
        ids.push((key, id));
    }
    if ids.is_empty() {
        DestroyMenu(m);
        return;
    }
    let mut pt: POINT = zeroed();
    GetCursorPos(&mut pt);
    let cmd = TrackPopupMenu(m, 0x0100 /* TPM_RETURNCMD */ | 0x0002, pt.x, pt.y, 0, owner, null());
    DestroyMenu(m);
    if let Some((key, _)) = ids.iter().find(|(_, id)| *id as i32 == cmd) {
        add(key);
        InvalidateRect(owner, null(), 0);
    }
}

/// Right-click menu of a button: open it, or take it off.
pub unsafe fn menu(owner: HWND, i: usize) {
    let m = CreatePopupMenu();
    if m.is_null() {
        return;
    }
    AppendMenuW(m, 0, 1, wide(t!("Открыть", "Open", ja: "開く", pt: "Abrir", zh: "打开")).as_ptr());
    AppendMenuW(m, 0x0800 /* MF_SEPARATOR */, 0, null());
    AppendMenuW(m, 0, 2, wide(t!("Убрать с панели", "Remove from the bar", ja: "バーから削除", pt: "Remover da barra", zh: "从任务栏移除")).as_ptr());
    let mut pt: POINT = zeroed();
    GetCursorPos(&mut pt);
    let cmd = TrackPopupMenu(m, 0x0100 | 0x0002, pt.x, pt.y, 0, owner, null());
    DestroyMenu(m);
    match cmd {
        1 => run(i),
        2 => remove(i),
        _ => {}
    }
    InvalidateRect(owner, null(), 0);
}
