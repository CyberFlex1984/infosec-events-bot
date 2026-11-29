"""Реестр парсеров (порт src/parsers.rs с макросом define_parsers!)."""

from __future__ import annotations

from collections.abc import Awaitable, Callable
from dataclasses import dataclass

from infosec_events_bot.event import Event
from infosec_events_bot.http import HttpClient

from . import baumantech, bizone, cybercamp, kaspersky, positive
from .utils import MONTHS_RU, clean_html_text, parse_local_datetime

__all__ = [
    "MONTHS_RU",
    "Parser",
    "all_parsers",
    "baumantech",
    "bizone",
    "clean_html_text",
    "cybercamp",
    "kaspersky",
    "parse_local_datetime",
    "positive",
]


@dataclass(frozen=True)
class Parser:
    """Описание одного источника мероприятий."""

    name: str
    tag: str
    parse: Callable[[HttpClient], Awaitable[list[Event]]]


def all_parsers() -> list[Parser]:
    """Все парсеры — в том же порядке, что и define_parsers! в оригинале."""
    return [
        Parser(cybercamp.NAME, cybercamp.TAG, cybercamp.parse),
        Parser(bizone.NAME, bizone.TAG, bizone.parse),
        Parser(baumantech.NAME, baumantech.TAG, baumantech.parse),
        Parser(kaspersky.NAME, kaspersky.TAG, kaspersky.parse),
        Parser(positive.NAME, positive.TAG, positive.parse),
    ]
