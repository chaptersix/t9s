//! The time and time zone used for display. Unit tests get a fixed instant in
//! UTC, so that snapshots don't depend on when or where they run.

use chrono::{DateTime, Utc};

#[cfg(not(test))]
pub fn now() -> DateTime<Utc> {
    Utc::now()
}

#[cfg(not(test))]
pub fn local(dt: DateTime<Utc>) -> DateTime<chrono::Local> {
    dt.with_timezone(&chrono::Local)
}

#[cfg(test)]
pub fn now() -> DateTime<Utc> {
    use chrono::TimeZone;
    Utc.with_ymd_and_hms(2026, 1, 15, 12, 0, 0).unwrap()
}

#[cfg(test)]
pub fn local(dt: DateTime<Utc>) -> DateTime<Utc> {
    dt
}
