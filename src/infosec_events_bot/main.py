"""Точка входа (порт src/main.rs)."""

from __future__ import annotations

import asyncio
import logging
import os

from dotenv import load_dotenv

from .bot import EventBot
from .config import Config
from .exceptions import ConfigError

logger = logging.getLogger("infosec_events_bot")


def setup_logging() -> None:
    level_name = os.getenv("LOG_LEVEL", "INFO").upper()
    level = getattr(logging, level_name, logging.INFO)
    logging.basicConfig(
        level=level,
        format="%(asctime)s | %(levelname)-7s | %(name)s | %(message)s",
    )


async def run() -> None:
    config = Config.from_env()
    bot = await EventBot.create(config)
    await bot.run()


def main() -> None:
    load_dotenv()
    setup_logging()

    try:
        asyncio.run(run())
    except ConfigError as err:
        logger.error("%s", err)
        raise SystemExit(1) from None
    except KeyboardInterrupt:
        logger.info("Получен сигнал завершения (Ctrl+C), мягко останавливаем бота...")
        logger.info("Бот и все фоновые задачи успешно остановлены. Пока!")


if __name__ == "__main__":
    main()
