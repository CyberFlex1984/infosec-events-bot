use std::sync::Arc;

use scraper::Element;

pub const NAME: &str = "Kaspersky";
pub const TAG: &str = "kaspersky";

pub async fn parse(client: Arc<reqwest::Client>) -> anyhow::Result<Vec<crate::event::Event>> {
    use anyhow::{Context, anyhow};
    use scraper::{Html, Selector};
    use url::Url;

    let page_url = Url::parse("https://careers.kaspersky.ru/events")?;
    let res = client.get(page_url.as_str()).send().await?;
    let html = res.error_for_status()?.text().await?;
    let document = Html::parse_document(&html);

    let title_sel =
        Selector::parse("h3").map_err(|e| anyhow!("Некорректный селектор заголовка: {e}"))?;
    let date_sel =
        Selector::parse("p span").map_err(|e| anyhow!("Некорректный селектор даты: {e}"))?;
    let description_sel = Selector::parse(".sanitized-content")
        .map_err(|e| anyhow!("Некорректный селектор описания: {e}"))?;
    let link_sel =
        Selector::parse("a[href]").map_err(|e| anyhow!("Некорректный селектор ссылки: {e}"))?;

    let transition_sel = Selector::parse(".transition-opacity")
        .map_err(|e| anyhow!("Некорректный селектор transition-opacity: {e}"))?;

    let events = document
        .select(&transition_sel)
        .flat_map(|container| {
            container
                .select(&title_sel)
                .map(move |title_el| (container, title_el))
        })
        .map(
            |(_container, title_el)| -> anyhow::Result<crate::event::Event> {
                // Поднимаемся от конкретного заголовка до ближайшей обёртки
                // с датой, описанием и ссылкой.
                let mut current = title_el.parent_element();
                let mut card = None;

                while let Some(el) = current {
                    let has_date = el.select(&date_sel).next().is_some();
                    let has_description = el.select(&description_sel).next().is_some();
                    let has_link =
                        el.value().attr("href").is_some() || el.select(&link_sel).next().is_some();

                    if has_date && has_description && has_link {
                        card = Some(el);
                        break;
                    }

                    current = el.parent_element();
                }

                let card = card.context("Не найдена обёртка события для заголовка")?;

                let title = title_el
                    .text()
                    .collect::<String>()
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ");

                let date_text = card
                    .select(&date_sel)
                    .next()
                    .context("В событии не найдена дата")?
                    .text()
                    .collect::<String>()
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ");

                let description = card
                    .select(&description_sel)
                    .next()
                    .context("В событии не найдено описание")?
                    .text()
                    .collect::<String>()
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ");

                let href = card
                    .value()
                    .attr("href")
                    .or_else(|| {
                        card.select(&link_sel)
                            .next()
                            .and_then(|link| link.value().attr("href"))
                    })
                    .context("В событии не найдена ссылка")?;

                let url = page_url.join(href)?;

                let starts_at = parse_kaspersky_date(&date_text)
                    .with_context(|| format!("Не удалось распарсить дату: {date_text}"))?;

                Ok(crate::event::Event {
                    title,
                    starts_at,
                    ends_at: None,
                    timezone: "Europe/Moscow".to_owned(),
                    city: None,
                    description: Some(description),
                    url,
                })
            },
        )
        .collect::<anyhow::Result<Vec<_>>>()?;

    Ok(events)
}

fn parse_kaspersky_date(input: &str) -> anyhow::Result<jiff::civil::DateTime> {
    use anyhow::{Context, bail};

    let (date_part, time_part) = input
        .split_once('/')
        .context("Ожидался формат «дата / время»")?;

    let mut parts = date_part.split_whitespace();

    let day: i8 = parts
        .next()
        .context("Не найден день")?
        .parse()
        .context("Некорректный день")?;

    let month_name = parts.next().context("Не найден месяц")?;
    let year: i16 = parts
        .next()
        .context("Не найден год")?
        .parse()
        .context("Некорректный год")?;

    let month: i8 = match month_name.to_lowercase().as_str() {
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
        _ => bail!("Неизвестный месяц: {month_name}"),
    };

    let (hour, minute) = time_part
        .trim()
        .split_once(':')
        .context("Ожидался формат времени HH:MM")?;

    let hour: i8 = hour.parse().context("Некорректный час")?;
    let minute: i8 = minute.parse().context("Некорректная минута")?;

    let date = jiff::civil::Date::new(year, month, day).context("Некорректная календарная дата")?;

    Ok(date.at(hour, minute, 0, 0))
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
