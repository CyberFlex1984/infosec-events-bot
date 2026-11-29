"""Парсер мероприятий Kaspersky (careers.kaspersky.ru/events)."""

from __future__ import annotations

from datetime import datetime
from typing import Any
from urllib.parse import urljoin

from bs4 import BeautifulSoup, Tag

from ..event import Event
from ..exceptions import ParseError
from ..http import HttpClient
from .utils import MONTHS_RU

NAME = "Kaspersky"
TAG = "kaspersky"

PAGE_URL = "https://careers.kaspersky.ru/events"

TITLE_SELECTOR = "h3"
DATE_SELECTOR = "p span"
DESCRIPTION_SELECTOR = ".sanitized-content"
LINK_SELECTOR = "a[href]"
CONTAINER_SELECTOR = ".transition-opacity"


async def parse(client: HttpClient) -> list[Event]:
    response = await client.get(PAGE_URL)
    response.raise_for_status()
    soup = BeautifulSoup(response.text, "lxml")

    events: list[Event] = []
    for container in soup.select(CONTAINER_SELECTOR):
        for title_el in container.select(TITLE_SELECTOR):
            events.append(_build_event(title_el))
    return events


def _build_event(title_el: Tag) -> Event:
    # Поднимаемся от заголовка до ближайшей обёртки
    # с датой, описанием и ссылкой.
    element: Any = title_el.parent
    card: Tag | None = None

    while isinstance(element, Tag):
        has_date = element.select_one(DATE_SELECTOR) is not None
        has_description = element.select_one(DESCRIPTION_SELECTOR) is not None
        has_link = (
            (getattr(element, "attrs", None) or {}).get("href") is not None
            or element.select_one(LINK_SELECTOR) is not None
        )

        if has_date and has_description and has_link:
            card = element
            break

        element = element.parent

    if card is None:
        raise ParseError("Не найдена обёртка события для заголовка")

    title = " ".join(title_el.get_text().split())

    date_el = card.select_one(DATE_SELECTOR)
    if date_el is None:
        raise ParseError("В событии не найдена дата")
    date_text = " ".join(date_el.get_text().split())

    description_el = card.select_one(DESCRIPTION_SELECTOR)
    if description_el is None:
        raise ParseError("В событии не найдено описание")
    description = " ".join(description_el.get_text().split())

    href = (getattr(card, "attrs", None) or {}).get("href")
    if not href:
        link = card.select_one(LINK_SELECTOR)
        href = link.get("href") if link is not None else None
    if not href:
        raise ParseError("В событии не найдена ссылка")

    url = urljoin(PAGE_URL, href)

    starts_at = parse_kaspersky_date(date_text)

    return Event(
        title=title,
        starts_at=starts_at,
        ends_at=None,
        timezone="Europe/Moscow",
        city=None,
        description=description,
        url=url,
    )


def parse_kaspersky_date(input_text: str) -> datetime:
    """Разбор даты формата «24 ноября 2026 / 10:00»."""
    date_part, sep, time_part = input_text.partition("/")
    if not sep:
        raise ParseError("Ожидался формат «дата / время»")

    parts = date_part.split()

    if not parts:
        raise ParseError("Не найден день")
    try:
        day = int(parts[0])
    except ValueError as err:
        raise ParseError("Некорректный день") from err

    if len(parts) < 2:
        raise ParseError("Не найден месяц")
    month_name = parts[1]
    month = MONTHS_RU.get(month_name.lower())
    if month is None:
        raise ParseError(f"Неизвестный месяц: {month_name}")

    if len(parts) < 3:
        raise ParseError("Не найден год")
    try:
        year = int(parts[2])
    except ValueError as err:
        raise ParseError("Некорректный год") from err

    hour_str, sep, minute_str = time_part.strip().partition(":")
    if not sep:
        raise ParseError("Ожидался формат времени HH:MM")
    try:
        hour = int(hour_str)
        minute = int(minute_str)
    except ValueError as err:
        raise ParseError("Некорректный час или минута") from err

    try:
        return datetime(year, month, day, hour, minute)
    except ValueError as err:
        raise ParseError("Некорректная календарная дата") from err
