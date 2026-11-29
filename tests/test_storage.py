"""Тесты хранилища (порт тестов из src/storage.rs)."""

from datetime import datetime

from infosec_events_bot.event import Event
from infosec_events_bot.storage import Storage


def make_event(title: str, url: str) -> Event:
    return Event(
        title=title,
        starts_at=datetime(2026, 1, 1, 10, 0),
        ends_at=None,
        timezone="Europe/Berlin",
        city="Berlin",
        description=None,
        url=url,
    )


async def test_creates_sqlite_database_and_tables(tmp_path):
    db_path = tmp_path / "test.db"
    database_url = f"sqlite://{db_path}?mode=rwc"

    storage = await Storage.create(database_url)

    assert db_path.exists()

    await storage.close()


async def test_sqlite_adds_and_finds_events_by_tag(tmp_path):
    db_path = tmp_path / "test.db"
    storage = await Storage.create(f"sqlite://{db_path}?mode=rwc")

    await storage.add_event(
        make_event("Live show", "https://example.com/events/live"),
        ["music", "live"],
    )

    await storage.add_event(
        make_event("Rust workshop", "https://example.com/events/rust"),
        ["workshop"],
    )

    music_events = await storage.find_by_tag("music", 10)
    assert len(music_events) == 1
    assert music_events[0].title == "Live show"
    assert music_events[0].starts_at == datetime(2026, 1, 1, 10, 0)
    assert music_events[0].timezone == "Europe/Berlin"

    workshop_events = await storage.find_by_tag("workshop", 10)
    assert len(workshop_events) == 1
    assert workshop_events[0].title == "Rust workshop"

    assert await storage.find_by_tag("unknown", 10) == []

    await storage.close()


async def test_add_events_by_tag_accumulates_tags(tmp_path):
    db_path = tmp_path / "test.db"
    storage = await Storage.create(f"sqlite://{db_path}?mode=rwc")

    event = make_event("Shared event", "https://example.com/events/shared")

    await storage.add_events_by_tag({"music": [event]})
    await storage.add_events_by_tag({"live": [event]})

    all_events = await storage.find_all(10)
    assert len(all_events) == 2
    tags = {tag for _, tag in all_events}
    assert tags == {"music", "live"}

    await storage.close()
