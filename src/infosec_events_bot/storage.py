"""Работа с хранилищем (порт src/storage.rs).

SQL идентичен оригиналу и работает и с SQLite (aiosqlite), и с
PostgreSQL (asyncpg) — как sqlx AnyPool в Rust-версии.
"""

from __future__ import annotations

import uuid
from collections.abc import Mapping, Sequence
from datetime import datetime
from zoneinfo import ZoneInfo

from sqlalchemy import text
from sqlalchemy.ext.asyncio import AsyncEngine, create_async_engine

from .event import Event

_CREATE_EVENTS = """
CREATE TABLE IF NOT EXISTS events (
    id          TEXT PRIMARY KEY,
    title       TEXT NOT NULL,
    starts_at   BIGINT NOT NULL,
    ends_at     BIGINT,
    timezone    TEXT NOT NULL,
    city        TEXT,
    description TEXT,
    url         TEXT NOT NULL UNIQUE
)
"""

_CREATE_EVENT_TAGS = """
CREATE TABLE IF NOT EXISTS event_tags (
    event_id TEXT NOT NULL REFERENCES events(id),
    tag      TEXT NOT NULL,
    PRIMARY KEY (event_id, tag)
)
"""

_INSERT_EVENT = """
INSERT INTO events
    (id, title, starts_at, ends_at, timezone, city, description, url)
VALUES
    (:id, :title, :starts_at, :ends_at, :timezone, :city, :description, :url)
ON CONFLICT (url) DO NOTHING
"""

_SELECT_EVENT_ID = "SELECT id FROM events WHERE url = :url"

_INSERT_EVENT_TAG = """
INSERT INTO event_tags (event_id, tag)
VALUES (:event_id, :tag)
ON CONFLICT (event_id, tag) DO NOTHING
"""

_SELECT_BY_TAG = """
SELECT e.title, e.starts_at, e.ends_at, e.timezone,
       e.city, e.description, e.url
FROM events AS e
JOIN event_tags AS et ON et.event_id = e.id
WHERE et.tag = :tag
ORDER BY e.starts_at DESC
LIMIT :limit
"""

_SELECT_ALL = """
SELECT e.title, e.starts_at, e.ends_at, e.timezone,
       e.city, e.description, e.url, et.tag
FROM events AS e
LEFT JOIN event_tags AS et ON et.event_id = e.id
ORDER BY e.starts_at DESC
LIMIT :limit
"""


class Storage:
    def __init__(self, engine: AsyncEngine) -> None:
        self._engine = engine

    @classmethod
    async def create(cls, database_url: str) -> Storage:
        engine = create_async_engine(to_sqlalchemy_url(database_url))

        async with engine.begin() as conn:
            await conn.execute(text(_CREATE_EVENTS))
            await conn.execute(text(_CREATE_EVENT_TAGS))

        return cls(engine)

    async def close(self) -> None:
        await self._engine.dispose()

    async def add_events_by_tag(self, events_by_tag: Mapping[str, Sequence[Event]]) -> None:
        for tag, events in events_by_tag.items():
            for event in events:
                await self.add_event(event, [tag])

    async def add_event(self, event: Event, tags: Sequence[str]) -> str:
        new_id = str(uuid.uuid4())
        starts_at = datetime_to_unix(event.starts_at, event.timezone)
        ends_at = (
            datetime_to_unix(event.ends_at, event.timezone)
            if event.ends_at is not None
            else None
        )

        async with self._engine.begin() as conn:
            await conn.execute(
                text(_INSERT_EVENT),
                {
                    "id": new_id,
                    "title": event.title,
                    "starts_at": starts_at,
                    "ends_at": ends_at,
                    "timezone": event.timezone,
                    "city": event.city,
                    "description": event.description,
                    "url": event.url,
                },
            )

            result = await conn.execute(text(_SELECT_EVENT_ID), {"url": event.url})
            event_id = result.scalar_one()

            for tag in tags:
                await conn.execute(
                    text(_INSERT_EVENT_TAG),
                    {"event_id": event_id, "tag": tag},
                )

        return event_id

    async def find_by_tag(self, tag: str, limit: int) -> list[Event]:
        async with self._engine.connect() as conn:
            rows = (
                await conn.execute(text(_SELECT_BY_TAG), {"tag": tag, "limit": limit})
            ).mappings().all()

        return [_row_to_event(row) for row in rows]

    async def find_all(self, limit: int) -> list[tuple[Event, str | None]]:
        async with self._engine.connect() as conn:
            rows = (
                await conn.execute(text(_SELECT_ALL), {"limit": limit})
            ).mappings().all()

        return [(_row_to_event(row), row["tag"]) for row in rows]


def _row_to_event(row: Mapping[str, object]) -> Event:
    timezone = str(row["timezone"])
    ends_at_unix = row["ends_at"]
    return Event(
        title=str(row["title"]),
        starts_at=unix_to_datetime(int(row["starts_at"]), timezone),  # type: ignore[arg-type]
        ends_at=unix_to_datetime(int(ends_at_unix), timezone) if ends_at_unix is not None else None,
        timezone=timezone,
        city=row["city"],  # type: ignore[arg-type]
        description=row["description"],  # type: ignore[arg-type]
        url=str(row["url"]),
    )


def datetime_to_unix(datetime_value: datetime, timezone: str) -> int:
    """Наивное локальное время -> unix-время в секундах."""
    return int(datetime_value.replace(tzinfo=ZoneInfo(timezone)).timestamp())


def unix_to_datetime(timestamp: int, timezone: str) -> datetime:
    """Unix-время в секундах -> наивное локальное время."""
    return datetime.fromtimestamp(timestamp, ZoneInfo(timezone)).replace(tzinfo=None)


def to_sqlalchemy_url(raw: str) -> str:
    """Перевод DATABASE_URL в формат SQLAlchemy.

    Поддерживаются:
    - sqlite://events.db?mode=rwc (как в оригинале) и sqlite:///путь/к/базе;
    - postgres://... и postgresql://... (драйвер asyncpg);
    - готовые SQLAlchemy-URL (sqlite+aiosqlite://, postgresql+asyncpg://).
    """
    url = raw.strip()

    if url.startswith("sqlite+"):
        return url
    if url.startswith("sqlite://"):
        path = url[len("sqlite://"):].partition("?")[0]
        return "sqlite+aiosqlite:///" + path
    if url.startswith("postgres://"):
        return "postgresql+asyncpg://" + url[len("postgres://"):]
    if url.startswith("postgresql://"):
        return "postgresql+asyncpg://" + url[len("postgresql://"):]

    return url
