use chrono::NaiveDateTime;
use rusqlite::Connection;

use crate::libraries::Result;
use crate::models::{BackupTarget, BackupTargetState, Schedule};
use crate::repositories::ScheduleRepository;

pub struct BackupScheduleService<'a> {
    schedules: ScheduleRepository<'a>,
}

impl<'a> BackupScheduleService<'a> {
    const TIME_FORMAT: &'static str = "%Y-%m-%d %H:%M:%S";

    pub fn new(conn: &'a Connection) -> Self {
        Self {
            schedules: ScheduleRepository::new(conn),
        }
    }

    pub fn load(&self) -> Result<Schedule> {
        self.schedules.load()
    }

    pub fn save(&self, schedule: &Schedule) -> Result<()> {
        self.schedules.save(schedule)
    }

    pub fn target_state(&self, target: BackupTarget) -> Result<BackupTargetState> {
        self.schedules.target_state(target)
    }

    pub fn record_success(&self, target: BackupTarget, at: &str, hash: &str) -> Result<()> {
        self.schedules.record_success(target, at, hash)
    }

    pub fn record_failure(&self, target: BackupTarget, message: &str) -> Result<()> {
        self.schedules.record_failure(target, message)
    }

    pub fn due_targets(&self, now: NaiveDateTime) -> Result<Vec<BackupTarget>> {
        let s = self.load()?;
        let mut due = Vec::new();
        for (target, on) in [
            (
                BackupTarget::Folder,
                s.to_folder && !s.folder.trim().is_empty(),
            ),
            (BackupTarget::Drive, s.to_drive),
        ] {
            let last = self
                .target_state(target)?
                .last_run
                .and_then(|t| NaiveDateTime::parse_from_str(&t, Self::TIME_FORMAT).ok());
            if on && s.frequency.is_due(last, now) {
                due.push(target);
            }
        }
        Ok(due)
    }
}
