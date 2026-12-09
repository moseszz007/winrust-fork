//! Recent documents for Start's "Recommended" block: the shortcuts Windows itself keeps in %APPDATA%\Recent.
use super::*;
use super::fly::{APPS, wstr};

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

/// Up to eight items, newest first. Files from Windows' own Recent list; when that list is empty (recent items
/// switched off), the apps launched most often stand in, so the block is never just a heading.
pub fn list() -> Vec<Item> {
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if let Some(v) = c.as_ref() {
            return v.clone();
        }
        let v = load();
        // an empty result while the app list is still loading would stick until the next open
        if !v.is_empty() || !APPS.lock().unwrap().is_empty() {
            *c = Some(v.clone());
        }
        v
    })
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
    if out.is_empty() {
        out = most_used();
    }
    out
}

/// The apps launched most often, as stand-ins for recent documents: name and the shortcut's path.
fn most_used() -> Vec<Item> {
    let usage = std::fs::read_to_string(appdata_file("topbar-usage.txt")).unwrap_or_default();
    let mut counts: Vec<(u32, String)> = usage
        .lines()
        .filter_map(|l| l.rsplit_once('\t'))
        .filter_map(|(k, n)| Some((n.parse().ok()?, k.to_string())))
        .collect();
    counts.sort_by(|a, b| b.0.cmp(&a.0));
    let apps = APPS.lock().unwrap();
    let mut out: Vec<Item> = Vec::new();
    for (_, want) in counts {
        if out.len() == 6 {
            break;
        }
        let Some((name, path)) = apps.iter().find(|a| {
            let p = wstr(&a.1);
            let stem = std::path::Path::new(&p).file_stem().unwrap_or_default().to_string_lossy().to_lowercase();
            !p.starts_with("shell:") && stem == want
        }) else {
            continue;
        };
        if out.iter().any(|i| i.path.eq_ignore_ascii_case(&wstr(path))) || super::fly::start_pinned(&wstr(path)) {
            continue;
        }
        out.push(Item { name: name.clone(), path: wstr(path) });
    }
    out
}
