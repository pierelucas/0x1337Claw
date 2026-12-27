//! Deep dreaming window — timezone-aware nightly window eligibility.
//!
//! IANA timezone support (Europe/Berlin default), 02:00-05:00 local window.
//! Handles DST gaps (spring forward) and repeated hours (autumn fall back).
//! Uses monotonic clock for idle/timeouts and wall clock for eligibility.

use chrono::{DateTime, TimeZone, Timelike, Utc};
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
    ///
    /// Handles DST gaps: when the wall clock time doesn't exist (spring forward),
    /// uses the first valid instant after the gap.
    fn next_window_start(&self, now: DateTime<Utc>) -> DateTime<Utc> {
        let local_now = now.with_timezone(&self.timezone);

        // Try today's window start, then tomorrow's
        for day_offset in 0..3 {
            let date = local_now.date_naive() + chrono::Duration::days(day_offset);
            let Some(wall_start) =
                date.and_hms_opt(self.window_start_hour, self.window_start_minute, 0)
            else {
                continue;
            };

            // Resolve the local wall-clock time to UTC, handling DST gaps
            let resolved = match self.timezone.from_local_datetime(&wall_start) {
                chrono::LocalResult::Single(dt) => Some(dt),
                chrono::LocalResult::Ambiguous(dt, _) => Some(dt), // Use first occurrence
                chrono::LocalResult::None => {
                    // DST gap — the wall clock time doesn't exist.
                    // Find the first valid instant after the gap by trying
                    // progressively later times.
                    let mut probe = wall_start;
                    let mut found = None;
                    for _ in 0..120 {
                        probe += chrono::Duration::minutes(1);
                        if let chrono::LocalResult::Single(dt) =
                            self.timezone.from_local_datetime(&probe)
                        {
                            found = Some(dt);
                            break;
                        }
                    }
                    found
                }
            };

            if let Some(local_dt) = resolved {
                let utc_dt = local_dt.with_timezone(&Utc);
                if utc_dt > now {
                    return utc_dt;
                }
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
        return Err(format!(
            "Invalid time format: {s} (expected zero-padded HH:MM)"
        ));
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

        if let (
            DeepWindowStatus::Inside { night_id: id1 },
            DeepWindowStatus::Inside { night_id: id2 },
        ) = (status1, status2)
        {
            assert_eq!(id1, id2, "Night ID should be stable within the same night");
        }
    }

    // ── DST Transition Tests ────────────────────────────────────────────────

    #[test]
    fn dst_spring_forward_gap() {
        // Europe/Berlin springs forward on last Sunday of March.
        // In 2026: March 29, 02:00 CET -> 03:00 CEST (02:00-02:59 doesn't exist)
        // A window at 02:00-05:00 should still work — 02:00 CET = 01:00 UTC
        let window = DeepWindow::new("Europe/Berlin", "02:00", "05:00", true).unwrap();

        // 2026-03-29 01:00 UTC = 02:00 CET (before spring forward)
        let before_gap = Utc.with_ymd_and_hms(2026, 3, 29, 0, 30, 0).unwrap();
        let status = window.check(before_gap);
        // 01:30 CET is before 02:00 window start — should be outside
        assert!(matches!(status, DeepWindowStatus::Outside { .. }));

        // 2026-03-29 01:30 UTC = 03:30 CEST (after spring forward, gap skipped)
        let after_gap = Utc.with_ymd_and_hms(2026, 3, 29, 1, 30, 0).unwrap();
        let status = window.check(after_gap);
        // 03:30 CEST is inside 02:00-05:00 window
        assert!(matches!(status, DeepWindowStatus::Inside { .. }));
    }

    #[test]
    fn dst_autumn_fall_back_repeated_hour() {
        // Europe/Berlin falls back on last Sunday of October.
        // In 2026: October 25, 03:00 CEST -> 02:00 CET (02:00-02:59 happens twice)
        // A window at 02:00-05:00 should have a stable night ID across both occurrences.
        let window = DeepWindow::new("Europe/Berlin", "02:00", "05:00", true).unwrap();

        // 2026-10-25 00:30 UTC = 02:30 CEST (first occurrence of 02:00-02:59)
        let first_occurrence = Utc.with_ymd_and_hms(2026, 10, 25, 0, 30, 0).unwrap();
        let status1 = window.check(first_occurrence);

        // 2026-10-25 01:30 UTC = 02:30 CET (second occurrence of 02:00-02:59)
        let second_occurrence = Utc.with_ymd_and_hms(2026, 10, 25, 1, 30, 0).unwrap();
        let status2 = window.check(second_occurrence);

        // Both should be inside the window
        assert!(matches!(status1, DeepWindowStatus::Inside { .. }));
        assert!(matches!(status2, DeepWindowStatus::Inside { .. }));

        // Both should share the same night ID (same local date)
        if let (
            DeepWindowStatus::Inside { night_id: id1 },
            DeepWindowStatus::Inside { night_id: id2 },
        ) = (status1, status2)
        {
            assert_eq!(id1, id2, "Repeated hour should share night ID");
        }
    }

    #[test]
    fn dst_midnight_crossing_with_dst() {
        // Test a midnight-crossing window during DST transition
        let window = DeepWindow::new("Europe/Berlin", "22:00", "02:00", true).unwrap();

        // Summer time (CEST): 22:00 CEST = 20:00 UTC
        let summer_evening = Utc.with_ymd_and_hms(2026, 6, 15, 20, 30, 0).unwrap();
        let status = window.check(summer_evening);
        assert!(matches!(status, DeepWindowStatus::Inside { .. }));

        // Winter time (CET): 22:00 CET = 21:00 UTC
        let winter_evening = Utc.with_ymd_and_hms(2026, 12, 15, 21, 30, 0).unwrap();
        let status = window.check(winter_evening);
        assert!(matches!(status, DeepWindowStatus::Inside { .. }));
    }

    #[test]
    fn next_window_start_after_dst_change() {
        let window = DeepWindow::new("Europe/Berlin", "02:00", "05:00", true).unwrap();

        // Day before spring forward (Saturday March 28, 2026)
        // 12:00 UTC = 13:00 CET — outside window
        let now = Utc.with_ymd_and_hms(2026, 3, 28, 12, 0, 0).unwrap();
        let status = window.check(now);

        if let DeepWindowStatus::Outside { next_start_utc } = status {
            // Next start should be around 01:00 UTC (02:00 CET) on March 29
            // But March 29 is DST change day, so 02:00 CET = 01:00 UTC
            let hours_until = (next_start_utc - now).num_hours();
            // Should be roughly 13 hours away (12:00 UTC -> 01:00 UTC next day)
            assert!(
                hours_until >= 12 && hours_until <= 14,
                "Next start should be ~13h away, got {hours_until}h"
            );
        } else {
            panic!("Expected Outside status");
        }
    }

    #[test]
    fn utc_timezone_no_dst() {
        // UTC has no DST — window should be consistent year-round
        let window = DeepWindow::new("UTC", "02:00", "05:00", true).unwrap();

        // Summer
        let summer = Utc.with_ymd_and_hms(2026, 6, 15, 3, 0, 0).unwrap();
        assert!(matches!(
            window.check(summer),
            DeepWindowStatus::Inside { .. }
        ));

        // Winter
        let winter = Utc.with_ymd_and_hms(2026, 12, 15, 3, 0, 0).unwrap();
        assert!(matches!(
            window.check(winter),
            DeepWindowStatus::Inside { .. }
        ));
    }
}
