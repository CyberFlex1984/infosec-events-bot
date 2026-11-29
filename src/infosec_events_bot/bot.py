"""Логика Telegram-бота (порт src/bot.rs с teloxide на aiogram 3)."""

from __future__ import annotations

import asyncio
import logging
from contextlib import suppress

from aiogram import Bot, Dispatcher, Router
from aiogram.client.default import DefaultBotProperties
from aiogram.client.session.aiohttp import AiohttpSession
from aiogram.enums import ParseMode
from aiogram.filters import Command, CommandObject
from aiogram.types import Message

from .config import Config
from .event import Event, escape_html
from .http import HttpClient
from .parsers import all_parsers
from .storage import Storage

logger = logging.getLogger(__name__)

TELEGRAM_MAX_LEN = 4000

START_TEXT = (
    "Привет!\n"
    "Жми /events, чтобы увидеть афишу ИБ-ивентов.\n"
    "Жми /tags, чтобы увидеть все теги\n"
    "Пиши /tag тег, чтобы получить мероприятия вендора\n"
    "Пиши /about, чтобы получить сводку по боту"
)

ABOUT_TEXT = (
    "Хватит собирать анонсы ИБ-ивентов по десяткам чатов и сайтов.\n"
    "Я автоматически парсю расписания крупных ИБ-компаний и собираю "
    "конференции и митапы в одном месте.\n"
    "Умею отдавать ближайшие события и фильтровать их по тегам.\n"
    "Сделано на Python 🐍\n"
    "Разработчик: @M0NST3R_65537\n"
    "Канал автора: @snowflake_65537"
)


class EventBot:
    """Бот: периодический сбор событий и ответы на команды."""

    def __init__(self, config: Config, storage: Storage, tg: Bot, http: HttpClient) -> None:
        self.config = config
        self.storage = storage
        self.tg = tg
        self.http = http

        self.router = Router(name="events")
        self._register_handlers()

    @classmethod
    async def create(cls, config: Config) -> EventBot:
        storage = await Storage.create(config.database_url)

        session = AiohttpSession(proxy=config.proxy_url_tg)
        tg = Bot(
            token=config.telegram_bot_token,
            session=session,
            default=DefaultBotProperties(parse_mode=ParseMode.HTML),
        )

        http = HttpClient(user_agent=config.user_agent, proxy_url=config.proxy_url)

        return cls(config=config, storage=storage, tg=tg, http=http)

    def _register_handlers(self) -> None:
        self.router.message.register(self._cmd_start, Command("start"))
        self.router.message.register(self._cmd_tags, Command("tags"))
        self.router.message.register(self._cmd_tag, Command("tag"))
        self.router.message.register(self._cmd_events, Command("events"))
        self.router.message.register(self._cmd_about, Command("about"))
        self.router.channel_post.register(self._channel_post)

    # ------------------------------------------------------------------
    # Сбор событий
    # ------------------------------------------------------------------

    async def sync_events(self) -> None:
        """Параллельно опрашивает все источники и сохраняет результат.

        Как и try_join_all! в оригинале: если хоть один парсер упал,
        вся синхронизация завершается ошибкой и события не сохраняются.
        """
        parsers = all_parsers()
        results = await asyncio.gather(*(parser.parse(self.http) for parser in parsers))
        events_by_tag = {
            parser.tag: events for parser, events in zip(parsers, results, strict=True)
        }

        await self.storage.add_events_by_tag(events_by_tag)

    async def _periodic_sync(self) -> None:
        while True:
            await asyncio.sleep(self.config.update_interval_seconds)
            logger.info("Начинаю плановое обновление базы...")
            try:
                await self.sync_events()
            except Exception as err:
                logger.error("Ошибка планового обновления: %s", err)
            else:
                logger.info("Плановое обновление завершено успешно!")

    async def run(self) -> None:
        try:
            await self.tg.delete_webhook(drop_pending_updates=True)
        except Exception as err:
            logger.warning("Не удалось сбросить отложенные обновления: %s", err)

        logger.info("Запускаю первичный парсинг...")
        try:
            await self.sync_events()
        except Exception as err:
            logger.error("Ошибка первичного парсинга (продолжаем запуск): %s", err)
        else:
            logger.info("Плановое обновление завершено успешно!")

        worker = asyncio.create_task(self._periodic_sync())
        logger.info("Telegram-бот запущен и готов к работе")

        dispatcher = Dispatcher()
        dispatcher["event_bot"] = self
        dispatcher.include_router(self.router)

        try:
            await dispatcher.start_polling(self.tg)
            logger.info("Диспетчер Telegram завершил работу.")
        finally:
            worker.cancel()
            with suppress(asyncio.CancelledError):
                await worker
            await self.http.aclose()
            logger.info("Бот и все фоновые задачи успешно остановлены. Пока!")

    # ------------------------------------------------------------------
    # Команды
    # ------------------------------------------------------------------

    async def _cmd_start(self, message: Message) -> None:
        await message.answer(START_TEXT)

    async def _cmd_tags(self, message: Message) -> None:
        formatted = "\n".join(
            f"- <code>{parser.name}</code> - /tag {parser.tag}" for parser in all_parsers()
        )
        text = f"<b>Доступные теги:</b>\n\n{formatted}\n\nИспользуй: <code>/tag название</code>"
        await message.answer(text)

    async def _cmd_tag(self, message: Message, command: CommandObject) -> None:
        raw_tag = command.args or ""
        tag = raw_tag.strip().lstrip("#").lower()

        if not tag:
            await message.answer(
                "Укажи тег после команды.\n"
                "Пример: <code>/tag baumantech</code>\n"
                "Посмотреть все теги: /tags"
            )
            return

        try:
            events = await self.storage.find_by_tag(tag, 10)
        except Exception as err:
            logger.error("Ошибка поиска по тегу: %s", err)
            await message.answer("Ошибка при поиске мероприятий.")
            return

        if not events:
            await message.answer(
                f"По тегу <b>#{tag}</b> ближайших событий не найдено.\n"
                "Список всех тегов: /tags"
            )
            return

        upcoming = [(event, tag) for event in events if not _has_started_safe(event)][::-1]
        header = f"Мероприятия по тегу #{tag}"

        await message.answer(format_events_list(upcoming, header))

    async def _cmd_events(self, message: Message) -> None:
        try:
            events = await self.storage.find_all(10)
        except Exception as err:
            logger.error("Ошибка поиска мероприятий: %s", err)
            await message.answer("Ошибка при поиске мероприятий.")
            return

        upcoming = [pair for pair in events if not _has_started_safe(pair[0])][::-1]

        await message.answer(format_events_list(upcoming, "Список всех мероприятий"))

    async def _cmd_about(self, message: Message) -> None:
        await message.answer(ABOUT_TEXT)

    # ------------------------------------------------------------------
    # Посты в каналах
    # ------------------------------------------------------------------

    async def _channel_post(self, message: Message) -> None:
        text = message.text or ""
        if text.strip() != "/post_events":
            return

        with suppress(Exception):
            await message.delete()

        try:
            events = await self.storage.find_all(10)
        except Exception as err:
            logger.error("Ошибка поиска мероприятий для /post_events: %s", err)
            return

        upcoming = [pair for pair in events if not _has_started_safe(pair[0])][::-1]

        await message.answer(format_events_list(upcoming, "Ближайшие ИБ-мероприятия"))


def _has_started_safe(event: Event) -> bool:
    """Аналог has_started().unwrap_or_default(): при ошибке считаем, что не началось."""
    try:
        return event.has_started()
    except Exception:
        return False


def format_events_list(events: list[tuple[Event, str | None]], header: str) -> str:
    if not events:
        return "По твоему запросу ближайших мероприятий пока не найдено."

    output = f"<b>{escape_html(header)}</b>\n"

    for index, (event, tag) in enumerate(events):
        card = event.to_telegram_html()
        card += f"\n<b>#{tag or ''}</b>\n"

        if len(output) + len(card) > TELEGRAM_MAX_LEN:
            remaining = len(events) - index
            output += f"<i>... и ещё {remaining} событий. Уточни фильтр через /tag</i>"
            break

        output += card

    return output
