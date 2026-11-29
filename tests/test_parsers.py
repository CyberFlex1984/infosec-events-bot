"""Тесты общих утилит и дат парсеров (порт unit-логики парсеров)."""

from datetime import datetime

import pytest

from infosec_events_bot.event import Event
from infosec_events_bot.exceptions import ParseError
from infosec_events_bot.parsers import (
    all_parsers,
    baumantech,
    bizone,
    clean_html_text,
    kaspersky,
    parse_local_datetime,
    positive,
)


def test_clean_html_text_decodes_entities_and_normalizes_whitespace():
    assert clean_html_text("&quot;Привет&nbsp;мир\u00ad") == '"Привет мир'
    assert clean_html_text("  много   пробелов ") == "много пробелов"
    assert clean_html_text("ко\u2011ffee") == "ко-ffee"


def test_parse_local_datetime_strips_utc_suffix():
    assert parse_local_datetime("2026-05-14T10:00:00Z") == datetime(2026, 5, 14, 10, 0)
    assert parse_local_datetime("2026-05-14T10:00:00") == datetime(2026, 5, 14, 10, 0)


def test_parse_bauman_date_with_prefix():
    assert baumantech.parse_bauman_date("Старт 24 ноября 2026 г.") == datetime(2026, 11, 24)


def test_parse_bauman_date_with_time():
    assert baumantech.parse_bauman_date("8 декабря 2026 г., 9:00") == datetime(2026, 12, 8, 9, 0)


def test_parse_bauman_date_unknown_month():
    with pytest.raises(ParseError):
        baumantech.parse_bauman_date("8 сентябряря 2026 г.")


def test_parse_kaspersky_date():
    assert kaspersky.parse_kaspersky_date("24 ноября 2026 / 18:30") == datetime(2026, 11, 24, 18, 30)


def test_parse_kaspersky_date_requires_slash():
    with pytest.raises(ParseError):
        kaspersky.parse_kaspersky_date("24 ноября 2026")


def test_parse_pt_date_plain():
    assert positive.parse_pt_date("20 ноября 2026") == datetime(2026, 11, 20)


def test_parse_pt_date_range():
    assert positive.parse_pt_date("20—21 ноября 2026") == datetime(2026, 11, 20)


def test_parse_pt_date_short_month_form():
    assert positive.parse_pt_date("5 сент. 2026") == datetime(2026, 9, 5)


def test_bizone_date_rolls_to_next_year_when_past():
    now = datetime(2026, 11, 30, 12, 0)
    assert bizone.parse_date_start("25 ноября, четверг, 10:00", now=now) == datetime(
        2027, 11, 25, 10, 0
    )


def test_bizone_date_keeps_current_year_when_future():
    now = datetime(2026, 11, 30, 12, 0)
    assert bizone.parse_date_start("5 декабря, пятница, 12:00", now=now) == datetime(
        2026, 12, 5, 12, 0
    )


def test_registry_matches_original():
    parsers = all_parsers()
    tags = [parser.tag for parser in parsers]
    names = [parser.name for parser in parsers]

    assert tags == ["cybercamp", "bizone", "baumantech", "kaspersky", "pt"]
    assert names == [
        "CyberCamp",
        "BI.ZONE",
        "Baumantech",
        "Kaspersky",
        "Positive Technologies",
    ]
    assert len(set(tags)) == len(tags)


def test_event_to_telegram_html():
    event = Event(
        title="Test <event>",
        starts_at=datetime(2026, 11, 20, 11, 0),
        ends_at=datetime(2026, 11, 20, 14, 0),
        timezone="Europe/Moscow",
        city="Москва",
        description="Описание",
        url="https://example.com/event",
    )

    html = event.to_telegram_html()

    assert '<a href="https://example.com/event"><b>Test &lt;event&gt;</b></a>' in html
    assert "Дата начала: 11:00, 20.11.2026" in html
    assert "Дата завершения: 14:00, 20.11.2026" in html
    assert "Описание: Описание" in html


def test_format_events_list_truncates():
    from infosec_events_bot.bot import format_events_list

    events = [
        (
            Event(
                title=f"Событие №{i}" + "x" * 500,
                starts_at=datetime(2026, 12, 1 + i % 28, 10, 0),
                ends_at=None,
                timezone="Europe/Moscow",
                city=None,
                description=None,
                url=f"https://example.com/events/{i}",
            ),
            "test",
        )
        for i in range(20)
    ]

    result = format_events_list(events, "Заголовок")
    assert len(result) <= 4100
    assert "Уточни фильтр через /tag" in result
