pub(crate) struct PdfText;

const HELV: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556,
    556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667,
    611, 778, 722, 278, 500, 667, 556, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667,
    667, 611, 278, 278, 278, 469, 556, 333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500,
    222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584,
];
const HELV_BOLD: [u16; 95] = [
    278, 333, 474, 556, 556, 889, 722, 238, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556,
    556, 556, 556, 556, 556, 556, 556, 333, 333, 584, 584, 584, 611, 975, 722, 722, 722, 722, 667,
    611, 778, 722, 278, 556, 722, 611, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667,
    667, 611, 333, 278, 333, 584, 556, 333, 556, 611, 556, 611, 556, 333, 611, 611, 278, 278, 556,
    278, 889, 611, 611, 611, 611, 389, 556, 333, 611, 556, 778, 556, 556, 500, 389, 280, 389, 584,
];

impl PdfText {
    pub(crate) fn sanitize(s: &str) -> String {
        s.chars()
            .map(|c| match c {
                '\t' => ' ',
                c if (c as u32) < 0x20 => ' ',
                c if (c as u32) <= 0xFF => c,
                '€' | '–' | '—' | '‘' | '’' | '“' | '”' | '•' | '…' | '™' | 'Œ' | 'œ' | 'Š'
                | 'š' | 'Ž' | 'ž' | 'Ÿ' | 'ƒ' | '†' | '‡' | '‰' => c,
                _ => '?',
            })
            .collect()
    }

    pub(crate) fn width(s: &str, size_pt: f32, bold: bool) -> f32 {
        let table = if bold { &HELV_BOLD } else { &HELV };
        let units: u32 = Self::sanitize(s)
            .chars()
            .map(|c| match c as u32 {
                n @ 32..=126 => table[(n - 32) as usize] as u32,
                _ => 556,
            })
            .sum();
        units as f32 / 1000.0 * size_pt * 0.352_778
    }

    pub(crate) fn wrap(text: &str, size: f32, max_w: f32, bold: bool) -> Vec<String> {
        let mut lines = Vec::new();
        let mut current = String::new();
        for word in text.split_whitespace() {
            let candidate = if current.is_empty() {
                word.to_string()
            } else {
                format!("{current} {word}")
            };
            if Self::width(&candidate, size, bold) <= max_w {
                current = candidate;
                continue;
            }
            if !current.is_empty() {
                lines.push(std::mem::take(&mut current));
            }
            let mut piece = String::new();
            for ch in word.chars() {
                piece.push(ch);
                if Self::width(&piece, size, bold) > max_w {
                    piece.pop();
                    lines.push(std::mem::take(&mut piece));
                    piece.push(ch);
                }
            }
            current = piece;
        }
        if !current.is_empty() || lines.is_empty() {
            lines.push(current);
        }
        lines
    }
}
