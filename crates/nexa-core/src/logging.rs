use std::path::Path;
use tracing_appender::non_blocking::WorkerGuard;
use tracing_subscriber::{fmt, layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

/// Initializes structured rotating file logging and console logging.
/// Never logs secrets, passwords, or encryption keys.
pub fn init_logging(log_dir: &Path) -> Option<WorkerGuard> {
    let _ = std::fs::create_dir_all(log_dir);
    let file_appender = tracing_appender::rolling::daily(log_dir, "nexabackup.log");
    let (non_blocking, guard) = tracing_appender::non_blocking(file_appender);

    let env_filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,nexa_core=debug,nexa_db=debug,nexa_engine=debug"));

    let _ = tracing_subscriber::registry()
        .with(env_filter)
        .with(fmt::layer().with_target(true).with_ansi(false).with_writer(non_blocking))
        .with(fmt::layer().with_target(true).with_writer(std::io::stdout))
        .try_init();

    Some(guard)
}
