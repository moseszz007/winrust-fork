//! Start-only geometry: normal and compact density. The default values are the current layout.
use crate::start_menu::Appearance;
use winrust_common::style::{pal, rgb};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StartMetrics {
    pub pad_x: i32,
    pub header_y: i32,
    pub tile_h: i32,
    pub grid_gap: i32,
    pub section_gap: i32,
    pub rec_gap: i32,
    pub rec_header_h: i32,
    pub rec_row_h: i32,
    pub rec_item_h: i32,
    pub list_pad_x: i32,
    pub list_row_h: i32,
    pub list_bottom: i32,
    pub list_gap: i32,
    pub typed_list_y: i32,
}

impl StartMetrics {
    pub const fn normal() -> Self {
        Self { pad_x: 20, header_y: 88, tile_h: 88, grid_gap: 12, section_gap: 26, rec_gap: 14, rec_header_h: 22, rec_row_h: 38, rec_item_h: 36, list_pad_x: 12, list_row_h: 42, list_bottom: 64, list_gap: 34, typed_list_y: 66 }
    }
    pub const fn compact() -> Self {
        Self { pad_x: 16, header_y: 84, tile_h: 78, grid_gap: 6, section_gap: 18, rec_gap: 10, rec_header_h: 20, rec_row_h: 32, rec_item_h: 30, list_pad_x: 10, list_row_h: 34, list_bottom: 56, list_gap: 26, typed_list_y: 62 }
    }
}

pub fn metrics(a: &Appearance) -> StartMetrics {
    if a.compact { StartMetrics::compact() } else { StartMetrics::normal() }
}

/// Start's accent: the configured #RRGGBB, or the theme accent.
pub fn accent(a: &Appearance) -> u32 {
    a.accent.as_deref().and_then(parse_hex).unwrap_or_else(|| pal().accent)
}

fn parse_hex(s: &str) -> Option<u32> {
    let s = s.trim().trim_start_matches('#');
    if s.len() != 6 { return None; }
    let v = u32::from_str_radix(s, 16).ok()?;
    Some(rgb((v >> 16) as u8, (v >> 8) as u8, v as u8))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::start_menu::Appearance;

    #[test]
    fn normal_is_the_current_geometry() {
        let m = StartMetrics::normal();
        assert_eq!((m.pad_x, m.header_y, m.tile_h, m.list_row_h, m.list_pad_x), (20, 88, 88, 42, 12));
    }

    #[test]
    fn compact_is_tighter() {
        let n = StartMetrics::normal();
        let c = StartMetrics::compact();
        assert!(c.tile_h < n.tile_h);
        assert!(c.list_row_h < n.list_row_h);
        assert!(c.rec_row_h < n.rec_row_h);
        assert!(c.pad_x < n.pad_x);
    }

    #[test]
    fn compact_switch_follows_appearance() {
        let mut a = Appearance::default();
        a.compact = false;
        assert_eq!(metrics(&a), StartMetrics::normal());
        a.compact = true;
        assert_eq!(metrics(&a), StartMetrics::compact());
    }

    #[test]
    fn accent_parses_hex() {
        let a = Appearance { accent: Some("#112233".into()), ..Default::default() };
        assert_eq!(accent(&a), rgb(0x11, 0x22, 0x33));
    }

    #[test]
    fn accent_falls_back_to_theme() {
        let a = Appearance::default();
        assert_eq!(accent(&a), pal().accent);
    }
}
