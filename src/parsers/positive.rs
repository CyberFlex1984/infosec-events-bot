use jiff::civil::DateTime;

pub const NAME: &str = "Positive Technologies";
pub const TAG: &str = "pt";

pub async fn parse(client: &reqwest::Client) -> anyhow::Result<Vec<crate::event::Event>> {
    use anyhow::Context;
    use scraper::{Html, Selector};
    use url::Url;

    let page_url = Url::parse("https://ptsecurity.com/about/events/")?;
    let res = client.get(page_url.as_str()).send().await?;
    let html = res.error_for_status()?.text().await?;
    let document = Html::parse_document(&html);

    let card_sel = Selector::parse(r#"[data-testid="event-list-card"]"#)?;
    let link_sel = Selector::parse(r#"[data-testid="event-list-card-link"]"#)?;
    let date_sel = Selector::parse("time")?;
    let title_sel = Selector::parse("h2")?;
    let description_sel = Selector::parse("span.line-clamp-4")?;

    let events = document
        .select(&card_sel)
        .map(|card| -> anyhow::Result<crate::event::Event> {
            let link = card
                .select(&link_sel)
                .next()
                .context("Не найдена ссылка на мероприятие")?;

            let href = link
                .value()
                .attr("href")
                .context("У ссылки на мероприятие отсутствует href")?;

            let url = page_url.join(href)?;

            let date_text = card
                .select(&date_sel)
                .next()
                .context("Не найдена дата мероприятия")?
                .text()
                .collect::<String>()
                .trim()
                .to_owned();

            let title = card
                .select(&title_sel)
                .next()
                .context("Не найден заголовок мероприятия")?
                .text()
                .collect::<String>()
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");

            let description = card.select(&description_sel).next().map(|el| {
                el.text()
                    .collect::<String>()
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
            });

            let starts_at = parse_pt_date(&date_text)
                .with_context(|| format!("Не удалось распарсить дату: {date_text}"))?;

            Ok(crate::event::Event {
                title,
                starts_at,
                ends_at: None,
                timezone: "Europe/Moscow".to_owned(),
                city: None,
                description,
                url,
            })
        })
        .collect::<anyhow::Result<Vec<_>>>()?;

    Ok(events)
}

fn parse_pt_date(text: &str) -> anyhow::Result<DateTime> {
    use anyhow::Context;

    let normalized = text
        .replace('\u{00a0}', " ") // неразрывный пробел
        .replace('—', " ")
        .replace('–', " ")
        .replace('-', " ");

    let parts: Vec<&str> = normalized.split_whitespace().collect();

    let day: u8 = parts
        .first()
        .context("Не найдена дата начала")?
        .parse()
        .context("Некорректный день")?;

    let month_name = parts
        .iter()
        .find(|part| month_number(part).is_some())
        .context("Не найден месяц")?;

    let month = month_number(month_name).context("Неизвестный месяц")?;

    let year: i32 = parts
        .iter()
        .filter_map(|part| part.parse::<i32>().ok())
        .find(|&n| (1000..=9999).contains(&n))
        .context("Не найден год")?;

    Ok(DateTime::new(
        year.try_into()?,
        month.try_into()?,
        day.try_into()?,
        0,
        0,
        0,
        0,
    )?)
}

fn month_number(name: &str) -> Option<u8> {
    match name.trim_end_matches('.').to_lowercase().as_str() {
        "января" | "январь" | "янв" => Some(1),
        "февраля" | "февраль" | "фев" => Some(2),
        "марта" | "март" | "мар" => Some(3),
        "апреля" | "апрель" | "апр" => Some(4),
        "мая" | "май" => Some(5),
        "июня" | "июнь" | "июн" => Some(6),
        "июля" | "июль" | "июл" => Some(7),
        "августа" | "август" | "авг" => Some(8),
        "сентября" | "сентябрь" | "сен" | "сент" => Some(9),
        "октября" | "октябрь" | "окт" => Some(10),
        "ноября" | "ноябрь" | "ноя" | "нояб" => Some(11),
        "декабря" | "декабрь" | "дек" => Some(12),
        _ => None,
    }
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
