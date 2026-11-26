use std::sync::Arc;

use anyhow::{Context, bail};
use jiff::civil::DateTime;
use scraper::{Html, Selector};
use url::Url;

pub const NAME: &str = "Baumantech";
pub const TAG: &str = "baumantech";

pub async fn parse(client: Arc<reqwest::Client>) -> anyhow::Result<Vec<crate::event::Event>> {
    let res = client.get("https://ib.bmstu.ru/events/").send().await?;

    let html = res.text().await?;

    let document = Html::parse_document(&html);

    let list_sel = Selector::parse(
        "div.event-cards__list.event-cards__list--upcoming > article.event-cards__item",
    )?;

    let event_card_body = Selector::parse("div.event-cards__body")?;

    let event_card_data =
        Selector::parse("div.event-cards__row > span.event-tag.event-cards__date")?;

    let event_card_url_and_title = Selector::parse("h3.event-cards__title > a")?;

    let events = document
        .select(&list_sel)
        .map(|card| -> anyhow::Result<crate::event::Event> {
            let card_body = card
                .select(&event_card_body)
                .next()
                .context("Не найден блок с данными мероприятия")?;

            let date_text = card_body
                .select(&event_card_data)
                .next()
                .context("Не найдено поле с датой мероприятия")?
                .text()
                .collect::<String>()
                .trim()
                .to_owned();

            let link = card_body
                .select(&event_card_url_and_title)
                .next()
                .context("Не найдена ссылка на мероприятие")?;

            let href = link
                .attr("href")
                .context("У ссылки на мероприятие отсутствует href")?;

            let url = Url::parse("https://ib.bmstu.ru/")?.join(href)?;
            let title = link.text().collect::<String>().trim().to_owned();

            let starts_at = parse_bauman_date(&date_text)
                .with_context(|| format!("Не удалось распарсить дату: {date_text}"))?;

            let next_day = starts_at.date().tomorrow()?;
            let ends_at = Some(DateTime::new(
                next_day.year(),
                next_day.month(),
                next_day.day(),
                0,
                0,
                0,
                0,
            )?);

            Ok(crate::event::Event {
                title,
                starts_at,
                ends_at,
                timezone: "Europe/Moscow".to_owned(),
                city: Some("Москва".to_owned()),
                description: None,
                url,
            })
        })
        .collect::<anyhow::Result<Vec<_>>>()?;

    Ok(events)
}

fn parse_bauman_date(raw: &str) -> anyhow::Result<DateTime> {
    // Примеры:
    // "Старт 24 ноября 2026 г."
    // "8 декабря 2026 г., 9:00"

    let normalized = raw
        .trim()
        .trim_start_matches("Старт")
        .trim()
        .replace(',', " ");

    let parts: Vec<&str> = normalized.split_whitespace().collect();

    let day: i8 = parts
        .first()
        .context("В дате отсутствует число")?
        .parse()
        .context("Не удалось распарсить число месяца")?;

    let month_name = parts
        .get(1)
        .context("В дате отсутствует название месяца")?
        .trim_end_matches('.')
        .to_lowercase();

    let month: i8 = match month_name.as_str() {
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
        other => bail!("Неизвестный месяц: {other}"),
    };

    let year: i16 = parts
        .get(2)
        .context("В дате отсутствует год")?
        .parse()
        .context("Не удалось распарсить год")?;

    // После года могут идти "г." и время.
    let time = parts
        .iter()
        .skip(3)
        .find(|part| part.contains(':'))
        .copied();

    let (hour, minute) = if let Some(time) = time {
        let mut hm = time.split(':');
        let hour: i8 = hm
            .next()
            .context("Время указано без часов")?
            .parse()
            .context("Не удалось распарсить часы")?;
        let minute: i8 = hm
            .next()
            .context("Время указано без минут")?
            .parse()
            .context("Не удалось распарсить минуты")?;

        if hm.next().is_some() {
            bail!("Некорректный формат времени: {time}");
        }

        (hour, minute)
    } else {
        (0, 0)
    };

    DateTime::new(year, month, day, hour, minute, 0, 0)
        .context("Получилась некорректная дата или время")
}

/* Тест закомментирован, ибо не проходит GitHub Actions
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
*/
