#![allow(unreachable_code)]
use std::{collections::HashMap, sync::Arc, time::Duration};

use anyhow::Context;
use futures::future::try_join_all;
use reqwest::{Client, Proxy};
use teloxide::{
    Bot,
    dispatching::{Dispatcher, HandlerExt, UpdateFilterExt},
    dptree,
    error_handlers::LoggingErrorHandler,
    macros::BotCommands,
    payloads::SendMessageSetters,
    requests::{Requester, ResponseResult},
    types::{Message, Update},
    update_listeners::Polling,
    utils::html::escape,
};
use tokio::{signal::ctrl_c, time};
use tracing::{error, info};

use crate::{config::Config, event::Event, parsers::Parser, storage::Storage};

pub struct EventBot {
    client: reqwest::Client,
    storage: Storage,
    tg: Bot,
    update_interval: Duration,
}

impl EventBot {
    pub async fn new(config: Config) -> anyhow::Result<Self> {
        let storage = Storage::new(&config.database_url).await?;

        let client_tg = {
            let mut builder = Client::builder();

            if let Some(url) = config.proxy_url_tg {
                let proxy = Proxy::all(url).context("Некорректный URL прокси в PROXY_URL")?;
                builder = builder.proxy(proxy);
            }

            builder.build().context("Не удалось собрать HTTP-клиент")?
        };

        let client = {
            let mut builder = Client::builder()
                .danger_accept_invalid_certs(true)
                .user_agent(config.user_agent);
            if let Some(url) = config.proxy_url {
                let proxy = Proxy::all(url).context("Некорректный URL прокси в PROXY_URL")?;
                builder = builder.proxy(proxy);
            }
            builder.build().context("Не удалось собрать HTTP-клиент")?
        };

        let tg = Bot::with_client(&config.telegram_bot_token, client_tg);

        let update_interval = Duration::from_hours(config.update_interval_hours);

        Ok(EventBot {
            client,
            storage,
            tg,
            update_interval,
        })
    }

    async fn sync_events(&self) -> anyhow::Result<()> {
        let binding = Parser::all();

        let parsers = binding.iter().map(|x| {
            let f = async |x: &Parser,
                           client: reqwest::Client|
                   -> anyhow::Result<(String, Vec<crate::event::Event>)> {
                Ok((x.tag().to_string(), x.parse(&client).await?))
            };
            f(x, self.client.clone())
        });

        let results: HashMap<String, Vec<_>> = try_join_all(parsers).await?.into_iter().collect();

        self.storage.add_events_by_tag(&results).await?;

        Ok(())
    }

    pub async fn run(self) -> anyhow::Result<()> {
        let app = Arc::new(self);

        info!("Запускаю первичный парсинг...");
        match app.sync_events().await {
            Ok(()) => info!("Плановое обновление завершено успешно!"),
            Err(err) => error!("Ошибка первичного парсинга (продолжаем запуск): {err:#}"),
        }

        let worker_app = Arc::clone(&app);
        let worker_handle = tokio::spawn(async move {
            loop {
                time::sleep(worker_app.update_interval).await;
                info!("Начинаю плановое обновление базы...");
                match worker_app.sync_events().await {
                    Ok(()) => info!("Плановое обновление завершено успешно!"),
                    Err(err) => error!("Ошибка планового обновления: {err:#}"),
                }
            }
        });

        info!("Telegram-бот запущен и готов к работе");

        let handler = dptree::entry()
            .branch(
                Update::filter_message()
                    .filter_command::<Command>()
                    .endpoint(Self::handle_command),
            )
            .branch(Update::filter_channel_post().endpoint(Self::handle_channel_post));

        let mut dispatcher = Dispatcher::builder(app.tg.clone(), handler)
            .dependencies(dptree::deps![Arc::clone(&app)])
            .build();

        let listener = Polling::builder(app.tg.clone())
            .allowed_updates(vec![])
            .drop_pending_updates()
            .build();

        let shutdown_token = dispatcher.shutdown_token();

        tokio::select! {
            _ = dispatcher.dispatch_with_listener(
                listener,
                LoggingErrorHandler::with_custom_text("Ошибка в update listener"),
            ) => {
                info!("Диспетчер Telegram завершил работу.");
            }
            _ = ctrl_c() => {
                info!("Получен сигнал завершения (Ctrl+C), мягко останавливаем бота...");

                if let Ok(fut) = shutdown_token.shutdown() {
                    let _ = tokio::time::timeout(std::time::Duration::from_secs(2), fut).await;
                }
            }
        }

        worker_handle.abort();

        info!("Бот и все фоновые задачи успешно остановлены. Пока!");

        Ok(())
    }

    async fn handle_channel_post(bot: Bot, post: Message, app: Arc<Self>) -> ResponseResult<()> {
        let Some(text) = post.text() else {
            return Ok(());
        };

        if text.trim() == "/post_events" {
            let _ = bot.delete_message(post.chat.id, post.id).await;

            if let Ok(events) = app.storage.find_all(10).await {
                let events = events
                    .into_iter()
                    .filter(|x| !x.0.has_started().unwrap_or_default())
                    .rev()
                    .collect::<Vec<_>>();
                let response = format_events_list(&events, "Ближайшие ИБ-мероприятия");
                bot.send_message(post.chat.id, response)
                    .parse_mode(teloxide::types::ParseMode::Html)
                    .await?;
            };
        }
        Ok(())
    }

    async fn handle_command(
        bot: Bot,
        msg: Message,
        cmd: Command,
        app: Arc<Self>,
    ) -> ResponseResult<()> {
        match cmd {
            Command::Start => {
                bot.send_message(msg.chat.id, "Привет!\nЖми /events, чтобы увидеть афишу ИБ-ивентов.\nЖми /tags, чтобы увидеть все теги\nПиши /tag тег, чтобы получить мероприятия вендора\nПиши /about, чтобы получить сводку по боту").await?;
            }
            Command::Tags => {
                let formatted = Parser::all()
                    .into_iter()
                    .map(|x| format!("- <code>{}</code> - /tag {}", x.name(), x.tag()))
                    .collect::<Vec<_>>()
                    .join("\n");

                let text = format!(
                    "<b>Доступные теги:</b>\n\n{formatted}\n\nИспользуй: <code>/tag название</code>"
                );

                bot.send_message(msg.chat.id, text)
                    .parse_mode(teloxide::types::ParseMode::Html)
                    .await?;
            }
            Command::Tag(raw_tag) => {
                let tag = raw_tag.trim().trim_start_matches('#').to_lowercase();

                if tag.is_empty() {
                    bot.send_message(
                            msg.chat.id,
                    "Укажи тег после команды.\nПример: <code>/tag baumantech</code>\nПосмотреть все теги: /tags").parse_mode(teloxide::types::ParseMode::Html).await?;
                    return Ok(());
                }

                match app.storage.find_by_tag(&tag, 10).await {
                    Ok(events) if events.is_empty() => {
                        bot.send_message(
                            msg.chat.id,
                            format!("По тегу <b>#{tag}</b> ближайших событий не найдено.\nСписок всех тегов: /tags")
                        ).parse_mode(teloxide::types::ParseMode::Html)
                        .await?;
                    }
                    Ok(events) => {
                        let events = events
                            .into_iter()
                            .filter(|x| !x.has_started().unwrap_or_default())
                            .map(|x| (x, Some(tag.clone())))
                            .rev()
                            .collect::<Vec<_>>();
                        let header = format!("Мероприятия по тегу #{}", tag);

                        let res = format_events_list(&events, &header);

                        bot.send_message(msg.chat.id, res)
                            .parse_mode(teloxide::types::ParseMode::Html)
                            .await?;
                    }
                    Err(err) => {
                        error!(tag = %tag, "Ошибка поиска по тегу: {err:#}");
                        bot.send_message(msg.chat.id, "Ошибка при поиске мероприятий.")
                            .await?;
                    }
                }
            }
            Command::Events => match app.storage.find_all(10).await {
                Ok(events) => {
                    let events = events
                        .into_iter()
                        .filter(|(x, _tag)| !x.has_started().unwrap_or_default())
                        .rev()
                        .collect::<Vec<_>>();
                    let header = "Список всех мероприятий".to_string();

                    let res = format_events_list(&events, &header);

                    bot.send_message(msg.chat.id, res)
                        .parse_mode(teloxide::types::ParseMode::Html)
                        .await?;
                }
                Err(err) => {
                    error!("Ошибка поиска мероприятий: {err:#}");
                    bot.send_message(msg.chat.id, "Ошибка при поиске мероприятий.")
                        .await?;
                }
            },
            Command::About => {
                bot.send_message(
                    msg.chat.id,
                    r#"
Хватит собирать анонсы ИБ-ивентов по десяткам чатов и сайтов. 
Я автоматически парсю расписания крупных ИБ-компаний и собираю конференции и митапы в одном месте.
Умею отдавать ближайшие события и фильтровать их по тегам.
Сделано на Rust 🦀
Разработчик: @M0NST3R_65537
Канал автора: @snowflake_65537
                "#,
                )
                .await?;
            }
        }
        Ok(())
    }
}

#[derive(BotCommands, Clone)]
#[command(rename_rule = "lowercase", description = "Доступные команды")]
pub enum Command {
    #[command(description = "Запустить бота и показать справку")]
    Start,
    #[command(description = "Вывести список всех доступных тегов")]
    Tags,
    #[command(description = "Показать события по тегу (пример: /tag baumantech")]
    Tag(String),
    #[command(description = "Показать все события")]
    Events,
    #[command(description = "Подробнее о боте")]
    About,
}

impl Event {
    pub fn to_telegram_html(&self) -> String {
        let title = escape(&self.title);
        let starts_at = escape(&self.starts_at.strftime("%H:%M, %d.%m.%Y").to_string());
        // let ends_at = escape(&self.ends_at.map_or_else(
        //     || "Нет данных".to_string(),
        //     |x| x.strftime("%H:%M, %d.%m.%Y").to_string(),
        // ));

        // let description = escape(
        //     &self
        //         .description
        //         .clone()
        //         .unwrap_or_else(|| "Нет данных".to_string()),
        // );
        let url = escape(self.url.as_str());

        /*
        format!(
            "\n<a href=\"{url}\"><b>{title}</b></a>\n\nДата начала: {starts_at}\nДата конца: {ends_at}\n\nОписание: {description}\n"
        )*/
        let mut res =
            format!("\n<a href=\"{url}\"><b>{title}</b></a>\n\nДата начала: {starts_at}\n");

        if let Some(ends_at) = self.ends_at {
            res.push_str(&format!(
                "Дата завершения: {}\n",
                ends_at.strftime("%H:%M, %d.%m.%Y")
            ));
        }

        if let Some(ref description) = self.description {
            res.push_str(&format!("\nОписание: {}\n", description));
        }

        res
    }
}

fn format_events_list(events: &[(Event, Option<String>)], header: &str) -> String {
    if events.is_empty() {
        return "По твоему запросу ближайших мероприятий пока не найдено.".to_string();
    }

    let mut output = format!("<b>{}</b>\n", escape(header));

    for (idx, event) in events.iter().enumerate() {
        let mut card = event.0.to_telegram_html();
        card.push_str(&format!(
            "\n<b>#{}</b>\n",
            event.1.clone().unwrap_or_default()
        ));

        const TELEGRAM_MAX_LEN: usize = 4000;
        if output.len() + card.len() > TELEGRAM_MAX_LEN {
            let remaining = events.len() - idx;
            output.push_str(&format!(
                "<i>... и ещё {remaining} событий. Уточни фильтр через /tag</i>"
            ));
            break;
        }

        output.push_str(&card);
    }

    output
}
