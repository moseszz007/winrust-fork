//! Fluent design tokens and motion, after PecoFence v0.5.6 (Apache-2.0,
//! <https://github.com/DayuanJiang/PecoFence>, crates/render/src/theme.rs and motion.rs).
//! WinRust keeps its own palettes (`style::PALS`): these are the ratios, radii and timings that make
//! a surface read as Windows 11 Fluent on any of them. Lengths are DIP — the caller scales them;
//! durations are milliseconds. Colours are COLORREF, like everywhere in WinRust.
use crate::style::mix;

// ---------- geometry (DIP) ----------
/// Window and card corner radius (Windows 11; PecoFence `corner_radius`).
pub const CORNER: i32 = 8;
/// Small controls: chips, badges, progress bars.
pub const CORNER_SMALL: i32 = 4;
/// One device pixel: the hairline stroke and the glass rim.
pub const HAIRLINE: i32 = 1;
/// Title bar height (PecoFence `title_height`).
pub const TITLE_H: i32 = 36;
/// Focus visual: a 2 px outer ring plus a 1 px inner one, readable on any background.
pub const FOCUS_OUTER: i32 = 2;
pub const FOCUS_INNER: i32 = 1;

// ---------- surface ratios (how far to mix toward the ink) ----------
/// Glass rim lit from the top. PecoFence uses 0.28; the bar ships 0.24, which is what reads as a lit edge on our
/// darkest palettes without looking like a sticker. The light theme uses RIM_TOP_LIGHT.
pub const RIM_TOP: f32 = 0.24;
pub const RIM_BOTTOM: f32 = 0.05;

/// The rim of a glass plate in the light theme: Windows 11 draws it darker than the plate, not lighter.
pub const RIM_TOP_LIGHT: f32 = 0.16;
/// Card/tile surface over the plate colour.
pub const SURFACE: f32 = 0.06;
/// A groove/track cut into the surface (sliders, the view switch).
pub const TRACK: f32 = 0.18;
/// Icons and glyphs that are not the focus of the row.
pub const ICON_DIM: f32 = 0.50;
/// A destructive action, quietly (hover on "disconnect", "delete").
pub const DANGER_SOFT: f32 = 0.14;
/// A destructive action under the pointer.
pub const DANGER_HOVER: f32 = 0.22;
/// The hint column of a menu row.
pub const HINT: f32 = 0.25;

/// The scroll indicator thumb over the plate colour.
pub const THUMB: f32 = 0.25;

/// Static sheen over the plate: white 16% at the top, gone by mid-height.
pub const SHEEN: f32 = 0.16;
/// Subtle hover (PecoFence `subtle_hover`, white 5.9% on dark).
pub const HOVER: f32 = 0.06;
/// Subtle pressed (PecoFence `subtle_pressed`, white 3.9% on dark).
pub const PRESSED: f32 = 0.04;
/// Selected row: accent 20% fill, accent 40% stroke.
pub const SELECTION: f32 = 0.20;
pub const SELECTION_STROKE: f32 = 0.40;

/// The plate colour of a tile that is switched on: the accent, kept far from the text.
pub const ON_TINT: f32 = 0.12;

// ---------- motion (ms, WinUI durations) ----------
/// Hover fades, tooltips.
pub const FAST: u64 = 83;
/// Small moves, exits, collapsing.
pub const NORMAL: u64 = 167;
/// Medium moves, entrances.
pub const SLOW: u64 = 250;
/// Large entrances (WinUI Expander).
pub const SLOWER: u64 = 333;
/// List scroll: a short, responsive glide (row jumps in WinUI feel sluggish at 5 ms/px).
pub const SCROLL_MS_PER_PX: f32 = 1.2;
pub const SCROLL_MIN: u64 = 30;
pub const SCROLL_MAX: u64 = 90;

/// CSS cubic-bezier(x1,y1,x2,y2) at time `t` (0..1): bisects the curve parameter whose x is `t`
/// (20 steps, ~0.0005 precision) and returns its y. PecoFence `bezier_easing`.
pub fn bezier(x1: f32, y1: f32, x2: f32, y2: f32, t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let cx = 3.0 * x1;
    let bx = 3.0 * (x2 - x1) - cx;
    let ax = 1.0 - cx - bx;
    let cy = 3.0 * y1;
    let by = 3.0 * (y2 - y1) - cy;
    let ay = 1.0 - cy - by;
    let sx = |s: f32| ((ax * s + bx) * s + cx) * s;
    let sy = |s: f32| ((ay * s + by) * s + cy) * s;
    let (mut lo, mut hi, mut s) = (0.0f32, 1.0f32, t);
    for _ in 0..20 {
        let x = sx(s);
        if (x - t).abs() < 0.0005 {
            break;
        }
        if x < t { lo = s; } else { hi = s; }
        s = (lo + hi) * 0.5;
    }
    sy(s)
}

/// Entrances: fast out, slow in (Fluent decelerate; the cubic ease-out stands in for bezier(0,0,0,1)).
pub fn decelerate(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t) * (1.0 - t) * (1.0 - t)
}
/// Exits: slow out, fast in (Fluent accelerate).
pub fn accelerate(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * t
}
/// A value moving from one resting place to another: scroll, reorder (0.55, 0.55, 0, 1).
pub fn point_to_point(t: f32) -> f32 {
    bezier(0.55, 0.55, 0.0, 1.0, t)
}
/// Collapsing (1, 1, 0, 1).
pub fn collapse(t: f32) -> f32 {
    bezier(1.0, 1.0, 0.0, 1.0, t)
}
/// Scroll duration for a distance in pixels (WinUI ScrollPresenter rule).
pub fn scroll_ms(px: f32) -> u64 {
    ((px.abs() * SCROLL_MS_PER_PX).round() as u64).clamp(SCROLL_MIN, SCROLL_MAX)
}
/// Hover fill: `base` moved toward the ink by the subtle-hover ratio.
pub fn hover(base: u32, ink: u32) -> u32 {
    mix(base, ink, HOVER)
}
/// Pressed fill: the same, a little weaker.
pub fn pressed(base: u32, ink: u32) -> u32 {
    mix(base, ink, PRESSED)
}
/// Selected row fill / its stroke.
pub fn selection(base: u32, accent: u32) -> u32 {
    mix(base, accent, SELECTION)
}
pub fn selection_stroke(base: u32, accent: u32) -> u32 {
    mix(base, accent, SELECTION_STROKE)
}

/// A tile/plate surface: `base` lifted toward the ink by the surface ratio.
pub fn surface(base: u32, ink: u32) -> u32 {
    mix(base, ink, SURFACE)
}
/// A groove cut into `base`: darkened toward `sink` (black in the dark theme, the plate in the light one).
pub fn track(base: u32, sink: u32) -> u32 {
    mix(base, sink, TRACK)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::rgb;

    #[test]
    fn curves_start_at_zero_and_end_at_one() {
        for f in [decelerate, accelerate, point_to_point, collapse] {
            assert!(f(0.0).abs() < 0.001, "start");
            assert!((f(1.0) - 1.0).abs() < 0.001, "end");
        }
    }

    #[test]
    fn decelerate_is_front_loaded_and_accelerate_back_loaded() {
        assert!(decelerate(0.5) > 0.5);
        assert!(accelerate(0.5) < 0.5);
    }

    #[test]
    fn curves_are_monotonic_and_clamped() {
        for f in [decelerate, accelerate, point_to_point, collapse] {
            let mut last = f(-1.0);
            assert!(last.abs() < 0.001);
            for i in 0..=100 {
                let v = f(i as f32 / 100.0);
                assert!(v >= last - 0.001, "not monotonic at {i}");
                last = v;
            }
            assert!((f(2.0) - 1.0).abs() < 0.001);
        }
    }

    #[test]
    fn scroll_is_fast_and_clamped() {
        assert_eq!(scroll_ms(0.0), SCROLL_MIN);
        assert_eq!(scroll_ms(10.0), 30);
        assert_eq!(scroll_ms(40.0), 48);
        assert_eq!(scroll_ms(-40.0), 48);
        assert_eq!(scroll_ms(1000.0), SCROLL_MAX);
    }

    #[test]
    fn fills_move_the_base_toward_the_ink_or_accent() {
        let (base, ink, accent) = (rgb(32, 32, 32), rgb(255, 255, 255), rgb(96, 205, 255));
        assert!(hover(base, ink) > base);
        assert!(pressed(base, ink) > base && pressed(base, ink) < hover(base, ink));
        let sel = selection(base, accent);
        assert!(sel > base && sel < accent);
        assert!(selection_stroke(base, accent) > sel);
    }

    #[test]
    fn surfaces_and_tracks_stay_between_their_ends() {
        let (base, ink, accent) = (rgb(32, 32, 32), rgb(255, 255, 255), rgb(96, 205, 255));
        let s = surface(base, ink);
        assert!(s > base && s < ink, "a surface is lighter than the plate");
        let tr = track(base, rgb(0, 0, 0));
        assert!(tr < base, "a groove is darker than the plate");
        assert!(mix(accent, base, ON_TINT) < accent, "an off tile does not shine");
        let rtl = RIM_TOP_LIGHT;
        let rt = RIM_TOP;
        assert!(rtl < rt, "the light rim is softer than the dark one");
    }
}
