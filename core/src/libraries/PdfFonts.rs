use printpdf::IndirectFontRef;

pub(crate) struct PdfFonts {
    pub(crate) regular: IndirectFontRef,
    pub(crate) bold: IndirectFontRef,
}
