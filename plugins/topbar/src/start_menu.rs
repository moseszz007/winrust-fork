use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub const CONFIG_VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PinnedEntry {
    App(App),
    Folder(Folder),
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct App {
    pub path: String,
    pub label: Option<String>,
    pub icon: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Folder {
    pub id: String,
    pub name: String,
    pub icon: Option<String>,
    pub apps: Vec<App>,
    pub open: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecommendedKind { App, File }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecommendedStatus {
    RecentlyLaunched,
    FrequentlyUsed,
    JustNow,
    MinutesAgo(u32),
    HoursAgo(u32),
    Yesterday,
    DaysAgo(u32),
    Custom(String),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RecommendedItem {
    pub kind: RecommendedKind,
    pub target: String,
    pub label: String,
    pub status: RecommendedStatus,
    pub last_used: Option<u64>,
}
impl Default for RecommendedItem {
    fn default() -> Self {
        Self { kind: RecommendedKind::App, target: String::new(), label: String::new(), status: RecommendedStatus::RecentlyLaunched, last_used: None }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecommendedMode { Auto, Recent, Frequent, Off }
impl Default for RecommendedMode { fn default() -> Self { Self::Auto } }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RecommendedPrefs {
    pub mode: RecommendedMode,
    pub max_items: u8,
    pub show_apps: bool,
    pub show_files: bool,
    pub pinned: Vec<RecommendedItem>,
}
impl Default for RecommendedPrefs {
    fn default() -> Self { Self { mode: RecommendedMode::Auto, max_items: 6, show_apps: true, show_files: true, pinned: Vec::new() } }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StartView { Az, Categories, Folders }
impl Default for StartView { fn default() -> Self { Self::Az } }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StartSort { Az, Za, Usage }
impl Default for StartSort { fn default() -> Self { Self::Az } }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IndexMode { Auto, Letters, LettersDigits }
impl Default for IndexMode { fn default() -> Self { Self::Auto } }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CategoryPrefs {
    pub view: StartView,
    pub quick_index: bool,
    pub index_mode: IndexMode,
    pub sort: StartSort,
    pub order: Vec<String>,
    pub hidden: BTreeSet<String>,
    pub overrides: BTreeMap<String, String>,
    pub expanded: BTreeSet<String>,
}
impl Default for CategoryPrefs {
    fn default() -> Self { Self { view: StartView::Az, quick_index: true, index_mode: IndexMode::Auto, sort: StartSort::Az, order: Vec::new(), hidden: BTreeSet::new(), overrides: BTreeMap::new(), expanded: BTreeSet::new() } }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Profile {
    pub show: bool,
    pub name: Option<String>,
    pub avatar: Option<String>,
}
impl Default for Profile { fn default() -> Self { Self { show: true, name: None, avatar: None } } }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct BottomShortcut {
    pub id: String,
    pub target: String,
    pub label: String,
    pub icon: Option<String>,
    pub args: Option<String>,
}
impl Default for BottomShortcut {
    fn default() -> Self { Self { id: String::new(), target: String::new(), label: String::new(), icon: None, args: None } }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PowerAction { Lock, Sleep, Restart, Shutdown, SignOut }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct BottomBar {
    pub profile: Profile,
    pub shortcuts: Vec<BottomShortcut>,
    pub power: Vec<PowerAction>,
    pub system_places: bool,
}
impl Default for BottomBar {
    fn default() -> Self {
        Self { profile: Profile::default(), shortcuts: Vec::new(), power: vec![PowerAction::Lock, PowerAction::Sleep, PowerAction::Restart, PowerAction::Shutdown], system_places: true }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BuiltinCommand { Settings, TaskManager, RecycleBin, Lock, SignOut }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommandAction {
    Run(String),
    Open(String),
    Builtin(BuiltinCommand),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SearchCommand {
    pub trigger: String,
    pub title: String,
    pub description: String,
    pub action: CommandAction,
    pub hint: Option<String>,
    pub enabled: bool,
}
impl Default for SearchCommand {
    fn default() -> Self {
        Self { trigger: String::new(), title: String::new(), description: String::new(), action: CommandAction::Builtin(BuiltinCommand::Settings), hint: None, enabled: true }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SearchSettings {
    pub commands: Vec<SearchCommand>,
    pub calculator: bool,
    pub max_suggestions: u8,
    pub aliases: BTreeMap<String, Vec<String>>,
}
impl Default for SearchSettings {
    fn default() -> Self { Self { commands: Vec::new(), calculator: true, max_suggestions: 8, aliases: BTreeMap::new() } }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Appearance {
    pub compact: bool,
    pub transparency: u8,
    pub accent: Option<String>,
    pub acrylic: bool,
    pub height: u8,
    pub width: u16,
    pub height_px: u16,
}
impl Default for Appearance {
    fn default() -> Self { Self { compact: false, transparency: 100, accent: None, acrylic: false, height: 100, width: 700, height_px: 0 } }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct QuickActions {
    pub network: bool,
    pub hotspot: bool,
    pub night_light: bool,
    pub audio_device: bool,
}
impl Default for QuickActions {
    fn default() -> Self { Self { network: true, hotspot: true, night_light: true, audio_device: true } }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct StartConfig {
    pub version: u32,
    pub pins: Vec<PinnedEntry>,
    pub recommended: RecommendedPrefs,
    pub categories: CategoryPrefs,
    pub bottom: BottomBar,
    pub search: SearchSettings,
    pub appearance: Appearance,
    pub quick_actions: QuickActions,
}
impl Default for StartConfig {
    fn default() -> Self {
        Self { version: CONFIG_VERSION, pins: Vec::new(), recommended: RecommendedPrefs::default(), categories: CategoryPrefs::default(), bottom: BottomBar::default(), search: SearchSettings::default(), appearance: Appearance::default(), quick_actions: QuickActions::default() }
    }
}

pub fn config_path() -> PathBuf { crate::appdata_file("topbar-start.json") }

/// Pins kept in the config, in order (top-level apps only for now).
pub fn pinned_paths() -> Vec<String> {
    load().pinned_app_paths()
}

/// Adds or removes a top-level pin and saves the config. true = it was added.
pub fn toggle_pin(path: &str) -> bool {
    let mut cfg = load();
    let added = cfg.toggle_app(path);
    let _ = save(&cfg);
    added
}

/// Removes the app from any pinned folder. true = it was in one.
pub fn remove_from_folder(path: &str) -> bool {
    let mut cfg = load();
    let removed = cfg.remove_folder_app(path);
    if removed { let _ = save(&cfg); }
    removed
}

pub fn folders() -> Vec<Folder> {
    load().pins.into_iter().filter_map(|p| match p {
        PinnedEntry::Folder(f) => Some(f),
        _ => None,
    }).collect()
}

pub fn create_folder(base: &str) -> String {
    let mut cfg = load();
    let id = cfg.new_folder(base);
    let _ = save(&cfg);
    id
}

pub fn move_to_folder(path: &str, folder_id: &str) -> bool {
    let mut cfg = load();
    let ok = cfg.move_app_to_folder(path, folder_id);
    if ok { let _ = save(&cfg); }
    ok
}

/// Renames a pinned folder. Returns false if no folder has that id. An empty name keeps the current one.
pub fn set_folder_name(id: &str, name: &str) -> bool {
    let name = name.trim();
    if name.is_empty() {
        return false;
    }
    let mut cfg = load();
    let mut ok = false;
    for p in &mut cfg.pins {
        if let PinnedEntry::Folder(f) = p {
            if f.id == id {
                f.name = name.to_string();
                ok = true;
            }
        }
    }
    if ok {
        let _ = save(&cfg);
    }
    ok
}

/// Deletes a pinned folder and moves its apps back to the top-level pinned list (deduped). Returns false if no such folder.
pub fn delete_folder(id: &str) -> bool {
    let mut cfg = load();
    let before = cfg.pins.len();
    let mut lost: Vec<App> = Vec::new();
    cfg.pins.retain(|p| match p {
        PinnedEntry::Folder(f) if f.id == id => {
            lost.extend(f.apps.iter().cloned());
            false
        }
        _ => true,
    });
    if cfg.pins.len() == before {
        return false;
    }
    for a in lost {
        let dup = cfg.pins.iter().any(|p| matches!(p, PinnedEntry::App(x) if x.path.eq_ignore_ascii_case(&a.path)));
        if !dup {
            cfg.pins.push(PinnedEntry::App(a));
        }
    }
    let _ = save(&cfg);
    true
}

pub fn set_category(path: &str, slug: Option<&str>) {
    let mut cfg = load();
    cfg.set_app_category(path, slug);
    let _ = save(&cfg);
}

pub fn set_expanded(slugs: Vec<String>) {
    let mut cfg = load();
    cfg.categories.expanded = slugs.into_iter().collect();
    let _ = save(&cfg);
}

pub fn folder_of(path: &str) -> Option<String> {
    load().pins.into_iter().find_map(|p| match p {
        PinnedEntry::Folder(f) if f.apps.iter().any(|a| a.path.eq_ignore_ascii_case(path)) => Some(f.id),
        _ => None,
    })
}

/// The Start view last chosen by the user.
pub fn view_categories() -> bool {
    load().categories.view == StartView::Categories
}

pub fn set_view_categories(on: bool) {
    let mut cfg = load();
    let v = if on { StartView::Categories } else { StartView::Az };
    if cfg.categories.view != v {
        cfg.categories.view = v;
        let _ = save(&cfg);
    }
}

pub fn view() -> StartView {
    load().categories.view
}
pub fn set_view(v: StartView) {
    let mut cfg = load();
    if cfg.categories.view != v {
        cfg.categories.view = v;
        let _ = save(&cfg);
    }
}

pub fn set_sort(s: StartSort) {
    let mut cfg = load();
    if cfg.categories.sort != s {
        cfg.categories.sort = s;
        let _ = save(&cfg);
    }
}

/// The category view's preferences: row order, hidden slugs and per-app overrides.
pub fn category_prefs() -> CategoryPrefs {
    load().categories
}

/// The "Recommended" block's preferences: pinned items, kind filters and the item cap.
pub fn recommended_prefs() -> RecommendedPrefs {
    load().recommended
}

pub fn set_recommended_mode(mode: RecommendedMode) {
    let mut cfg = load();
    if cfg.recommended.mode != mode {
        cfg.recommended.mode = mode;
        let _ = save(&cfg);
    }
}

/// The footer's power buttons, deduped and never empty: an empty list falls back to the default four.
pub fn power_actions() -> Vec<PowerAction> {
    normalize_power(load().bottom.power)
}

fn normalize_power(v: Vec<PowerAction>) -> Vec<PowerAction> {
    let mut out: Vec<PowerAction> = Vec::new();
    for p in v {
        if !out.contains(&p) {
            out.push(p);
        }
    }
    if out.is_empty() {
        out = BottomBar::default().power;
    }
    out
}

/// The footer's profile and system-place preferences.
pub fn bottom_prefs() -> BottomBar {
    load().bottom
}

/// The search box's preferences: calculator toggle, suggestion cap and command list.
pub fn search_prefs() -> SearchSettings {
    load().search
}

/// Start's local appearance: density, transparency and accent.
pub fn appearance() -> Appearance { load().appearance }

/// The quick system actions the Start panel may show.
pub fn quick_actions() -> QuickActions { load().quick_actions }

pub fn set_start_appearance(a: Appearance) {
    let mut cfg = load();
    cfg.appearance = a;
    let _ = save(&cfg);
}

pub fn set_start_compact(on: bool) {
    let mut cfg = load();
    cfg.appearance.compact = on;
    let _ = save(&cfg);
}

pub fn set_start_transparency(v: u8) {
    let mut cfg = load();
    cfg.appearance.transparency = v.clamp(15, 100);
    let _ = save(&cfg);
}

pub fn set_start_acrylic(on: bool) {
    let mut cfg = load();
    cfg.appearance.acrylic = on;
    let _ = save(&cfg);
}

pub fn set_start_height(v: u8) {
    let mut cfg = load();
    cfg.appearance.height = v.clamp(55, 100);
    cfg.appearance.height_px = 0;
    let _ = save(&cfg);
}
pub fn set_start_width(v: u16) {
    let mut cfg = load();
    cfg.appearance.width = v.clamp(480, 1400);
    let _ = save(&cfg);
}
pub fn set_start_height_px(v: u16) {
    let mut cfg = load();
    cfg.appearance.height_px = if v == 0 { 0 } else { v.clamp(360, 1100) };
    let _ = save(&cfg);
}

pub fn set_start_accent(c: Option<u32>) {
    let mut cfg = load();
    cfg.appearance.accent = c.map(|v| format!("#{:02X}{:02X}{:02X}", v & 255, (v >> 8) & 255, (v >> 16) & 255));
    let _ = save(&cfg);
}

/// Indices of enabled commands the typed query names. A trigger that starts with the query (">se" finds ">settings")
/// or a query that starts with the trigger (">settings now") matches; a bare ">" lists every ">"-triggered command.
pub fn matching_commands(prefs: &SearchSettings, query: &str) -> Vec<usize> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (i, c) in prefs.commands.iter().enumerate() {
        if !c.enabled {
            continue;
        }
        let t = c.trigger.trim().to_lowercase();
        if t.is_empty() {
            continue;
        }
        if t.starts_with(&q) || q.starts_with(&t) {
            out.push(i);
        }
    }
    out
}

/// The quick-index rail's letters for names in list order: one entry per leading character present.
/// `LettersDigits` folds names that start with a digit into '#'; `Auto` and `Letters` skip them.
pub fn index_letters(names: &[&str], mode: IndexMode) -> Vec<char> {
    let mut out: Vec<char> = Vec::new();
    for name in names {
        let Some(first) = name.trim_start().chars().next() else { continue };
        let c = if first.is_ascii_digit() {
            if mode == IndexMode::LettersDigits { '#' } else { continue }
        } else if first.is_alphabetic() {
            first.to_uppercase().next().unwrap_or(first)
        } else {
            continue;
        };
        if !out.contains(&c) {
            out.push(c);
        }
    }
    out
}

/// rs-launcher still appends to topbar-start.txt from another process: merge lines the JSON lacks (case-insensitive).
fn merge_legacy_paths(cfg: &mut StartConfig, start: &str) -> bool {
    let mut added = false;
    for line in start.lines() {
        let line = line.trim();
        if line.is_empty() || cfg.app_pinned(line) {
            continue;
        }
        cfg.pins.push(PinnedEntry::App(App { path: line.to_string(), ..Default::default() }));
        added = true;
    }
    added
}

pub fn load() -> StartConfig {
    let path = config_path();
    if path.exists() {
        if let Ok(text) = std::fs::read_to_string(&path) {
            match serde_json::from_str::<StartConfig>(&text) {
                Ok(mut cfg) => {
                    let start = std::fs::read_to_string(crate::appdata_file("topbar-start.txt")).unwrap_or_default();
                    let merged = merge_legacy_paths(&mut cfg, &start);
                    normalize(&mut cfg);
                    if merged {
                        let _ = save(&cfg);
                    }
                    return cfg;
                }
                Err(_) => {
                    let bad = path.with_extension("json.bad");
                    let _ = std::fs::copy(&path, &bad);
                }
            }
        }
    }
    let start = std::fs::read_to_string(crate::appdata_file("topbar-start.txt")).unwrap_or_default();
    let view = std::fs::read_to_string(crate::appdata_file("topbar-start-view.txt")).unwrap_or_default();
    let cfg = parse_legacy(&start, &view);
    let _ = save(&cfg);
    cfg
}

pub fn parse_legacy(start: &str, view: &str) -> StartConfig {
    let mut cfg = StartConfig::default();
    cfg.version = CONFIG_VERSION;
    let mut seen: Vec<String> = Vec::new();
    for line in start.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if seen.iter().any(|s| s.eq_ignore_ascii_case(line)) {
            continue;
        }
        seen.push(line.to_string());
        cfg.pins.push(PinnedEntry::App(App { path: line.to_string(), ..Default::default() }));
    }
    if view.trim().eq_ignore_ascii_case("categories") {
        cfg.categories.view = StartView::Categories;
    }
    cfg
}

pub fn save(cfg: &StartConfig) -> std::io::Result<()> {
    let path: &Path = &config_path();
    let tmp = path.with_extension("json.tmp");
    let data = serde_json::to_vec_pretty(cfg)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    std::fs::write(&tmp, &data)?;
    match std::fs::rename(&tmp, path) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            std::fs::remove_file(path)?;
            std::fs::rename(&tmp, path)?;
        }
        Err(e) => return Err(e),
    }
    // keep the launcher's list and the legacy view file in step: rs-launcher writes the .txt directly
    let _ = std::fs::write(crate::appdata_file("topbar-start.txt"), cfg.pinned_app_paths().join("\n"));
    let view = if cfg.categories.view == StartView::Categories { "categories" } else { "apps" };
    let _ = std::fs::write(crate::appdata_file("topbar-start-view.txt"), view);
    Ok(())
}

impl StartConfig {
    pub fn pinned_app_paths(&self) -> Vec<String> {
        self.pins
            .iter()
            .filter_map(|p| match p {
                PinnedEntry::App(a) => Some(a.path.clone()),
                PinnedEntry::Folder(_) => None,
            })
            .collect()
    }

    pub fn app_pinned(&self, path: &str) -> bool {
        self.pins.iter().any(|p| matches!(p, PinnedEntry::App(a) if a.path.eq_ignore_ascii_case(path)))
    }

    pub fn toggle_app(&mut self, path: &str) -> bool {
        if let Some(i) = self.pins.iter().position(|p| matches!(p, PinnedEntry::App(a) if a.path.eq_ignore_ascii_case(path))) {
            self.pins.remove(i);
            false
        } else {
            self.pins.push(PinnedEntry::App(App { path: path.into(), ..Default::default() }));
            true
        }
    }

    pub fn remove_folder_app(&mut self, path: &str) -> bool {
        let mut removed = false;
        for p in &mut self.pins {
            if let PinnedEntry::Folder(f) = p {
                let before = f.apps.len();
                f.apps.retain(|a| !a.path.eq_ignore_ascii_case(path));
                removed |= f.apps.len() != before;
            }
        }
        removed
    }

    pub fn new_folder(&mut self, base: &str) -> String {
        let mut n = 1;
        let id = loop {
            let id = format!("folder-{n}");
            if !self.pins.iter().any(|p| matches!(p, PinnedEntry::Folder(f) if f.id == id)) { break id; }
            n += 1;
        };
        let mut name = if base.trim().is_empty() { "Папка".to_string() } else { base.trim().to_string() };
        if self.pins.iter().any(|p| matches!(p, PinnedEntry::Folder(f) if f.name.eq_ignore_ascii_case(&name))) {
            let mut k = 2;
            loop {
                let cand = format!("{name} {k}");
                if !self.pins.iter().any(|p| matches!(p, PinnedEntry::Folder(f) if f.name.eq_ignore_ascii_case(&cand))) {
                    name = cand;
                    break;
                }
                k += 1;
            }
        }
        self.pins.push(PinnedEntry::Folder(Folder { id: id.clone(), name, ..Default::default() }));
        id
    }

    pub fn move_app_to_folder(&mut self, path: &str, folder_id: &str) -> bool {
        if !self.pins.iter().any(|p| matches!(p, PinnedEntry::Folder(f) if f.id == folder_id)) { return false; }
        self.pins.retain(|p| !matches!(p, PinnedEntry::App(a) if a.path.eq_ignore_ascii_case(path)));
        for p in &mut self.pins {
            if let PinnedEntry::Folder(f) = p {
                f.apps.retain(|a| !a.path.eq_ignore_ascii_case(path));
            }
        }
        for p in &mut self.pins {
            if let PinnedEntry::Folder(f) = p {
                if f.id == folder_id {
                    f.apps.push(App { path: path.into(), ..Default::default() });
                    return true;
                }
            }
        }
        false
    }

    pub fn set_app_category(&mut self, path: &str, slug: Option<&str>) {
        match slug {
            Some(s) => { self.categories.overrides.insert(path.to_string(), s.to_string()); }
            None => { self.categories.overrides.retain(|k, _| !k.eq_ignore_ascii_case(path)); }
        }
    }
}

fn normalize(cfg: &mut StartConfig) {
    if cfg.version == 0 {
        cfg.version = CONFIG_VERSION;
    }
    let mut seen: BTreeSet<String> = BTreeSet::new();
    cfg.pins.retain(|p| match p {
        PinnedEntry::App(a) => seen.insert(a.path.to_lowercase()),
        PinnedEntry::Folder(_) => true,
    });
    cfg.recommended.max_items = cfg.recommended.max_items.clamp(1, 8);
    cfg.search.max_suggestions = cfg.search.max_suggestions.clamp(1, 16);
    cfg.appearance.transparency = cfg.appearance.transparency.clamp(15, 100);
    cfg.appearance.height = cfg.appearance.height.clamp(55, 100);
    cfg.appearance.width = cfg.appearance.width.clamp(480, 1400);
    if cfg.appearance.height_px != 0 {
        cfg.appearance.height_px = cfg.appearance.height_px.clamp(360, 1100);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_json_uses_defaults() {
        let cfg: StartConfig = serde_json::from_str("{}").unwrap();
        assert_eq!(cfg.version, CONFIG_VERSION);
        assert_eq!(cfg.categories.view, StartView::Az);
        assert_eq!(cfg.bottom.power, [PowerAction::Lock, PowerAction::Sleep, PowerAction::Restart, PowerAction::Shutdown]);
        assert!(cfg.search.calculator);
        assert!(!cfg.appearance.compact);
        assert_eq!(cfg.appearance.transparency, 100);
        assert_eq!(cfg.recommended.mode, RecommendedMode::Auto);
        assert!(cfg.quick_actions.network && cfg.quick_actions.hotspot && cfg.quick_actions.night_light && cfg.quick_actions.audio_device);
    }

    #[test]
    fn legacy_lines_become_apps() {
        let cfg = parse_legacy("a.lnk\nB.lnk\na.lnk\n", "categories");
        assert_eq!(cfg.pins.len(), 2);
        assert_eq!(cfg.categories.view, StartView::Categories);
        assert_eq!(cfg.pinned_app_paths().len(), 2);
    }

    #[test]
    fn folder_round_trip() {
        let mut cfg = StartConfig::default();
        cfg.pins.push(PinnedEntry::Folder(Folder {
            name: "Rust".into(),
            apps: vec![App { path: "rust.lnk".into(), ..Default::default() }],
            ..Default::default()
        }));
        cfg.recommended.pinned.push(RecommendedItem {
            kind: RecommendedKind::File,
            target: "r.txt".into(),
            label: "r".into(),
            status: RecommendedStatus::MinutesAgo(10),
            last_used: Some(1),
        });
        let json = serde_json::to_string(&cfg).unwrap();
        let back: StartConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(cfg, back);
    }

    #[test]
    fn unknown_fields_are_ignored() {
        let cfg: StartConfig = serde_json::from_str("{\"pins\": [], \"surprise\": 1}").unwrap();
        assert!(cfg.pins.is_empty());
    }

    #[test]
    fn toggle_app_adds_and_removes() {
        let mut cfg = StartConfig::default();
        assert!(cfg.toggle_app("x.lnk"));
        assert!(cfg.app_pinned("x.lnk"));
        assert!(!cfg.toggle_app("x.lnk"));
        assert!(!cfg.app_pinned("x.lnk"));
    }

    #[test]
    fn legacy_txt_merges_without_duplicates() {
        let mut cfg = StartConfig::default();
        cfg.pins.push(PinnedEntry::App(App { path: "A.lnk".into(), ..Default::default() }));
        assert!(merge_legacy_paths(&mut cfg, "a.lnk\nB.lnk\n"));
        assert_eq!(cfg.pinned_app_paths(), vec!["A.lnk".to_string(), "B.lnk".to_string()]);
        assert!(!merge_legacy_paths(&mut cfg, "A.lnk\nb.lnk\n"));
    }

    #[test]
    fn power_actions_are_deduped_and_never_empty() {
        assert_eq!(
            normalize_power(vec![PowerAction::SignOut, PowerAction::Lock, PowerAction::SignOut]),
            vec![PowerAction::SignOut, PowerAction::Lock]
        );
        assert_eq!(normalize_power(Vec::new()), BottomBar::default().power);
    }

    #[test]
    fn commands_match_by_trigger_prefix() {
        let mut s = SearchSettings::default();
        s.commands = vec![
            SearchCommand { trigger: ">set".into(), title: "Settings".into(), ..Default::default() },
            SearchCommand { trigger: ">tm".into(), title: "Task Manager".into(), ..Default::default() },
            SearchCommand { trigger: ">off".into(), title: "Off".into(), enabled: false, ..Default::default() },
        ];
        assert_eq!(matching_commands(&s, ">se"), vec![0]);
        assert_eq!(matching_commands(&s, ">set now"), vec![0]);
        assert_eq!(matching_commands(&s, ">"), vec![0, 1]);
        assert!(matching_commands(&s, "set").is_empty());
        assert!(matching_commands(&s, ">off").is_empty());
    }

    #[test]
    fn index_letters_follow_the_mode() {
        let names = ["AIMP", "Calc", "7-Zip", "Блокнот", "-x"];
        assert_eq!(index_letters(&names, IndexMode::Auto), vec!['A', 'C', 'Б']);
        assert_eq!(index_letters(&names, IndexMode::Letters), vec!['A', 'C', 'Б']);
        assert_eq!(index_letters(&names, IndexMode::LettersDigits), vec!['A', 'C', '#', 'Б']);
    }

    #[test]
    fn new_fields_round_trip() {
        let mut cfg = StartConfig::default();
        cfg.appearance = Appearance { compact: true, transparency: 55, accent: Some("#112233".into()), acrylic: false, height: 90, width: 700, height_px: 0 };
        cfg.recommended.mode = RecommendedMode::Frequent;
        cfg.categories.expanded.insert("dev".into());
        cfg.search.aliases.insert(r"C:\x\code.exe".into(), vec!["vs".into(), "code".into()]);
        cfg.quick_actions.audio_device = false;
        let s = serde_json::to_string(&cfg).unwrap();
        let back: StartConfig = serde_json::from_str(&s).unwrap();
        assert_eq!(back.appearance, cfg.appearance);
        assert_eq!(back.recommended.mode, RecommendedMode::Frequent);
        assert!(back.categories.expanded.contains("dev"));
        assert_eq!(back.search.aliases[r"C:\x\code.exe"], ["vs", "code"]);
        assert!(!back.quick_actions.audio_device);
    }

    #[test]
    fn transparency_is_clamped() {
        let mut cfg = StartConfig::default();
        cfg.appearance.transparency = 250;
        normalize(&mut cfg);
        assert_eq!(cfg.appearance.transparency, 100);
    }

    #[test]
    fn remove_app_from_folder() {
        let mut cfg = StartConfig::default();
        cfg.pins.push(PinnedEntry::Folder(Folder {
            id: "f".into(),
            name: "F".into(),
            apps: vec![App { path: r"C:\x\a.exe".into(), ..Default::default() }],
            ..Default::default()
        }));
        assert!(cfg.remove_folder_app(r"c:\X\A.EXE"));
        match &cfg.pins[0] { PinnedEntry::Folder(f) => assert!(f.apps.is_empty()), _ => panic!() }
        assert!(!cfg.remove_folder_app(r"C:\x\a.exe"));
    }

    #[test]
    fn move_app_into_new_folder() {
        let mut cfg = StartConfig::default();
        let id = cfg.new_folder("Папка");
        assert!(cfg.move_app_to_folder(r"C:\x\a.exe", &id));
        assert!(!cfg.app_pinned(r"C:\x\a.exe"));
        let f = cfg.pins.iter().find_map(|p| match p { PinnedEntry::Folder(f) if f.id == id => Some(f), _ => None }).unwrap();
        assert!(f.apps.iter().any(|a| a.path.eq_ignore_ascii_case(r"C:\x\a.exe")));
    }

    #[test]
    fn category_override_round_trip() {
        let mut cfg = StartConfig::default();
        cfg.set_app_category(r"C:\x\a.exe", Some("dev"));
        assert_eq!(cfg.categories.overrides.get(r"C:\x\a.exe").map(String::as_str), Some("dev"));
        cfg.set_app_category(r"c:\X\A.EXE", None);
        assert!(cfg.categories.overrides.is_empty());
    }
}
