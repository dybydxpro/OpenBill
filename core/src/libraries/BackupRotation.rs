use chrono::NaiveDateTime;
use std::path::Path;

use crate::libraries::{BackupArchive, Result};

pub struct BackupRotation;

impl BackupRotation {
    pub const AUTO_PREFIX: &'static str = "OpenBill-auto-";

    pub fn auto_file_name(at: NaiveDateTime) -> String {
        format!(
            "{}{}.{}",
            Self::AUTO_PREFIX,
            at.format("%Y-%m-%d_%H%M%S"),
            BackupArchive::FILE_EXTENSION
        )
    }

    pub fn is_auto_name(name: &str) -> bool {
        name.starts_with(Self::AUTO_PREFIX)
            && name.ends_with(&format!(".{}", BackupArchive::FILE_EXTENSION))
    }

    pub fn to_prune(names: &[String], keep: u32) -> Vec<String> {
        let mut auto: Vec<&String> = names.iter().filter(|n| Self::is_auto_name(n)).collect();
        auto.sort_unstable_by(|a, b| b.cmp(a));
        auto.into_iter()
            .skip(keep.max(1) as usize)
            .cloned()
            .collect()
    }

    pub fn prune_folder(dir: &Path, keep: u32) -> Result<usize> {
        let names: Vec<String> = std::fs::read_dir(dir)?
            .filter_map(|e| e.ok())
            .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
            .map(|e| e.file_name().to_string_lossy().to_string())
            .collect();
        let gone = Self::to_prune(&names, keep);
        for name in &gone {
            std::fs::remove_file(dir.join(name))?;
        }
        Ok(gone.len())
    }
}
