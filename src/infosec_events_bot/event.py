"""Модель мероприятия (порт src/event.rs).

Даты хранятся как наивные datetime в локальном времени события
(аналог jiff::civil::DateTime), часовой пояс — отдельным полем.
"""

from __future__ import annotations

import html as html_module
from dataclasses import dataclass
from datetime import datetime, time, timedelta
from zoneinfo import ZoneInfo


def escape_html(text: str) -> str:
    """Экранирование спецсимволов HTML (аналог teloxide::utils::html::escape)."""
    return html_module.escape(text, quote=False)


@dataclass
class Event:
    title: str
    starts_at: datetime
    ends_at: datetime | None
    timezone: str
    city: str | None
    description: str | None
    url: str

    def now_local(self) -> datetime:
        return datetime.now(ZoneInfo(self.timezone)).replace(tzinfo=None)

    def effective_end(self) -> datetime:
        if self.ends_at is not None:
            return self.ends_at
        next_day = self.starts_at.date() + timedelta(days=1)
        return datetime.combine(next_day, time(0, 0))

    def has_started(self) -> bool:
        return self.now_local() >= self.starts_at

    def has_ended(self) -> bool:
        return self.now_local() >= self.effective_end()

    def is_ongoing(self) -> bool:
        now = self.now_local()
        return self.starts_at <= now < self.effective_end()

    def starts_in(self) -> timedelta | None:
        now = self.now_local()
        if self.starts_at > now:
            return self.starts_at - now
        return None

    def duration(self) -> timedelta | None:
        if self.ends_at is None:
            return None
        if self.ends_at > self.starts_at:
            return self.ends_at - self.starts_at
        return None

    def to_telegram_html(self) -> str:
        """HTML-карточка мероприятия для Telegram (порт impl Event в bot.rs).

        Примечание: описание, как и в оригинале, не экранируется.
        """
        title = escape_html(self.title)
        starts_at = escape_html(self.starts_at.strftime("%H:%M, %d.%m.%Y"))
        url = escape_html(self.url)

        result = f'\n<a href="{url}"><b>{title}</b></a>\n\nДата начала: {starts_at}\n'

        if self.ends_at is not None:
            result += f"Дата завершения: {self.ends_at.strftime('%H:%M, %d.%m.%Y')}\n"

        if self.description is not None:
            result += f"\nОписание: {self.description}\n"

        return result
