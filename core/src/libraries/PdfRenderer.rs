use printpdf::{
    BuiltinFont, ColorBits, ColorSpace, Image, ImageTransform, ImageXObject, Mm, PdfDocument,
    PdfDocumentReference, PdfLayerReference, Px,
};

use crate::libraries::{CoreError, HexColor, LogoImage, Money, PdfFonts, PdfPen, PdfText, Result};
use crate::models::{InvoiceSnapshot, OrderStatus};

const PAGE_W: f32 = 210.0;
const PAGE_H: f32 = 297.0;
const MARGIN: f32 = 18.0;
const RIGHT: f32 = PAGE_W - MARGIN;
const ROW_H: f32 = 7.5;
const LOGO_DPI: f32 = 300.0;
const LOGO_MAX_W: f32 = 55.0;
const LOGO_MAX_H: f32 = 22.0;
const TABLE_BOTTOM: f32 = 30.0;

const INK: (u8, u8, u8) = (15, 23, 42);
const MUTED: (u8, u8, u8) = (100, 116, 139);
const RULE: (u8, u8, u8) = (226, 232, 240);
const PAID: (u8, u8, u8) = (4, 120, 87);

pub struct PdfRenderer;

impl PdfRenderer {
    pub fn render_invoice(inv: &InvoiceSnapshot) -> Result<Vec<u8>> {
        let t = &inv.template;
        let accent = HexColor::parse(&t.settings.accent_color).unwrap_or((79, 70, 229));
        let tint = Self::mix(accent, (255, 255, 255), 0.90);
        let sym = t.settings.currency_symbol.as_str();
        let money = |c: i64| Money::format(c, sym);

        let title = format!("{} {}", t.settings.title, inv.invoice_no);
        let (doc, page, layer) = PdfDocument::new(&title, Mm(PAGE_W), Mm(PAGE_H), "content");
        let fonts = PdfFonts {
            regular: doc
                .add_builtin_font(BuiltinFont::Helvetica)
                .map_err(Self::pdf_err)?,
            bold: doc
                .add_builtin_font(BuiltinFont::HelveticaBold)
                .map_err(Self::pdf_err)?,
        };
        let mut pages = vec![doc.get_page(page).get_layer(layer)];
        let mut pen = PdfPen {
            layer: pages[0].clone(),
            fonts: &fonts,
        };

        pen.rect(0.0, PAGE_H - 6.0, PAGE_W, PAGE_H, accent);

        let mut y = PAGE_H - 22.0;
        if let Some(logo) = LogoImage::decode(&t.business.logo) {
            let (w_mm, h_mm) = Self::logo_size(logo.width, logo.height);
            let bottom = PAGE_H - 12.0 - h_mm;
            let (width, height) = (logo.width as usize, logo.height as usize);
            Image::from(ImageXObject {
                width: Px(width),
                height: Px(height),
                color_space: ColorSpace::Rgb,
                bits_per_component: ColorBits::Bit8,
                interpolate: true,
                image_data: logo.rgb,
                image_filter: None,
                smask: None,
                clipping_bbox: None,
            })
            .add_to_layer(
                pen.layer.clone(),
                ImageTransform {
                    translate_x: Some(Mm(MARGIN)),
                    translate_y: Some(Mm(bottom)),
                    scale_x: Some(w_mm / (logo.width as f32 / LOGO_DPI * 25.4)),
                    scale_y: Some(h_mm / (logo.height as f32 / LOGO_DPI * 25.4)),
                    dpi: Some(LOGO_DPI),
                    ..Default::default()
                },
            );
            y = bottom - 8.0;
        }
        for line in PdfText::wrap(&t.business.name, 18.0, 105.0, true) {
            pen.text(&line, 18.0, MARGIN, y, true, INK);
            y -= 7.0;
        }
        y -= 1.0;
        let mut contact: Vec<String> = t.business.address.lines().map(str::to_string).collect();
        contact.extend(
            [&t.business.phone, &t.business.email, &t.business.website]
                .into_iter()
                .filter(|s| !s.trim().is_empty())
                .cloned(),
        );
        if !t.business.tax_id.trim().is_empty() {
            contact.push(format!("Tax ID: {}", t.business.tax_id));
        }
        for line in contact
            .iter()
            .flat_map(|l| PdfText::wrap(l, 9.0, 105.0, false))
        {
            pen.text(&line, 9.0, MARGIN, y, false, MUTED);
            y -= 4.6;
        }
        let left_bottom = y;

        let mut ry = PAGE_H - 24.0;
        pen.text_right(&t.settings.title, 24.0, RIGHT, ry, true, accent);
        ry -= 9.0;
        let mut meta = vec![
            ("Invoice no.", inv.invoice_no.clone()),
            ("Issue date", inv.issue_date.clone()),
            ("Due date", inv.due_date.clone()),
            ("Order no.", inv.order_no.clone()),
        ];
        if inv.version > 1 {
            meta.push(("Revision", inv.version.to_string()));
        }
        for (label, value) in &meta {
            pen.text_right(value, 9.5, RIGHT, ry, true, INK);
            pen.text_right(label, 9.0, RIGHT - 38.0, ry, false, MUTED);
            ry -= 5.2;
        }
        if inv.status == OrderStatus::Paid {
            ry -= 3.0;
            pen.text_right("PAID", 16.0, RIGHT, ry, true, PAID);
            ry -= 6.0;
        }

        y = left_bottom.min(ry) - 8.0;
        pen.text("BILL TO", 8.5, MARGIN, y, true, accent);
        y -= 6.0;
        pen.text(&inv.customer.name, 11.5, MARGIN, y, true, INK);
        y -= 5.2;
        let mut cust: Vec<String> = inv.customer.address.lines().map(str::to_string).collect();
        cust.extend(
            [&inv.customer.phone, &inv.customer.email]
                .into_iter()
                .filter(|s| !s.trim().is_empty())
                .cloned(),
        );
        for line in cust
            .iter()
            .flat_map(|l| PdfText::wrap(l, 9.0, 110.0, false))
        {
            pen.text(&line, 9.0, MARGIN, y, false, MUTED);
            y -= 4.6;
        }
        y -= 6.0;

        const C_NUM: f32 = MARGIN + 2.0;
        const C_DESC: f32 = MARGIN + 10.0;
        const DESC_W: f32 = 88.0;
        const C_QTY: f32 = 128.0;
        const C_PRICE: f32 = 157.0;
        let header = |pen: &PdfPen, y: f32| {
            pen.rect(MARGIN, y - 2.6, RIGHT, y + 5.0, tint);
            pen.text("#", 8.5, C_NUM, y, true, accent);
            pen.text("DESCRIPTION", 8.5, C_DESC, y, true, accent);
            pen.text_right("QTY", 8.5, C_QTY, y, true, accent);
            pen.text_right("UNIT PRICE", 8.5, C_PRICE, y, true, accent);
            pen.text_right("AMOUNT", 8.5, RIGHT - 2.0, y, true, accent);
        };
        header(&pen, y);
        y -= ROW_H + 1.0;

        for (i, item) in inv.items.iter().enumerate() {
            let lines = PdfText::wrap(&item.description, 9.5, DESC_W, false);
            let needed = ROW_H + (lines.len().saturating_sub(1)) as f32 * 4.4;
            if y - needed < TABLE_BOTTOM {
                pen = Self::new_page(&doc, &fonts, &mut pages);
                y = PAGE_H - MARGIN - 6.0;
                header(&pen, y);
                y -= ROW_H + 1.0;
            }
            pen.text(&(i + 1).to_string(), 9.5, C_NUM, y, false, MUTED);
            for (j, line) in lines.iter().enumerate() {
                pen.text(line, 9.5, C_DESC, y - j as f32 * 4.4, false, INK);
            }
            pen.text_right(
                &Money::format_quantity(item.quantity),
                9.5,
                C_QTY,
                y,
                false,
                INK,
            );
            pen.text_right(&money(item.unit_price_cents), 9.5, C_PRICE, y, false, INK);
            pen.text_right(
                &money(item.line_total_cents()),
                9.5,
                RIGHT - 2.0,
                y,
                false,
                INK,
            );
            y -= needed;
            pen.hline(MARGIN, RIGHT, y + 4.2, RULE, 0.5);
        }

        let totals_h = 34.0;
        if y - totals_h < TABLE_BOTTOM {
            pen = Self::new_page(&doc, &fonts, &mut pages);
            y = PAGE_H - MARGIN - 6.0;
        }
        y -= 3.0;
        let label_x = 150.0;
        let row = |pen: &PdfPen, label: &str, value: &str, y: &mut f32| {
            pen.text_right(label, 9.5, label_x, *y, false, MUTED);
            pen.text_right(value, 9.5, RIGHT - 2.0, *y, false, INK);
            *y -= 5.6;
        };
        row(&pen, "Subtotal", &money(inv.totals.subtotal_cents), &mut y);
        if inv.totals.discount_cents > 0 {
            row(
                &pen,
                "Discount",
                &format!("-{}", money(inv.totals.discount_cents)),
                &mut y,
            );
        }
        if inv.tax_rate > 0.0 || inv.totals.tax_cents != 0 {
            let label = format!(
                "{} ({}%)",
                t.settings.tax_label,
                Money::format_percent(inv.tax_rate)
            );
            row(&pen, &label, &money(inv.totals.tax_cents), &mut y);
        }
        y -= 1.5;
        pen.rect(110.0, y - 3.4, RIGHT, y + 6.0, accent);
        pen.text("TOTAL", 10.5, 114.0, y, true, (255, 255, 255));
        let total_label = if t.settings.currency_code.trim().is_empty() {
            money(inv.totals.total_cents)
        } else {
            format!(
                "{} {}",
                money(inv.totals.total_cents),
                t.settings.currency_code.trim()
            )
        };
        pen.text_right(&total_label, 11.5, RIGHT - 2.0, y, true, (255, 255, 255));
        y -= 14.0;

        let blocks = [
            ("NOTES", inv.notes.as_str()),
            ("PAYMENT DETAILS", t.footer.payment_instructions.as_str()),
            ("TERMS", t.footer.terms.as_str()),
        ];
        for (heading, body) in blocks.iter().filter(|(_, b)| !b.trim().is_empty()) {
            let lines: Vec<String> = body
                .lines()
                .flat_map(|l| PdfText::wrap(l, 9.0, PAGE_W - 2.0 * MARGIN, false))
                .collect();
            let needed = 6.0 + lines.len() as f32 * 4.4;
            if y - needed < TABLE_BOTTOM {
                pen = Self::new_page(&doc, &fonts, &mut pages);
                y = PAGE_H - MARGIN - 6.0;
            }
            pen.text(heading, 8.5, MARGIN, y, true, accent);
            y -= 5.0;
            for line in &lines {
                pen.text(line, 9.0, MARGIN, y, false, MUTED);
                y -= 4.4;
            }
            y -= 4.0;
        }

        let n = pages.len();
        for (i, layer) in pages.iter().enumerate() {
            let pen = PdfPen {
                layer: layer.clone(),
                fonts: &fonts,
            };
            pen.hline(MARGIN, RIGHT, 18.0, RULE, 0.5);
            if !t.footer.notes.trim().is_empty() {
                pen.text_center(&t.footer.notes, 9.0, PAGE_W / 2.0, 12.5, true, accent);
            }
            pen.text(
                &format!("{} {}", inv.invoice_no, Self::version_tag(inv)),
                7.5,
                MARGIN,
                7.0,
                false,
                MUTED,
            );
            pen.text_right(
                &format!("Page {} of {n}", i + 1),
                7.5,
                RIGHT,
                7.0,
                false,
                MUTED,
            );
        }

        doc.save_to_bytes().map_err(Self::pdf_err)
    }

    pub fn logo_size(px_w: u32, px_h: u32) -> (f32, f32) {
        let (w, h) = (px_w.max(1) as f32, px_h.max(1) as f32);
        let scale = (LOGO_MAX_W / w).min(LOGO_MAX_H / h);
        (w * scale, h * scale)
    }

    fn version_tag(inv: &InvoiceSnapshot) -> String {
        format!("v{}", inv.version)
    }

    fn new_page<'a>(
        doc: &PdfDocumentReference,
        fonts: &'a PdfFonts,
        pages: &mut Vec<PdfLayerReference>,
    ) -> PdfPen<'a> {
        let (p, l) = doc.add_page(Mm(PAGE_W), Mm(PAGE_H), "content");
        let layer = doc.get_page(p).get_layer(l);
        pages.push(layer.clone());
        PdfPen { layer, fonts }
    }

    fn pdf_err(e: impl std::fmt::Display) -> CoreError {
        CoreError::Pdf(e.to_string())
    }

    fn mix(a: (u8, u8, u8), b: (u8, u8, u8), t: f32) -> (u8, u8, u8) {
        let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
        (m(a.0, b.0), m(a.1, b.1), m(a.2, b.2))
    }
}
