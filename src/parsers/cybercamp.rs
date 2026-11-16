pub const NAME: &str = "CyberCamp";
pub const TAG: &str = "cybercamp";

use chrono::{DateTime, Utc};
use chrono_tz::Europe::Moscow;
use serde::Deserialize;

use crate::event::Event;

#[derive(Debug, Deserialize)]
struct ApiResponse {
    success: bool,
    message: String,
    data: Vec<CyberCampEvent>,
}

#[allow(dead_code)]
#[derive(Debug, Deserialize)]
struct CyberCampEvent {
    id: String,
    name: String,
    slug: String,
    #[serde(rename = "type")]
    event_type: String,
    subtitle: String,
    description: String,
    location: String,
    format: String,
    stage: String,
    is_published: bool,
    starts_at: DateTime<Utc>,
    ends_at: Option<DateTime<Utc>>,
}

pub async fn parse(client: &reqwest::Client) -> anyhow::Result<Vec<crate::event::Event>> {
    let res = client
        .get("https://cybercamp.su/catalog?tab=events")
        .send()
        .await?;

    let set_cookie = res
        .headers()
        .get("set-cookie")
        .ok_or(anyhow::anyhow!(
            "Не получилось получить куки с платформы CyberCamp"
        ))?
        .to_str()?
        .split(';')
        .next()
        .ok_or(anyhow::anyhow!(
            "Не получилось получить куки из заголовка ответа с сайта CyberCamp"
        ))?; // session-cookie=...

    let res = client
        .get("https://cybercamp.su/api/proxy/events?all_seasons=true")
        .header("Cookie", format!("{}; ccp_cookie_ok=1", set_cookie))
        .send()
        .await?;

    let api_response: ApiResponse = serde_json::from_str(res.text().await?.as_str())?;

    if !api_response.success {
        anyhow::bail!(
            "API CyberCamp вернул success=false: {}",
            api_response.message
        );
    }

    let events = api_response
        .data
        .into_iter()
        .map(|x| Event {
            title: x.name,
            starts_at: x.starts_at.naive_utc(),
            ends_at: x.ends_at.map(|t| t.naive_utc()),
            timezone: Moscow,
            city: None,
            description: if x.description.is_empty() {
                None
            } else {
                Some(x.description)
            },
            url: url::Url::parse(&format!("https://cybercamp.su/events/{}", x.slug))
                .unwrap_or_else(|_| {
                    url::Url::parse("https://cybercamp.su")
                        .expect("Запасной URL должен быть валидным!!!")
                }),
        })
        .collect();

    Ok(events)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn parses_events() -> anyhow::Result<()> {
        let client = reqwest::Client::builder()
            .user_agent("Mozilla/5.0 (X11; Linux x86_64; rv:152.0) Gecko/20100101 Firefox/152.0")
            .build()?;

        parse(&client).await?;

        Ok(())
    }
}
