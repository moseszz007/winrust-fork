//! Recent documents for Start's "Recommended" block: the shortcuts Windows itself keeps in %APPDATA%\Recent.
use super::*;

#[derive(Clone)]
pub struct Item {
    pub name: String,
    pub path: String,
}

thread_local! {
    static CACHE: RefCell<Option<Vec<Item>>> = const { RefCell::new(None) };
}

/// Drops the cache: called when Start opens, so the block shows what was opened since the last time.
pub fn refresh() {
    CACHE.with_borrow_mut(|c| *c = None);
}

/// Up to eight recent files, newest first. Only targets that still exist as files: a shortcut to a folder or to a
/// deleted document is not something Start can open usefully.
pub fn list() -> Vec<Item> {
    CACHE.with(|c| c.borrow_mut().get_or_insert_with(load).clone())
}

pub fn count() -> usize {
    list().len()
}

fn dir() -> PathBuf {
    PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join(r"Microsoft\Windows\Recent")
}

fn load() -> Vec<Item> {
    let mut links: Vec<(std::time::SystemTime, PathBuf)> = match std::fs::read_dir(dir()) {
        Ok(rd) => rd
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")))
            .filter_map(|p| Some((std::fs::metadata(&p).ok()?.modified().ok()?, p)))
            .collect(),
        Err(_) => Vec::new(),
    };
    links.sort_by(|a, b| b.0.cmp(&a.0));
    let mut out: Vec<Item> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for (_, lnk) in links.iter().take(32) {
        let target = unsafe { lnk_target(&wide(&lnk.to_string_lossy())) };
        if target.is_empty() || !std::path::Path::new(&target).is_file() {
            continue;
        }
        let key = target.to_lowercase();
        if seen.contains(&key) {
            continue;
        }
        let name = std::path::Path::new(&target)
            .file_stem()
            .filter(|s| !s.is_empty())
            .map_or_else(|| lnk.file_stem().unwrap_or_default().to_string_lossy().to_string(), |s| s.to_string_lossy().to_string());
        if name.is_empty() || name.starts_with('~') {
            continue; // Office lock files and the like
        }
        seen.push(key);
        out.push(Item { name, path: target });
        if out.len() == 8 {
            break;
        }
    }
    out
}
