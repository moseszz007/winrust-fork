//! The weather chip on the bar: the current temperature and a small sky drawn by hand (the icon fonts have no complete
//! weather set). The forecast is Open-Meteo; the place comes from %ProgramData%\WinRust\weather.txt — two coordinates, or
//! a city name resolved through Open-Meteo's geocoding. Without that file it is found once by IP and saved there as
//! coordinates, because Open-Meteo has no IP lookup. Nothing else leaves the machine.
use super::*;
use windows_sys::Win32::Graphics::GdiPlus::{
    GdipAddPathEllipseI, GdipCreateFromHDC, GdipCreatePath, GdipCreatePen1, GdipCreateSolidFill, GdipDeleteBrush,
    GdipDeleteGraphics, GdipDeletePath, GdipDeletePen, GdipDrawLineI, GdipFillEllipseI, GdipFillPath, GdipFillPolygonI,
    GdipSetPenEndCap, GdipSetPenStartCap, GdipSetSmoothingMode, GpBrush, GpGraphics, GpPath, GpPen, GpSolidFill, Point,
    SmoothingModeAntiAlias,
};

static TEMP: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(i32::MIN); // °C; MIN = not fetched yet
static CODE: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1); // WMO weather code
static DAYK: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(1); // 1 = day, 0 = night
static ONCE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static PLACE: std::sync::Mutex<String> = std::sync::Mutex::new(String::new()); // display name of the place
static DAYS: std::sync::Mutex<Vec<Day>> = std::sync::Mutex::new(Vec::new());
static NOTE: std::sync::Mutex<String> = std::sync::Mutex::new(String::new()); // "not found" and the like

/// One day of the forecast.
#[derive(Clone)]
pub(crate) struct Day {
    pub date: String, // YYYY-MM-DD
    pub code: i32,
    pub min: i32,
    pub max: i32,
}

pub(crate) fn days() -> Vec<Day> {
    DAYS.lock().unwrap().clone()
}

pub(crate) fn place_name() -> String {
    PLACE.lock().unwrap().clone()
}

pub(crate) fn note() -> String {
    NOTE.lock().unwrap().clone()
}

pub(crate) fn night() -> bool {
    DAYK.load(Relaxed) == 0
}

/// (temperature, WMO code) once a forecast arrived.
pub(crate) fn value() -> Option<(i32, i32)> {
    let t = TEMP.load(Relaxed);
    (t != i32::MIN).then(|| (t, CODE.load(Relaxed)))
}

/// A change worth a repaint.
pub(crate) fn sig() -> u64 {
    (TEMP.load(Relaxed) as u32 as u64) << 32 | CODE.load(Relaxed) as u32 as u64
}

/// Starts the background fetch once: now, then every 30 minutes.
pub(crate) fn refresh() {
    if ONCE.swap(true, Relaxed) {
        return;
    }
    std::thread::spawn(|| {
        loop {
            if crate::opt(crate::Opt::NoWeather) == 0 {
                fetch();
            }
            std::thread::sleep(std::time::Duration::from_secs(1800));
        }
    });
}

fn curl(url: &str) -> Option<String> {
    let out = Command::new("curl.exe").args(["-s", "-L", "--max-time", "8", url]).creation_flags(0x0800_0000).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&out.stdout).to_string();
    (!s.trim().is_empty()).then_some(s)
}

/// A number value of a JSON field (the payloads here are small and flat).
fn num(s: &str, key: &str) -> Option<f64> {
    let pat = format!("\"{key}\":");
    let i = s.find(&pat)? + pat.len();
    let rest = s[i..].trim_start();
    let end = rest.find([',', '}', ']']).unwrap_or(rest.len());
    rest[..end].trim().trim_matches('"').parse().ok()
}

fn place_file() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("ProgramData")?).join(r"WinRust\weather.txt"))
}

/// Coordinates from the settings file, else from one IP lookup (saved to the file so it is asked once). The file may
/// hold two numbers, or a city name that Open-Meteo's geocoder resolves.
fn place() -> Option<(f64, f64)> {
    let file = place_file();
    if let Some(p) = &file {
        if let Ok(s) = std::fs::read_to_string(p) {
            let toks: Vec<&str> = s.split_whitespace().collect();
            if toks.len() >= 2 {
                if let (Ok(lat), Ok(lon)) = (toks[0].parse::<f64>(), toks[1].parse::<f64>()) {
                    let rest = toks[2..].join(" ");
                    if !rest.is_empty() {
                        *PLACE.lock().unwrap() = rest;
                    }
                    return Some((lat, lon));
                }
            }
            let city = s.trim();
            if !city.is_empty() {
                if let Some((lat, lon)) = geocode(city) {
                    *PLACE.lock().unwrap() = city.to_string();
                    return Some((lat, lon));
                }
            }
        }
    }
    let mut found: Option<(f64, f64, String)> = None;
    if let Some(s) = curl("https://freeipapi.com/api/json") {
        found = num(&s, "latitude").zip(num(&s, "longitude")).map(|(a, b)| (a, b, str_field(&s, "city").unwrap_or_default()));
    }
    if found.is_none() {
        if let Some(s) = curl("https://ipwho.is/") {
            found = num(&s, "latitude").zip(num(&s, "longitude")).map(|(a, b)| (a, b, str_field(&s, "city").unwrap_or_default()));
        }
    }
    if found.is_none() {
        if let Some(s) = curl("https://ipinfo.io/json") {
            if let Some(i) = s.find("\"loc\":\"") {
                let rest = &s[i + 7..];
                let end = rest.find('"').unwrap_or(rest.len());
                let n: Vec<f64> = rest[..end].split(',').filter_map(|x| x.trim().parse().ok()).collect();
                if n.len() == 2 {
                    found = Some((n[0], n[1], str_field(&s, "city").unwrap_or_default()));
                }
            }
        }
    }
    let (lat, lon, city) = found?;
    if !city.is_empty() {
        *PLACE.lock().unwrap() = city.clone();
    }
    if let Some(p) = &file {
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let _ = std::fs::write(p, format!("{lat} {lon} {city}").trim_end().to_string());
    }
    Some((lat, lon))
}

/// A city name through Open-Meteo's geocoding API.
fn geocode(city: &str) -> Option<(f64, f64)> {
    let s = curl(&format!("https://geocoding-api.open-meteo.com/v1/search?name={}&count=1&language=ru&format=json", encode(city)))?;
    num(&s, "latitude").zip(num(&s, "longitude"))
}

/// Percent-encoding for a query value (city names are UTF-8, often Cyrillic).
fn encode(s: &str) -> String {
    let mut o = String::new();
    for b in s.as_bytes() {
        match *b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => o.push(*b as char),
            _ => o.push_str(&format!("%{b:02X}")),
        }
    }
    o
}

fn fetch() {
    let Some((lat, lon)) = place() else { return };
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={lat:.4}&longitude={lon:.4}&current=temperature_2m,weather_code,is_day&daily=temperature_2m_max,temperature_2m_min,weather_code&forecast_days=5&timezone=auto"
    );
    let Some(s) = curl(&url) else { return };
    let cur = s.find("\"current\":{").map_or(s.as_str(), |i| &s[i..]);
    if let Some(t) = num(cur, "temperature_2m") {
        TEMP.store(t.round() as i32, Relaxed);
    }
    if let Some(c) = num(cur, "weather_code") {
        CODE.store(c as i32, Relaxed);
    }
    if let Some(d) = num(cur, "is_day") {
        DAYK.store(d as i32, Relaxed);
    }
    let d = s.find("\"daily\":{").map_or("", |i| &s[i..]);
    if let (Some(times), Some(max), Some(min), Some(codes)) = (arr(d, "time"), arr(d, "temperature_2m_max"), arr(d, "temperature_2m_min"), arr(d, "weather_code")) {
        let (times, max, min, codes) = (strs(times), nums(max), nums(min), nums(codes));
        let days: Vec<Day> = times
            .iter()
            .enumerate()
            .filter_map(|(i, date)| Some(Day { date: date.clone(), code: *codes.get(i)? as i32, min: min.get(i)?.round() as i32, max: max.get(i)?.round() as i32 }))
            .collect();
        *DAYS.lock().unwrap() = days;
    }
}

/// The city in the weather panel's field: resolved through Open-Meteo's geocoding, saved to the place file.
pub(crate) fn set_city(name: &str) {
    let name = name.trim().to_string();
    if name.is_empty() {
        return;
    }
    NOTE.lock().unwrap().clear();
    std::thread::spawn(move || {
        let Some((lat, lon)) = geocode(&name) else {
            *NOTE.lock().unwrap() = t!("Город не найден", "City not found", ja: "都市が見つかりません", pt: "Cidade não encontrada", zh: "未找到城市").to_string();
            return;
        };
        if let Some(p) = place_file() {
            if let Some(d) = p.parent() {
                let _ = std::fs::create_dir_all(d);
            }
            let _ = std::fs::write(p, format!("{lat} {lon} {name}"));
        }
        *PLACE.lock().unwrap() = name;
        *NOTE.lock().unwrap() = String::new();
        fetch();
    });
}

/// The value of a JSON string field.
fn str_field(s: &str, key: &str) -> Option<String> {
    let pat = format!("\"{key}\":\"");
    let i = s.find(&pat)? + pat.len();
    let rest = &s[i..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

/// The array after `"key":[`.
fn arr<'a>(s: &'a str, key: &str) -> Option<&'a str> {
    let pat = format!("\"{key}\":[");
    let i = s.find(&pat)? + pat.len();
    let end = s[i..].find(']')?;
    Some(&s[i..i + end])
}

fn nums(a: &str) -> Vec<f64> {
    a.split(',').filter_map(|x| x.trim().trim_matches('"').parse().ok()).collect()
}

fn strs(a: &str) -> Vec<String> {
    a.split(',').map(|x| x.trim().trim_matches('"').to_string()).filter(|x| !x.is_empty()).collect()
}

/// Opens the weather: the Windows Weather app when it is installed, else the forecast page in the browser.
pub(crate) unsafe fn open_app() {
    if !activate_app("Microsoft.BingWeather_8wekyb3d8bbwe!App") {
        open(&wide("https://www.msn.com/ru-ru/weather"));
    }
}

/// The chip's tooltip: the sky in words and the temperature.
pub(crate) fn tooltip() -> String {
    match value() {
        Some((t, c)) => format!("{} · {t}°", condition(c)),
        None => t!("Погода", "Weather", ja: "天気", pt: "Clima", zh: "天气").to_string(),
    }
}

pub(crate) fn condition(code: i32) -> &'static str {
    match code {
        0 | 1 => t!("Ясно", "Clear", ja: "晴れ", pt: "Céu limpo", zh: "晴"),
        2 => t!("Малооблачно", "Partly cloudy", ja: "晴れ時々曇り", pt: "Parcialmente nublado", zh: "少云"),
        3 => t!("Облачно", "Cloudy", ja: "曇り", pt: "Nublado", zh: "多云"),
        45 | 48 => t!("Туман", "Fog", ja: "霧", pt: "Neblina", zh: "雾"),
        51..=57 => t!("Морось", "Drizzle", ja: "霧雨", pt: "Garoa", zh: "毛毛雨"),
        61..=67 | 80..=82 => t!("Дождь", "Rain", ja: "雨", pt: "Chuva", zh: "雨"),
        71..=77 | 85..=86 => t!("Снег", "Snow", ja: "雪", pt: "Neve", zh: "雪"),
        95..=99 => t!("Гроза", "Thunderstorm", ja: "雷雨", pt: "Trovoada", zh: "雷暴"),
        _ => t!("Погода", "Weather", ja: "天気", pt: "Clima", zh: "天气"),
    }
}

const CHIP_W: i32 = 62;

/// The chip's width on the bar (0 on a side bar or when the weather is off).
pub(crate) fn width() -> i32 {
    if vert() || crate::opt(crate::Opt::NoWeather) != 0 {
        return 0;
    }
    sc(CHIP_W)
}

thread_local! {
    static WX: Cell<RECT> = const { Cell::new(RECT { left: 0, top: 0, right: 0, bottom: 0 }) }; // where it was painted
}

/// Whether the bar point is on the weather chip (painted this frame).
pub(crate) fn hit(x: i32, y: i32) -> bool {
    let r = WX.get();
    r.right > r.left && x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

/// The chip's middle, for the tooltip.
pub(crate) fn center() -> i32 {
    let r = WX.get();
    (r.left + r.right) / 2
}

pub(crate) unsafe fn paint(dc: HDC, x: i32, top: i32, bot: i32) {
    let w = width();
    if w == 0 {
        return;
    }
    let (pt, pb) = (top + sc(4), bot - sc(4));
    let r = RECT { left: x, top: pt, right: x + w, bottom: pb };
    WX.set(r);
    // like the system icons: no permanent pill, only a rounded highlight under the pointer (and the click flash)
    glow(dc, WEATHER_I, HOT.get() == WEATHER_I, r, pal().bg, pal().hover, sc(8));
    let mid = (pt + pb) / 2;
    let (t, code) = value().unwrap_or((0, -1));
    if value().is_some() {
        symbol(dc, r.left + sc(9), mid, code, sc(16), night());
    } else {
        cloud(dc, r.left + sc(5), mid - sc(4), sc(11), sc(8), mix(pal().text, pal().bg, 0.55));
    }
    let [_, f_small, _, _] = bar_fonts();
    SelectObject(dc, f_small);
    let label = if value().is_some() { format!("{t}°") } else { "—°".into() };
    let col = if value().is_some() { pal().text } else { pal().dim };
    text(dc, &label, RECT { left: r.left + sc(22), top: pt, right: r.right - sc(6), bottom: pb }, col, DT_LEFT | DT_VCENTER);
}

/// ARGB from the bar's COLORREF.
fn argb(c: u32, a: u8) -> u32 {
    (a as u32) << 24 | ((c & 0xFF) << 16) | (c & 0xFF00) | ((c >> 16) & 0xFF)
}

fn cloud_color() -> u32 {
    if style().light() { rgb(116, 132, 154) } else { rgb(228, 235, 246) }
}

unsafe fn with_gp(dc: HDC, f: impl FnOnce(*mut GpGraphics)) {
    let mut g: *mut GpGraphics = null_mut();
    if GdipCreateFromHDC(dc, &mut g) == 0 && !g.is_null() {
        GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
        f(g);
        GdipDeleteGraphics(g);
    }
}

unsafe fn ellipse(g: *mut GpGraphics, cx: i32, cy: i32, rx: i32, ry: i32, col: u32) {
    let mut br: *mut GpSolidFill = null_mut();
    if GdipCreateSolidFill(argb(col, 255), &mut br) == 0 && !br.is_null() {
        GdipFillEllipseI(g, br as *mut GpBrush, cx - rx, cy - ry, rx * 2, ry * 2);
        GdipDeleteBrush(br as *mut GpBrush);
    }
}

unsafe fn line(g: *mut GpGraphics, x1: i32, y1: i32, x2: i32, y2: i32, width: i32, col: u32) {
    let mut pen: *mut GpPen = null_mut();
    if GdipCreatePen1(argb(col, 255), width.max(1) as f32, 2, &mut pen) == 0 && !pen.is_null() {
        GdipSetPenStartCap(pen, 2);
        GdipSetPenEndCap(pen, 2);
        GdipDrawLineI(g, pen, x1, y1, x2, y2);
        GdipDeletePen(pen);
    }
}

unsafe fn poly(g: *mut GpGraphics, pts: &[Point], col: u32) {
    let mut br: *mut GpSolidFill = null_mut();
    if GdipCreateSolidFill(argb(col, 255), &mut br) == 0 && !br.is_null() {
        GdipFillPolygonI(g, br as *mut GpBrush, pts.as_ptr() as *const _, pts.len() as i32, 0);
        GdipDeleteBrush(br as *mut GpBrush);
    }
}

fn sun_gp(g: *mut GpGraphics, cx: i32, cy: i32, r: i32, col: u32) {
    unsafe {
        ellipse(g, cx, cy, r, r, col);
        for k in 0..8 {
            let a = k as f32 * std::f32::consts::PI / 4.0;
            let (s, c) = a.sin_cos();
            line(
                g,
                cx + (c * r as f32 * 1.35) as i32,
                cy + (s * r as f32 * 1.35) as i32,
                cx + (c * r as f32 * 1.95) as i32,
                cy + (s * r as f32 * 1.95) as i32,
                (r / 3).max(1),
                col,
            );
        }
    }
}

fn moon_gp(g: *mut GpGraphics, cx: i32, cy: i32, r: i32, col: u32, stars: bool) {
    unsafe {
        let mut path: *mut GpPath = null_mut();
        if GdipCreatePath(0, &mut path) == 0 && !path.is_null() {
            GdipAddPathEllipseI(path, cx - r, cy - r, r * 2, r * 2);
            // the cut circle: an alternate fill leaves a crescent on the lower-left
            GdipAddPathEllipseI(path, cx + r / 2 - r * 95 / 100, cy - r / 2 - r * 95 / 100, r * 190 / 100, r * 190 / 100);
            let mut br: *mut GpSolidFill = null_mut();
            if GdipCreateSolidFill(argb(col, 255), &mut br) == 0 && !br.is_null() {
                GdipFillPath(g, br as *mut GpBrush, path);
                GdipDeleteBrush(br as *mut GpBrush);
            }
            GdipDeletePath(path);
        }
        if stars {
            let d = (r / 5).max(1);
            ellipse(g, cx + r * 8 / 10, cy - r * 6 / 10, d, d, col);
            ellipse(g, cx + r * 3 / 10, cy - r * 11 / 10, d / 2 + 1, d / 2 + 1, col);
        }
    }
}

fn cloud_gp(g: *mut GpGraphics, l: i32, t: i32, w: i32, h: i32, col: u32) {
    unsafe {
        ellipse(g, l + w / 2, t + h * 68 / 100, w / 2, h * 26 / 100, col);
        ellipse(g, l + w * 28 / 100, t + h * 55 / 100, h * 28 / 100, h * 28 / 100, col);
        ellipse(g, l + w * 52 / 100, t + h * 40 / 100, h * 38 / 100, h * 38 / 100, col);
        ellipse(g, l + w * 76 / 100, t + h * 56 / 100, h * 27 / 100, h * 27 / 100, col);
    }
}

pub(crate) unsafe fn symbol(dc: HDC, cx: i32, cy: i32, code: i32, size: i32, night: bool) {
    let u = size.max(16);
    let cloud = if night { rgb(182, 193, 212) } else { cloud_color() };
    with_gp(dc, |g| {
        let (l, t) = (cx - u / 2, cy - u / 2);
        match code {
            0 | 1 => {
                if night {
                    moon_gp(g, cx, cy, u * 5 / 16, rgb(240, 235, 205), u >= 22);
                } else {
                    sun_gp(g, cx, cy, u * 5 / 16, rgb(255, 190, 60));
                }
            }
            2 => {
                if night {
                    moon_gp(g, cx - u * 3 / 16, cy - u * 3 / 16, u * 4 / 16, rgb(240, 235, 205), false);
                } else {
                    sun_gp(g, cx - u * 3 / 16, cy - u * 3 / 16, u * 4 / 16, rgb(255, 190, 60));
                }
                cloud_gp(g, l + u / 16, t + u * 3 / 16, u * 14 / 16, u * 8 / 16, cloud);
            }
            45 | 48 => {
                cloud_gp(g, l + u / 16, t + u / 16, u * 14 / 16, u * 8 / 16, cloud);
                for k in 0..3 {
                    let y = t + u * (11 + 2 * k) / 16;
                    line(g, l + u * 3 / 16, y, l + u * 13 / 16, y, (u / 16).max(1), cloud);
                }
            }
            51..=57 | 61..=67 | 80..=82 => {
                cloud_gp(g, l + u / 16, t + u / 16, u * 14 / 16, u * 8 / 16, cloud);
                for k in 0..3 {
                    let x = l + u * (4 + 4 * k) / 16;
                    line(g, x, t + u * 10 / 16, x - u / 16, t + u * 14 / 16, (u / 12).max(1), rgb(90, 170, 255));
                }
            }
            71..=77 | 85..=86 => {
                cloud_gp(g, l + u / 16, t + u / 16, u * 14 / 16, u * 8 / 16, cloud);
                for k in 0..3 {
                    let x = l + u * (4 + 4 * k) / 16;
                    ellipse(g, x, t + u * 12 / 16, (u / 12).max(1), (u / 12).max(1), rgb(205, 228, 255));
                }
            }
            95..=99 => {
                cloud_gp(g, l + u / 16, t + u / 16, u * 14 / 16, u * 8 / 16, cloud);
                let pts = [
                    Point { X: l + u * 9 / 16, Y: t + u * 8 / 16 },
                    Point { X: l + u * 6 / 16, Y: t + u * 12 / 16 },
                    Point { X: l + u * 9 / 16, Y: t + u * 12 / 16 },
                    Point { X: l + u * 7 / 16, Y: t + u * 15 / 16 },
                    Point { X: l + u * 12 / 16, Y: t + u * 10 / 16 },
                    Point { X: l + u * 9 / 16, Y: t + u * 10 / 16 },
                ];
                poly(g, &pts, rgb(255, 205, 60));
            }
            _ => cloud_gp(g, l + u / 16, t + u * 3 / 16, u * 14 / 16, u * 8 / 16, cloud),
        }
    });
}

unsafe fn cloud(dc: HDC, l: i32, t: i32, w: i32, h: i32, col: u32) {
    with_gp(dc, |g| cloud_gp(g, l, t, w, h, col));
}


