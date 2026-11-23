use jiff::{Span, Timestamp, civil::DateTime};
use serde::{Deserialize, Serialize};
use url::Url;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Event {
    pub title: String,
    pub starts_at: DateTime,
    pub ends_at: Option<DateTime>,

    pub timezone: String,
    pub city: Option<String>,
    pub description: Option<String>,
    pub url: Url,
}

impl Event {
    fn now_local(&self) -> anyhow::Result<DateTime> {
        Ok(Timestamp::now().in_tz(&self.timezone)?.datetime())
    }

    fn effective_end(&self) -> anyhow::Result<DateTime> {
        match self.ends_at {
            Some(end) => Ok(end),
            None => {
                let next_day = self.starts_at.date().checked_add(Span::new().days(1))?;

                Ok(next_day.at(0, 0, 0, 0))
            }
        }
    }

    pub fn has_started(&self) -> anyhow::Result<bool> {
        Ok(self.now_local()? >= self.starts_at)
    }

    pub fn has_ended(&self) -> anyhow::Result<bool> {
        Ok(self.now_local()? >= self.effective_end()?)
    }

    pub fn is_ongoing(&self) -> anyhow::Result<bool> {
        let now = self.now_local()?;
        Ok(now >= self.starts_at && now < self.effective_end()?)
    }

    pub fn starts_in(&self) -> anyhow::Result<Option<Span>> {
        let now = self.now_local()?;

        Ok((self.starts_at > now).then(|| self.starts_at - now))
    }

    pub fn duration(&self) -> Option<Span> {
        let end = self.ends_at?;
        (end > self.starts_at).then(|| end - self.starts_at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::{
        Span, Timestamp,
        civil::{Date, DateTime},
    };
    use url::Url;

    fn make_event(starts_at: DateTime, ends_at: Option<DateTime>) -> Event {
        Event {
            title: "Test event".to_string(),
            starts_at,
            ends_at,
            timezone: "America/New_York".to_string(),
            city: Some("New York".to_string()),
            description: None,
            url: Url::parse("https://example.com/event").unwrap(),
        }
    }

    fn now_new_york() -> DateTime {
        Timestamp::now()
            .in_tz("America/New_York")
            .unwrap()
            .datetime()
    }

    fn add(datetime: DateTime, span: Span) -> DateTime {
        datetime.checked_add(span).unwrap()
    }

    #[test]
    fn future_event_has_not_started() {
        let starts_at = add(now_new_york(), Span::new().days(1));
        let event = make_event(starts_at, None);

        assert!(!event.has_started().unwrap());
    }

    #[test]
    fn past_event_has_started() {
        let starts_at = add(now_new_york(), Span::new().days(-1));
        let event = make_event(starts_at, None);

        assert!(event.has_started().unwrap());
    }

    #[test]
    fn event_with_past_end_has_ended() {
        let now = now_new_york();
        let starts_at = add(now, Span::new().days(-2));
        let ends_at = add(now, Span::new().days(-1));
        let event = make_event(starts_at, Some(ends_at));

        assert!(event.has_ended().unwrap());
    }

    #[test]
    fn event_without_end_ends_at_midnight_after_start_date() {
        let yesterday = now_new_york()
            .date()
            .checked_add(Span::new().days(-1))
            .unwrap();
        let starts_at = yesterday.at(10, 0, 0, 0);
        let event = make_event(starts_at, None);

        assert!(event.has_ended().unwrap());
    }

    #[test]
    fn currently_running_event_is_ongoing() {
        let now = now_new_york();
        let starts_at = add(now, Span::new().hours(-1));
        let ends_at = add(now, Span::new().hours(1));
        let event = make_event(starts_at, Some(ends_at));

        assert!(event.is_ongoing().unwrap());
    }

    #[test]
    fn future_event_is_not_ongoing() {
        let starts_at = add(now_new_york(), Span::new().days(1));
        let event = make_event(starts_at, None);

        assert!(!event.is_ongoing().unwrap());
    }

    #[test]
    fn duration_returns_difference_between_start_and_end() {
        let starts_at = Date::new(2026, 11, 20).unwrap().at(11, 0, 0, 0);
        let ends_at = add(starts_at, Span::new().hours(3));
        let event = make_event(starts_at, Some(ends_at));

        let duration = event.duration().expect("duration should be present");
        assert_eq!(duration.get_hours(), 3);
    }

    #[test]
    fn duration_is_none_when_end_is_missing() {
        let starts_at = Date::new(2026, 11, 20).unwrap().at(11, 0, 0, 0);
        let event = make_event(starts_at, None);

        assert!(event.duration().is_none());
    }
}
