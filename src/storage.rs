use std::collections::HashMap;

use sqlx::{AnyPool, Row};
use uuid::Uuid;

use url::Url;

pub struct Storage {
    pool: AnyPool,
}

impl Storage {
    pub async fn new(database_url: &str) -> anyhow::Result<Self> {
        sqlx::any::install_default_drivers();

        let pool = AnyPool::connect(database_url).await?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS events (
                id          TEXT PRIMARY KEY,
                title       TEXT NOT NULL,
                starts_at   BIGINT NOT NULL,
                ends_at     BIGINT,
                timezone    TEXT NOT NULL,
                city        TEXT,
                description TEXT,
                url         TEXT NOT NULL UNIQUE
            )
            "#,
        )
        .execute(&pool)
        .await?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS event_tags (
                event_id TEXT NOT NULL REFERENCES events(id),
                tag      TEXT NOT NULL,
                PRIMARY KEY (event_id, tag)
            )
            "#,
        )
        .execute(&pool)
        .await?;

        Ok(Self { pool })
    }

    pub async fn add_events_by_tag(
        &self,
        events_by_tag: &HashMap<String, Vec<crate::event::Event>>,
    ) -> anyhow::Result<()> {
        for (tag, events) in events_by_tag {
            for event in events {
                self.add_event(event, std::slice::from_ref(tag)).await?;
            }
        }

        Ok(())
    }

    pub async fn add_event(
        &self,
        event: &crate::event::Event,
        tags: &[String],
    ) -> anyhow::Result<String> {
        let new_id = Uuid::new_v4().to_string();
        let starts_at = datetime_to_unix(&event.starts_at, &event.timezone)?;
        let ends_at = event
            .ends_at
            .as_ref()
            .map(|dt| datetime_to_unix(dt, &event.timezone))
            .transpose()?;
        let url = event.url.as_str();

        let mut tx = self.pool.begin().await?;

        sqlx::query(
            r#"
            INSERT INTO events
                (id, title, starts_at, ends_at, timezone, city, description, url)
            VALUES
                ($1, $2, $3, $4, $5, $6, $7, $8)
            ON CONFLICT (url) DO NOTHING
            "#,
        )
        .bind(&new_id)
        .bind(&event.title)
        .bind(starts_at)
        .bind(ends_at)
        .bind(&event.timezone)
        .bind(&event.city)
        .bind(&event.description)
        .bind(url)
        .execute(&mut *tx)
        .await?;

        let event_id: String = sqlx::query_scalar("SELECT id FROM events WHERE url = $1")
            .bind(url)
            .fetch_one(&mut *tx)
            .await?;

        for tag in tags {
            sqlx::query(
                r#"
                INSERT INTO event_tags (event_id, tag)
                VALUES ($1, $2)
                ON CONFLICT (event_id, tag) DO NOTHING
                "#,
            )
            .bind(&event_id)
            .bind(tag)
            .execute(&mut *tx)
            .await?;
        }

        tx.commit().await?;
        Ok(event_id)
    }

    pub async fn find_by_tag(
        &self,
        tag: &str,
        limit: usize,
    ) -> anyhow::Result<Vec<crate::event::Event>> {
        let rows = sqlx::query(
            r#"
            SELECT e.title, e.starts_at, e.ends_at, e.timezone,
                   e.city, e.description, e.url
            FROM events AS e
            JOIN event_tags AS et ON et.event_id = e.id
            WHERE et.tag = $1
            ORDER BY e.starts_at DESC
            LIMIT $2
            "#,
        )
        .bind(tag)
        .bind(TryInto::<i64>::try_into(limit)?)
        .fetch_all(&self.pool)
        .await?;

        rows.into_iter()
            .map(|row| {
                let timezone: String = row.try_get("timezone")?;
                let starts_at_unix: i64 = row.try_get("starts_at")?;
                let ends_at_unix: Option<i64> = row.try_get("ends_at")?;

                let starts_at = unix_to_datetime(starts_at_unix, &timezone)?;
                let ends_at = ends_at_unix
                    .map(|ts| unix_to_datetime(ts, &timezone))
                    .transpose()?;

                Ok(crate::event::Event {
                    title: row.try_get("title")?,
                    starts_at,
                    ends_at,
                    timezone,
                    city: row.try_get("city")?,
                    description: row.try_get("description")?,
                    url: Url::parse(&row.try_get::<String, _>("url")?)?,
                })
            })
            .collect()
    }
    pub async fn find_all(
        &self,
        limit: usize,
    ) -> anyhow::Result<Vec<(crate::event::Event, Option<String>)>> {
        let rows = sqlx::query(
            r#"
        SELECT e.title, e.starts_at, e.ends_at, e.timezone,
               e.city, e.description, e.url, et.tag
        FROM events AS e
        LEFT JOIN event_tags AS et ON et.event_id = e.id
        ORDER BY e.starts_at DESC
        LIMIT $1
        "#,
        )
        .bind(TryInto::<i64>::try_into(limit)?)
        .fetch_all(&self.pool)
        .await?;

        rows.into_iter()
            .map(|row| {
                let timezone: String = row.try_get("timezone")?;
                let starts_at_unix: i64 = row.try_get("starts_at")?;
                let ends_at_unix: Option<i64> = row.try_get("ends_at")?;

                let starts_at = unix_to_datetime(starts_at_unix, &timezone)?;
                let ends_at = ends_at_unix
                    .map(|ts| unix_to_datetime(ts, &timezone))
                    .transpose()?;

                let event = crate::event::Event {
                    title: row.try_get("title")?,
                    starts_at,
                    ends_at,
                    timezone,
                    city: row.try_get("city")?,
                    description: row.try_get("description")?,
                    url: Url::parse(&row.try_get::<String, _>("url")?)?,
                };

                let tag: Option<String> = row.try_get("tag")?;

                Ok((event, tag))
            })
            .collect()
    }
}

fn datetime_to_unix(datetime: &jiff::civil::DateTime, timezone: &str) -> anyhow::Result<i64> {
    let timestamp = datetime.in_tz(timezone)?.timestamp().as_second();

    Ok(timestamp)
}

fn unix_to_datetime(timestamp: i64, timezone: &str) -> anyhow::Result<jiff::civil::DateTime> {
    let datetime = jiff::Timestamp::from_second(timestamp)?
        .in_tz(timezone)?
        .datetime();

    Ok(datetime)
}

#[cfg(test)]
mod tests {
    use jiff::civil::DateTime;
    use uuid::Uuid;

    use crate::event::Event;

    use super::*;

    #[tokio::test]
    async fn creates_sqlite_database_and_tables() -> anyhow::Result<()> {
        let filename = format!("test-{}.db", Uuid::new_v4());
        let database_url = format!("sqlite://{filename}?mode=rwc");

        let storage = Storage::new(&database_url).await?;

        assert!(tokio::fs::try_exists(&filename).await?);

        storage.pool.close().await;
        tokio::fs::remove_file(&filename).await?;

        Ok(())
    }

    fn event(title: &str, url: &str) -> anyhow::Result<Event> {
        Ok(Event {
            title: title.to_string(),
            starts_at: "2026-01-01T10:00:00".parse::<DateTime>()?,
            ends_at: None,
            timezone: "Europe/Berlin".to_string(),
            city: Some("Berlin".to_string()),
            description: None,
            url: Url::parse(url)?,
        })
    }

    #[tokio::test]
    async fn sqlite_adds_and_finds_events_by_tag() -> anyhow::Result<()> {
        let filename = format!("test-{}.db", Uuid::new_v4());
        let database_url = format!("sqlite://{filename}?mode=rwc");

        let storage = Storage::new(&database_url).await?;

        assert!(tokio::fs::try_exists(&filename).await?);

        storage
            .add_event(
                &event("Live show", "https://example.com/events/live")?,
                &["music".to_string(), "live".to_string()],
            )
            .await?;

        storage
            .add_event(
                &event("Rust workshop", "https://example.com/events/rust")?,
                &["workshop".to_string()],
            )
            .await?;

        let music_events = storage.find_by_tag("music", 10).await?;
        assert_eq!(music_events.len(), 1);
        assert_eq!(music_events[0].title, "Live show");
        assert_eq!(
            music_events[0].starts_at,
            "2026-01-01T10:00:00".parse::<DateTime>()?
        );
        assert_eq!(music_events[0].timezone, "Europe/Berlin");

        let workshop_events = storage.find_by_tag("workshop", 10).await?;
        assert_eq!(workshop_events.len(), 1);
        assert_eq!(workshop_events[0].title, "Rust workshop");

        assert!(storage.find_by_tag("unknown", 10).await?.is_empty());

        storage.pool.close().await;
        drop(storage);
        tokio::fs::remove_file(&filename).await?;

        Ok(())
    }
}
