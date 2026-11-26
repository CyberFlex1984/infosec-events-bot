pub mod config;
pub mod event;
pub mod parsers;
pub mod storage;

use anyhow::Result;

fn main() -> Result<()> {
    dotenvy::dotenv()?;

    let _config = config::Config::from_env()?;

    Ok(())
}
