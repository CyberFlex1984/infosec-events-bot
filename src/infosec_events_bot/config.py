"""Конфигурация приложения (порт src/config.rs)."""

from __future__ import annotations

import os
from dataclasses import dataclass

from .exceptions import ConfigError

DEFAULT_DATABASE_URL = "sqlite://events.db?mode=rwc"
DEFAULT_USER_AGENT = "Mozilla/5.0 (X11; Linux x86_64; rv:152.0) Gecko/20100101 Firefox/152.0"
DEFAULT_UPDATE_INTERVAL_HOURS = 24


@dataclass(frozen=True)
class Config:
    telegram_bot_token: str
    database_url: str
    update_interval_hours: int
    user_agent: str
    proxy_url: str | None
    proxy_url_tg: str | None

    @property
    def update_interval_seconds(self) -> int:
        return self.update_interval_hours * 3600

    @classmethod
    def from_env(cls) -> Config:
        telegram_bot_token = os.getenv("TELEGRAM_BOT_TOKEN")
        if not telegram_bot_token:
            raise ConfigError("TELEGRAM_BOT_TOKEN is not set")

        database_url = os.getenv("DATABASE_URL", DEFAULT_DATABASE_URL)

        raw_interval = os.getenv("UPDATE_INTERVAL_HOURS", str(DEFAULT_UPDATE_INTERVAL_HOURS))
        try:
            update_interval_hours = int(raw_interval)
        except ValueError as err:
            raise ConfigError("UPDATE_INTERVAL_HOURS должен быть числом") from err

        user_agent = os.getenv("USER_AGENT", DEFAULT_USER_AGENT)

        return cls(
            telegram_bot_token=telegram_bot_token,
            database_url=database_url,
            update_interval_hours=update_interval_hours,
            user_agent=user_agent,
            proxy_url=_clean_optional(os.getenv("PROXY_URL")),
            proxy_url_tg=_clean_optional(os.getenv("PROXY_URL_TG")),
        )


def _clean_optional(value: str | None) -> str | None:
    """Пустая строка или одни пробелы эквивалентны отсутствию переменной."""
    if value is None or not value.strip():
        return None
    return value
