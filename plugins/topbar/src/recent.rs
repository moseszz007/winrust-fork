//! Recent documents for Start's "Recommended" block: the shortcuts Windows itself keeps in %APPDATA%\Recent.
use super::*;
use super::fly::{APPS, wstr};
use crate::start_menu::{RecommendedKind, RecommendedPrefs};

#[derive(Clone)]
pub struct Item {
    pub name: String,
    pub path: String,
    pub kind: RecommendedKind,
    pub frequent: bool,
}

thread_local! {
    static CACHE: RefCell<Option<Vec<Item>>> = const { RefCell::new(None) };
    static MODE: Cell<Option<crate::start_menu::RecommendedMode>> = const { Cell::new(None) };
}

/// Drops the cache: called when Start opens, so the block shows what was opened since the last time.
pub fn refresh() {
    CACHE.with_borrow_mut(|c| *c = None);
    MODE.with(|m| m.set(None));
}

pub fn mode() -> crate::start_menu::RecommendedMode {
    MODE.with(|m| m.get()).unwrap_or_else(|| {
        let v = crate::start_menu::recommended_prefs().mode;
        MODE.with(|mm| mm.set(Some(v)));
        v
    })
}

pub fn section_visible() -> bool {
    mode() != crate::start_menu::RecommendedMode::Off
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
        out.push(Item { name, path: target, kind: RecommendedKind::File, frequent: false });
        if out.len() == 8 {
            break;
        }
    }
    let prefs = crate::start_menu::recommended_prefs();
    match prefs.mode {
        crate::start_menu::RecommendedMode::Off => Vec::new(),
        crate::start_menu::RecommendedMode::Frequent => apply_prefs(most_used(), &prefs),
        crate::start_menu::RecommendedMode::Recent => apply_prefs(out, &prefs),
        crate::start_menu::RecommendedMode::Auto => {
            if out.is_empty() { out = most_used(); }
            apply_prefs(out, &prefs)
        }
    }
}

/// Pinned recommendations first, then the recent list: deduped by path, filtered by kind, capped by `max_items`.
fn apply_prefs(recent: Vec<Item>, prefs: &RecommendedPrefs) -> Vec<Item> {
    if prefs.mode == crate::start_menu::RecommendedMode::Off {
        return Vec::new();
    }
    let mut v: Vec<Item> = Vec::new();
    for p in &prefs.pinned {
        let show = match p.kind {
            RecommendedKind::App => prefs.show_apps,
            RecommendedKind::File => prefs.show_files,
        };
        if !show || p.target.is_empty() {
            continue;
        }
        let name = if p.label.is_empty() { p.target.clone() } else { p.label.clone() };
        v.push(Item { name, path: p.target.clone(), kind: p.kind.clone(), frequent: false });
    }
    for it in recent {
        if !v.iter().any(|x| x.path.eq_ignore_ascii_case(&it.path)) {
            v.push(it);
        }
    }
    v.retain(|i| match i.kind {
        RecommendedKind::App => prefs.show_apps,
        RecommendedKind::File => prefs.show_files,
    });
    v.truncate(prefs.max_items.clamp(1, 8) as usize);
    v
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
        out.push(Item { name: name.clone(), path: wstr(path), kind: RecommendedKind::App, frequent: true });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::start_menu::{RecommendedItem, RecommendedPrefs};

    #[test]
    fn prefs_pin_dedupe_filter_and_cap() {
        let mut prefs = RecommendedPrefs::default();
        prefs.show_files = false;
        prefs.max_items = 2;
        prefs.pinned = vec![RecommendedItem {
            kind: RecommendedKind::App,
            target: "a.exe".into(),
            label: "A".into(),
            ..Default::default()
        }];
        let recent = vec![
            Item { name: "f1".into(), path: "f1.txt".into(), kind: RecommendedKind::File, frequent: false },
            Item { name: "a".into(), path: "A.EXE".into(), kind: RecommendedKind::App, frequent: false },
            Item { name: "b".into(), path: "b.exe".into(), kind: RecommendedKind::App, frequent: false },
        ];
        let out = apply_prefs(recent, &prefs);
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].name, "A");
        assert_eq!(out[1].name, "b");
    }

    #[test]
    fn modes_pick_the_right_source() {
        use crate::start_menu::RecommendedMode;
        let mut p = RecommendedPrefs::default();
        p.mode = RecommendedMode::Off;
        assert!(apply_prefs(vec![Item { name:"a".into(), path:"a".into(), kind:RecommendedKind::App, frequent: false }], &p).is_empty());
    }
}
