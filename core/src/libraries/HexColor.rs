pub struct HexColor;

impl HexColor {
    pub fn parse(s: &str) -> Option<(u8, u8, u8)> {
        let h = s.trim().strip_prefix('#')?;
        if h.len() != 6 {
            return None;
        }
        let v = u32::from_str_radix(h, 16).ok()?;
        Some(((v >> 16) as u8, (v >> 8) as u8, v as u8))
    }
}
