use crate::models::{Biometrics, FileAccess, GoogleAccess, PublicDownloads, SystemFiles};
use std::path::{Path, PathBuf};

pub struct Platform {
    pub data_dir: PathBuf,
    pub files: FileAccess,
    pub mobile: bool,
    pub window_size: Option<(f32, f32)>,
    pub public_downloads: Option<PublicDownloads>,
    pub biometrics: Option<Biometrics>,
    pub system_files: Option<SystemFiles>,
    pub google: Option<GoogleAccess>,
}

impl Platform {
    #[cfg(feature = "desktop")]
    pub fn desktop() -> Self {
        let data_dir = std::env::var("OpenBill_DATA_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| {
                directories::ProjectDirs::from("com", "OpenBill", "OpenBill")
                    .map(|d| d.data_dir().to_path_buf())
                    .unwrap_or_else(|| PathBuf::from("OpenBill-data"))
            });
        Self {
            data_dir,
            files: FileAccess::Native,
            mobile: false,
            window_size: None,
            public_downloads: None,
            biometrics: None,
            system_files: None,
            google: None,
        }
    }

    pub fn export_folder(&self) -> Option<&Path> {
        match &self.files {
            FileAccess::Folder(dir) => Some(dir),
            #[cfg(feature = "desktop")]
            FileAccess::Native => None,
        }
    }
}
