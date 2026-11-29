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
src/
├── parsers/       # Парсеры мероприятий
├── bot.rs         # Логика бота
├── config.rs      # Конфигурация
├── event.rs       # Модель мероприятия
├── parsers.rs     # Подключение парсеров
├── storage.rs     # Работа с хранилищем
└── main.rs        # Точка входа
```

## Настройка

Скопируйте шаблон переменных окружения:

```bash
cp .env.example .env
```

Заполните `.env`, сверившись с `.env.example` и `src/config.rs`. Не добавляйте секреты в Git.

## Запуск

```bash
cargo run
```

Сборка оптимизированной версии:

```bash
cargo build --release
```

## Проверка

```bash
cargo check
cargo test
```

## Лицензия

См. файл [LICENSE](LICENSE).
