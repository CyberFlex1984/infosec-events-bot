use anyhow::{Context, Result};
use std::env;

pub struct Config {
    pub telegram_bot_token: String,
    pub database_url: String,
    pub update_interval_hours: u64,
    pub user_agent: String,
    pub proxy_url: Option<String>,
    pub proxy_url_tg: Option<String>,
}

impl Config {
    pub fn from_env() -> Result<Self> {
        let telegram_bot_token =
            env::var("TELEGRAM_BOT_TOKEN").context("TELEGRAM_BOT_TOKEN is not set")?;

        let database_url =
            env::var("DATABASE_URL").unwrap_or_else(|_| "sqlite://events.db?mode=rwc".to_string());

        let update_interval_hours = env::var("UPDATE_INTERVAL_HOURS")
            .unwrap_or_else(|_| "24".to_string())
            .parse()
            .context("UPDATE_INTERVAL_HOURS должен быть числом")?;

        let user_agent = env::var("USER_AGENT").unwrap_or_else(|_| {
            "Mozilla/5.0 (X11; Linux x86_64; rv:152.0) Gecko/20100101 Firefox/152.0".to_string()
        });

        let proxy_url = env::var("PROXY_URL").ok().filter(|s| !s.trim().is_empty());
        let proxy_url_tg = env::var("PROXY_URL_TG")
            .ok()
            .filter(|s| !s.trim().is_empty());

        Ok(Self {
            telegram_bot_token,
            database_url,
            update_interval_hours,
            user_agent,
            proxy_url,
            proxy_url_tg,
        })
    }
}
