"""Иерархия ошибок приложения."""

from __future__ import annotations


class InfosecEventsBotError(Exception):
    """Базовая ошибка приложения."""


class ConfigError(InfosecEventsBotError):
    """Ошибка конфигурации (отсутствующие/некорректные переменные окружения)."""


class StorageError(InfosecEventsBotError):
    """Ошибка работы с хранилищем."""


class ParseError(InfosecEventsBotError):
    """Ошибка разбора источника мероприятий."""
