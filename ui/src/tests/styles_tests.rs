use crate::views::STYLES;

#[test]
fn embedded_stylesheet_is_compiled_tailwind() {
    assert!(
        !STYLES.trim().is_empty(),
        "ui/assets/tailwind.out.css is empty: run `npm run css` in ui/"
    );
    assert!(
        !STYLES.contains("@import \"tailwindcss\""),
        "tailwind.out.css holds the uncompiled source: run `npm run css` in ui/"
    );
    for needle in [".glass", ".backdrop", ".ob-input", "--ob-bg:", ".bg-primary"] {
        assert!(STYLES.contains(needle), "compiled stylesheet lacks {needle}");
    }
}
