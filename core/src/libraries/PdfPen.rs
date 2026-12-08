use printpdf::{Color, Line, Mm, PdfLayerReference, Point, Rect, Rgb};

use crate::libraries::{PdfFonts, PdfText};

pub(crate) struct PdfPen<'a> {
    pub(crate) layer: PdfLayerReference,
    pub(crate) fonts: &'a PdfFonts,
}

impl PdfPen<'_> {
    pub(crate) fn text(&self, s: &str, size: f32, x: f32, y: f32, bold: bool, color: (u8, u8, u8)) {
        self.layer.set_fill_color(Self::rgb(color));
        let font = if bold {
            &self.fonts.bold
        } else {
            &self.fonts.regular
        };
        self.layer
            .use_text(PdfText::sanitize(s), size, Mm(x), Mm(y), font);
    }

    pub(crate) fn text_right(
        &self,
        s: &str,
        size: f32,
        right: f32,
        y: f32,
        bold: bool,
        color: (u8, u8, u8),
    ) {
        let w = PdfText::width(s, size, bold);
        self.text(s, size, right - w, y, bold, color);
    }

    pub(crate) fn text_center(
        &self,
        s: &str,
        size: f32,
        cx: f32,
        y: f32,
        bold: bool,
        color: (u8, u8, u8),
    ) {
        let w = PdfText::width(s, size, bold);
        self.text(s, size, cx - w / 2.0, y, bold, color);
    }

    pub(crate) fn rect(&self, x1: f32, y1: f32, x2: f32, y2: f32, color: (u8, u8, u8)) {
        self.layer.set_fill_color(Self::rgb(color));
        self.layer
            .add_rect(Rect::new(Mm(x1), Mm(y1), Mm(x2), Mm(y2)));
    }

    pub(crate) fn hline(&self, x1: f32, x2: f32, y: f32, color: (u8, u8, u8), thickness: f32) {
        self.layer.set_outline_color(Self::rgb(color));
        self.layer.set_outline_thickness(thickness);
        self.layer.add_line(Line {
            points: vec![
                (Point::new(Mm(x1), Mm(y)), false),
                (Point::new(Mm(x2), Mm(y)), false),
            ],
            is_closed: false,
        });
    }

    pub(crate) fn rgb((r, g, b): (u8, u8, u8)) -> Color {
        Color::Rgb(Rgb::new(
            r as f32 / 255.0,
            g as f32 / 255.0,
            b as f32 / 255.0,
            None,
        ))
    }
}
