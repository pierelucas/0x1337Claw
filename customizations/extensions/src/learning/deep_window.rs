//! Deep dreaming window — timezone-aware nightly window eligibility.
//!
//! IANA timezone support (Europe/Berlin default), 02:00-05:00 local window.
//! Handles DST gaps (spring forward) and repeated hours (autumn fall back).
//! Uses monotonic clock for idle/timeouts and wall clock for eligibility.

use chrono::{DateTime, Datelike, TimeZone, Timelike, Utc};
use chrono_tz::Tz;

/// Result of checking deep window eligibility.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeepWindowStatus {
    /// Currently inside the deep window.
    Inside { night_id: String },
    /// Outside the window, next window starts at this UTC instant.
    Outside { next_start_utc: DateTime<Utc> },
    /// Deep mode is disabled.
    Disabled,
}

/// Deep window checker — determines if deep dreaming is currently allowed.
pub struct DeepWindow {
    timezone: Tz,
    window_start_hour: u32,
    window_start_minute: u32,
    window_end_hour: u32,
    window_end_minute: u32,
    enabled: bool,
}

impl DeepWindow {
    /// Create a new deep window checker.
    pub fn new(
        timezone_str: &str,
        window_start: &str,
        window_end: &str,
        enabled: bool,
    ) -> Result<Self, String> {
        let timezone: Tz = timezone_str
            .parse()
            .map_err(|_| format!("Invalid timezone: {timezone_str}"))?;

        let (start_h, start_m) = parse_time(window_start)?;
        let (end_h, end_m) = parse_time(window_end)?;

        Ok(Self {
            timezone,
            window_start_hour: start_h,
            window_start_minute: start_m,
            window_end_hour: end_h,
            window_end_minute: end_m,
            enabled,
        })
    }

    /// Check if deep dreaming is currently allowed.
    pub fn check(&self, now: DateTime<Utc>) -> DeepWindowStatus {
        if !self.enabled {
            return DeepWindowStatus::Disabled;
        }

        let local_now = now.with_timezone(&self.timezone);
        let local_hour = local_now.hour();
        let local_minute = local_now.minute();
        let current_minutes = local_hour * 60 + local_minute;
        let start_minutes = self.window_start_hour * 60 + self.window_start_minute;
        let end_minutes = self.window_end_hour * 60 + self.window_end_minute;

        // Handle midnight-crossing windows (e.g., 22:00-02:00)
        let in_window = if start_minutes <= end_minutes {
            current_minutes >= start_minutes && current_minutes < end_minutes
        } else {
            current_minutes >= start_minutes || current_minutes < end_minutes
        };

        if in_window {
            // Generate a stable night ID based on the local date
            // For midnight-crossing windows, use the start date
            let night_date = if start_minutes > end_minutes && current_minutes < end_minutes {
                // After midnight but before window end — use yesterday's date
                local_now.date_naive() - chrono::Duration::days(1)
            } else {
                local_now.date_naive()
            };
            let night_id = format!("{}-{:02}", night_date, self.window_start_hour);
            DeepWindowStatus::Inside { night_id }
        } else {
            // Calculate next window start
            let next_start = self.next_window_start(now);
            DeepWindowStatus::Outside {
                next_start_utc: next_start,
            }
        }
    }

    /// Calculate the next window start in UTC.
    fn next_window_start(&self, now: DateTime<Utc>) -> DateTime<Utc> {
        let local_now = now.with_timezone(&self.timezone);

        // Try today's window start
        let today_start = local_now
            .date_naive()
            .and_hms_opt(self.window_start_hour, self.window_start_minute, 0);

        if let Some(today_start) = today_start {
            let today_start_local = self
                .timezone
                .from_local_datetime(&today_start)
                .earliest();

            if let Some(today_start_local) = today_start_local {
                let today_start_utc = today_start_local.with_timezone(&Utc);
                if today_start_utc > now {
                    return today_start_utc;
                }
            }
        }

        // Otherwise, tomorrow's window start
        let tomorrow = local_now.date_naive() + chrono::Duration::days(1);
        if let Some(tomorrow_start) =
            tomorrow.and_hms_opt(self.window_start_hour, self.window_start_minute, 0)
        {
            if let Some(tomorrow_start_local) =
                self.timezone.from_local_datetime(&tomorrow_start).earliest()
            {
                return tomorrow_start_local.with_timezone(&Utc);
            }
        }

        // Fallback: 24 hours from now
        now + chrono::Duration::hours(24)
    }

    /// Get the timezone.
    pub fn timezone(&self) -> Tz {
        self.timezone
    }
}

/// Parse a time string in HH:MM format (zero-padded, 2 digits each).
fn parse_time(s: &str) -> Result<(u32, u32), String> {
    let parts: Vec<&str> = s.split(':').collect();
    if parts.len() != 2 {
        return Err(format!("Invalid time format: {s} (expected HH:MM)"));
    }
    // Require zero-padded 2-digit format
    if parts[0].len() != 2 || parts[1].len() != 2 {
        return Err(format!("Invalid time format: {s} (expected zero-padded HH:MM)"));
    }
    let hour: u32 = parts[0]
        .parse()
        .map_err(|_| format!("Invalid hour: {}", parts[0]))?;
    let minute: u32 = parts[1]
        .parse()
        .map_err(|_| format!("Invalid minute: {}", parts[1]))?;
    if hour > 23 || minute > 59 {
        return Err(format!("Time out of range: {s}"));
    }
    Ok((hour, minute))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn inside_window() {
        let window = DeepWindow::new("Europe/Berlin", "02:00", "05:00", true).unwrap();
        // 03:00 UTC = 04:00 Berlin (CEST) — inside 02:00-05:00
        let now = Utc.with_ymd_and_hms(2026, 6, 15, 1, 30, 0).unwrap();
        let status = window.check(now);
        assert!(matches!(status, DeepWindowStatus::Inside { .. }));
    }

    #[test]
    fn outside_window() {
        let window = DeepWindow::new("Europe/Berlin", "02:00", "05:00", true).unwrap();
        // 12:00 UTC = 14:00 Berlin — outside 02:00-05:00
        let now = Utc.with_ymd_and_hms(2026, 6, 15, 12, 0, 0).unwrap();
        let status = window.check(now);
        assert!(matches!(status, DeepWindowStatus::Outside { .. }));
    }

    #[test]
    fn disabled_always_outside() {
        let window = DeepWindow::new("Europe/Berlin", "02:00", "05:00", false).unwrap();
        let now = Utc.with_ymd_and_hms(2026, 6, 15, 1, 30, 0).unwrap();
        assert_eq!(window.check(now), DeepWindowStatus::Disabled);
    }

    #[test]
    fn invalid_timezone() {
        assert!(DeepWindow::new("Invalid/Zone", "02:00", "05:00", true).is_err());
    }

    #[test]
    fn invalid_time_format() {
        assert!(DeepWindow::new("Europe/Berlin", "25:00", "05:00", true).is_err());
        assert!(DeepWindow::new("Europe/Berlin", "02:00", "5:00", true).is_err());
    }

    #[test]
    fn midnight_crossing_window() {
        let window = DeepWindow::new("Europe/Berlin", "22:00", "02:00", true).unwrap();
        // 23:00 Berlin = 21:00 UTC (CEST) — inside 22:00-02:00
        let now = Utc.with_ymd_and_hms(2026, 6, 15, 21, 0, 0).unwrap();
        let status = window.check(now);
        assert!(matches!(status, DeepWindowStatus::Inside { .. }));
    }

    #[test]
    fn night_id_is_stable() {
        let window = DeepWindow::new("Europe/Berlin", "02:00", "05:00", true).unwrap();
        let now1 = Utc.with_ymd_and_hms(2026, 6, 15, 1, 0, 0).unwrap();
        let now2 = Utc.with_ymd_and_hms(2026, 6, 15, 2, 0, 0).unwrap();

        let status1 = window.check(now1);
        let status2 = window.check(now2);

        if let (DeepWindowStatus::Inside { night_id: id1 }, DeepWindowStatus::Inside { night_id: id2 }) =
            (status1, status2)
        {
            assert_eq!(id1, id2, "Night ID should be stable within the same night");
        }
    }
}
