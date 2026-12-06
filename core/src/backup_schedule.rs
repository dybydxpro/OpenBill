//! Automatic backups: how often, where to, and how many to keep.
//!
//! Data only changes while the app is open, so the app checks for due backups
//! while it runs (and right after it starts) instead of installing an OS task.
//! Each destination ([`Target`]) keeps its own history, so a Drive upload that
//! fails offline is retried without writing another local copy. Everything here
//! is stored as device settings: each device has its own schedule.

use chrono::{Months, NaiveDateTime, TimeDelta};
use rusqlite::Connection;
use std::path::Path;

use crate::backup_service::FILE_EXTENSION;
use crate::db::{get_setting, set_setting};
use crate::error::Result;

/// Name prefix of automatic backups. Pruning only ever touches these.
pub const AUTO_PREFIX: &str = "OpenBill-auto-";
pub const DEFAULT_KEEP: u32 = 10;
const TIME_FORMAT: &str = "%Y-%m-%d %H:%M:%S";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Frequency {
    #[default]
    Off,
    Hourly,
    Every6Hours,
    Daily,
    Weekly,
    Monthly,
}

impl Frequency {
    pub const ALL: [Frequency; 6] = [
        Frequency::Off,
        Frequency::Hourly,
        Frequency::Every6Hours,
        Frequency::Daily,
        Frequency::Weekly,
        Frequency::Monthly,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Frequency::Off => "off",
            Frequency::Hourly => "hourly",
            Frequency::Every6Hours => "6h",
            Frequency::Daily => "daily",
            Frequency::Weekly => "weekly",
            Frequency::Monthly => "monthly",
        }
    }

    pub fn from_key(key: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|f| f.key() == key)
            .unwrap_or_default()
    }

    pub fn label(self) -> &'static str {
        match self {
            Frequency::Off => "Off",
            Frequency::Hourly => "Hourly",
            Frequency::Every6Hours => "Every 6 hours",
            Frequency::Daily => "Daily",
            Frequency::Weekly => "Weekly",
            Frequency::Monthly => "Monthly",
        }
    }

    /// When the next backup is due after one made at `last`.
    pub fn next_after(self, last: NaiveDateTime) -> Option<NaiveDateTime> {
        match self {
            Frequency::Off => None,
            Frequency::Hourly => Some(last + TimeDelta::hours(1)),
            Frequency::Every6Hours => Some(last + TimeDelta::hours(6)),
            Frequency::Daily => Some(last + TimeDelta::days(1)),
            Frequency::Weekly => Some(last + TimeDelta::weeks(1)),
            Frequency::Monthly => last.checked_add_months(Months::new(1)),
        }
    }
}

/// True when a backup last made at `last` (never: `None`) is due at `now`.
pub fn is_due(freq: Frequency, last: Option<NaiveDateTime>, now: NaiveDateTime) -> bool {
    if freq == Frequency::Off {
        return false;
    }
    match last {
        None => true,
        // The clock was moved back: start over rather than wait for it.
        Some(last) if last > now + TimeDelta::minutes(1) => true,
        Some(last) => freq.next_after(last).is_some_and(|next| next <= now),
    }
}

/// This device's automatic backup settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Schedule {
    pub frequency: Frequency,
    /// Save a copy into `folder`.
    pub to_folder: bool,
    pub folder: String,
    /// Upload a copy to Google Drive.
    pub to_drive: bool,
    /// Automatic backups kept in each place; older ones are deleted.
    pub keep: u32,
}

impl Default for Schedule {
    fn default() -> Self {
        Self {
            frequency: Frequency::Off,
            to_folder: false,
            folder: String::new(),
            to_drive: false,
            keep: DEFAULT_KEEP,
        }
    }
}

const FREQUENCY: &str = "device.schedule.frequency";
const TO_FOLDER: &str = "device.schedule.to_folder";
const FOLDER: &str = "device.schedule.folder";
const TO_DRIVE: &str = "device.schedule.to_drive";
const KEEP: &str = "device.schedule.keep";

pub fn load(conn: &Connection) -> Result<Schedule> {
    let flag = |key| -> Result<bool> { Ok(get_setting(conn, key)?.as_deref() == Some("1")) };
    Ok(Schedule {
        frequency: Frequency::from_key(&get_setting(conn, FREQUENCY)?.unwrap_or_default()),
        to_folder: flag(TO_FOLDER)?,
        folder: get_setting(conn, FOLDER)?.unwrap_or_default(),
        to_drive: flag(TO_DRIVE)?,
        keep: get_setting(conn, KEEP)?
            .and_then(|k| k.parse().ok())
            .filter(|k| *k > 0)
            .unwrap_or(DEFAULT_KEEP),
    })
}

pub fn save(conn: &Connection, s: &Schedule) -> Result<()> {
    let tx = conn.unchecked_transaction()?;
    let flag = |on: bool| if on { "1" } else { "0" };
    set_setting(&tx, FREQUENCY, s.frequency.key())?;
    set_setting(&tx, TO_FOLDER, flag(s.to_folder))?;
    set_setting(&tx, FOLDER, &s.folder)?;
    set_setting(&tx, TO_DRIVE, flag(s.to_drive))?;
    set_setting(&tx, KEEP, &s.keep.max(1).to_string())?;
    tx.commit()?;
    Ok(())
}

/// A place automatic backups go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Folder,
    Drive,
}

impl Target {
    fn key(self, field: &str) -> String {
        let name = match self {
            Target::Folder => "folder",
            Target::Drive => "drive",
        };
        format!("device.schedule.{name}.{field}")
    }
}

/// History of one destination.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TargetState {
    /// When the last automatic backup succeeded (`YYYY-MM-DD HH:MM:SS`).
    pub last_run: Option<String>,
    /// [`crate::backup_service::Snapshot::content_hash`] of that backup.
    pub last_hash: Option<String>,
    /// Why the latest attempt failed; cleared by a success.
    pub last_error: Option<String>,
}

pub fn target_state(conn: &Connection, target: Target) -> Result<TargetState> {
    Ok(TargetState {
        last_run: get_setting(conn, &target.key("last"))?,
        last_hash: get_setting(conn, &target.key("hash"))?,
        last_error: get_setting(conn, &target.key("error"))?.filter(|e| !e.is_empty()),
    })
}

pub fn record_success(conn: &Connection, target: Target, at: &str, hash: &str) -> Result<()> {
    set_setting(conn, &target.key("last"), at)?;
    set_setting(conn, &target.key("hash"), hash)?;
    set_setting(conn, &target.key("error"), "")
}

pub fn record_failure(conn: &Connection, target: Target, message: &str) -> Result<()> {
    set_setting(conn, &target.key("error"), message)
}

/// Destinations whose automatic backup is due at `now`.
pub fn due_targets(conn: &Connection, now: NaiveDateTime) -> Result<Vec<Target>> {
    let s = load(conn)?;
    let mut due = Vec::new();
    for (target, on) in [
        (Target::Folder, s.to_folder && !s.folder.trim().is_empty()),
        (Target::Drive, s.to_drive),
    ] {
        let last = target_state(conn, target)?
            .last_run
            .and_then(|t| NaiveDateTime::parse_from_str(&t, TIME_FORMAT).ok());
        if on && is_due(s.frequency, last, now) {
            due.push(target);
        }
    }
    Ok(due)
}

/// File name of an automatic backup made at `at`. Names sort by time.
pub fn auto_file_name(at: NaiveDateTime) -> String {
    format!("{AUTO_PREFIX}{}.{FILE_EXTENSION}", at.format("%Y-%m-%d_%H%M%S"))
}

fn is_auto_name(name: &str) -> bool {
    name.starts_with(AUTO_PREFIX) && name.ends_with(&format!(".{FILE_EXTENSION}"))
}

/// Automatic backups among `names` beyond the newest `keep`, newest first.
/// Other files (manual backups included) are never listed.
pub fn to_prune(names: &[String], keep: u32) -> Vec<String> {
    let mut auto: Vec<&String> = names.iter().filter(|n| is_auto_name(n)).collect();
    auto.sort_unstable_by(|a, b| b.cmp(a));
    auto.into_iter()
        .skip(keep.max(1) as usize)
        .cloned()
        .collect()
}

/// Deletes automatic backups in `dir` beyond the newest `keep`. Returns how
/// many were deleted.
pub fn prune_folder(dir: &Path, keep: u32) -> Result<usize> {
    let names: Vec<String> = std::fs::read_dir(dir)?
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    let gone = to_prune(&names, keep);
    for name in &gone {
        std::fs::remove_file(dir.join(name))?;
    }
    Ok(gone.len())
}
