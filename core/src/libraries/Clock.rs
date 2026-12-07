use chrono::NaiveDate;

use crate::libraries::{CoreError, Result};

pub struct Clock;

impl Clock {
    pub fn now_string() -> String {
        chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
    }

    pub fn today_string() -> String {
        chrono::Local::now().format("%Y-%m-%d").to_string()
    }

    pub fn unix_now() -> i64 {
        chrono::Utc::now().timestamp()
    }

    pub fn parse_date(s: &str, field: &str) -> Result<NaiveDate> {
        NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").or_else(|_| {
            CoreError::invalid(format!(
                "Enter the {} as a date like 2026-01-31.",
                field.to_lowercase()
            ))
        })
    }
}
