use anyhow::{Context, Result};
use std::env;

pub struct Config {
    pub telegram_bot_token: String,
    pub database_url: String,
}

impl Config {
    pub fn from_env() -> Result<Self> {
        let telegram_bot_token =
            env::var("TELEGRAM_BOT_TOKEN").context("TELEGRAM_BOT_TOKEN is not set")?;

        let database_url =
            env::var("DATABASE_URL").unwrap_or_else(|_| "sqlite://events.db?mode=rwc".to_string());

        Ok(Self {
            telegram_bot_token,
            database_url,
        })
    }
}
