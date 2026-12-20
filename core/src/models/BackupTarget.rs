#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackupTarget {
    Folder,
    Drive,
}

impl BackupTarget {
    pub(crate) fn setting_key(self, field: &str) -> String {
        let name = match self {
            BackupTarget::Folder => "folder",
            BackupTarget::Drive => "drive",
        };
        format!("device.schedule.{name}.{field}")
    }
}
