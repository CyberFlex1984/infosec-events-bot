pub const NAME: &str = "CyberCamp";
pub const TAG: &str = "cybercamp";

use std::sync::Arc;

use serde::Deserialize;

use crate::{
    event::Event,
    parsers::{clean_html_text, parse_local_datetime},
};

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
    starts_at: String,
    ends_at: Option<String>,
}

pub async fn parse(client: Arc<reqwest::Client>) -> anyhow::Result<Vec<crate::event::Event>> {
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

    let base_url = url::Url::parse("https://cybercamp.su")?;

    let events = api_response
        .data
        .into_iter()
        .map(|x| {
            let description = clean_html_text(&x.description);

            Ok(Event {
                title: clean_html_text(&x.name),
                starts_at: parse_local_datetime(&x.starts_at)?,
                ends_at: x.ends_at.as_deref().map(parse_local_datetime).transpose()?,
                timezone: "Europe/Moscow".to_string(),
                city: None,
                description: (!description.is_empty()).then_some(description),
                url: base_url.join(&format!("events/{}", x.slug))?,
            })
        })
        .collect::<anyhow::Result<Vec<Event>>>()?;

    Ok(events)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn parses_events() -> anyhow::Result<()> {
        let client = reqwest::Client::builder()
            .danger_accept_invalid_certs(true)
            .user_agent("Mozilla/5.0 (X11; Linux x86_64; rv:152.0) Gecko/20100101 Firefox/152.0")
            .build()?;

        let client = Arc::new(client);

        parse(client).await?;

        Ok(())
    }
}
