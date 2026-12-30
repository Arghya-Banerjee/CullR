//! Resolve platform-specific config, cache and log locations.

use std::path::PathBuf;

pub(crate) struct Paths {
    pub(crate) config: PathBuf,
    pub(crate) database: PathBuf,
    pub(crate) log: PathBuf,
}

impl Paths {
    pub(crate) fn find() -> anyhow::Result<Self> {
        let roaming = dirs::config_dir()
            .ok_or_else(|| anyhow::anyhow!("configuration directory unavailable"))?
            .join("Cullr");
        let local = dirs::data_local_dir()
            .ok_or_else(|| anyhow::anyhow!("local data directory unavailable"))?
            .join("Cullr");
        Ok(Self {
            config: roaming.join("config.toml"),
            database: local.join("cache").join("thumbs.sqlite3"),
            log: local.join("logs").join("cullr.log"),
        })
    }
}
