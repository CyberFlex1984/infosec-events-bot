use anyhow::{Context, Result};
use std::env;

pub struct Config {
    pub telegram_bot_token: String,
}

impl Config {
    pub fn from_env() -> Result<Self> {
        let telegram_bot_token =
            env::var("TELEGRAM_BOT_TOKEN").context("TELEGRAM_BOT_TOKEN is not set")?;

        Ok(Self { telegram_bot_token })
    }
}
