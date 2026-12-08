use app_core::CoreError;
use app_core::libraries::{BackupRotation, BackupSnapshot, DriveClient};
use app_core::models::{BackupKey, BackupTarget};
use app_core::services::BackupService;
use std::path::PathBuf;

pub(crate) struct BackupJob {
    pub(crate) snapshot: BackupSnapshot,
    pub(crate) key: Option<BackupKey>,
    pub(crate) targets: Vec<BackupTarget>,
    pub(crate) folder: PathBuf,
    pub(crate) keep: u32,
    pub(crate) name: String,
}

impl BackupJob {
    pub(crate) fn run(
        self,
        drive: Option<app_core::Result<DriveClient>>,
    ) -> Vec<(BackupTarget, Result<(), String>)> {
        let bytes = match self.snapshot.seal(self.key.as_ref()) {
            Ok(b) => b,
            Err(e) => {
                return self
                    .targets
                    .iter()
                    .map(|t| (*t, Err(e.to_string())))
                    .collect();
            }
        };
        self.targets
            .iter()
            .map(|t| {
                let result = match t {
                    BackupTarget::Folder => (|| -> app_core::Result<()> {
                        std::fs::create_dir_all(&self.folder)?;
                        BackupService::write_atomic(&self.folder.join(&self.name), &bytes)?;
                        BackupRotation::prune_folder(&self.folder, self.keep)?;
                        Ok(())
                    })(),
                    BackupTarget::Drive => match &drive {
                        Some(Ok(d)) => (|| -> app_core::Result<()> {
                            let folder = d.backup_folder()?;
                            d.upload(&folder, &self.name, &bytes)?;
                            d.prune(&folder, self.keep)?;
                            Ok(())
                        })(),
                        Some(Err(e)) => Err(CoreError::Network(e.to_string())),
                        None => Err(CoreError::Network("Google Drive isn't connected.".into())),
                    },
                };
                (*t, result.map_err(|e| e.to_string()))
            })
            .collect()
    }
}
