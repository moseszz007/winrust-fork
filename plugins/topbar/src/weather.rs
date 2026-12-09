//! The weather chip on the bar: the current temperature and a small sky drawn by hand (the icon fonts have no complete
//! weather set). The forecast is Open-Meteo; the place comes from %ProgramData%\WinRust\weather.txt — two coordinates, or
//! a city name resolved through Open-Meteo's geocoding. Without that file it is found once by IP and saved there as
//! coordinates, because Open-Meteo has no IP lookup. Nothing else leaves the machine.
use super::*;

static TEMP: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(i32::MIN); // °C; MIN = not fetched yet
static CODE: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1); // WMO weather code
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
        "https://api.open-meteo.com/v1/forecast?latitude={lat:.4}&longitude={lon:.4}&current=temperature_2m,weather_code&daily=temperature_2m_max,temperature_2m_min,weather_code&forecast_days=5&timezone=auto"
    );
    let Some(s) = curl(&url) else { return };
    let cur = s.find("\"current\":{").map_or(s.as_str(), |i| &s[i..]);
    if let Some(t) = num(cur, "temperature_2m") {
        TEMP.store(t.round() as i32, Relaxed);
    }
    if let Some(c) = num(cur, "weather_code") {
        CODE.store(c as i32, Relaxed);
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
        symbol(dc, r.left + sc(9), mid, code, sc(16));
    } else {
        cloud(dc, r.left + sc(5), mid - sc(4), sc(11), sc(8), mix(pal().text, pal().bg, 0.55));
    }
    let [_, f_small, _, _] = bar_fonts();
    SelectObject(dc, f_small);
    let label = if value().is_some() { format!("{t}°") } else { "—°".into() };
    let col = if value().is_some() { pal().text } else { pal().dim };
    text(dc, &label, RECT { left: r.left + sc(22), top: pt, right: r.right - sc(6), bottom: pb }, col, DT_LEFT | DT_VCENTER);
}

/// The sky for a WMO code in a `size` px box centered on (cx, cy); `size` 16 is the bar chip's.
pub(crate) unsafe fn symbol(dc: HDC, cx: i32, cy: i32, code: i32, size: i32) {
    let u = |v: i32| ((v as f32 * size as f32 / 16.0).round() as i32).max(1);
    let sun_c = rgb(255, 197, 61);
    let cloud_c = mix(pal().text, pal().bg, 0.12);
    let rain_c = rgb(96, 190, 255);
    let (l, t) = (cx - size / 2, cy - size / 2);
    match code {
        0 | 1 => sun(dc, cx, cy, u(4), sun_c),
        2 => {
            sun(dc, l + u(5), t + u(4), u(3), sun_c);
            cloud(dc, l + u(3), t + u(5), u(12), u(9), cloud_c);
        }
        45 | 48 => fog(dc, l + u(2), cy, cloud_c, size),
        51..=57 | 61..=67 | 80..=82 => {
            cloud(dc, l + u(1), t + u(1), u(14), u(9), cloud_c);
            lines(
                dc,
                &[
                    (l + u(4), cy + u(2), l + u(3), cy + u(6)),
                    (l + u(8), cy + u(2), l + u(7), cy + u(6)),
                    (l + u(12), cy + u(2), l + u(11), cy + u(6)),
                ],
                rain_c,
                u(2),
            );
        }
        71..=77 | 85..=86 => {
            cloud(dc, l + u(1), t + u(1), u(14), u(9), cloud_c);
            for k in 0..3 {
                let x = l + u(4) + u(4) * k;
                fill(dc, RECT { left: x, top: cy + u(3), right: x + u(2), bottom: cy + u(5) }, pal().text, u(2));
            }
        }
        95..=99 => {
            cloud(dc, l + u(1), t + u(1), u(14), u(9), cloud_c);
            lines(dc, &[(l + u(9), cy + u(1), l + u(6), cy + u(5)), (l + u(6), cy + u(5), l + u(9), cy + u(5)), (l + u(9), cy + u(5), l + u(7), cy + u(9))], sun_c, u(2));
        }
        _ => cloud(dc, l + u(2), cy - u(3), u(13), u(9), cloud_c),
    }
}

/// A filled circle with eight short rays.
unsafe fn sun(dc: HDC, cx: i32, cy: i32, r: i32, col: u32) {
    fill(dc, RECT { left: cx - r, top: cy - r, right: cx + r, bottom: cy + r }, col, 2 * r);
    let a = r + (r / 4).max(1);
    let b = r + (r * 3 / 4).max(2);
    let segs = [
        (cx - b, cy, cx - a, cy),
        (cx + a, cy, cx + b, cy),
        (cx, cy - b, cx, cy - a),
        (cx, cy + a, cx, cy + b),
        (cx - b + r / 4, cy - b + r / 4, cx - a, cy - a),
        (cx + a, cy - a, cx + b - r / 4, cy - b + r / 4),
        (cx - b + r / 4, cy + b - r / 4, cx - a, cy + a),
        (cx + a, cy + a, cx + b - r / 4, cy + b - r / 4),
    ];
    lines(dc, &segs, col, (r / 4).max(1));
}

/// A flat bottom with two bumps on it.
unsafe fn cloud(dc: HDC, l: i32, t: i32, w: i32, h: i32, col: u32) {
    let base = (h * 5 + 9) / 10; // a little over half: the flat bottom
    let by = t + h - base;
    fill(dc, RECT { left: l, top: by, right: l + w, bottom: t + h }, col, base);
    let d1 = (h * 11 + 19) / 20; // the small left bump
    let c1 = (l + w * 3 / 10, by);
    fill(dc, RECT { left: c1.0 - d1 / 2, top: c1.1 - d1 / 2, right: c1.0 + d1 / 2, bottom: c1.1 + d1 / 2 }, col, d1);
    let d2 = (h * 17 + 19) / 20; // the big right bump
    let c2 = (l + w * 3 / 5, by - d2 / 6);
    fill(dc, RECT { left: c2.0 - d2 / 2, top: c2.1 - d2 / 2, right: c2.0 + d2 / 2, bottom: c2.1 + d2 / 2 }, col, d2);
}

/// Three short slanted drops.
unsafe fn lines(dc: HDC, segs: &[(i32, i32, i32, i32)], col: u32, w: i32) {
    let mut g: *mut GpGraphics = null_mut();
    if GdipCreateFromHDC(dc, &mut g) != 0 || g.is_null() {
        return;
    }
    let mut pen: *mut GpPen = null_mut();
    if GdipCreatePen1(0xFF00_0000 | col, w as f32, UnitPixel, &mut pen) == 0 && !pen.is_null() {
        GdipSetPenStartCap(pen, LineCapRound);
        GdipSetPenEndCap(pen, LineCapRound);
        for &(x1, y1, x2, y2) in segs {
            GdipDrawLine(g, pen, x1 as f32, y1 as f32, x2 as f32, y2 as f32);
        }
        GdipDeletePen(pen);
    }
    GdipDeleteGraphics(g);
}

/// Three hazy bars.
unsafe fn fog(dc: HDC, l: i32, cy: i32, col: u32, size: i32) {
    let u = |v: i32| ((v as f32 * size as f32 / 16.0).round() as i32).max(1);
    for (k, w) in [u(13), u(9), u(11)].into_iter().enumerate() {
        let y = cy - u(4) + u(3) * k as i32;
        fill(dc, RECT { left: l, top: y, right: l + w, bottom: y + u(2) }, col, u(2));
    }
}
