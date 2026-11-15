use chrono::{Duration, NaiveDateTime, NaiveTime, Utc};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use url::Url;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Event {
    pub title: String,
    pub starts_at: NaiveDateTime,
    pub ends_at: Option<NaiveDateTime>,
    pub timezone: Tz,
    pub city: Option<String>,
    pub description: Option<String>,
    pub url: Url,
}


impl Event {
    pub fn has_started(&self) -> bool {
        let now = Utc::now()
            .with_timezone(&self.timezone)
            .naive_local();

        now >= self.starts_at
    }
    pub fn has_ended(&self) -> bool {
        let now = Utc::now()
            .with_timezone(&self.timezone)
            .naive_local();

        let end = self.ends_at.unwrap_or_else(||{
            (self.starts_at.date() + Duration::days(1))
                .and_time(NaiveTime::MIN)
        });

        now >= end
    }
    pub fn is_ongoing(&self) -> bool {
        self.has_started() && !self.has_ended()
    }
    pub fn starts_in(&self) -> Option<Duration> {
        let now = Utc::now()
            .with_timezone(&self.timezone)
            .naive_local();

        (self.starts_at > now).then(|| self.starts_at - now)
    }
    pub fn duration(&self) -> Option<Duration> {
        let end = self.ends_at?;

        (end > self.starts_at).then_some(end - self.starts_at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Duration, NaiveDate, Utc};
    use chrono_tz::America::New_York;
    use url::Url;

    fn make_event(starts_at: NaiveDateTime, ends_at: Option<NaiveDateTime>) -> Event {
        Event {
            title: "Test event".to_string(),
            starts_at,
            ends_at,
            timezone: New_York,
            city: Some("New York".to_string()),
            description: None,
            url: Url::parse("https://example.com/event").unwrap(),
        }
    }

    fn now_new_york() -> NaiveDateTime {
        Utc::now().with_timezone(&New_York).naive_local()
    }

    #[test]
    fn future_event_has_not_started() {
        let event = make_event(now_new_york() + Duration::days(1), None);

        assert!(!event.has_started());
    }

    #[test]
    fn past_event_has_started() {
        let event = make_event(now_new_york() - Duration::days(1), None);

        assert!(event.has_started());
    }

    #[test]
    fn event_with_past_end_has_ended() {
        let now = now_new_york();
        let event = make_event(
            now - Duration::days(2),
            Some(now - Duration::days(1)),
        );

        assert!(event.has_ended());
    }

    #[test]
    fn event_without_end_ends_at_midnight_after_start_date() {
        let now = now_new_york();
        let yesterday = now.date() - Duration::days(1);

        let starts_at = yesterday.and_hms_opt(10, 0, 0).unwrap();
        let event = make_event(starts_at, None);

        assert!(event.has_ended());
    }

    #[test]
    fn currently_running_event_is_ongoing() {
        let now = now_new_york();
        let event = make_event(
            now - Duration::hours(1),
            Some(now + Duration::hours(1)),
        );

        assert!(event.is_ongoing());
    }

    #[test]
    fn future_event_is_not_ongoing() {
        let event = make_event(now_new_york() + Duration::days(1), None);

        assert!(!event.is_ongoing());
    }

    #[test]
    fn duration_returns_difference_between_start_and_end() {
        let starts_at = NaiveDate::parse_from_str("2026-11-20", "%Y-%m-%d")
            .unwrap()
            .and_hms_opt(11, 0, 0)
            .unwrap();
        let ends_at = starts_at + Duration::hours(3);

        let event = make_event(starts_at, Some(ends_at));

        assert_eq!(event.duration(), Some(Duration::hours(3)));
    }

    #[test]
    fn duration_is_none_when_end_is_missing() {
        let starts_at = NaiveDate::parse_from_str("2026-11-20", "%Y-%m-%d")
            .unwrap()
            .and_hms_opt(11, 0, 0)
            .unwrap();
        let event = make_event(starts_at, None);

        assert_eq!(event.duration(), None);
    }
}
