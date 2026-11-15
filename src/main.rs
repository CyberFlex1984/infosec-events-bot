pub mod config;
pub mod event;

use anyhow::Result;

fn main() -> Result<()> {
    dotenvy::dotenv()?;

    let _config = config::Config::from_env()?;

    Ok(())
}
