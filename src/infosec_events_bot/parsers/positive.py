"""Парсер мероприятий Positive Technologies (ptsecurity.com/about/events/)."""

from __future__ import annotations

from datetime import datetime
from urllib.parse import urljoin

from bs4 import BeautifulSoup

from ..event import Event
from ..exceptions import ParseError
from ..http import HttpClient

NAME = "Positive Technologies"
TAG = "pt"

PAGE_URL = "https://ptsecurity.com/about/events/"

CARD_SELECTOR = '[data-testid="event-list-card"]'
LINK_SELECTOR = '[data-testid="event-list-card-link"]'
DATE_SELECTOR = "time"
TITLE_SELECTOR = "h2"
DESCRIPTION_SELECTOR = "span.line-clamp-4"

# Полная и сокращённые формы названий месяцев (как month_number в positive.rs).
MONTHS: dict[str, int] = {
    "января": 1, "январь": 1, "янв": 1,
    "февраля": 2, "февраль": 2, "фев": 2,
    "марта": 3, "март": 3, "мар": 3,
    "апреля": 4, "апрель": 4, "апр": 4,
    "мая": 5, "май": 5,
    "июня": 6, "июнь": 6, "июн": 6,
    "июля": 7, "июль": 7, "июл": 7,
    "августа": 8, "август": 8, "авг": 8,
    "сентября": 9, "сентябрь": 9, "сен": 9, "сент": 9,
    "октября": 10, "октябрь": 10, "окт": 10,
    "ноября": 11, "ноябрь": 11, "ноя": 11, "нояб": 11,
    "декабря": 12, "декабрь": 12, "дек": 12,
}


async def parse(client: HttpClient) -> list[Event]:
    response = await client.get(PAGE_URL)
    response.raise_for_status()
    soup = BeautifulSoup(response.text, "lxml")

    events: list[Event] = []

    for card in soup.select(CARD_SELECTOR):
        link = card.select_one(LINK_SELECTOR)
        if link is None:
            raise ParseError("Не найдена ссылка на мероприятие")

        href = link.get("href")
        if not href:
            raise ParseError("У ссылки на мероприятие отсутствует href")

        url = urljoin(PAGE_URL, href)

        date_el = card.select_one(DATE_SELECTOR)
        if date_el is None:
            raise ParseError("Не найдена дата мероприятия")
        date_text = date_el.get_text().strip()

        title_el = card.select_one(TITLE_SELECTOR)
        if title_el is None:
            raise ParseError("Не найден заголовок мероприятия")
        title = " ".join(title_el.get_text().split())

        description_el = card.select_one(DESCRIPTION_SELECTOR)
        description = (
            " ".join(description_el.get_text().split()) if description_el is not None else None
        )

        starts_at = parse_pt_date(date_text)

        events.append(
            Event(
                title=title,
                starts_at=starts_at,
                ends_at=None,
                timezone="Europe/Moscow",
                city=None,
                description=description,
                url=url,
            )
        )

    return events


def parse_pt_date(text_value: str) -> datetime:
    """Разбор даты вида «20 ноября 2026» (время — 00:00)."""
    normalized = (
        text_value.replace("\u00a0", " ")
        .replace("—", " ")
        .replace("–", " ")
        .replace("-", " ")
    )
    parts = normalized.split()

    if not parts:
        raise ParseError("Не найдена дата начала")
    try:
        day = int(parts[0])
    except ValueError as err:
        raise ParseError("Некорректный день") from err

    month_name = next((part for part in parts if month_number(part) is not None), None)
    if month_name is None:
        raise ParseError("Не найден месяц")
    month = month_number(month_name)
    if month is None:
        raise ParseError("Неизвестный месяц")

    year = next((n for n in _integers(parts) if 1000 <= n <= 9999), None)
    if year is None:
        raise ParseError("Не найден год")

    try:
        return datetime(year, month, day)
    except ValueError as err:
        raise ParseError("Некорректная дата") from err


def month_number(name: str) -> int | None:
    return MONTHS.get(name.rstrip(".").lower())


def _integers(parts: list[str]) -> list[int]:
    integers: list[int] = []
    for part in parts:
        try:
            integers.append(int(part))
        except ValueError:
            continue
    return integers
