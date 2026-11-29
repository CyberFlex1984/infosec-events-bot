"""Общие утилиты парсеров (в оригинале — в src/parsers.rs)."""

from __future__ import annotations

import html as html_module
from datetime import datetime

# Родительный падеж названий месяцев на русском.
MONTHS_RU: dict[str, int] = {
    "января": 1,
    "февраля": 2,
    "марта": 3,
    "апреля": 4,
    "мая": 5,
    "июня": 6,
    "июля": 7,
    "августа": 8,
    "сентября": 9,
    "октября": 10,
    "ноября": 11,
    "декабря": 12,
}


def clean_html_text(value: str) -> str:
    """Декодирование HTML-сущностей и нормализация пробелов.

    Аналог clean_html_text из parsers.rs: декодирует сущности,
    заменяет неразрывный пробел и неразрывный дефис, убирает мягкие
    переносы и схлопывает пробельные символы.
    """
    decoded = html_module.unescape(value)
    decoded = decoded.replace("\u00a0", " ").replace("\u2011", "-").replace("\u00ad", "")
    return " ".join(decoded.split())


def parse_local_datetime(value: str) -> datetime:
    """ISO-строка локального времени -> наивный datetime (аналог parse_local_datetime)."""
    parsed = datetime.fromisoformat(value.removesuffix("Z"))
    if parsed.tzinfo is not None:
        parsed = parsed.replace(tzinfo=None)
    return parsed
