"""Парсер мероприятий МГТУ им. Баумана (ib.bmstu.ru)."""

from __future__ import annotations

from datetime import datetime, timedelta
from urllib.parse import urljoin

from bs4 import BeautifulSoup

from ..event import Event
from ..exceptions import ParseError
from ..http import HttpClient
from .utils import MONTHS_RU

NAME = "Baumantech"
TAG = "baumantech"

BASE_URL = "https://ib.bmstu.ru/"
EVENTS_URL = "https://ib.bmstu.ru/events/"

LIST_SELECTOR = "div.event-cards__list.event-cards__list--upcoming > article.event-cards__item"
BODY_SELECTOR = "div.event-cards__body"
DATE_SELECTOR = "div.event-cards__row > span.event-tag.event-cards__date"
LINK_SELECTOR = "h3.event-cards__title > a"


async def parse(client: HttpClient) -> list[Event]:
    response = await client.get(EVENTS_URL)
    soup = BeautifulSoup(response.text, "lxml")

    events: list[Event] = []

    for card in soup.select(LIST_SELECTOR):
        body = card.select_one(BODY_SELECTOR)
        if body is None:
            raise ParseError("Не найден блок с данными мероприятия")

        date_el = body.select_one(DATE_SELECTOR)
        if date_el is None:
            raise ParseError("Не найдено поле с датой мероприятия")
        date_text = date_el.get_text().strip()

        link = body.select_one(LINK_SELECTOR)
        if link is None:
            raise ParseError("Не найдена ссылка на мероприятие")

        href = link.get("href")
        if not href:
            raise ParseError("У ссылки на мероприятие отсутствует href")

        url = urljoin(BASE_URL, href)
        title = link.get_text().strip()

        starts_at = parse_bauman_date(date_text)

        # Мероприятие длится до полуночи следующего дня.
        ends_at = datetime.combine(starts_at.date() + timedelta(days=1), datetime.min.time())

        events.append(
            Event(
                title=title,
                starts_at=starts_at,
                ends_at=ends_at,
                timezone="Europe/Moscow",
                city="Москва",
                description=None,
                url=url,
            )
        )

    return events


def parse_bauman_date(raw: str) -> datetime:
    """Разбор даты с сайта Бауманки.

    Примеры:
        «Старт 24 ноября 2026 г.»
        «8 декабря 2026 г., 9:00»
    """
    normalized = raw.strip().removeprefix("Старт").strip().replace(",", " ")
    parts = normalized.split()

    if not parts:
        raise ParseError("В дате отсутствует число")
    try:
        day = int(parts[0])
    except ValueError as err:
        raise ParseError("Не удалось распарсить число месяца") from err

    if len(parts) < 2:
        raise ParseError("В дате отсутствует название месяца")
    month_name = parts[1].rstrip(".").lower()
    month = MONTHS_RU.get(month_name)
    if month is None:
        raise ParseError(f"Неизвестный месяц: {month_name}")

    if len(parts) < 3:
        raise ParseError("В дате отсутствует год")
    try:
        year = int(parts[2])
    except ValueError as err:
        raise ParseError("Не удалось распарсить год") from err

    # После года могут идти «г.» и время.
    time_part = next((part for part in parts[3:] if ":" in part), None)
    hour, minute = 0, 0
    if time_part is not None:
        hour_str, sep, minute_str = time_part.partition(":")
        if not sep or not hour_str or not minute_str or ":" in minute_str:
            raise ParseError(f"Некорректный формат времени: {time_part}")
        try:
            hour = int(hour_str)
            minute = int(minute_str)
        except ValueError as err:
            raise ParseError(f"Некорректный формат времени: {time_part}") from err

    try:
        return datetime(year, month, day, hour, minute)
    except ValueError as err:
        raise ParseError("Получилась некорректная дата или время") from err
