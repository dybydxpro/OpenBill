use std::io::Cursor;

use chrono::NaiveDate;
use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};

use crate::dto::Report;
use crate::libraries::{LogoImage, Money, PdfText};
use crate::models::{InvoiceTemplate, OrderItem, TemplateSettings, Totals};
use crate::services::ReportService;

#[test]
fn money_round_trip() {
    assert_eq!(Money::parse("1,234.56").unwrap(), 123456);
    assert_eq!(Money::parse("$ 12").unwrap(), 1200);
    assert_eq!(Money::parse("").unwrap(), 0);
    assert_eq!(Money::parse("0.105").unwrap(), 11);
    assert!(Money::parse("abc.def.").is_err());
    assert_eq!(Money::format_amount(123456789), "1,234,567.89");
    assert_eq!(Money::format_amount(5), "0.05");
    assert_eq!(Money::format(-1050, "$"), "-$ 10.50");
    assert_eq!(Money::format(1050, "Rs"), "Rs 10.50");
    assert_eq!(Money::format(1050, "₨"), "₨ 10.50");
    assert_eq!(Money::format(1050, ""), "10.50");
    assert_eq!(Money::format_quantity(2.0), "2");
    assert_eq!(Money::format_quantity(1.25), "1.25");
}

#[test]
fn xml_round_trip() {
    let mut t = InvoiceTemplate::default();
    t.business.address = "Line 1\nLine 2 & <co>".into();
    t.settings.default_tax_rate = 8.5;
    let xml = t.to_xml().unwrap();
    assert!(xml.contains("<invoice-template version=\"1\">"), "{xml}");
    let back = InvoiceTemplate::from_xml(&xml).unwrap();
    assert_eq!(back, t);
}

#[test]
fn minimal_xml_uses_defaults() {
    let xml = r#"<invoice-template><name>Mini</name><business><name>Shop</name></business></invoice-template>"#;
    let t = InvoiceTemplate::from_xml(xml).unwrap();
    assert_eq!(t.settings.invoice_prefix, "INV-");
    assert_eq!(t.business.phone, "");
}

#[test]
fn rejects_bad_documents() {
    assert!(InvoiceTemplate::from_xml("<foo/>").is_err());
    assert!(InvoiceTemplate::from_xml("not xml at all").is_err());
    let bad_color = InvoiceTemplate {
        settings: TemplateSettings {
            accent_color: "blue".into(),
            ..Default::default()
        },
        ..Default::default()
    };
    assert!(InvoiceTemplate::from_xml(&bad_color.to_xml().unwrap()).is_err());
}

#[test]
fn totals_apply_discount_before_tax() {
    let items = vec![
        OrderItem {
            description: "A".into(),
            quantity: 2.0,
            unit_price_cents: 1000,
            ..Default::default()
        },
        OrderItem {
            description: "B".into(),
            quantity: 0.5,
            unit_price_cents: 333,
            ..Default::default()
        },
    ];
    let t = Totals::compute(&items, 500, 10.0);
    assert_eq!(t.subtotal_cents, 2167);
    assert_eq!(t.discount_cents, 500);
    assert_eq!(t.tax_cents, 167);
    assert_eq!(t.total_cents, 1834);
}

#[test]
fn month_math() {
    let d = NaiveDate::from_ymd_opt(2026, 1, 15).unwrap();
    assert_eq!(
        ReportService::add_months(d, -1),
        NaiveDate::from_ymd_opt(2025, 12, 1).unwrap()
    );
    assert_eq!(
        ReportService::add_months(d, 12),
        NaiveDate::from_ymd_opt(2027, 1, 1).unwrap()
    );
}

#[test]
fn csv_escapes() {
    assert_eq!(Report::csv_field("A, \"B\""), "\"A, \"\"B\"\"\"");
}

fn sample_png(w: u32, h: u32) -> Vec<u8> {
    let img = RgbaImage::from_pixel(w, h, Rgba([200, 30, 30, 128]));
    let mut out = Vec::new();
    DynamicImage::ImageRgba8(img)
        .write_to(&mut Cursor::new(&mut out), ImageFormat::Png)
        .unwrap();
    out
}

#[test]
fn logo_shrinks_and_flattens() {
    let stored = LogoImage::from_file_bytes(&sample_png(960, 480)).unwrap();
    let px = LogoImage::decode(&stored).unwrap();
    assert_eq!((px.width, px.height), (480, 240));
    assert!(px.rgb[1] > 100);
}

#[test]
fn logo_rejects_non_images() {
    assert!(LogoImage::from_file_bytes(b"hello").is_err());
    assert!(LogoImage::decode("").is_none());
    assert!(LogoImage::decode("!!!").is_none());
}

#[test]
fn wraps_long_text() {
    let lines = PdfText::wrap(
        "the quick brown fox jumps over the lazy dog "
            .repeat(5)
            .as_str(),
        10.0,
        50.0,
        false,
    );
    assert!(lines.len() > 3);
    assert!(lines.iter().all(|l| PdfText::width(l, 10.0, false) <= 50.0));
}

#[test]
fn sanitizes_unsupported_chars() {
    assert_eq!(PdfText::sanitize("Café €5 ₹"), "Café €5 ?");
}
