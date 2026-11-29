use jiff::{Timestamp, civil::DateTime};
use scraper::{Html, Selector};
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashMap;

use crate::parsers::clean_html_text;

pub const NAME: &str = "BI.ZONE";
pub const TAG: &str = "bizone";

#[allow(dead_code)]
#[derive(Debug, Deserialize)]
struct Response {
    status: String,
    data: Option<Vec<Event>>,
    errors: Vec<ApiError>,
}

#[allow(dead_code)]
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Event {
    id: u64,
    detail_url: String,
    badge: String,
    title: String,
    description: String,
    ext_info: Option<String>,
    bg_desktop: String,
    bg_mobile: String,
    date_start: String,
    date_reg_end: i64,
    is_light: bool,
}

#[allow(dead_code)]
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ApiError {
    message: String,
    code: String,
    custom_data: Option<HashMap<String, Value>>,
}

pub async fn parse(client: &reqwest::Client) -> anyhow::Result<Vec<crate::event::Event>> {
    let res = client
        .get("https://bi.zone/expertise/events/")
        .send()
        .await?;

    let set_cookie_viewer = res.headers().get_all("set-cookie");

    let bitrix_cookie = set_cookie_viewer
        .iter()
        .filter_map(|val| val.to_str().ok())
        .filter(|s| s.contains("BITRIX_PHPSESSID="))
        .collect::<Vec<&str>>()
        .first()
        .ok_or(anyhow::anyhow!(
            "Не получилось получить Cookie с платформы BI.ZONE"
        ))?
        .split(";")
        .next()
        .ok_or(anyhow::anyhow!(
            "Не получилось получить куки из заголовка ответа с сайта BI.ZONE"
        ))?
        .to_string(); // BITRIX_PHPSESSID=...

    let (csrf_token, site_id) = {
        let html = res.text().await?;

        let document = Html::parse_document(&html);
        let selector = Selector::parse(
            r#"div[id="app"][data-site-id][data-sess-id][data-lang][data-cookieprefix="BITRIX_SM_PROD"]"#,
        )?;

        let el = document
            .select(&selector)
            .next()
            .ok_or(anyhow::anyhow!(
                "Не удалось из страницы BI.ZONE извлечь CSRF токен"
            ))?
            .value();

        let csrf_token = el
            .attr("data-sess-id")
            .ok_or(anyhow::anyhow!(
                "Не удалось из страницы BI.ZONE извлечь CSRF токен"
            ))?
            .to_string();
        let site_id = el
            .attr("data-site-id")
            .ok_or(anyhow::anyhow!(
                "Не удалось из страницы BI.ZONE извлечь CSRF токен"
            ))?
            .to_string();

        (csrf_token, site_id)
    };

    let res = client
        .get(format!("https://bi.zone/bitrix/services/main/ajax.php?SITE_ID={}&action=bizone:main.api.popup.getEvents", site_id))
        .header("Cookie", bitrix_cookie)
        .header("X-Bitrix-Csrf-Token", csrf_token)
        .header("X-Bitrix-Site-Id", site_id)
        .send()
        .await?;

    let response: Response = serde_json::from_str(res.text().await?.as_str())?;

    if response.status != "success" {
        let details = response
            .errors
            .iter()
            .map(|e| format!("{}: {}", e.code, e.message))
            .collect::<Vec<_>>()
            .join("; ");

        anyhow::bail!("API вернул статус {}: {details}", response.status);
    }

    let data = response
        .data
        .ok_or_else(|| anyhow::anyhow!("API вернул null вместо data"))?;

    let base_url = url::Url::parse("https://bi.zone")?;

    let events = data
        .into_iter()
        .map(|item| {
            Ok(crate::event::Event {
                title: clean_html_text(&item.title),
                starts_at: parse_date_start(&item.date_start)?,
                ends_at: None,
                timezone: "Europe/Moscow".to_string(),
                city: None,
                description: Some(clean_html_text(&item.description)),
                url: base_url.join(&item.detail_url)?,
            })
        })
        .collect::<anyhow::Result<Vec<_>>>()?;
    Ok(events)
}

fn parse_date_start(value: &str) -> anyhow::Result<DateTime> {
    let mut parts = value.split(',').map(str::trim);

    let date_part = parts
        .next()
        .ok_or_else(|| anyhow::anyhow!("Нет даты в date_start: {value}"))?;

    // День недели пока не используем.
    let _weekday = parts
        .next()
        .ok_or_else(|| anyhow::anyhow!("Нет дня недели в date_start: {value}"))?;

    let time_part = parts
        .next()
        .ok_or_else(|| anyhow::anyhow!("Нет времени в date_start: {value}"))?;

    let mut date_parts = date_part.split_whitespace();

    let day: i8 = date_parts
        .next()
        .ok_or_else(|| anyhow::anyhow!("Нет числа месяца в date_start: {value}"))?
        .parse()?;

    let month_name = date_parts
        .next()
        .ok_or_else(|| anyhow::anyhow!("Нет названия месяца в date_start: {value}"))?;

    let month: i8 = match month_name {
        "января" => 1,
        "февраля" => 2,
        "марта" => 3,
        "апреля" => 4,
        "мая" => 5,
        "июня" => 6,
        "июля" => 7,
        "августа" => 8,
        "сентября" => 9,
        "октября" => 10,
        "ноября" => 11,
        "декабря" => 12,
        _ => anyhow::bail!("Неизвестный месяц в date_start: {month_name}"),
    };

    let (hour, minute) = time_part
        .split_once(':')
        .ok_or_else(|| anyhow::anyhow!("Некорректное время в date_start: {time_part}"))?;

    let hour: i8 = hour
        .parse()
        .map_err(|e| anyhow::anyhow!("Некорректный час в date_start: {e}"))?;
    let minute: i8 = minute
        .parse()
        .map_err(|e| anyhow::anyhow!("Некорректная минута в date_start: {e}"))?;

    let now = Timestamp::now().in_tz("Europe/Moscow")?.datetime();

    let current_year = now.year();

    let mut date_time = DateTime::new(current_year, month, day, hour, minute, 0, 0)
        .map_err(|e| anyhow::anyhow!("Некорректная дата в date_start: {e}"))?;

    if date_time < now {
        let next_year = current_year + 1;
        date_time = DateTime::new(next_year, month, day, hour, minute, 0, 0)
            .map_err(|e| anyhow::anyhow!("Некорректная дата в следующем году: {e}"))?;
    }

    Ok(date_time)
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

        parse(&client).await?;

        Ok(())
    }
}
