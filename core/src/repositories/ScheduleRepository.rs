use rusqlite::Connection;

use crate::libraries::Result;
use crate::models::{BackupTarget, BackupTargetState, Frequency, Schedule};
use crate::repositories::SettingRepository;

pub(crate) struct ScheduleRepository<'a> {
    conn: &'a Connection,
}

impl<'a> ScheduleRepository<'a> {
    const FREQUENCY: &'static str = "device.schedule.frequency";
    const TO_FOLDER: &'static str = "device.schedule.to_folder";
    const FOLDER: &'static str = "device.schedule.folder";
    const TO_DRIVE: &'static str = "device.schedule.to_drive";
    const KEEP: &'static str = "device.schedule.keep";

    pub(crate) fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    pub(crate) fn load(&self) -> Result<Schedule> {
        let settings = SettingRepository::new(self.conn);
        let flag = |key| -> Result<bool> { Ok(settings.get(key)?.as_deref() == Some("1")) };
        Ok(Schedule {
            frequency: Frequency::from_key(&settings.get(Self::FREQUENCY)?.unwrap_or_default()),
            to_folder: flag(Self::TO_FOLDER)?,
            folder: settings.get(Self::FOLDER)?.unwrap_or_default(),
            to_drive: flag(Self::TO_DRIVE)?,
            keep: settings
                .get(Self::KEEP)?
                .and_then(|k| k.parse().ok())
                .filter(|k| *k > 0)
                .unwrap_or(Schedule::DEFAULT_KEEP),
        })
    }

    pub(crate) fn save(&self, s: &Schedule) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        let settings = SettingRepository::new(&tx);
        let flag = |on: bool| if on { "1" } else { "0" };
        settings.set(Self::FREQUENCY, s.frequency.key())?;
        settings.set(Self::TO_FOLDER, flag(s.to_folder))?;
        settings.set(Self::FOLDER, &s.folder)?;
        settings.set(Self::TO_DRIVE, flag(s.to_drive))?;
        settings.set(Self::KEEP, &s.keep.max(1).to_string())?;
        tx.commit()?;
        Ok(())
    }

    pub(crate) fn target_state(&self, target: BackupTarget) -> Result<BackupTargetState> {
        let settings = SettingRepository::new(self.conn);
        Ok(BackupTargetState {
            last_run: settings.get(&target.setting_key("last"))?,
            last_hash: settings.get(&target.setting_key("hash"))?,
            last_error: settings
                .get(&target.setting_key("error"))?
                .filter(|e| !e.is_empty()),
        })
    }

    pub(crate) fn record_success(&self, target: BackupTarget, at: &str, hash: &str) -> Result<()> {
        let settings = SettingRepository::new(self.conn);
        settings.set(&target.setting_key("last"), at)?;
        settings.set(&target.setting_key("hash"), hash)?;
        settings.set(&target.setting_key("error"), "")
    }

    pub(crate) fn record_failure(&self, target: BackupTarget, message: &str) -> Result<()> {
        SettingRepository::new(self.conn).set(&target.setting_key("error"), message)
    }
}
