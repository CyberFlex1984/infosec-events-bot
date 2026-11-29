# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.2.0] - 2026-11-30

### Changed

- Проект полностью переписан с Rust на Python: aiogram 3 (Telegram), SQLAlchemy 2 (SQLite/PostgreSQL), aiohttp, BeautifulSoup4, pydantic.
- Логика команд (/start, /tags, /tag, /events, /about), обработчик канала /post_events, парсеры источников и схема БД сохранены 1:1.

### Removed

- Rust-реализация (Cargo.toml, src/*.rs, release-plz.toml).

## [0.1.0](https://github.com/CyberFlex1984/infosec-events-bot/releases/tag/v0.1.0) - 2026-11-26

### Other

- Merge pull request #31 from CyberFlex1984/fix/fix-changelog-1
