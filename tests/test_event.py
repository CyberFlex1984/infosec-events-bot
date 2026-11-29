"""Тесты модели Event (порт тестов из src/event.rs)."""

from datetime import datetime, timedelta
from zoneinfo import ZoneInfo

from infosec_events_bot.event import Event


def make_event(starts_at: datetime, ends_at: datetime | None) -> Event:
    return Event(
        title="Test event",
        starts_at=starts_at,
        ends_at=ends_at,
        timezone="America/New_York",
        city="New York",
        description=None,
        url="https://example.com/event",
    )


def now_new_york() -> datetime:
    return datetime.now(ZoneInfo("America/New_York")).replace(tzinfo=None)


def test_future_event_has_not_started():
    starts_at = now_new_york() + timedelta(days=1)
    event = make_event(starts_at, None)

    assert not event.has_started()


def test_past_event_has_started():
    starts_at = now_new_york() - timedelta(days=1)
    event = make_event(starts_at, None)

    assert event.has_started()


def test_event_with_past_end_has_ended():
    now = now_new_york()
    starts_at = now - timedelta(days=2)
    ends_at = now - timedelta(days=1)
    event = make_event(starts_at, ends_at)

    assert event.has_ended()


def test_event_without_end_ends_at_midnight_after_start_date():
    yesterday = (now_new_york() - timedelta(days=1)).date()
    starts_at = datetime.combine(yesterday, datetime.min.time()).replace(hour=10)
    event = make_event(starts_at, None)

    assert event.has_ended()


def test_currently_running_event_is_ongoing():
    now = now_new_york()
    starts_at = now - timedelta(hours=1)
    ends_at = now + timedelta(hours=1)
    event = make_event(starts_at, ends_at)

    assert event.is_ongoing()


def test_future_event_is_not_ongoing():
    starts_at = now_new_york() + timedelta(days=1)
    event = make_event(starts_at, None)

    assert not event.is_ongoing()


def test_duration_returns_difference_between_start_and_end():
    starts_at = datetime(2026, 11, 20, 11, 0)
    ends_at = starts_at + timedelta(hours=3)
    event = make_event(starts_at, ends_at)

    duration = event.duration()
    assert duration is not None
    assert duration == timedelta(hours=3)


def test_duration_is_none_when_end_is_missing():
    starts_at = datetime(2026, 11, 20, 11, 0)
    event = make_event(starts_at, None)

    assert event.duration() is None
