pub mod bot;
pub mod config;
pub mod event;
pub mod parsers;
pub mod storage;

use anyhow::Result;

use crate::bot::EventBot;

#[tokio::main]
async fn main() -> Result<()> {
    dotenvy::dotenv()?;
    tracing_subscriber::fmt::init();

    let config = config::Config::from_env()?;

    let bot = EventBot::new(config).await?;

    bot.run().await
}
