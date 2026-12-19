use bevy_app::{App, Plugin};
use tracing::{Level, debug};
use tracing_subscriber::EnvFilter;

// some of this yoinked from bevy_log

/// A simple plugin which enables [`tracing`] logs for our client.
///
/// We don't use `bevy_log` because it pulls in too many dependencies which
/// cannot be disabled. :(
///
/// If you're pulling in all of Bevy (like, for rendering), then you should
/// disable this plugin and use `bevy_log::LogPlugin` instead.
///
/// This plugin will not do anything if another logger was configured first.
pub struct LogPlugin {
    pub filter: String,
    pub level: Level,
}
impl Default for LogPlugin {
    fn default() -> Self {
        Self {
            filter: "".to_string(),
            level: Level::INFO,
        }
    }
}

impl Plugin for LogPlugin {
    fn build(&self, _app: &mut App) {
        // if RUST_LOG is set then use that, otherwise use the filter specified
        // in LogPlugin
        let env_filter = EnvFilter::builder().try_from_env().unwrap_or_else(|_| {
            EnvFilter::builder().parse_lossy(format!("{},{}", self.level, self.filter))
        });
        if tracing_subscriber::fmt()
            .with_env_filter(env_filter)
            .try_init()
            .is_err()
        {
            debug!(
                "azalea_client's LogPlugin failed to start, another logger was probably already enabled."
            )
        }
    }
}
