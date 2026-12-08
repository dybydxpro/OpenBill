use chrono::{Months, NaiveDateTime, TimeDelta};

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

    pub fn is_due(self, last: Option<NaiveDateTime>, now: NaiveDateTime) -> bool {
        if self == Frequency::Off {
            return false;
        }
        match last {
            None => true,
            Some(last) if last > now + TimeDelta::minutes(1) => true,
            Some(last) => self.next_after(last).is_some_and(|next| next <= now),
        }
    }
}
