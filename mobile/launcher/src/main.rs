fn main() -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(target_os = "android")]
    {
        OpenBill::android_main();
        return Ok(());
    }

    #[cfg(target_os = "ios")]
    {
        let home = std::path::PathBuf::from(std::env::var("HOME")?);
        let data_dir = home.join("Library/Application Support/OpenBill");
        let export_dir = home.join("Documents/OpenBill");
        return OpenBill::run(data_dir, export_dir, None, None, None, None, None);
    }

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        let data_dir = std::env::var("OpenBill_DATA_DIR")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|_| std::path::PathBuf::from("mobile-preview-data"));
        let export_dir = data_dir.join("exports");
        OpenBill::run(
            data_dir,
            export_dir,
            Some((390.0, 844.0)),
            None,
            None,
            None,
            None,
        )
    }
}
