//! The small system icons beside the clock: Explorer by default, plus whatever the user adds with the + button
//! (%ProgramData%\WinRust\system-icons.txt, one path per line).
use super::*;

static CACHE: std::sync::Mutex<Option<(u64, Vec<String>)>> = std::sync::Mutex::new(None);

fn config() -> PathBuf {
    PathBuf::from(std::env::var_os("ProgramData").unwrap_or_default()).join(r"WinRust\system-icons.txt")
}

fn default_explorer() -> String {
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    format!(r"{root}\explorer.exe")
}

/// The configured paths; a missing file means just the file manager. Re-read only when the file changes.
pub fn list() -> Vec<String> {
    let p = config();
    let mtime = std::fs::metadata(&p).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
    let mut c = CACHE.lock().unwrap();
    if let Some((_, v)) = c.as_ref().filter(|(m, _)| *m == mtime) {
        return v.clone();
    }
    let v: Vec<String> = if !p.is_file() {
        vec![default_explorer()]
    } else {
        std::fs::read_to_string(&p).unwrap_or_default().lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect()
    };
    *c = Some((mtime, v.clone()));
    v
}

fn save(lines: &[String]) {
    let p = config();
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = std::fs::write(p, lines.join("\n") + "\n");
    *CACHE.lock().unwrap() = None;
}

pub fn add(path: &str) {
    let mut v = list();
    if !v.iter().any(|p| p.eq_ignore_ascii_case(path)) {
        v.push(path.to_string());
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

pub fn width() -> i32 {
    if cfg!(test) {
        return 0; // unit tests must not depend on the machine's system-icons.txt
    }
    (list().len() as i32 + 1) * sc(22) // one slot per icon and one for the + button
}

pub fn count() -> usize {
    list().len()
}

/// A custom icon at exactly the drawn size, loaded once per path.
pub unsafe fn icon(path: &str, px: i32) -> HICON {
    thread_local! {
        static CACHE: RefCell<HashMap<String, HICON>> = RefCell::new(HashMap::new());
    }
    CACHE.with_borrow_mut(|m| {
        *m.entry(path.to_string()).or_insert_with(|| {
            let ic = item_icon(path, px);
            if !ic.is_null() {
                return ic;
            }
            let w = wide(path);
            let t = lnk_target(&w);
            lnk_icon(&w, &t)
        })
    })
}

/// The file picker for a new icon: programs, shortcuts and scripts.
pub unsafe fn pick(owner: HWND) -> Option<String> {
    use windows_sys::Win32::UI::Controls::Dialogs::{GetOpenFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_PATHMUSTEXIST, OPENFILENAMEW};
    let filter: Vec<u16> = t!("Программы и ярлыки", "Programs and shortcuts", ja: "プログラムとショートカット", pt: "Programas e atalhos", zh: "程序和快捷方式")
        .encode_utf16()
        .chain([0])
        .chain("*.exe;*.lnk;*.bat;*.cmd".encode_utf16())
        .chain([0, 0])
        .chain(t!("Все файлы", "All files", ja: "すべてのファイル", pt: "Todos os arquivos", zh: "所有文件").encode_utf16())
        .chain([0])
        .chain("*.*".encode_utf16())
        .chain([0, 0])
        .collect();
    let title = wide(t!("Добавить системную иконку", "Add a system icon", ja: "システム アイコンを追加", pt: "Adicionar um ícone do sistema", zh: "添加系统图标"));
    let mut file = [0u16; 1024];
    let mut ofn: OPENFILENAMEW = zeroed();
    ofn.lStructSize = size_of::<OPENFILENAMEW>() as u32;
    ofn.hwndOwner = owner;
    ofn.lpstrFilter = filter.as_ptr();
    ofn.lpstrFile = file.as_mut_ptr();
    ofn.nMaxFile = file.len() as u32;
    ofn.lpstrTitle = title.as_ptr();
    ofn.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_EXPLORER;
    (GetOpenFileNameW(&mut ofn) != 0).then(|| wstr_of(&file))
}

/// Opens the i-th custom icon with the usual file/URL handling.
pub unsafe fn run(i: usize) {
    if let Some(p) = list().get(i) {
        open(&wide(p));
    }
}

/// Right-click menu of an icon: open it, or take it off the bar.
pub unsafe fn menu(owner: HWND, i: usize) {
    let m = CreatePopupMenu();
    if m.is_null() {
        return;
    }
    AppendMenuW(m, MF_STRING, 1, wide(t!("Открыть", "Open", ja: "開く", pt: "Abrir", zh: "打开")).as_ptr());
    AppendMenuW(m, MF_SEPARATOR, 0, null());
    AppendMenuW(m, MF_STRING, 2, wide(t!("Убрать с панели", "Remove from the bar", ja: "バーから削除", pt: "Remover da barra", zh: "从任务栏移除")).as_ptr());
    let mut pt: POINT = zeroed();
    GetCursorPos(&mut pt);
    let cmd = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, pt.x, pt.y, 0, owner, null());
    DestroyMenu(m);
    match cmd {
        1 => run(i),
        2 => remove(i),
        _ => {}
    }
    InvalidateRect(BAR.load(Relaxed) as HWND, null(), 0);
}

/// One-line tooltip: the file's name.
pub fn label(i: usize) -> String {
    list().get(i).map(|p| std::path::Path::new(p).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| p.clone())).unwrap_or_default()
}
