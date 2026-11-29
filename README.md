# Infosec Events Bot

Бот собирает анонсы мероприятий по информационной безопасности от вендоров.

## Источники

- BaumanTech
- Bi.Zone
- CyberCamp
- Kaspersky
- Positive Technologies

## Структура проекта

```text
src/infosec_events_bot/
├── parsers/       # Парсеры мероприятий
├── bot.py         # Логика бота
├── config.py      # Конфигурация
├── event.py       # Модель мероприятия
├── http.py        # HTTP-клиент для парсеров
├── storage.py     # Работа с хранилищем
├── main.py        # Точка входа
└── __main__.py    # Запуск через python -m infosec_events_bot
```

## Технологии

- Python 3.11+
- [aiogram 3](https://docs.aiogram.dev/) — Telegram Bot API
- [SQLAlchemy 2](https://docs.sqlalchemy.org/) (aiosqlite / asyncpg) — SQLite или PostgreSQL
- aiohttp + BeautifulSoup4 — загрузка и разбор страниц
- pydantic — разбор JSON API

## Настройка

Скопируйте шаблон переменных окружения:

```bash
cp .env.example .env
```

Заполните `.env`, сверившись с `.env.example` и `src/infosec_events_bot/config.py`. Не добавляйте секреты в Git.

## Запуск

```bash
python -m venv .venv
source .venv/bin/activate
pip install -e .

python -m infosec_events_bot
```

Либо после установки пакета:

```bash
infosec-events-bot
```

## Команды бота

| Команда | Описание |
| --- | --- |
| `/start` | Запустить бота и показать справку |
| `/events` | Показать все события |
| `/tags` | Вывести список всех доступных тегов |
| `/tag <тег>` | Показать события по тегу (пример: `/tag baumantech`) |
| `/about` | Подробнее о боте |

В канале, где бот является администратором, сообщение `/post_events` удаляется и вместо него публикуется афиша ближайших событий.

## Хранилище

По умолчанию используется SQLite (`DATABASE_URL=sqlite://events.db?mode=rwc`).
Для PostgreSQL укажите, например:

```env
DATABASE_URL=postgres://user:password@localhost:5432/events
```

## Проверка

```bash
pip install -e ".[dev]"
pytest
ruff check .
```

## Лицензия

См. файл [LICENSE](LICENSE).
